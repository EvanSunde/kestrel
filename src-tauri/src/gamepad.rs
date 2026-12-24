//! Controller input via gilrs → "gamepad" events for the UI's spatial navigation.
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gilrs::{Axis, Button, EventType, Gilrs};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

#[derive(Serialize, Clone)]
struct PadEvent { button: &'static str, repeat: bool }

#[derive(Serialize, Clone)]
pub struct PadInfo { pub id: usize, pub name: String }

fn name(b: Button) -> Option<&'static str> {
    Some(match b {
        Button::South => "a",
        Button::East => "b",
        Button::West => "x",
        Button::North => "y",
        Button::LeftTrigger => "lb",
        Button::RightTrigger => "rb",
        Button::LeftTrigger2 => "lt",
        Button::RightTrigger2 => "rt",
        Button::Select => "select",
        Button::Start => "start",
        Button::Mode => "guide",
        Button::LeftThumb => "ls",
        Button::RightThumb => "rs",
        Button::DPadUp => "up",
        Button::DPadDown => "down",
        Button::DPadLeft => "left",
        Button::DPadRight => "right",
        _ => return None,
    })
}

const REPEAT_DELAY: Duration = Duration::from_millis(380);
const REPEAT_RATE: Duration = Duration::from_millis(95);

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        let mut gilrs = match Gilrs::new() {
            Ok(g) => g,
            Err(e) => { log::warn!("controller support unavailable: {e}"); return; }
        };
        // held direction/button → (next repeat time)
        let mut held: HashMap<&'static str, Instant> = HashMap::new();
        let mut stick: Option<&'static str> = None;
        loop {
            // Sleep until input or the next held direction needs repeating.
            let timeout = held.values().min().map(|next| next.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)));
            let event = gilrs.next_event_blocking(timeout);
            if event.is_none() && held.is_empty() { continue; }
            let game_running = app.state::<AppState>().running.lock().values().any(|r| !r.tool);
            let focused = !game_running && app.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(false);
            if !focused {
                held.clear();
                stick = None;
            }
            if let Some(ev) = event {
                match ev.event {
                    EventType::Connected | EventType::Disconnected => {
                        held.clear();
                        stick = None;
                        let _ = app.emit("gamepads-changed", ());
                    }
                    EventType::ButtonPressed(b, _) => {
                        let Some(n) = name(b) else { continue };
                        if n == "guide" && !game_running {
                            crate::tray::show_window(&app);
                            let _ = app.emit("gamepad", PadEvent { button: n, repeat: false });
                            continue;
                        }
                        if !focused { continue; }
                        let _ = app.emit("gamepad", PadEvent { button: n, repeat: false });
                        if matches!(n, "up" | "down" | "left" | "right") { held.insert(n, Instant::now() + REPEAT_DELAY); }
                    }
                    EventType::ButtonReleased(b, _) => { if let Some(n) = name(b) { held.remove(n); } }
                    EventType::AxisChanged(axis, v, _) => {
                        if !focused { continue; }
                        let dir = match axis {
                            Axis::LeftStickX if v > 0.6 => Some("right"),
                            Axis::LeftStickX if v < -0.6 => Some("left"),
                            Axis::LeftStickY if v > 0.6 => Some("up"),
                            Axis::LeftStickY if v < -0.6 => Some("down"),
                            Axis::LeftStickX | Axis::LeftStickY if v.abs() < 0.35 => {
                                if let Some(s) = stick { let horiz = matches!(s, "left" | "right"); if horiz == (axis == Axis::LeftStickX) { held.remove(s); stick = None; } }
                                None
                            }
                            _ => None,
                        };
                        if let Some(d) = dir {
                            if stick != Some(d) {
                                if let Some(s) = stick { held.remove(s); }
                                stick = Some(d);
                                let _ = app.emit("gamepad", PadEvent { button: d, repeat: false });
                                held.insert(d, Instant::now() + REPEAT_DELAY);
                            }
                        }
                    }
                    _ => {}
                }
            }
            let now = Instant::now();
            for (n, next) in held.iter_mut() {
                if now >= *next {
                    let _ = app.emit("gamepad", PadEvent { button: n, repeat: true });
                    *next = now + REPEAT_RATE;
                }
            }
        }
    });
}

pub fn list() -> Vec<PadInfo> {
    match Gilrs::new() {
        Ok(g) => g.gamepads().map(|(id, p)| PadInfo { id: usize::from(id), name: p.name().to_string() }).collect(),
        Err(_) => vec![],
    }
}

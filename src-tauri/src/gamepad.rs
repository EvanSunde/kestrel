//! Controller input via gilrs → "gamepad" events for the UI's spatial navigation.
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
const REPEAT_RATE: Duration = Duration::from_millis(155);

// Lock to one axis until it returns to the inner dead zone. Diagonal noise
// must not alternate between two directions or start two repeat timers.
#[derive(Default)]
struct Stick {
    x: f32,
    y: f32,
    direction: Option<&'static str>,
}

impl Stick {
    fn update(&mut self, axis: Axis, value: f32) -> Option<&'static str> {
        match axis {
            Axis::LeftStickX => self.x = value,
            Axis::LeftStickY => self.y = value,
            _ => return self.direction,
        }
        let held = match self.direction {
            Some("left") => -self.x,
            Some("right") => self.x,
            Some("up") => self.y,
            Some("down") => -self.y,
            _ => 0.0,
        };
        if held > 0.38 { return self.direction; }
        self.direction = if self.x.abs().max(self.y.abs()) < 0.68 {
            None
        } else if self.x.abs() >= self.y.abs() {
            Some(if self.x > 0.0 { "right" } else { "left" })
        } else {
            Some(if self.y > 0.0 { "up" } else { "down" })
        };
        self.direction
    }
}

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        let mut gilrs = match Gilrs::new() {
            Ok(g) => g,
            Err(e) => { log::warn!("controller support unavailable: {e}"); return; }
        };
        let mut held: Option<(&'static str, Instant)> = None;
        let mut dpad = None;
        let mut stick = Stick::default();
        loop {
            let timeout = held.map(|(_, next)| next.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)));
            let event = gilrs.next_event_blocking(timeout);
            if event.is_none() && held.is_none() { continue; }
            let game_running = app.state::<AppState>().running.lock().values().any(|r| !r.tool);
            let focused = !game_running && app.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(false);
            if !focused || event.as_ref().is_some_and(|e| matches!(e.event, EventType::Connected | EventType::Disconnected)) {
                held = None;
                stick = Stick::default();
                dpad = None;
            }
            if let Some(ev) = event {
                match ev.event {
                    EventType::Connected | EventType::Disconnected => { let _ = app.emit("gamepads-changed", ()); }
                    EventType::ButtonPressed(Button::Mode, _) if !game_running => {
                        crate::tray::show_window(&app);
                        let _ = app.emit("gamepad", PadEvent { button: "guide", repeat: false });
                    }
                    EventType::ButtonPressed(b, _) if focused => {
                        if let Some(button) = name(b) {
                            if matches!(button, "up" | "down" | "left" | "right") {
                                dpad = Some(button);
                            } else {
                                let _ = app.emit("gamepad", PadEvent { button, repeat: false });
                            }
                        }
                    }
                    EventType::ButtonReleased(b, _) if name(b) == dpad => dpad = None,
                    EventType::AxisChanged(axis, value, _) if focused => { stick.update(axis, value); }
                    _ => {}
                }
            }
            let Some(button) = dpad.or(stick.direction) else { held = None; continue };
            let now = Instant::now();
            let repeat = match held {
                Some((prev, next)) if prev == button => {
                    if now < next { continue; }
                    true
                }
                _ => false,
            };
            let _ = app.emit("gamepad", PadEvent { button, repeat });
            held = Some((button, now + if repeat { REPEAT_RATE } else { REPEAT_DELAY }));
        }
    });
}

pub fn list() -> Vec<PadInfo> {
    match Gilrs::new() {
        Ok(g) => g.gamepads().map(|(id, p)| PadInfo { id: usize::from(id), name: p.name().to_string() }).collect(),
        Err(_) => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagonal_noise_and_release_do_not_skip_steps() {
        let mut s = Stick::default();
        assert_eq!(s.update(Axis::LeftStickX, 0.5), None);
        assert_eq!(s.update(Axis::LeftStickX, 0.8), Some("right"));
        assert_eq!(s.update(Axis::LeftStickY, 0.9), Some("right"));
        assert_eq!(s.update(Axis::LeftStickX, 0.4), Some("right"));
        assert_eq!(s.update(Axis::LeftStickX, 0.1), Some("up"));
        assert_eq!(s.update(Axis::LeftStickY, 0.0), None);
        assert_eq!(s.update(Axis::LeftStickY, -1.0), Some("down"));
        assert_eq!(s.update(Axis::LeftStickY, 1.0), Some("up"));
    }
}

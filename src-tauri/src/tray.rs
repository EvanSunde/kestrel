//! System tray: show/hide, recent games, stop running games, Big Picture, quit.
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Listener, Manager};

use crate::state::AppState;

const ID: &str = "kestrel-tray";

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let st = app.state::<AppState>();
    let visible = app.get_webview_window("main").and_then(|w| w.is_visible().ok()).unwrap_or(true);
    let m = Menu::new(app)?;
    m.append(&MenuItem::with_id(app, "toggle", if visible { "Hide Kestrel" } else { "Show Kestrel" }, true, None::<&str>)?)?;

    let running: Vec<i64> = st.running.lock().values().filter(|r| !r.tool).map(|r| r.game_id).collect();
    let mut games = st.db.list_games().unwrap_or_default();
    games.retain(|g| running.contains(&g.id) || (g.last_played.is_some() && !g.hidden));
    crate::commands::mark_installed(&mut games);
    if !running.is_empty() {
        m.append(&PredefinedMenuItem::separator(app)?)?;
        for id in &running {
            if let Some(g) = games.iter().find(|g| g.id == *id) {
                m.append(&MenuItem::with_id(app, format!("stop:{id}"), format!("Stop {}", g.title), true, None::<&str>)?)?;
            }
        }
    }

    let mut recent: Vec<_> = games.iter().filter(|g| g.last_played.is_some() && !g.hidden && g.installed && !running.contains(&g.id)).collect();
    recent.sort_by(|a, b| b.last_played.cmp(&a.last_played));
    if !recent.is_empty() {
        m.append(&PredefinedMenuItem::separator(app)?)?;
        m.append(&MenuItem::with_id(app, "label", "Play", false, None::<&str>)?)?;
        for g in recent.into_iter().take(6) {
            m.append(&MenuItem::with_id(app, format!("play:{}", g.id), &g.title, true, None::<&str>)?)?;
        }
    }

    m.append(&PredefinedMenuItem::separator(app)?)?;
    m.append(&MenuItem::with_id(app, "bigpicture", "Big Picture", true, None::<&str>)?)?;
    m.append(&MenuItem::with_id(app, "quit", "Quit Kestrel", true, None::<&str>)?)?;
    Ok(m)
}

pub fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    refresh(app);
}

pub fn hide_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") { let _ = w.hide(); }
    refresh(app);
}

/// Is a tray host (StatusNotifierWatcher) running? Without one the icon is invisible, so
/// hiding the window would leave no way back. Stock GNOME needs the AppIndicator extension.
pub fn host_available() -> bool {
    let check = || -> zbus::Result<bool> {
        let c = zbus::blocking::Connection::session()?;
        let reply = c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &("org.kde.StatusNotifierWatcher",))?;
        reply.body().deserialize::<bool>()
    };
    check().unwrap_or(false)
}

/// A tray icon exists *and* something is showing it.
pub fn is_active(app: &AppHandle) -> bool { app.tray_by_id(ID).is_some() && host_available() }

/// Rebuild the menu (recent games and running games change over time).
pub fn refresh(app: &AppHandle) {
    if app.tray_by_id(ID).is_none() { return; }
    if let Some(t) = app.tray_by_id(ID) {
        if let Ok(m) = menu(app) { let _ = t.set_menu(Some(m)); }
    }
}

fn create(app: &AppHandle) -> tauri::Result<()> {
    let icon = app.default_window_icon().cloned().ok_or_else(|| tauri::Error::AssetNotFound("icon".into()))?;
    TrayIconBuilder::with_id(ID)
        .icon(icon)
        .tooltip("Kestrel")
        .menu(&menu(app)?)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, ev| {
            let id = ev.id().as_ref().to_string();
            match id.as_str() {
                "toggle" => {
                    let visible = app.get_webview_window("main").and_then(|w| w.is_visible().ok()).unwrap_or(false);
                    if visible { hide_window(app) } else { show_window(app) }
                }
                "bigpicture" => { show_window(app); let _ = app.emit("open-big-picture", ()); }
                "quit" => app.exit(0),
                other => {
                    if let Some(gid) = other.strip_prefix("play:").and_then(|s| s.parse::<i64>().ok()) {
                        if let Err(e) = crate::launcher::launch(app, gid, None) { show_window(app); let _ = app.emit("toast-error", e.to_string()); }
                    } else if let Some(gid) = other.strip_prefix("stop:").and_then(|s| s.parse::<i64>().ok()) {
                        let _ = crate::launcher::stop(app, gid);
                    }
                }
            }
        })
        .build(app)?;
    Ok(())
}

/// Create or remove the tray to match settings. Returns whether a tray is showing.
pub fn apply(app: &AppHandle) -> bool {
    let enabled = app.state::<AppState>().settings.read().tray;
    match (enabled, app.tray_by_id(ID).is_some()) {
        (true, false) => {
            if let Err(e) = create(app) { log::warn!("tray unavailable: {e}"); }
        }
        (false, _) => { let _ = app.remove_tray_by_id(ID); }
        _ => {}
    }
    is_active(app)
}

/// Keep the menu current as games start, stop and get played.
pub fn listen(app: &AppHandle) {
    for ev in ["library-changed", "game-started", "game-stopped", "game-updated"] {
        let h = app.clone();
        app.listen_any(ev, move |_| refresh(&h));
    }
}

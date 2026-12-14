//! Scan → add → enrich pipeline, Steam import and the folder watcher.
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::models::{Game, GameKind};
use crate::state::AppState;
use crate::{metadata, scanner, steam};

#[derive(Serialize, Clone)]
pub struct ScanResult { pub added: Vec<Game>, pub steam_added: usize }

#[derive(Serialize, Clone)]
struct MetaProgress { done: usize, total: usize, title: String }

pub async fn scan_and_add(app: &AppHandle) -> crate::error::Result<ScanResult> {
    let state = app.state::<AppState>();
    {
        let mut s = state.scanning.lock();
        if *s { return Ok(ScanResult { added: vec![], steam_added: 0 }); }
        *s = true;
    }
    let _ = app.emit("scan-state", true);
    let settings = state.settings.read().clone();
    let db = state.db.clone();
    let folders = settings.library_folders.clone();
    let candidates = tokio::task::spawn_blocking(move || scanner::scan(&db, &folders)).await.unwrap_or_default();

    let mut added = Vec::new();
    for c in &candidates {
        let mut g = scanner::candidate_to_game(c);
        if let Ok(id) = state.db.insert_game(&g) { g.id = id; added.push(g); }
    }

    let mut steam_added = 0;
    if settings.import_steam {
        for app_info in steam::installed_apps() {
            if state.db.find_by_steam_appid(app_info.appid, "steam").ok().flatten().is_some() { continue; }
            let dir = app_info.install_dir.to_string_lossy().to_string();
            if state.db.is_ignored(&format!("steam:{}", app_info.appid)) { continue; }
            let mut g = Game::new(&app_info.name, GameKind::Steam, &format!("steam:{}", app_info.appid), &dir);
            g.steam_appid = Some(app_info.appid);
            if let Ok(id) = state.db.insert_game(&g) { g.id = id; added.push(g); steam_added += 1; }
        }
    }

    *state.scanning.lock() = false;
    let _ = app.emit("scan-state", false);
    if !added.is_empty() {
        let _ = app.emit("library-changed", ());
        if settings.auto_metadata {
            let ids: Vec<i64> = added.iter().map(|g| g.id).collect();
            let app2 = app.clone();
            tauri::async_runtime::spawn(async move { enrich(&app2, ids).await });
        }
    }
    Ok(ScanResult { added, steam_added })
}

/// Fetch metadata + art for games, one at a time (gentle on the Steam store API).
pub async fn enrich(app: &AppHandle, ids: Vec<i64>) {
    let state = app.state::<AppState>();
    let key = state.settings.read().steamgriddb_key.clone();
    let total = ids.len();
    for (i, id) in ids.into_iter().enumerate() {
        let Ok(mut g) = state.db.get_game(id) else { continue };
        let _ = app.emit("metadata-progress", MetaProgress { done: i, total, title: g.title.clone() });
        let ok = metadata::auto_enrich(&mut g, &key).await;
        if ok {
            let _ = state.db.update_game(&g);
            let _ = app.emit("game-updated", g.id);
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    let _ = app.emit("metadata-progress", MetaProgress { done: total, total, title: String::new() });
    let _ = app.emit("library-changed", ());
}

/// (Re)start the folder watcher: new folders appearing in a library folder trigger a scan.
pub fn restart_watcher(app: &AppHandle) {
    use notify::RecursiveMode;
    let state = app.state::<AppState>();
    let settings = state.settings.read().clone();
    *state.watcher.lock() = None;
    if !settings.watch_folders || settings.library_folders.is_empty() { return; }
    let app2 = app.clone();
    // 12s debounce: lets copies/extractions settle before we look.
    let deb = notify_debouncer_mini::new_debouncer(Duration::from_secs(12), move |res: notify_debouncer_mini::DebounceEventResult| {
        if res.is_ok() {
            let app3 = app2.clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(r) = scan_and_add(&app3).await {
                    if !r.added.is_empty() { let _ = app3.emit("auto-added", r.added.iter().map(|g| g.title.clone()).collect::<Vec<_>>()); }
                }
            });
        }
    });
    match deb {
        Ok(mut d) => {
            for f in &settings.library_folders {
                if let Err(e) = d.watcher().watch(std::path::Path::new(f), RecursiveMode::NonRecursive) { log::warn!("watch {f}: {e}"); }
            }
            *state.watcher.lock() = Some(d);
        }
        Err(e) => log::warn!("watcher: {e}"),
    }
}

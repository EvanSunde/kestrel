use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Emitter, Manager, State};

use crate::error::{msg, Result};
use crate::launcher::{self, RunningInfo};
use crate::models::{Game, GameKind, ReleaseInfo, Runner};
use crate::settings::Settings;
use crate::state::AppState;
use crate::{gamepad, library, lutris, metadata, paths, runners, saves, scanner, stats, steam, system};

// ---------- settings ----------

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings { state.settings.read().clone() }

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Result<()> {
    settings.save()?;
    *state.settings.write() = settings;
    library::restart_watcher(&app);
    crate::tray::apply(&app);
    Ok(())
}

// ---------- library ----------

// Read Steam manifests at most once per check and only for Steam libraries.
#[derive(Default)]
struct InstallCheck {
    steam: Option<std::collections::HashSet<i64>>,
}

impl InstallCheck {
    fn present(&mut self, kind: &GameKind, exe: &str, appid: Option<i64>, removed: bool) -> bool {
        !removed && match kind {
            GameKind::Steam => appid.is_some_and(|id| self.steam.get_or_insert_with(||
                steam::installed_apps().into_iter().map(|a| a.appid).collect()
            ).contains(&id)),
            _ => exe == "lutris" || (!exe.is_empty() && Path::new(exe).is_file()),
        }
    }
}

pub(crate) fn mark_installed(games: &mut [Game]) {
    let mut check = InstallCheck::default();
    for g in games {
        g.installed = check.present(&g.kind, &g.exe, g.steam_appid, g.uninstalled);
    }
}

#[tauri::command]
pub async fn installation_state(state: State<'_, AppState>) -> Result<Vec<(i64, bool)>> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut check = InstallCheck::default();
        Ok(db.install_targets()?.into_iter().map(|(id, kind, exe, appid, removed)| {
            (id, check.present(&kind, &exe, appid, removed))
        }).collect())
    }).await.map_err(anyhow::Error::from)?
}

#[tauri::command]
pub fn list_games(state: State<AppState>) -> Result<Vec<Game>> {
    let mut gs = state.db.list_games()?;
    mark_installed(&mut gs);
    Ok(gs)
}

#[tauri::command]
pub fn get_game(state: State<AppState>, id: i64) -> Result<Game> {
    let mut g = [state.db.get_game(id)?];
    mark_installed(&mut g);
    Ok(g.into_iter().next().unwrap())
}

#[tauri::command]
pub fn update_game(app: AppHandle, state: State<AppState>, game: Game) -> Result<Game> {
    state.db.update_game(&game)?;
    let _ = app.emit("game-updated", game.id);
    get_game(state, game.id)
}

#[tauri::command]
pub fn delete_game(state: State<AppState>, id: i64, forget: bool, delete_prefix: bool) -> Result<()> {
    let g = state.db.get_game(id)?;
    let s = state.settings.read().clone();
    if delete_prefix && g.kind == GameKind::Windows && g.prefix.is_empty() && !launcher::uses_shared_prefix(&g, &s) {
        let p = launcher::prefix_dir(&g, &s);
        if p.starts_with(paths::prefixes_dir()) { let _ = std::fs::remove_dir_all(p); }
    }
    let _ = std::fs::remove_dir_all(paths::images_dir().join(id.to_string()));
    state.db.delete_game(id, forget)
}

#[tauri::command]
pub fn clear_ignored(state: State<AppState>) -> Result<usize> { state.db.clear_ignored() }

#[tauri::command]
pub async fn scan_library(app: AppHandle) -> Result<library::ScanResult> { library::scan_and_add(&app).await }

#[tauri::command]
pub async fn add_game(app: AppHandle, exe: String, title: Option<String>, skip_metadata: Option<bool>) -> Result<Game> {
    let state = app.state::<AppState>();
    let p = PathBuf::from(&exe);
    if !p.is_file() { return msg("That file doesn't exist"); }
    if let Some(g) = state.db.find_by_exe(&exe)? { return Ok(g); }
    let parent = p.parent().unwrap_or(Path::new("/")).to_path_buf();
    let is_exe = exe.to_lowercase().ends_with(".exe") || exe.to_lowercase().ends_with(".bat") || exe.to_lowercase().ends_with(".msi");
    let title = title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| scanner::clean_title(&parent.file_name().unwrap_or_default().to_string_lossy()));
    let mut g = Game::new(&title, if is_exe { GameKind::Windows } else { GameKind::Native }, &exe, &parent.to_string_lossy());
    g.work_dir = parent.to_string_lossy().into();
    g.id = state.db.insert_game(&g)?;
    let _ = app.emit("library-changed", ());
    if !skip_metadata.unwrap_or(false) && state.settings.read().auto_metadata {
        let app2 = app.clone();
        let id = g.id;
        tauri::async_runtime::spawn(async move { library::enrich(&app2, vec![id]).await });
    }
    Ok(g)
}

/// Run a Windows installer in the game's prefix, then find what it installed.
#[tauri::command]
pub fn install_from_setup(app: AppHandle, state: State<AppState>, setup: String, title: String) -> Result<i64> {
    if !Path::new(&setup).is_file() { return msg("Installer not found"); }
    let settings = state.settings.read().clone();
    let mut g = Game::new(title.trim(), GameKind::Windows, "", "");
    g.origin = "installer".into();
    g.uninstalled = true;
    g.id = state.db.insert_game(&g)?;
    if settings.prefix_mode != "shared" {
        // Pin the per-game prefix so renaming the game later doesn't move it.
        g.prefix = launcher::prefix_dir(&g, &settings).to_string_lossy().into();
        state.db.update_game(&g)?;
    }
    let prefix = launcher::prefix_dir(&g, &settings);
    let before = scanner::prefix_install_dirs(&prefix);
    let _ = app.emit("library-changed", ());
    // The game is "uninstalled" until the installer finishes; tools may still run.
    launcher::launch(&app, g.id, Some((setup, vec![])))?;
    let app2 = app.clone();
    let id = g.id;
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if !app2.state::<AppState>().running.lock().contains_key(&id) { break; }
        }
        let st = app2.state::<AppState>();
        let Ok(mut g) = st.db.get_game(id) else { return };
        let new_dirs: Vec<PathBuf> = scanner::prefix_install_dirs(&prefix).into_iter().filter(|d| !before.contains(d)).collect();
        let found = scanner::detect_in_dirs(&new_dirs, &g.title);
        if let Some(c) = &found {
            g.exe = c.exe.clone();
            g.install_dir = c.install_dir.clone();
            g.work_dir = c.work_dir.clone();
            g.gog_id = c.gog_id.clone();
            g.uninstalled = false;
            let _ = st.db.update_game(&g);
            let app3 = app2.clone();
            tauri::async_runtime::spawn(async move { library::enrich(&app3, vec![id]).await });
        }
        let _ = app2.emit("installer-finished", serde_json::json!({ "game_id": id, "found": found.is_some() }));
        let _ = app2.emit("library-changed", ());
    });
    Ok(g.id)
}

// ---------- metadata ----------

#[tauri::command]
pub async fn search_metadata(term: String, source: Option<String>) -> Result<Vec<metadata::SearchHit>> {
    metadata::search(&term, source.as_deref().unwrap_or("steam")).await
}

#[tauri::command]
pub async fn apply_metadata(app: AppHandle, id: i64, source: String, source_id: String, name: Option<String>) -> Result<Game> {
    let state = app.state::<AppState>();
    let mut g = state.db.get_game(id)?;
    let key = state.settings.read().steamgriddb_key.clone();
    // Switching source: forget ids from the old one so refreshes use the new match.
    if source != "libretro" {
        // Steam uses its app ID for launching even when the art comes from elsewhere.
        if source != "steam" && g.kind != GameKind::Steam { g.steam_appid = None; }
        if source != "gog" { g.gog_id = None; }
        if source != "vndb" { g.vndb_id = None; g.vndb_minutes = None; }
    }
    metadata::apply(&mut g, &source, &source_id, &key).await?;
    if source == "libretro" && g.metadata_source == "none" { g.metadata_source = "libretro".into(); }
    if let Some(n) = name.filter(|n| !n.trim().is_empty()) { g.title = n; }
    state.db.update_game(&g)?;
    let _ = app.emit("game-updated", id);
    Ok(g)
}

#[tauri::command]
pub async fn refresh_metadata(app: AppHandle, ids: Vec<i64>) -> Result<()> {
    library::enrich(&app, ids).await;
    Ok(())
}

#[tauri::command]
pub fn set_custom_art(app: AppHandle, state: State<AppState>, id: i64, kind: String, path: String) -> Result<Game> {
    let mut g = state.db.get_game(id)?;
    metadata::set_custom_art(&mut g, &kind, Path::new(&path))?;
    state.db.update_game(&g)?;
    let _ = app.emit("game-updated", id);
    Ok(g)
}

// ---------- launching ----------

#[tauri::command]
pub fn launch_game(app: AppHandle, id: i64) -> Result<RunningInfo> { launcher::launch(&app, id, None) }

#[tauri::command]
pub fn stop_game(app: AppHandle, id: i64) -> Result<()> { launcher::stop(&app, id) }

#[tauri::command]
pub fn running_games(app: AppHandle) -> HashMap<i64, RunningInfo> { launcher::running(&app) }

#[tauri::command]
pub fn launch_command(state: State<AppState>, id: i64) -> Result<String> {
    let g = state.db.get_game(id)?;
    let s = state.settings.read().clone();
    Ok(launcher::plan(&g, &s, None)?.display())
}

#[tauri::command]
pub fn read_log(id: i64) -> String { launcher::read_log(id) }

/// Run a helper inside the game's prefix: winecfg, regedit, winetricks, or any .exe.
#[tauri::command]
pub fn run_in_prefix(app: AppHandle, state: State<AppState>, id: i64, tool: String, exe: Option<String>, args: Option<Vec<String>>) -> Result<()> {
    let g = state.db.get_game(id)?;
    if g.kind != GameKind::Windows { return msg("Prefix tools are only for Windows games"); }
    let args = args.unwrap_or_default();
    let (program, a) = match tool.as_str() {
        "winecfg" => ("winecfg".to_string(), vec![]),
        "regedit" => ("regedit".to_string(), vec![]),
        "cmd" => ("cmd".to_string(), vec![]),
        "winetricks" => {
            let s = state.settings.read().clone();
            let runner = runners::resolve(&g.runner, s.default_runner.as_deref()).ok_or_else(|| crate::error::Error::Msg("No Wine or Proton installed".into()))?;
            if runner.kind == "proton" && s.prefer_umu && paths::which("umu-run").is_some() {
                ("winetricks".to_string(), if args.is_empty() { vec!["--gui".into()] } else { args })
            } else {
                // Run system winetricks against the game's Wine (or Proton's bundled Wine).
                let wt = paths::which("winetricks").ok_or_else(|| crate::error::Error::Msg("winetricks isn't installed (sudo pacman -S winetricks)".into()))?;
                let prefix = launcher::prefix_dir(&g, &s);
                let mut c = std::process::Command::new(wt);
                c.args(if args.is_empty() { vec!["--gui".to_string()] } else { args })
                    .env("WINEPREFIX", launcher::drive_c(&prefix).parent().unwrap_or(&prefix))
                    .env("WINE", runners::wine_bin(&runner))
                    .env("WINESERVER", runners::wineserver_bin(&runner));
                c.spawn()?;
                return Ok(());
            }
        }
        "exe" => (exe.ok_or_else(|| crate::error::Error::Msg("Pick a program to run".into()))?, args),
        _ => return msg("Unknown tool"),
    };
    launcher::launch(&app, id, Some((program, a)))?;
    Ok(())
}

#[tauri::command]
pub fn prefix_path(state: State<AppState>, id: i64) -> Result<String> {
    let g = state.db.get_game(id)?;
    Ok(launcher::prefix_dir(&g, &state.settings.read()).to_string_lossy().into())
}

#[tauri::command]
pub fn reset_prefix(state: State<AppState>, id: i64) -> Result<()> {
    let g = state.db.get_game(id)?;
    let p = launcher::prefix_dir(&g, &state.settings.read());
    if !p.starts_with(paths::prefixes_dir()) { return msg("This game uses a custom prefix. Delete it yourself if you're sure."); }
    if state.running.lock().values().any(|r| r.prefix.as_deref() == Some(&*p.to_string_lossy())) { return msg("A game is running in this prefix. Close it first."); }
    if p.exists() { std::fs::remove_dir_all(p)?; }
    Ok(())
}

#[tauri::command]
pub fn create_desktop_entry(state: State<AppState>, id: i64) -> Result<String> {
    let g = state.db.get_game(id)?;
    launcher::create_desktop_entry(&g)
}

// ---------- runners ----------

#[tauri::command]
pub fn list_runners() -> Vec<Runner> { runners::inventory() }

#[tauri::command]
pub fn runner_sources() -> Vec<(String, String)> { runners::SOURCES.iter().map(|s| (s.id.to_string(), s.label.to_string())).collect() }

#[tauri::command]
pub async fn runner_releases(app: AppHandle, source: String, force: bool) -> Result<Vec<ReleaseInfo>> {
    let db = app.state::<AppState>().db.clone();
    runners::releases(&db, &source, force).await
}

#[tauri::command]
pub fn cancel_runner_download(tag: String) { runners::cancel(&tag); }

#[tauri::command]
pub async fn install_runner(app: AppHandle, source: String, tag: String, make_default: bool) -> Result<Option<String>> {
    // Only download the host-compatible asset chosen from GitHub metadata.
    let db = app.state::<AppState>().db.clone();
    let release = runners::releases(&db, &source, false).await?.into_iter()
        .find(|r| r.tag == tag)
        .ok_or_else(|| crate::error::Error::Msg("Release unavailable for this CPU. Refresh the list.".into()))?;
    let Some(id) = runners::install(&app, release).await? else { return Ok(None) };
    if make_default {
        let state = app.state::<AppState>();
        let mut s = state.settings.read().clone();
        s.default_runner = Some(id.clone());
        s.save()?;
        *state.settings.write() = s;
    }
    let _ = app.emit("runners-changed", ());
    Ok(Some(id))
}

#[tauri::command]
pub fn remove_runner(app: AppHandle, id: String) -> Result<()> {
    runners::remove(&id)?;
    let _ = app.emit("runners-changed", ());
    Ok(())
}

// ---------- stats ----------

#[tauri::command]
pub fn stats_overview(state: State<AppState>, range_days: i64) -> Result<stats::Overview> { stats::overview(&state.db, range_days) }

#[tauri::command]
pub fn game_stats(state: State<AppState>, id: i64) -> Result<stats::GameStats> { stats::for_game(&state.db, id) }

#[tauri::command]
pub fn adjust_playtime(app: AppHandle, state: State<AppState>, id: i64, seconds: i64) -> Result<()> {
    state.db.adjust_playtime(id, seconds)?;
    let _ = app.emit("game-updated", id);
    Ok(())
}

// ---------- saves ----------

#[tauri::command]
pub async fn save_info(app: AppHandle, id: i64) -> Result<saves::SaveInfo> {
    let g = app.state::<AppState>().db.get_game(id)?;
    if saves::index().is_none() { let _ = saves::update_manifest().await; }
    let s = app.state::<AppState>().settings.read().clone();
    Ok(tokio::task::spawn_blocking(move || saves::locate(&g, &s)).await.map_err(|e| crate::error::Error::Msg(e.to_string()))?)
}

#[tauri::command]
pub async fn backup_saves(app: AppHandle, id: i64) -> Result<Option<saves::Backup>> {
    let state = app.state::<AppState>();
    let g = state.db.get_game(id)?;
    let s = state.settings.read().clone();
    tokio::task::spawn_blocking(move || saves::backup(&g, &s, "manual")).await.map_err(|e| crate::error::Error::Msg(e.to_string()))?
}

#[tauri::command]
pub fn list_backups(state: State<AppState>, id: i64) -> Result<Vec<saves::Backup>> {
    let g = state.db.get_game(id)?;
    Ok(saves::list_backups(&g, &state.settings.read()))
}

#[tauri::command]
pub fn restore_backup(app: AppHandle, state: State<AppState>, id: i64, file: String) -> Result<usize> {
    if app.state::<AppState>().running.lock().contains_key(&id) { return msg("Close the game before restoring saves"); }
    let g = state.db.get_game(id)?;
    saves::restore(&g, &state.settings.read(), &file)
}

#[tauri::command]
pub fn delete_backup(state: State<AppState>, id: i64, file: String) -> Result<()> {
    let g = state.db.get_game(id)?;
    saves::delete_backup(&g, &state.settings.read(), &file)
}

#[tauri::command]
pub async fn update_save_manifest() -> Result<usize> { saves::update_manifest().await }

// ---------- system ----------

#[tauri::command]
pub fn system_checks() -> Vec<system::Check> { system::checks() }

#[tauri::command]
pub fn list_gamepads() -> Vec<gamepad::PadInfo> { gamepad::list() }

#[tauri::command]
pub fn app_paths() -> HashMap<&'static str, String> {
    HashMap::from([
        ("data", paths::data_dir().to_string_lossy().to_string()),
        ("config", paths::config_dir().to_string_lossy().to_string()),
        ("prefixes", paths::prefixes_dir().to_string_lossy().to_string()),
        ("runners", paths::runners_dir().to_string_lossy().to_string()),
        ("logs", paths::logs_dir().to_string_lossy().to_string()),
    ])
}

// ---------- imports ----------

#[tauri::command]
pub fn lutris_status(state: State<AppState>) -> lutris::Status { lutris::status(&state.db) }

#[tauri::command]
pub async fn import_lutris(app: AppHandle, keep_prefixes: bool) -> Result<lutris::ImportResult> {
    let db = app.state::<AppState>().db.clone();
    let res = tokio::task::spawn_blocking(move || lutris::import(&db, keep_prefixes)).await.map_err(|e| crate::error::Error::Msg(e.to_string()))??;
    let _ = app.emit("library-changed", ());
    if !res.new_ids.is_empty() && app.state::<AppState>().settings.read().auto_metadata {
        let ids = res.new_ids.clone();
        let app2 = app.clone();
        tauri::async_runtime::spawn(async move { library::enrich(&app2, ids).await });
    }
    Ok(res)
}

#[derive(serde::Serialize)]
pub struct SteamImport { pub games: usize, pub playtime_added: i64, pub found: bool }

/// Bring in Steam's own hours for every library game that has a Steam app id.
#[tauri::command]
pub fn import_steam_playtime(app: AppHandle, state: State<AppState>) -> Result<SteamImport> {
    let times = lutris::steam_playtimes();
    if times.is_empty() { return Ok(SteamImport { games: 0, playtime_added: 0, found: paths::steam_root().is_some() }); }
    let (mut n, mut added) = (0, 0);
    for g in state.db.list_games()? {
        let Some(appid) = g.steam_appid else { continue };
        let Some((mins, last)) = times.get(&appid) else { continue };
        let mut secs = mins * 60;
        // Steam already counts sessions Kestrel launched through Steam: don't count those twice.
        if g.kind == GameKind::Steam {
            let tracked: i64 = state.db.sessions_for(g.id, 100_000)?.iter().map(|s| s.duration).sum();
            secs = (secs - tracked).max(0);
        }
        let d = state.db.apply_import("steam", &appid.to_string(), g.id, secs, *last)?;
        if d > 0 { n += 1; added += d; }
    }
    let _ = app.emit("library-changed", ());
    Ok(SteamImport { games: n, playtime_added: added, found: true })
}

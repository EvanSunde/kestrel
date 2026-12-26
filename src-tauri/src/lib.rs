mod commands;
mod db;
mod discovery;
mod error;
mod gamepad;
mod launcher;
mod library;
mod lutris;
mod metadata;
mod models;
mod online_fix;
mod paths;
mod rom_metadata;
mod roms;
mod runners;
mod saves;
mod scanner;
mod settings;
mod state;
mod stats;
mod steam;
mod vndb;
mod system;
mod tray;

use std::collections::HashMap;

use parking_lot::{Mutex, RwLock};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

use state::AppState;

const HELP: &str = "Kestrel — game launcher for Linux

Usage: {command} [options]

  -b, --big-picture     Open in Big Picture (fullscreen, controller-first)
  -f, --fullscreen      Open the normal interface fullscreen
      --tray            Start hidden in the system tray
  -l, --launch <game>   Start a game: its Kestrel id or its title
  -h, --help            Show this help
  -V, --version         Show the version

If Kestrel is already running, these act on the running window.
";

/// Command-line flags, also forwarded from a second launch to the running instance.
#[derive(serde::Serialize, Clone, Default)]
pub struct Flags { pub big_picture: bool, pub fullscreen: bool, pub tray: bool, pub launch: Option<String> }

pub fn parse_flags(args: &[String]) -> Flags {
    let mut f = Flags::default();
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "-b" | "--big-picture" | "--bigpicture" => f.big_picture = true,
            "-f" | "--fullscreen" => f.fullscreen = true,
            "--tray" | "--minimized" => f.tray = true,
            "-l" | "--launch" => f.launch = it.next().cloned(),
            s if s.starts_with("--launch=") => f.launch = Some(s["--launch=".len()..].to_string()),
            _ => {}
        }
    }
    f
}

fn launch_arg(args: &[String]) -> Option<String> { parse_flags(args).launch }

/// Find a game by id, exact title, or a unique partial title match.
fn find_game(app: &AppHandle, q: &str) -> Option<i64> {
    let games = app.state::<AppState>().db.list_games().ok()?;
    if let Ok(id) = q.parse::<i64>() { if games.iter().any(|g| g.id == id) { return Some(id); } }
    let ql = q.to_lowercase();
    if let Some(g) = games.iter().find(|g| g.title.to_lowercase() == ql) { return Some(g.id); }
    let partial: Vec<_> = games.iter().filter(|g| g.title.to_lowercase().contains(&ql)).collect();
    if partial.len() == 1 { Some(partial[0].id) } else { None }
}

fn handle_launch_arg(app: &AppHandle, args: &[String]) {
    if let Some(q) = launch_arg(args) {
        let res = match find_game(app, &q) {
            Some(id) => launcher::launch(app, id, None).map(|_| ()),
            None => Err(crate::error::Error::Msg(format!("No game matches \"{q}\" (use its id or exact title)"))),
        };
        if let Err(e) = res { tray::show_window(app); let _ = app.emit("toast-error", e.to_string()); }
    }
}

/// Apply window-level flags (fullscreen, Big Picture, tray) to a running app.
fn apply_window_flags(app: &AppHandle, f: &Flags) {
    if f.big_picture || f.fullscreen {
        tray::show_window(app);
        if let Some(w) = app.get_webview_window("main") { let _ = w.set_fullscreen(true); }
    }
    if f.big_picture { let _ = app.emit("open-big-picture", ()); }
}

#[tauri::command]
fn startup_flags() -> Flags { parse_flags(&std::env::args().collect::<Vec<_>>()) }

/// On start: make sure a current GE-Proton is around, and the save manifest is fresh.
async fn startup_tasks(app: AppHandle) {
    let state = app.state::<AppState>();
    let s = state.settings.read().clone();
    if runners::list().is_empty() { let _ = app.emit("no-runner", ()); }
    if s.check_runner_updates {
        if let Ok(rels) = runners::releases(&state.db, "ge", false).await {
            if let Some(latest) = rels.into_iter().next() {
                if !latest.installed {
                    let current = s.default_runner.clone().unwrap_or_default();
                    let follows_ge = current.is_empty() || current.contains("GE-Proton");
                    if s.auto_update_runner && follows_ge {
                        match runners::install(&app, latest.clone()).await {
                            Ok(None) => {}
                            Ok(Some(id)) => {
                                let mut ns = state.settings.read().clone();
                                ns.default_runner = Some(id);
                                let _ = ns.save();
                                *state.settings.write() = ns;
                                let _ = app.emit("runner-updated", latest.tag.clone());
                                let _ = app.emit("runners-changed", ());
                            }
                            Err(e) => {
                                let _ = app.emit("toast-error", e.to_string());
                                let _ = app.emit("runner-update-available", latest);
                            }
                        }
                    } else {
                        let _ = app.emit("runner-update-available", latest);
                    }
                }
            }
        }
    }
    // Games that didn't match last time get another try once a day (matching keeps improving).
    let now = chrono::Utc::now().timestamp();
    let last: i64 = state.db.kv_get("rematch_at").and_then(|v| v.parse().ok()).unwrap_or(0);
    if s.auto_metadata && now - last > 86_400 {
        let _ = state.db.kv_set("rematch_at", &now.to_string());
        let ids: Vec<i64> = state.db.list_games().unwrap_or_default().into_iter().filter(|g| g.metadata_source == "none" && g.origin != "rom" && !g.hidden).map(|g| g.id).collect();
        if !ids.is_empty() { library::enrich(&app, ids).await; }
    }
    if saves::manifest_age_days().map(|d| d > 7).unwrap_or(true) {
        let _ = saves::update_manifest().await;
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "-h" || a == "--help") { print!("{}", HELP.replace("{command}", &args[0])); return; }
    if args.iter().any(|a| a == "-V" || a == "--version") { println!("{} {}", args[0], env!("CARGO_PKG_VERSION")); return; }
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    paths::ensure_all();
    let db = db::Db::open().expect("failed to open the Kestrel database");
    let settings = settings::Settings::load();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            let f = parse_flags(&args);
            if f.launch.is_none() && !f.tray { tray::show_window(app); }
            apply_window_flags(app, &f);
            handle_launch_arg(app, &args);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            db,
            settings: RwLock::new(settings),
            running: Mutex::new(HashMap::new()),
            scanning: Mutex::new(false),
            watcher: Mutex::new(None),
        })
        .on_window_event(|window, event| {
            // Close button → hide to the tray (when there is one and the user wants that).
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                if app.state::<AppState>().settings.read().close_to_tray && tray::is_active(app) {
                    api.prevent_close();
                    tray::hide_window(app);
                }
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            // The window starts hidden (see tauri.conf.json) so "start in tray" doesn't flash.
            let tray_ok = tray::apply(&handle);
            tray::listen(&handle);
            let flags = parse_flags(&std::env::args().collect::<Vec<_>>());
            let wants_window = flags.big_picture || flags.fullscreen;
            let start_hidden = tray_ok && !wants_window && (flags.tray || flags.launch.is_some() || handle.state::<AppState>().settings.read().start_in_tray);
            if !start_hidden {
                if let Some(w) = handle.get_webview_window("main") {
                    let _ = w.show();
                    if wants_window { let _ = w.set_fullscreen(true); }
                }
            }
            gamepad::spawn(handle.clone());
            library::restart_watcher(&handle);
            let args: Vec<String> = std::env::args().collect();
            let h2 = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                let _ = library::scan_and_add(&h2).await;
                handle_launch_arg(&h2, &args);
                startup_tasks(h2).await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::list_games,
            commands::installation_state,
            commands::get_game,
            commands::update_game,
            commands::delete_game,
            commands::clear_ignored,
            commands::scan_library,
            commands::add_game,
            commands::install_from_setup,
            commands::search_metadata,
            rom_metadata::search_roms,
            commands::apply_metadata,
            commands::refresh_metadata,
            commands::set_custom_art,
            commands::launch_game,
            commands::stop_game,
            commands::running_games,
            commands::launch_command,
            commands::read_log,
            commands::run_in_prefix,
            commands::prefix_path,
            commands::reset_prefix,
            commands::create_desktop_entry,
            commands::list_runners,
            commands::runner_sources,
            commands::runner_releases,
            commands::install_runner,
            commands::cancel_runner_download,
            commands::remove_runner,
            discovery::similar_games,
            discovery::beat_times,
            commands::stats_overview,
            stats::session_detail,
            commands::game_stats,
            commands::adjust_playtime,
            commands::save_info,
            commands::backup_saves,
            commands::list_backups,
            commands::restore_backup,
            commands::delete_backup,
            commands::update_save_manifest,
            commands::system_checks,
            commands::list_gamepads,
            commands::app_paths,
            commands::lutris_status,
            commands::import_lutris,
            commands::import_steam_playtime,
            roms::import_roms,
            vndb::vndb_account,
            vndb::vndb_login,
            vndb::vndb_list,
            startup_flags,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Kestrel");
}

//! Building launch commands, running games and tracking play sessions.
use std::collections::HashMap;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::error::{msg, Result};
use crate::models::{Game, GameKind};
use crate::settings::Settings;
use crate::state::AppState;
use crate::{paths, runners};

#[derive(Debug, Clone, Serialize)]
pub struct LaunchPlan {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: String,
    pub runner: Option<String>,
    pub prefix: Option<String>,
    pub via_umu: bool,
}

impl LaunchPlan {
    /// Human-readable command line (shown in the UI and logs).
    pub fn display(&self) -> String {
        let mut s = String::new();
        for (k, v) in &self.env { s.push_str(&format!("{k}={} ", shell_quote(v))); }
        s.push_str(&shell_quote(&self.program));
        for a in &self.args { s.push(' '); s.push_str(&shell_quote(a)); }
        s
    }
}

pub fn shell_quote(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:,+@%".contains(c)) { s.to_string() } else { format!("'{}'", s.replace('\'', "'\\''")) }
}

/// Split a command-line string honouring single/double quotes and backslashes.
pub fn shell_split(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut chars = s.chars();
    let (mut sq, mut dq) = (false, false);
    while let Some(c) = chars.next() {
        match c {
            '\'' if !dq => { sq = !sq; has = true; }
            '"' if !sq => { dq = !dq; has = true; }
            '\\' if !sq => { if let Some(n) = chars.next() { cur.push(n); has = true; } }
            c if c.is_whitespace() && !sq && !dq => { if has { out.push(std::mem::take(&mut cur)); has = false; } }
            c => { cur.push(c); has = true; }
        }
    }
    if has { out.push(cur); }
    out
}

/// The prefix folder Kestrel uses for a game: its own setting, else the shared prefix, else a per-game one.
pub fn prefix_dir(game: &Game, s: &Settings) -> PathBuf {
    if !game.prefix.trim().is_empty() { return PathBuf::from(game.prefix.trim()); }
    if s.prefix_mode == "shared" { return s.shared_prefix_path(); }
    paths::prefixes_dir().join(format!("{}-{}", paths::slug(&game.title), game.id))
}

/// True when the game uses the shared prefix (so deleting it affects other games).
pub fn uses_shared_prefix(game: &Game, s: &Settings) -> bool {
    game.prefix.trim().is_empty() && s.prefix_mode == "shared"
}

/// `drive_c` inside a prefix, whether it's a plain Wine prefix or a Proton compatdata dir.
pub fn drive_c(prefix: &Path) -> PathBuf {
    if prefix.join("drive_c").is_dir() { return prefix.join("drive_c"); }
    if prefix.join("pfx/drive_c").is_dir() { return prefix.join("pfx/drive_c"); }
    prefix.join("drive_c")
}

/// Make the prefix usable by both umu-run (WINEPREFIX) and plain `proton` (STEAM_COMPAT_DATA_PATH):
/// a `pfx -> .` symlink keeps drive_c in one place for both, just like umu does.
fn prepare_prefix(prefix: &Path) -> Result<()> {
    std::fs::create_dir_all(prefix)?;
    let pfx = prefix.join("pfx");
    if pfx.symlink_metadata().is_err() {
        std::os::unix::fs::symlink(".", &pfx)?;
    }
    Ok(())
}

struct Opts { mangohud: bool, gamemode: bool, gamescope: bool, wayland: bool, nvapi: bool, fsr: bool, dxvk_hud: bool, no_esync: bool, no_fsync: bool, ntsync: bool, hdr: bool }

fn effective(game: &Game, s: &Settings) -> Opts {
    let d = &s.defaults;
    let o = &game.launch;
    Opts {
        mangohud: o.mangohud.unwrap_or(d.mangohud),
        gamemode: o.gamemode.unwrap_or(d.gamemode),
        gamescope: o.gamescope.unwrap_or(d.gamescope),
        wayland: o.wayland.unwrap_or(d.wayland),
        nvapi: o.nvapi.unwrap_or(d.nvapi),
        fsr: o.fsr.unwrap_or(d.fsr),
        dxvk_hud: o.dxvk_hud.unwrap_or(d.dxvk_hud),
        no_esync: o.disable_esync.unwrap_or(d.disable_esync),
        no_fsync: o.disable_fsync.unwrap_or(d.disable_fsync),
        ntsync: o.ntsync.unwrap_or(d.ntsync),
        hdr: o.hdr.unwrap_or(d.hdr),
    }
}

/// Build the full command for a game. `override_exe` runs another program (installer, winecfg…) in the same prefix.
pub fn plan(game: &Game, s: &Settings, override_exe: Option<(&str, Vec<String>)>) -> Result<LaunchPlan> {
    let o = effective(game, s);
    let mut env: Vec<(String, String)> = vec![("KESTREL_GAME_ID".into(), game.id.to_string())];
    let (exe, game_args) = match &override_exe {
        Some((e, a)) => (e.to_string(), a.clone()),
        None => (game.exe.clone(), shell_split(&game.args)),
    };
    let cwd = if override_exe.is_none() && !game.work_dir.is_empty() {
        game.work_dir.clone()
    } else {
        Path::new(&exe).parent().map(|p| p.to_string_lossy().to_string()).filter(|p| !p.is_empty()).unwrap_or_else(|| paths::home().to_string_lossy().into())
    };

    let mut program: String;
    let mut args: Vec<String> = vec![];
    let mut dxvk_setup: Option<PathBuf> = None;
    let (mut runner_name, mut prefix_out, mut via_umu) = (None, None, false);
    match game.kind {
        GameKind::Steam => {
            let appid = game.steam_appid.ok_or_else(|| crate::error::Error::Msg("Steam game without an app id".into()))?;
            let program = if paths::which("steam").is_some() { "steam".into() } else { "xdg-open".into() };
            return Ok(LaunchPlan { program, args: vec![format!("steam://rungameid/{appid}")], env, cwd, runner: None, prefix: None, via_umu: false });
        }
        GameKind::Native if game.origin == "rom" && override_exe.is_none() => {
            program = game.origin_ref.clone();
            if !Path::new(&program).is_file() || !is_exec(Path::new(&program)) {
                return msg("Choose a runnable emulator in Launch options.");
            }
            args.extend(game_args);
            args.push(exe);
        }
        GameKind::Native => {
            if exe.is_empty() { return msg("No executable set for this game"); }
            let lower = exe.to_lowercase();
            if lower.ends_with(".sh") && !is_exec(Path::new(&exe)) { program = "bash".into(); args.push(exe.clone()); } else { program = exe.clone(); }
            args.extend(game_args);
        }
        GameKind::Windows => {
            if exe.is_empty() { return msg("No executable set for this game"); }
            let runner = runners::resolve(&game.runner, s.default_runner.as_deref())
                .ok_or_else(|| crate::error::Error::Msg("No Proton version installed. Open Runners and install GE-Proton.".into()))?;
            let prefix = prefix_dir(game, s);
            prepare_prefix(&prefix)?;
            runner_name = Some(runner.name.clone());
            prefix_out = Some(prefix.to_string_lossy().to_string());
            let gameid = game.steam_appid.map(|a| format!("umu-{a}")).unwrap_or_else(|| "umu-default".into());
            if runner.kind == "wine" {
                // Plain Wine: the prefix is WINEPREFIX itself; Proton-only switches don't apply.
                program = runners::wine_bin(&runner).to_string_lossy().into();
                env.push(("WINEPREFIX".into(), prefix.to_string_lossy().into()));
                env.push(("WINESERVER".into(), runners::wineserver_bin(&runner).to_string_lossy().into()));
                if !o.no_esync { env.push(("WINEESYNC".into(), "1".into())); }
                if !o.no_fsync { env.push(("WINEFSYNC".into(), "1".into())); }
                if s.wine_auto_dxvk && override_exe.is_none() && !prefix.join(".kestrel-dxvk").exists() && paths::which("winetricks").is_some() {
                    dxvk_setup = Some(prefix.clone());
                }
                args.push(exe.clone());
            } else if s.prefer_umu && paths::which("umu-run").is_some() {
                via_umu = true;
                program = "umu-run".into();
                env.push(("WINEPREFIX".into(), prefix.to_string_lossy().into()));
                env.push(("PROTONPATH".into(), runner.path.clone()));
                env.push(("GAMEID".into(), gameid));
                env.push(("STORE".into(), "none".into()));
                args.push(exe.clone());
            } else {
                program = format!("{}/proton", runner.path);
                let client = paths::steam_root().unwrap_or_else(paths::data_dir);
                env.push(("STEAM_COMPAT_DATA_PATH".into(), prefix.to_string_lossy().into()));
                env.push(("STEAM_COMPAT_CLIENT_INSTALL_PATH".into(), client.to_string_lossy().into()));
                env.push(("STEAM_COMPAT_INSTALL_PATH".into(), game.install_dir.clone()));
                env.push(("WINEPREFIX".into(), prefix.to_string_lossy().into()));
                let appid = game.steam_appid.unwrap_or(0).to_string();
                env.push(("SteamAppId".into(), appid.clone()));
                env.push(("SteamGameId".into(), appid));
                env.push(("UMU_ID".into(), "umu-default".into()));
                args.push("waitforexitandrun".into());
                args.push(exe.clone());
            }
            args.extend(game_args);
            if o.wayland && runner.kind == "proton" { env.push(("PROTON_ENABLE_WAYLAND".into(), "1".into())); }
            if o.nvapi { env.push(("PROTON_ENABLE_NVAPI".into(), "1".into())); env.push(("DXVK_ENABLE_NVAPI".into(), "1".into())); }
            if o.fsr { env.push(("WINE_FULLSCREEN_FSR".into(), "1".into())); }
            if o.dxvk_hud { env.push(("DXVK_HUD".into(), "fps,frametimes,gpuload,version".into())); }
            if o.no_esync { env.push(("PROTON_NO_ESYNC".into(), "1".into())); }
            if o.no_fsync { env.push(("PROTON_NO_FSYNC".into(), "1".into())); }
            if o.ntsync { env.push(("PROTON_USE_NTSYNC".into(), "1".into())); }
            if o.hdr { env.push(("PROTON_ENABLE_HDR".into(), "1".into())); env.push(("DXVK_HDR".into(), "1".into())); }
        }
    }

    // Tools launched in a prefix (winecfg, installers) skip performance wrappers.
    if override_exe.is_none() {
        if o.mangohud && !o.gamescope {
            if game.kind == GameKind::Windows { env.push(("MANGOHUD".into(), "1".into())); }
            else if paths::which("mangohud").is_some() { args.insert(0, program.clone()); program = "mangohud".into(); }
        }
        if o.gamescope && paths::which("gamescope").is_some() {
            let (opts, extra) = match &game.launch.gamescope_opts {
                Some(go) => (go.clone(), game.launch.gamescope_args.clone().unwrap_or_default()),
                None => (s.defaults.gamescope_opts.clone(), s.defaults.gamescope_args.clone()),
            };
            let mut g = opts.flags();
            g.extend(shell_split(&opts.extra_args));
            g.extend(shell_split(&extra));
            if o.mangohud { g.push("--mangoapp".into()); }
            if o.hdr && !g.iter().any(|a| a == "--hdr-enabled") { g.push("--hdr-enabled".into()); }
            g.push("--".into());
            g.push(program.clone());
            g.extend(args);
            program = "gamescope".into();
            args = g;
        }
        if o.gamemode && paths::which("gamemoderun").is_some() {
            args.insert(0, program.clone());
            program = "gamemoderun".into();
        }
    }

    for (k, v) in s.defaults.env.iter().chain(game.env.iter()) {
        if k.trim().is_empty() { continue; }
        env.retain(|(ek, _)| ek != k);
        env.push((k.trim().into(), v.clone()));
    }

    if game.kind == GameKind::Windows && override_exe.is_none() && game.launch.online_fix == Some(true) {
        crate::online_fix::apply(&mut env);
    }

    // Custom launch command (Steam-style). `%command%` stands for everything built above.
    let wrapper = game.launch.wrapper.clone().unwrap_or_else(|| s.defaults.wrapper.clone());
    if override_exe.is_none() && !wrapper.trim().is_empty() && game.kind != GameKind::Steam {
        let mut cmd = shell_quote(&program);
        for a in &args { cmd.push(' '); cmd.push_str(&shell_quote(a)); }
        let line = if wrapper.contains("%command%") { wrapper.replace("%command%", &cmd) } else { format!("{} {cmd}", wrapper.trim()) };
        program = "sh".into();
        args = vec!["-c".into(), line];
    }

    // First launch with plain Wine: put DXVK and VKD3D-Proton into the prefix, then start the game.
    if let Some(pfx) = dxvk_setup {
        let mut cmd = shell_quote(&program);
        for a in &args { cmd.push(' '); cmd.push_str(&shell_quote(a)); }
        let marker = pfx.join(".kestrel-dxvk");
        let line = format!(
            "echo '# Installing DXVK and VKD3D-Proton into the prefix (first launch only)…'; winetricks -q --unattended dxvk vkd3d && touch {}; exec {cmd}",
            shell_quote(&marker.to_string_lossy())
        );
        if let Some(w) = env.iter().find(|(k, _)| k == "WINESERVER").map(|(_, v)| v.replace("wineserver", "wine")) { env.push(("WINE".into(), w)); }
        program = "sh".into();
        args = vec!["-c".into(), line];
    }
    Ok(LaunchPlan { program, args, env, cwd, runner: runner_name, prefix: prefix_out, via_umu })
}

pub(crate) fn is_exec(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata().map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

/// PIDs of processes whose environment contains `needle` (e.g. "KESTREL_GAME_ID=4").
pub fn pids_with_env(needle: &str, skip_comm: &[&str]) -> Vec<i32> {
    let me = std::process::id() as i32;
    let mut needle_bytes = needle.as_bytes().to_vec();
    needle_bytes.push(0);
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir("/proc") else { return out };
    for e in rd.flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<i32>() else { continue };
        if pid == me { continue; }
        let Ok(env) = std::fs::read(e.path().join("environ")) else { continue };
        let found = env.split(|b| *b == 0).any(|kv| kv == &needle_bytes[..needle_bytes.len() - 1]);
        if !found { continue; }
        let comm = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default();
        let comm = comm.trim();
        if skip_comm.iter().any(|s| comm == *s) { continue; }
        // Zombies don't count.
        let stat = std::fs::read_to_string(e.path().join("stat")).unwrap_or_default();
        if stat.rsplit(')').next().map(|r| r.trim_start().starts_with('Z')).unwrap_or(false) { continue; }
        out.push(pid);
    }
    out
}

#[derive(Clone, Serialize)]
pub struct RunningInfo { pub game_id: i64, pub started_at: i64, pub pgid: i32, pub tool: bool, pub prefix: Option<String>, pub runner: Option<String> }

#[derive(Clone, Serialize)]
struct StoppedEvent { game_id: i64, duration: i64, recorded: bool, tool: bool }

fn log_path(game_id: i64) -> PathBuf { paths::logs_dir().join(format!("{game_id}.log")) }

pub fn read_log(game_id: i64) -> String {
    let s = std::fs::read_to_string(log_path(game_id)).unwrap_or_default();
    let max = 400_000;
    if s.len() > max {
        let mut start = s.len() - max;
        while !s.is_char_boundary(start) { start += 1; }
        s[start..].to_string()
    } else { s }
}

fn run_hook(script: &str, game: &Game, env: &[(String, String)]) {
    if script.trim().is_empty() { return; }
    let mut c = Command::new("sh");
    c.arg("-c").arg(script).current_dir(if game.install_dir.is_empty() { paths::home() } else { PathBuf::from(&game.install_dir) });
    for (k, v) in env { c.env(k, v); }
    c.env("KESTREL_GAME_TITLE", &game.title).env("KESTREL_GAME_EXE", &game.exe);
    if let Ok(mut ch) = c.spawn() {
        for _ in 0..600 {
            if let Ok(Some(_)) = ch.try_wait() { return; }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = ch.kill();
    }
}

/// Launch a game (or, with `tool`, another program inside its prefix) and track it until it exits.
pub fn launch(app: &AppHandle, game_id: i64, tool: Option<(String, Vec<String>)>) -> Result<RunningInfo> {
    let state = app.state::<AppState>();
    if state.running.lock().contains_key(&game_id) { return msg("This game is already running"); }
    let game = state.db.get_game(game_id)?;
    let settings = state.settings.read().clone();
    let is_tool = tool.is_some();
    let plan = plan(&game, &settings, tool.as_ref().map(|(e, a)| (e.as_str(), a.clone())))?;

    if !is_tool && game.uninstalled {
        return msg("This game isn't installed. Use Locate to point Kestrel at its executable.");
    }
    if !is_tool && game.kind != GameKind::Steam && game.exe != "lutris" && !Path::new(&game.exe).exists() {
        return msg(format!("Executable not found: {}. The game may have moved; use Locate to fix the path.", game.exe));
    }
    // Two games can share a prefix only if they use the same Proton (one wineserver per prefix).
    if let (Some(p), Some(r)) = (&plan.prefix, &plan.runner) {
        let clash = state.running.lock().values().any(|i| i.prefix.as_ref() == Some(p) && i.runner.as_ref() != Some(r));
        if clash { return msg("Another game is running in the same prefix with a different Proton version. Close it first."); }
    }

    std::fs::create_dir_all(paths::logs_dir())?;
    let lp = log_path(game_id);
    if lp.exists() { let _ = std::fs::rename(&lp, lp.with_extension("log.1")); }
    let mut log = std::fs::File::create(&lp)?;
    writeln!(log, "# Kestrel {} — {}", env!("CARGO_PKG_VERSION"), chrono::Local::now().format("%Y-%m-%d %H:%M:%S"))?;
    writeln!(log, "# {}", game.title)?;
    if let Some(r) = &plan.runner { writeln!(log, "# Runner: {r}{}", if plan.via_umu { " (via umu-run)" } else { "" })?; }
    if let Some(p) = &plan.prefix { writeln!(log, "# Prefix: {p}")?; }
    writeln!(log, "# Command: {}\n", plan.display())?;
    log.flush()?;

    if !is_tool { run_hook(&game.pre_launch, &game, &plan.env); }

    let mut cmd = Command::new(&plan.program);
    cmd.args(&plan.args)
        .current_dir(&plan.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .process_group(0);
    for (k, v) in &plan.env { cmd.env(k, v); }
    let mut child = cmd.spawn().map_err(|e| crate::error::Error::Msg(format!("Couldn't start {}: {e}", plan.program)))?;
    let pgid = child.id() as i32;
    let started_at = chrono::Utc::now().timestamp();
    let info = RunningInfo { game_id, started_at, pgid, tool: is_tool, prefix: plan.prefix.clone(), runner: plan.runner.clone() };
    state.running.lock().insert(game_id, info.clone());
    let _ = app.emit("game-started", info.clone());

    if !is_tool && settings.minimize_on_launch {
        if crate::tray::is_active(app) { crate::tray::hide_window(app); }
        else if let Some(w) = app.get_webview_window("main") { let _ = w.minimize(); }
    }

    let app2 = app.clone();
    let steam_appid = game.steam_appid;
    let kind = game.kind.clone();
    std::thread::spawn(move || {
        let _ = child.wait();
        let mut started = started_at;
        let mut ended = started_at;
        if kind == GameKind::Steam {
            // The steam:// call returns immediately; follow the game by the env Steam gives it.
            let needle = format!("SteamAppId={}", steam_appid.unwrap_or(0));
            let mut seen = false;
            for _ in 0..90 {
                if !pids_with_env(&needle, &[]).is_empty() { seen = true; break; }
                std::thread::sleep(Duration::from_secs(2));
            }
            if seen {
                started = chrono::Utc::now().timestamp();
                while !pids_with_env(&needle, &[]).is_empty() { std::thread::sleep(Duration::from_secs(3)); }
                ended = chrono::Utc::now().timestamp();
            }
        } else {
            // Wait for every process that inherited our marker (Wine spawns detached children).
            // Two empty checks in a row: a launcher handing off to the game can briefly leave nothing running.
            let needle = format!("KESTREL_GAME_ID={game_id}");
            let mut empty = 0;
            while empty < 2 {
                if empty == 0 { ended = chrono::Utc::now().timestamp(); }
                if pids_with_env(&needle, &["wineserver"]).is_empty() { empty += 1; } else { empty = 0; }
                if empty < 2 { std::thread::sleep(Duration::from_millis(1500)); }
            }
        }
        let st = app2.state::<AppState>();
        st.running.lock().remove(&game_id);
        let duration = ended - started;
        let recorded = !is_tool && st.settings.read().counts_session(duration)
            && st.db.add_session(game_id, started, ended).map_err(|e| log::warn!("Saving session failed: {e}")).is_ok();
        if !is_tool {
            if let Ok(g) = st.db.get_game(game_id) {
                let s = st.settings.read().clone();
                run_hook(&g.post_exit, &g, &[]);
                if s.auto_backup_on_exit && duration >= 30 {
                    match crate::saves::backup(&g, &s, "auto") {
                        Ok(Some(b)) => { let _ = app2.emit("backup-created", b); }
                        Ok(None) => {}
                        Err(e) => log::warn!("auto backup failed for {}: {e}", g.title),
                    }
                }
            }
            if st.settings.read().minimize_on_launch { crate::tray::show_window(&app2); }
        }
        let _ = app2.emit("game-stopped", StoppedEvent { game_id, duration, recorded, tool: is_tool });
    });
    Ok(info)
}

/// Stop a running game: SIGTERM everything carrying our marker, then SIGKILL stragglers.
pub fn stop(app: &AppHandle, game_id: i64) -> Result<()> {
    let state = app.state::<AppState>();
    let info = state.running.lock().get(&game_id).cloned();
    let game = state.db.get_game(game_id)?;
    let needle = if game.kind == GameKind::Steam { format!("SteamAppId={}", game.steam_appid.unwrap_or(0)) } else { format!("KESTREL_GAME_ID={game_id}") };
    if let Some(i) = info { unsafe { libc::killpg(i.pgid, libc::SIGTERM); } }
    for pid in pids_with_env(&needle, &[]) { unsafe { libc::kill(pid, libc::SIGTERM); } }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        for pid in pids_with_env(&needle, &[]) { unsafe { libc::kill(pid, libc::SIGKILL); } }
    });
    Ok(())
}

pub fn running(app: &AppHandle) -> HashMap<i64, RunningInfo> {
    app.state::<AppState>().running.lock().clone()
}

/// Write a .desktop launcher so the game shows up in the app menu.
pub fn create_desktop_entry(game: &Game) -> Result<String> {
    let bin = std::env::var("APPIMAGE").ok().map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .ok_or_else(|| crate::error::Error::Msg("Can't locate the Kestrel binary".into()))?;
    let icon = [&game.icon, &game.cover].into_iter().find(|p| !p.is_empty()).cloned().unwrap_or_else(|| "applications-games".into());
    let dir = dirs::data_dir().unwrap_or_else(|| paths::home().join(".local/share")).join("applications");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("kestrel-{}.desktop", game.id));
    let body = format!(
        "[Desktop Entry]\nType=Application\nName={}\nComment=Play with Kestrel\nExec={} --launch {}\nIcon={}\nCategories=Game;\nTerminal=false\n",
        game.title.replace('\n', " "), shell_quote(&bin.to_string_lossy()), game.id, icon
    );
    std::fs::write(&file, body)?;
    Ok(file.to_string_lossy().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split() {
        assert_eq!(shell_split(r#"-a "b c" 'd e' f\ g"#), vec!["-a", "b c", "d e", "f g"]);
        assert!(shell_split("  ").is_empty());
    }
}

#[cfg(test)]
mod launch_tests {
    use super::*;

    #[test]
    fn tracks_detached_children() {
        // The direct child exits after ~0.3s but leaves a grandchild running, like Wine does.
        let mut c = Command::new("sh");
        c.args(["-c", "sleep 2 & exit 0"]).env("KESTREL_GAME_ID", "424242").process_group(0);
        let mut child = c.spawn().unwrap();
        child.wait().unwrap();
        let alive = (0..10).any(|_| { let found = !pids_with_env("KESTREL_GAME_ID=424242", &[]).is_empty(); if !found { std::thread::sleep(Duration::from_millis(30)); } found });
        assert!(alive, "grandchild should still be tracked");
        std::thread::sleep(Duration::from_millis(2600));
        assert!(pids_with_env("KESTREL_GAME_ID=424242", &[]).is_empty());
    }

    #[test]
    fn builds_proton_command() {
        let _env = crate::paths::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = std::env::temp_dir().join(format!("kestrel-test-{}", std::process::id()));
        std::env::set_var("XDG_DATA_HOME", &tmp);
        let runner = tmp.join("kestrel/runners/GE-Proton10-99");
        std::fs::create_dir_all(&runner).unwrap();
        std::fs::write(runner.join("proton"), "#!/bin/sh\n").unwrap();
        let mut g = Game::new("Hollow Knight", GameKind::Windows, "/games/hk/hollow_knight.exe", "/games/hk");
        g.id = 7;
        g.steam_appid = Some(367520);
        g.args = "-screen-fullscreen 1 \"-name x\"".into();
        g.launch.fsr = Some(true);
        let mut s = Settings::default();
        s.prefer_umu = false;
        s.defaults.gamemode = false;
        let p = plan(&g, &s, None).unwrap();
        println!("{}", p.display());
        assert!(p.program.ends_with("GE-Proton10-99/proton"));
        // An older Kestrel may have pinned the wrong architecture globally or per game.
        let wrong_arch = if cfg!(target_arch = "aarch64") { "x86_64" } else { "aarch64" };
        let wrong = format!("GE-Proton11-19-{wrong_arch}");
        let bad = runner.parent().unwrap().join(&wrong);
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join("proton"), "#!/bin/sh\n").unwrap();
        s.default_runner = Some(format!("managed:{wrong}"));
        g.runner = format!("managed:{wrong}");
        assert_eq!(plan(&g, &s, None).unwrap().program, p.program);
        assert_eq!(&p.args[..2], &["waitforexitandrun".to_string(), "/games/hk/hollow_knight.exe".to_string()]);
        assert!(p.args.contains(&"-name x".to_string()));
        assert!(p.env.iter().any(|(k, v)| k == "WINE_FULLSCREEN_FSR" && v == "1"));
        assert!(p.env.iter().any(|(k, v)| k == "STEAM_COMPAT_DATA_PATH" && v.ends_with("prefixes/hollow-knight-7")));
        let pfx = tmp.join("kestrel/prefixes/hollow-knight-7/pfx");
        assert_eq!(std::fs::read_link(pfx).unwrap(), PathBuf::from("."));
        let _ = std::fs::remove_dir_all(tmp);
    }
}

#[cfg(test)]
mod option_tests {
    use super::*;
    use crate::models::GamescopeOpts;

    #[test]
    fn shared_prefix_gamescope_and_wrapper() {
        let mut s = Settings::default();
        s.prefix_mode = "shared".into();
        s.shared_prefix = "/tmp/kestrel-shared-test".into();
        let mut g = Game::new("Elden Ring", GameKind::Native, "/bin/true", "/games/er");
        g.id = 3;
        assert_eq!(prefix_dir(&g, &s), PathBuf::from("/tmp/kestrel-shared-test"));
        assert!(uses_shared_prefix(&g, &s));
        g.prefix = "/own/prefix".into();
        assert_eq!(prefix_dir(&g, &s), PathBuf::from("/own/prefix"));

        let go = GamescopeOpts { output_w: 2560, output_h: 1440, game_w: 1920, game_h: 1080, refresh: 165, fps_limit: 120, mode: "borderless".into(), filter: "fsr".into(), sharpness: Some(5), grab_cursor: true, extra_args: "--expose-wayland".into(), ..Default::default() };
        assert_eq!(go.flags().join(" "), "-W 2560 -H 1440 -w 1920 -h 1080 -r 165 --framerate-limit 120 -b -F fsr --sharpness 5 --force-grab-cursor");

        // gamescope only applies when the binary exists; the wrapper always applies.
        g.launch.wrapper = Some("PROTON_LOG=1 %command% -windowed".into());
        let p = plan(&g, &s, None).unwrap();
        assert_eq!(p.program, "sh");
        assert_eq!(p.args[0], "-c");
        assert!(p.args[1].starts_with("PROTON_LOG=1 ") && p.args[1].ends_with(" -windowed"), "{}", p.args[1]);
        assert!(p.args[1].contains("/bin/true"));
    }
}

#[cfg(test)]
mod wine_tests {
    use super::*;

    #[test]
    fn system_wine_runner_with_dxvk_setup() {
        let _env = crate::paths::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = std::env::temp_dir().join(format!("kestrel-wine-{}", std::process::id()));
        let bin = tmp.join("usr/bin");
        std::fs::create_dir_all(&bin).unwrap();
        for b in ["wine", "wineserver", "winetricks"] {
            let p = bin.join(b);
            std::fs::write(&p, "#!/bin/sh\necho wine-10.0\n").unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let old_path = std::env::var("PATH").unwrap_or_default();
        std::env::set_var("PATH", format!("{}:{old_path}", bin.display()));
        std::env::set_var("XDG_DATA_HOME", tmp.join("data"));

        let wine = crate::runners::list().into_iter().find(|r| r.id == "wine:system").expect("system wine detected");
        assert_eq!(wine.kind, "wine");
        let mut s = Settings::default();
        s.default_runner = Some("wine:system".into());
        s.defaults.gamemode = false;
        let mut g = Game::new("Test Game", GameKind::Windows, "/games/t/t.exe", "/games/t");
        g.id = 9;
        let p = plan(&g, &s, None).unwrap();
        println!("{}", p.display());
        assert_eq!(p.program, "sh");
        assert!(p.args[1].contains("winetricks -q --unattended dxvk vkd3d"));
        assert!(p.args[1].contains("usr/bin/wine") && p.args[1].contains("/games/t/t.exe"));
        assert!(p.env.iter().any(|(k, v)| k == "WINEPREFIX" && v.ends_with("prefixes/test-game-9")));
        assert!(!p.env.iter().any(|(k, _)| k == "STEAM_COMPAT_DATA_PATH"));

        // Once DXVK is in, the game starts with wine directly.
        std::fs::write(tmp.join("data/kestrel/prefixes/test-game-9/.kestrel-dxvk"), "").unwrap();
        let p = plan(&g, &s, None).unwrap();
        assert!(p.program.ends_with("usr/bin/wine"));
        assert_eq!(p.args, vec!["/games/t/t.exe".to_string()]);

        std::env::set_var("PATH", old_path);
        let _ = std::fs::remove_dir_all(tmp);
    }
}

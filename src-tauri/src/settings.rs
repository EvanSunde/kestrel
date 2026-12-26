use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::models::GamescopeOpts;
use crate::paths;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// Folders scanned for games.
    pub library_folders: Vec<String>,
    /// Watch library folders and add new games automatically.
    pub watch_folders: bool,
    /// Fetch metadata/art automatically for newly found games.
    pub auto_metadata: bool,
    /// Import installed Steam games into the library.
    pub import_steam: bool,
    pub min_session_minutes: u8,
    /// Runner id used when a game doesn't pick one (e.g. "managed:GE-Proton10-20").
    pub default_runner: Option<String>,
    /// Check for new Proton builds on start.
    pub check_runner_updates: bool,
    /// When a newer GE-Proton exists, install it and make it the default automatically.
    pub auto_update_runner: bool,
    /// Prefer umu-launcher (Steam Runtime + protonfixes) when it is installed.
    pub prefer_umu: bool,
    /// With plain Wine runners, install DXVK + VKD3D-Proton into the prefix (winetricks) on first launch.
    pub wine_auto_dxvk: bool,
    /// "per_game" (a prefix per game) or "shared" (one prefix for every game).
    pub prefix_mode: String,
    /// Location of the shared prefix; empty = ~/.local/share/kestrel/prefixes/shared
    pub shared_prefix: String,
    /// Keep games whose files are gone in the library (shown as not installed).
    pub show_uninstalled: bool,
    /// Global launch defaults (per-game options override these).
    pub defaults: LaunchDefaults,
    /// Optional SteamGridDB key for better art on non-Steam titles.
    pub steamgriddb_key: String,
    pub backups_dir: String,
    pub auto_backup_on_exit: bool,
    pub backups_to_keep: u32,
    pub minimize_on_launch: bool,
    pub start_in_big_picture: bool,
    /// Show an icon in the system tray.
    pub tray: bool,
    /// The window's close button hides Kestrel to the tray instead of quitting.
    pub close_to_tray: bool,
    /// Start hidden in the tray.
    pub start_in_tray: bool,
    /// Library filter on start: last | all | installed | favorites
    pub library_start: String,
    pub accent: String,
    pub grid_size: u32,
    pub big_picture_sounds: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct LaunchDefaults {
    pub mangohud: bool,
    pub gamemode: bool,
    pub gamescope: bool,
    pub gamescope_args: String,
    pub wayland: bool,
    pub nvapi: bool,
    pub fsr: bool,
    pub dxvk_hud: bool,
    pub disable_esync: bool,
    pub disable_fsync: bool,
    pub ntsync: bool,
    pub hdr: bool,
    pub env: Vec<(String, String)>,
    pub gamescope_opts: GamescopeOpts,
    /// Custom launch command for every game, with %command% as the placeholder.
    pub wrapper: String,
}

impl Default for LaunchDefaults {
    fn default() -> Self {
        Self {
            mangohud: false,
            gamemode: paths::which("gamemoderun").is_some(),
            gamescope: false,
            gamescope_args: String::new(),
            wayland: false,
            nvapi: false,
            fsr: false,
            dxvk_hud: false,
            disable_esync: false,
            disable_fsync: false,
            ntsync: false,
            hdr: false,
            env: vec![],
            gamescope_opts: GamescopeOpts::default(),
            wrapper: String::new(),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        let games = paths::home().join("Games");
        Self {
            library_folders: if games.is_dir() { vec![games.to_string_lossy().into()] } else { vec![] },
            watch_folders: true,
            auto_metadata: true,
            import_steam: true,
            min_session_minutes: 3,
            default_runner: None,
            check_runner_updates: true,
            auto_update_runner: false,
            prefer_umu: true,
            wine_auto_dxvk: true,
            prefix_mode: "per_game".into(),
            shared_prefix: String::new(),
            show_uninstalled: true,
            defaults: LaunchDefaults::default(),
            steamgriddb_key: String::new(),
            backups_dir: paths::default_backups_dir().to_string_lossy().into(),
            auto_backup_on_exit: true,
            backups_to_keep: 5,
            minimize_on_launch: true,
            start_in_big_picture: false,
            tray: true,
            close_to_tray: true,
            start_in_tray: false,
            library_start: "last".into(),
            accent: "#F2B544".into(),
            grid_size: 190,
            big_picture_sounds: true,
        }
    }
}

fn file() -> PathBuf { paths::config_dir().join("settings.json") }

impl Settings {
    pub fn counts_session(&self, seconds: i64) -> bool {
        seconds >= if self.min_session_minutes == 5 { 300 } else { 180 }
    }

    pub fn load() -> Self {
        std::fs::read_to_string(file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        std::fs::create_dir_all(paths::config_dir())?;
        let tmp = file().with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, file())?;
        Ok(())
    }

    pub fn shared_prefix_path(&self) -> PathBuf {
        if self.shared_prefix.trim().is_empty() { paths::prefixes_dir().join("shared") } else { PathBuf::from(self.shared_prefix.trim()) }
    }

    pub fn backups_path(&self) -> PathBuf {
        if self.backups_dir.trim().is_empty() { paths::default_backups_dir() } else { PathBuf::from(&self.backups_dir) }
    }
}

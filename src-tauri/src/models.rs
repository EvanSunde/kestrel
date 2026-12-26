use serde::{Deserialize, Serialize};

/// Gamescope settings. Zero / empty values mean "let gamescope decide".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct GamescopeOpts {
    /// Output (window/monitor) resolution: -W / -H
    pub output_w: u32,
    pub output_h: u32,
    /// Resolution the game renders at: -w / -h
    pub game_w: u32,
    pub game_h: u32,
    /// Refresh rate: -r
    pub refresh: u32,
    /// Frame limit: --framerate-limit
    pub fps_limit: u32,
    /// fullscreen | borderless | windowed
    pub mode: String,
    /// Upscale filter: "" | linear | nearest | fsr | nis | pixel  (-F)
    pub filter: String,
    /// Scaler: "" | auto | integer | fit | fill | stretch  (-S)
    pub scaler: String,
    /// FSR/NIS sharpness 0 (sharpest) – 20
    pub sharpness: Option<u32>,
    pub grab_cursor: bool,
    pub adaptive_sync: bool,
    pub extra_args: String,
}

impl Default for GamescopeOpts {
    fn default() -> Self {
        Self { output_w: 0, output_h: 0, game_w: 0, game_h: 0, refresh: 0, fps_limit: 0, mode: "fullscreen".into(), filter: String::new(), scaler: String::new(), sharpness: None, grab_cursor: false, adaptive_sync: false, extra_args: String::new() }
    }
}

impl GamescopeOpts {
    pub fn flags(&self) -> Vec<String> {
        let mut f: Vec<String> = Vec::new();
        let mut pair = |flag: &str, v: u32| if v > 0 { f.push(flag.into()); f.push(v.to_string()); };
        pair("-W", self.output_w);
        pair("-H", self.output_h);
        pair("-w", self.game_w);
        pair("-h", self.game_h);
        pair("-r", self.refresh);
        pair("--framerate-limit", self.fps_limit);
        match self.mode.as_str() { "fullscreen" => f.push("-f".into()), "borderless" => f.push("-b".into()), _ => {} }
        if !self.filter.is_empty() { f.push("-F".into()); f.push(self.filter.clone()); }
        if !self.scaler.is_empty() { f.push("-S".into()); f.push(self.scaler.clone()); }
        if let Some(s) = self.sharpness { if matches!(self.filter.as_str(), "fsr" | "nis") { f.push("--sharpness".into()); f.push(s.min(20).to_string()); } }
        if self.grab_cursor { f.push("--force-grab-cursor".into()); }
        if self.adaptive_sync { f.push("--adaptive-sync".into()); }
        f
    }
}

/// Per-game launch overrides. `None` means "use the global default".
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct LaunchOverrides {
    pub mangohud: Option<bool>,
    pub gamemode: Option<bool>,
    pub gamescope: Option<bool>,
    pub gamescope_args: Option<String>,
    pub wayland: Option<bool>,
    pub nvapi: Option<bool>,
    pub online_fix: Option<bool>,
    pub fsr: Option<bool>,
    pub dxvk_hud: Option<bool>,
    pub disable_esync: Option<bool>,
    pub disable_fsync: Option<bool>,
    pub ntsync: Option<bool>,
    pub hdr: Option<bool>,
    /// Per-game gamescope settings; None = use the global gamescope settings.
    pub gamescope_opts: Option<GamescopeOpts>,
    /// Custom launch command, Steam-style: `VAR=1 mangohud %command% -arg`. None = global.
    pub wrapper: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GameKind {
    /// Windows executable run through Proton.
    Windows,
    /// Native Linux binary/script/AppImage.
    Native,
    /// Installed Steam game, launched through the Steam client.
    Steam,
}

impl GameKind {
    pub fn as_str(&self) -> &'static str {
        match self { GameKind::Windows => "windows", GameKind::Native => "native", GameKind::Steam => "steam" }
    }
    pub fn parse(s: &str) -> Self {
        match s { "native" => GameKind::Native, "steam" => GameKind::Steam, _ => GameKind::Windows }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Game {
    pub id: i64,
    pub title: String,
    pub kind: GameKind,
    pub exe: String,
    pub work_dir: String,
    pub args: String,
    pub install_dir: String,
    /// Runner id, empty = global default.
    pub runner: String,
    /// Explicit prefix dir, empty = auto (~/.local/share/kestrel/prefixes/<slug>).
    pub prefix: String,
    pub env: Vec<(String, String)>,
    pub launch: LaunchOverrides,
    pub pre_launch: String,
    pub post_exit: String,
    pub steam_appid: Option<i64>,
    pub description: String,
    pub developer: String,
    pub publisher: String,
    pub release_date: String,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub cover: String,
    pub hero: String,
    pub logo: String,
    pub icon: String,
    pub protondb_tier: String,
    pub metacritic: Option<i64>,
    pub favorite: bool,
    pub hidden: bool,
    /// none | backlog | playing | completed | dropped
    pub status: String,
    pub rating: Option<i64>,
    pub playtime: i64,
    pub last_played: Option<i64>,
    pub play_count: i64,
    pub added_at: i64,
    pub notes: String,
    pub save_paths: Vec<String>,
    pub metadata_source: String,
    #[serde(default)]
    pub gog_id: Option<String>,
    #[serde(default)]
    pub vndb_id: Option<String>,
    #[serde(default)]
    pub vndb_minutes: Option<i64>,
    /// Hours brought in from Lutris/Steam (already included in `playtime`).
    #[serde(default)]
    pub imported_playtime: i64,
    /// Marked as not installed (e.g. imported from Lutris without files).
    #[serde(default)]
    pub uninstalled: bool,
    /// Where the entry came from: scan | manual | steam | lutris | installer | rom
    #[serde(default)]
    pub origin: String,
    /// Source identifier, or the selected emulator executable for a ROM.
    #[serde(default)]
    pub origin_ref: String,
    /// Computed when listing: are the game's files there?
    #[serde(default = "yes")]
    pub installed: bool,
}

fn yes() -> bool { true }

impl Game {
    pub fn new(title: &str, kind: GameKind, exe: &str, install_dir: &str) -> Self {
        Game {
            id: 0,
            title: title.into(),
            kind,
            exe: exe.into(),
            work_dir: String::new(),
            args: String::new(),
            install_dir: install_dir.into(),
            runner: String::new(),
            prefix: String::new(),
            env: vec![],
            launch: LaunchOverrides::default(),
            pre_launch: String::new(),
            post_exit: String::new(),
            steam_appid: None,
            description: String::new(),
            developer: String::new(),
            publisher: String::new(),
            release_date: String::new(),
            genres: vec![],
            tags: vec![],
            cover: String::new(),
            hero: String::new(),
            logo: String::new(),
            icon: String::new(),
            protondb_tier: String::new(),
            metacritic: None,
            favorite: false,
            hidden: false,
            status: "none".into(),
            rating: None,
            playtime: 0,
            last_played: None,
            play_count: 0,
            added_at: chrono::Utc::now().timestamp(),
            notes: String::new(),
            save_paths: vec![],
            metadata_source: "none".into(),
            gog_id: None,
            vndb_id: None,
            vndb_minutes: None,
            imported_playtime: 0,
            uninstalled: false,
            origin: String::new(),
            origin_ref: String::new(),
            installed: true,
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Session {
    pub id: i64,
    pub game_id: i64,
    pub started_at: i64,
    pub ended_at: i64,
    pub duration: i64,
}

#[derive(Serialize, Clone, Debug)]
pub struct Runner {
    /// Stable id: "managed:<name>", "steam:<name>", "system:<name>".
    pub id: String,
    pub name: String,
    pub path: String,
    /// managed | steam | system
    pub source: String,
    pub removable: bool,
    pub compatible: bool,
    /// proton | wine
    pub kind: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ReleaseInfo {
    pub source: String,
    pub tag: String,
    pub name: String,
    pub published_at: String,
    pub asset_url: String,
    pub asset_name: String,
    pub size: u64,
    pub checksum_url: String,
    pub partial_size: u64,
    pub installed: bool,
    pub notes_url: String,
}

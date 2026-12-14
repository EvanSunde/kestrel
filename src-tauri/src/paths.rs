//! Filesystem layout. Everything Kestrel owns lives under XDG dirs:
//!   ~/.config/kestrel/settings.json
//!   ~/.local/share/kestrel/{kestrel.db, images/, prefixes/, runners/, backups/, logs/, cache/}
use std::path::PathBuf;

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| home().join(".local/share")).join("kestrel")
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| home().join(".config")).join("kestrel")
}

pub fn db_path() -> PathBuf { data_dir().join("kestrel.db") }
pub fn images_dir() -> PathBuf { data_dir().join("images") }
pub fn prefixes_dir() -> PathBuf { data_dir().join("prefixes") }
pub fn runners_dir() -> PathBuf { data_dir().join("runners") }
pub fn logs_dir() -> PathBuf { data_dir().join("logs") }
pub fn cache_dir() -> PathBuf { data_dir().join("cache") }
pub fn default_backups_dir() -> PathBuf { data_dir().join("backups") }

pub fn ensure_all() {
    for d in [data_dir(), config_dir(), images_dir(), prefixes_dir(), runners_dir(), logs_dir(), cache_dir()] {
        let _ = std::fs::create_dir_all(d);
    }
}

/// Lower-case, filesystem-safe slug used for prefix folder names etc.
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') { out.pop(); }
    if out.is_empty() { "game".into() } else { out }
}

/// Find an executable on $PATH.
pub fn which(bin: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let p = dir.join(bin);
        if p.is_file() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(m) = p.metadata() {
                    if m.permissions().mode() & 0o111 != 0 { return Some(p); }
                }
            }
        }
    }
    None
}

/// The Steam root, if Steam is installed natively or via Flatpak.
pub fn steam_root() -> Option<PathBuf> {
    let h = home();
    [
        h.join(".steam/root"),
        h.join(".steam/steam"),
        h.join(".local/share/Steam"),
        h.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ]
    .into_iter()
    .find(|p| p.join("steamapps").is_dir())
    .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
}

/// Tests that change HOME/XDG variables take this lock so they don't run at the same time.
#[cfg(test)]
pub static TEST_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

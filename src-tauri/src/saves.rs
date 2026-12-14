//! Save-game discovery (Ludusavi manifest) and versioned backups.
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use once_cell::sync::Lazy;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use crate::error::{msg, Result};
use crate::launcher::{drive_c, prefix_dir};
use crate::models::{Game, GameKind};
use crate::settings::Settings;
use crate::{paths, scanner};

const MANIFEST_URL: &str = "https://raw.githubusercontent.com/mtkennerly/ludusavi-manifest/master/data/manifest.yaml";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IFile { pub path: String, pub tags: Vec<String>, pub os: Vec<String> }

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IEntry {
    pub name: String,
    pub steam_id: Option<i64>,
    pub install_dirs: Vec<String>,
    pub files: Vec<IFile>,
    pub has_registry: bool,
    pub alias: Option<String>,
}

#[derive(Default)]
pub struct Index {
    entries: Vec<IEntry>,
    by_name: HashMap<String, usize>,
    by_steam: HashMap<i64, usize>,
    by_dir: HashMap<String, usize>,
}

static INDEX: Lazy<RwLock<Option<Arc<Index>>>> = Lazy::new(|| RwLock::new(None));

#[derive(Deserialize)]
struct MEntry {
    #[serde(default)] files: Option<HashMap<String, Option<MFile>>>,
    #[serde(default, rename = "installDir")] install_dir: Option<HashMap<String, serde_yaml::Value>>,
    #[serde(default)] steam: Option<MSteam>,
    #[serde(default)] registry: Option<HashMap<String, serde_yaml::Value>>,
    #[serde(default)] alias: Option<String>,
}
#[derive(Deserialize)]
struct MFile { #[serde(default)] tags: Option<Vec<String>>, #[serde(default)] when: Option<Vec<MWhen>> }
#[derive(Deserialize)]
struct MWhen { #[serde(default)] os: Option<String> }
#[derive(Deserialize)]
struct MSteam { #[serde(default)] id: Option<i64> }

fn index_file() -> PathBuf { paths::cache_dir().join("ludusavi-index.json") }

fn build_index(entries: Vec<IEntry>) -> Index {
    let mut idx = Index { entries, ..Default::default() };
    for (i, e) in idx.entries.iter().enumerate() {
        idx.by_name.insert(scanner::normalize(&e.name), i);
        if let Some(s) = e.steam_id { idx.by_steam.entry(s).or_insert(i); }
        for d in &e.install_dirs { idx.by_dir.entry(scanner::normalize(d)).or_insert(i); }
    }
    idx
}

fn parse_manifest(yaml: &str) -> Result<Vec<IEntry>> {
    let raw: HashMap<String, MEntry> = serde_yaml::from_str(yaml).map_err(|e| crate::error::Error::Msg(format!("manifest parse: {e}")))?;
    Ok(raw.into_iter().map(|(name, e)| IEntry {
        name,
        steam_id: e.steam.and_then(|s| s.id),
        install_dirs: e.install_dir.map(|m| m.into_keys().collect()).unwrap_or_default(),
        files: e.files.unwrap_or_default().into_iter().map(|(path, f)| {
            let f = f.unwrap_or(MFile { tags: None, when: None });
            IFile {
                path,
                tags: f.tags.unwrap_or_default(),
                os: f.when.unwrap_or_default().into_iter().filter_map(|w| w.os).collect(),
            }
        }).collect(),
        has_registry: e.registry.map(|r| !r.is_empty()).unwrap_or(false),
        alias: e.alias,
    }).filter(|e| !e.files.is_empty() || e.alias.is_some() || e.has_registry).collect())
}

/// Download (or reuse Ludusavi's own copy of) the manifest and build our compact index.
pub async fn update_manifest() -> Result<usize> {
    let ludusavi_local = dirs::config_dir().map(|c| c.join("ludusavi/manifest.yaml"));
    let yaml = match crate::runners::http().get(MANIFEST_URL).send().await {
        Ok(r) if r.status().is_success() => r.text().await?,
        _ => match ludusavi_local.filter(|p| p.exists()) {
            Some(p) => std::fs::read_to_string(p)?,
            None => return msg("Couldn't download the Ludusavi manifest — check your connection"),
        },
    };
    let entries = tokio::task::spawn_blocking(move || parse_manifest(&yaml)).await.map_err(|e| crate::error::Error::Msg(e.to_string()))??;
    let n = entries.len();
    std::fs::create_dir_all(paths::cache_dir())?;
    std::fs::write(index_file(), serde_json::to_vec(&entries)?)?;
    *INDEX.write() = Some(Arc::new(build_index(entries)));
    Ok(n)
}

pub fn index() -> Option<Arc<Index>> {
    if let Some(i) = INDEX.read().clone() { return Some(i); }
    let data = std::fs::read(index_file()).ok()?;
    let entries: Vec<IEntry> = serde_json::from_slice(&data).ok()?;
    let idx = Arc::new(build_index(entries));
    *INDEX.write() = Some(idx.clone());
    Some(idx)
}

pub fn manifest_age_days() -> Option<i64> {
    let m = std::fs::metadata(index_file()).ok()?.modified().ok()?;
    Some((std::time::SystemTime::now().duration_since(m).ok()?.as_secs() / 86400) as i64)
}

fn lookup<'a>(idx: &'a Index, game: &Game) -> Option<&'a IEntry> {
    let by = |i: usize| idx.entries.get(i);
    let mut e = game.steam_appid.and_then(|s| idx.by_steam.get(&s).copied()).and_then(by)
        .or_else(|| idx.by_name.get(&scanner::normalize(&game.title)).copied().and_then(by))
        .or_else(|| {
            let folder = Path::new(&game.install_dir).file_name()?.to_string_lossy().to_string();
            idx.by_dir.get(&scanner::normalize(&folder)).copied().and_then(by)
        })?;
    for _ in 0..3 {
        match &e.alias { Some(a) => match idx.by_name.get(&scanner::normalize(a)).and_then(|i| idx.entries.get(*i)) { Some(n) => e = n, None => break }, None => break }
    }
    Some(e)
}

/// Where the game's Windows user profile lives (Proton uses "steamuser").
fn wine_user(dc: &Path) -> PathBuf {
    let su = dc.join("users/steamuser");
    if su.exists() { return su; }
    std::fs::read_dir(dc.join("users")).ok()
        .and_then(|rd| rd.flatten().map(|e| e.path()).find(|p| p.is_dir() && p.file_name().map(|n| n != "Public").unwrap_or(false)))
        .unwrap_or(su)
}

/// The prefix a game's Windows saves live in, if any.
fn game_prefix(game: &Game, s: &Settings) -> Option<PathBuf> {
    match game.kind {
        GameKind::Windows => Some(prefix_dir(game, s)),
        GameKind::Steam => {
            let appid = game.steam_appid?;
            crate::steam::library_dirs().into_iter().map(|l| l.join("compatdata").join(appid.to_string())).find(|p| p.join("pfx").exists())
        }
        GameKind::Native => None,
    }
}

/// Expand Ludusavi placeholders for this game. Returns None when the path can't apply.
fn expand(path: &str, game: &Game, prefix: Option<&Path>) -> Option<String> {
    let windows = prefix.is_some();
    let home = paths::home();
    let base = PathBuf::from(&game.install_dir);
    let mut s = path.to_string();
    let mut sub = |k: &str, v: &Path| { s = s.replace(k, &v.to_string_lossy()); };
    sub("<base>", &base);
    sub("<root>", base.parent().unwrap_or(&base));
    sub("<game>", Path::new(base.file_name().unwrap_or_default()));
    if windows {
        let dc = drive_c(prefix?);
        let user = wine_user(&dc);
        sub("<home>", &user);
        sub("<winAppData>", &user.join("AppData/Roaming"));
        sub("<winLocalAppDataLow>", &user.join("AppData/LocalLow"));
        sub("<winLocalAppData>", &user.join("AppData/Local"));
        sub("<winDocuments>", &user.join("Documents"));
        sub("<winPublic>", &dc.join("users/Public"));
        sub("<winProgramData>", &dc.join("ProgramData"));
        sub("<winDir>", &dc.join("windows"));
        sub("<osUserName>", Path::new("steamuser"));
    } else {
        sub("<home>", &home);
        sub("<xdgData>", &dirs::data_dir().unwrap_or(home.join(".local/share")));
        sub("<xdgConfig>", &dirs::config_dir().unwrap_or(home.join(".config")));
        sub("<osUserName>", Path::new(&std::env::var("USER").unwrap_or_default()));
    }
    s = s.replace("<storeUserId>", "*").replace("<storeGameId>", "*");
    if s.contains('<') { return None; }
    Some(s.replace('\\', "/"))
}

fn wildcard_re(pat: &str) -> regex::Regex {
    let mut r = String::from("(?i)^");
    for c in pat.chars() {
        match c { '*' => r.push_str(".*"), '?' => r.push('.'), c => r.push_str(&regex::escape(&c.to_string())) }
    }
    r.push('$');
    regex::Regex::new(&r).unwrap_or_else(|_| regex::Regex::new("^$").unwrap())
}

/// Expand a path with * / ** wildcards to existing paths (case-insensitive like Windows).
fn glob(path: &str) -> Vec<PathBuf> {
    let mut current = vec![PathBuf::from("/")];
    for comp in path.split('/').filter(|c| !c.is_empty()) {
        let mut next = Vec::new();
        if comp == "**" {
            for c in &current {
                for e in walkdir::WalkDir::new(c).max_depth(6).into_iter().flatten() { if e.file_type().is_dir() { next.push(e.into_path()); } }
            }
        } else {
            let re = wildcard_re(comp);
            let literal = !comp.contains('*') && !comp.contains('?');
            for c in &current {
                if literal && c.join(comp).exists() { next.push(c.join(comp)); continue; }
                if let Ok(rd) = std::fs::read_dir(c) {
                    for e in rd.flatten() { if re.is_match(&e.file_name().to_string_lossy()) { next.push(e.path()); } }
                }
            }
        }
        next.sort();
        next.dedup();
        if next.len() > 5000 { next.truncate(5000); }
        current = next;
        if current.is_empty() { break; }
    }
    current
}

fn files_under(p: &Path) -> Vec<(PathBuf, u64, i64)> {
    walkdir::WalkDir::new(p).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_file()).filter_map(|e| {
        let m = e.metadata().ok()?;
        let mt = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
        Some((e.into_path(), m.len(), mt))
    }).collect()
}

#[derive(Serialize, Clone, Debug)]
pub struct Location { pub pattern: String, pub resolved: String, pub paths: Vec<String>, pub files: usize, pub size: u64, pub tags: Vec<String>, pub custom: bool }

#[derive(Serialize, Clone, Debug)]
pub struct SaveInfo {
    pub manifest_entry: Option<String>,
    pub manifest_loaded: bool,
    pub manifest_age_days: Option<i64>,
    pub locations: Vec<Location>,
    pub total_files: usize,
    pub total_size: u64,
    pub has_registry: bool,
    pub prefix: Option<String>,
}

pub fn locate(game: &Game, s: &Settings) -> SaveInfo {
    let idx = index();
    let entry = idx.as_ref().and_then(|i| lookup(i, game)).cloned();
    let prefix = game_prefix(game, s);
    let windows = prefix.is_some();
    let mut locations = Vec::new();
    let mut add = |pattern: &str, tags: Vec<String>, custom: bool| {
        let Some(resolved) = expand(pattern, game, prefix.as_deref()) else { return };
        let mut found = glob(&resolved);
        // Never back up a whole install dir or a whole user profile by accident.
        found.retain(|p| p != Path::new(&game.install_dir) && p.components().count() > 3);
        let mut files = 0; let mut size = 0;
        for p in &found { for (_, s, _) in files_under(p) { files += 1; size += s; } }
        locations.push(Location { pattern: pattern.into(), resolved, paths: found.iter().map(|p| p.to_string_lossy().into()).collect(), files, size, tags, custom });
    };
    if let Some(e) = &entry {
        for f in &e.files {
            let os_ok = f.os.is_empty() || f.os.iter().any(|o| if windows { o == "windows" } else { o == "linux" });
            if !os_ok { continue; }
            if !f.tags.is_empty() && !f.tags.iter().any(|t| t == "save") { continue; }
            add(&f.path, f.tags.clone(), false);
        }
    }
    for p in &game.save_paths { add(p, vec!["save".into()], true); }
    locations.sort_by(|a, b| b.files.cmp(&a.files));
    SaveInfo {
        manifest_entry: entry.as_ref().map(|e| e.name.clone()),
        manifest_loaded: idx.is_some(),
        manifest_age_days: manifest_age_days(),
        total_files: locations.iter().map(|l| l.files).sum(),
        total_size: locations.iter().map(|l| l.size).sum(),
        has_registry: entry.map(|e| e.has_registry).unwrap_or(false),
        prefix: prefix.as_ref().map(|p| p.to_string_lossy().into()),
        locations,
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Backup { pub game_id: i64, pub file: String, pub created_at: i64, pub label: String, pub size: u64, pub files: usize }

fn backups_dir_for(game: &Game, s: &Settings) -> PathBuf {
    s.backups_path().join(format!("{}-{}", paths::slug(&game.title), game.id))
}

/// Back up every save file we can find. Returns None when there's nothing new to save.
pub fn backup(game: &Game, s: &Settings, label: &str) -> Result<Option<Backup>> {
    let info = locate(game, s);
    let mut files: Vec<(PathBuf, u64, i64)> = Vec::new();
    for l in &info.locations { for p in &l.paths { files.extend(files_under(Path::new(p))); } }
    files.sort();
    files.dedup_by(|a, b| a.0 == b.0);
    if files.is_empty() {
        return if label == "auto" { Ok(None) } else { msg("No save files found for this game yet") };
    }
    let total: u64 = files.iter().map(|f| f.1).sum();
    if total > 4 * 1024 * 1024 * 1024 { return msg("Saves are larger than 4 GB — refusing to back up automatically"); }

    // Skip auto backups when nothing changed since the last one.
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for (p, sz, mt) in &files { h.update(p.to_string_lossy().as_bytes()); h.update(sz.to_le_bytes()); h.update(mt.to_le_bytes()); }
    let fp = hex::encode(h.finalize());
    let dir = backups_dir_for(game, s);
    std::fs::create_dir_all(&dir)?;
    let fp_file = dir.join(".last-fingerprint");
    if label == "auto" && std::fs::read_to_string(&fp_file).map(|x| x == fp).unwrap_or(false) { return Ok(None); }

    let now = chrono::Local::now();
    let name = format!("{}-{}.tar.gz", now.format("%Y%m%d-%H%M%S"), paths::slug(label));
    let path = dir.join(&name);
    let f = std::fs::File::create(&path)?;
    let gz = flate2::write::GzEncoder::new(f, flate2::Compression::default());
    let mut ar = tar::Builder::new(gz);
    let meta = serde_json::json!({ "title": game.title, "game_id": game.id, "created_at": now.timestamp(), "label": label, "files": files.iter().map(|f| f.0.to_string_lossy()).collect::<Vec<_>>() });
    let meta_bytes = serde_json::to_vec_pretty(&meta)?;
    let mut hdr = tar::Header::new_gnu();
    hdr.set_size(meta_bytes.len() as u64);
    hdr.set_mode(0o644);
    hdr.set_mtime(now.timestamp() as u64);
    hdr.set_cksum();
    ar.append_data(&mut hdr, "kestrel-backup.json", &meta_bytes[..])?;
    for (p, _, _) in &files {
        let rel = p.strip_prefix("/").unwrap_or(p);
        ar.append_path_with_name(p, Path::new("files").join(rel))?;
    }
    ar.into_inner()?.finish()?;
    std::fs::write(&fp_file, fp)?;

    if label == "auto" { prune(&dir, s.backups_to_keep as usize); }
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok(Some(Backup { game_id: game.id, file: path.to_string_lossy().into(), created_at: now.timestamp(), label: label.into(), size, files: files.len() }))
}

fn prune(dir: &Path, keep: usize) {
    let mut autos: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with("-auto.tar.gz")).collect()).unwrap_or_default();
    autos.sort();
    while autos.len() > keep.max(1) { let p = autos.remove(0); let _ = std::fs::remove_file(p); }
}

pub fn list_backups(game: &Game, s: &Settings) -> Vec<Backup> {
    let dir = backups_dir_for(game, s);
    let mut out: Vec<Backup> = std::fs::read_dir(&dir).map(|rd| rd.flatten().filter_map(|e| {
        let p = e.path();
        let name = p.file_name()?.to_string_lossy().to_string();
        if !name.ends_with(".tar.gz") { return None; }
        let stem = name.trim_end_matches(".tar.gz");
        let mut parts = stem.splitn(3, '-');
        let (d, t, label) = (parts.next()?, parts.next()?, parts.next().unwrap_or("manual"));
        let created = chrono::NaiveDateTime::parse_from_str(&format!("{d}{t}"), "%Y%m%d%H%M%S").ok()?
            .and_local_timezone(chrono::Local).single()?.timestamp();
        let size = e.metadata().ok()?.len();
        Some(Backup { game_id: game.id, file: p.to_string_lossy().into(), created_at: created, label: label.into(), size, files: 0 })
    }).collect()).unwrap_or_default();
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}

/// Restore a backup over the current saves (a safety backup of the current state is taken first).
pub fn restore(game: &Game, s: &Settings, file: &str) -> Result<usize> {
    let dir = backups_dir_for(game, s);
    let p = PathBuf::from(file);
    if !p.starts_with(&dir) { return msg("That backup doesn't belong to this game"); }
    let _ = backup(game, s, "before-restore");
    let f = std::fs::File::open(&p)?;
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(f));
    let mut n = 0;
    for entry in ar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_path_buf();
        let Ok(rel) = path.strip_prefix("files") else { continue };
        if rel.components().any(|c| matches!(c, std::path::Component::ParentDir)) { continue; }
        let dest = Path::new("/").join(rel);
        // Only restore into the user's home (prefixes and install dirs normally live there) or the game's install dir.
        if !(dest.starts_with(paths::home()) || dest.starts_with(&game.install_dir)) { continue; }
        if let Some(parent) = dest.parent() { std::fs::create_dir_all(parent)?; }
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf)?;
        std::fs::write(&dest, buf)?;
        n += 1;
    }
    Ok(n)
}

pub fn delete_backup(game: &Game, s: &Settings, file: &str) -> Result<()> {
    let p = PathBuf::from(file);
    if !p.starts_with(backups_dir_for(game, s)) { return msg("That backup doesn't belong to this game"); }
    std::fs::remove_file(p)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore]
    fn parse_real_manifest() {
        let p = std::env::var("MANIFEST").unwrap();
        let t = std::time::Instant::now();
        let e = parse_manifest(&std::fs::read_to_string(p).unwrap()).unwrap();
        let idx = build_index(e);
        println!("entries={} in {:?}", idx.entries.len(), t.elapsed());
        let hk = &idx.entries[*idx.by_steam.get(&367520).unwrap()];
        println!("{} {:?}", hk.name, hk.files.iter().map(|f| &f.path).collect::<Vec<_>>());
        let mut g = Game::new("Hollow Knight", GameKind::Windows, "/x/hk.exe", "/home/u/Games/Hollow Knight");
        g.id = 3;
        let pfx = std::path::PathBuf::from("/tmp/pfx");
        for f in &hk.files { println!("  {:?} -> {:?}", f.path, expand(&f.path, &g, Some(&pfx))); }
    }
}

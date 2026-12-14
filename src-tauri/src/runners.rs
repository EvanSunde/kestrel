//! Proton runner discovery and management (GE-Proton, Proton-CachyOS, UMU-Proton, Steam's Proton).
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha512};
use tauri::{AppHandle, Emitter};

use crate::error::{msg, Result};
use crate::models::{ReleaseInfo, Runner};
use crate::{paths, steam};

pub struct Source {
    pub id: &'static str,
    pub label: &'static str,
    pub repo: &'static str,
    pub asset_suffixes: &'static [&'static str],
}

pub const SOURCES: &[Source] = &[
    Source { id: "ge", label: "GE-Proton", repo: "GloriousEggroll/proton-ge-custom", asset_suffixes: &[".tar.gz"] },
    Source { id: "cachyos", label: "Proton-CachyOS", repo: "CachyOS/proton-cachyos", asset_suffixes: &["-x86_64.tar.xz"] },
    Source { id: "umu", label: "UMU-Proton", repo: "Open-Wine-Components/umu-proton", asset_suffixes: &[".tar.gz"] },
];

fn is_proton_dir(p: &Path) -> bool { p.join("proton").is_file() }

fn push_dir(out: &mut Vec<Runner>, dir: &Path, source: &str, removable: bool) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if !is_proton_dir(&p) { continue; }
        let name = e.file_name().to_string_lossy().to_string();
        let id = format!("{source}:{name}");
        if out.iter().any(|r| r.id == id) { continue; }
        out.push(Runner { id, name, path: p.to_string_lossy().into(), source: source.into(), removable, kind: "proton".into() });
    }
}

/// The `wine` binary a runner uses (Proton keeps it under files/bin).
pub fn wine_bin(r: &Runner) -> PathBuf {
    let p = PathBuf::from(&r.path);
    if r.kind == "wine" { p.join("bin/wine") } else { p.join("files/bin/wine") }
}

pub fn wineserver_bin(r: &Runner) -> PathBuf {
    let p = PathBuf::from(&r.path);
    if r.kind == "wine" { p.join("bin/wineserver") } else { p.join("files/bin/wineserver") }
}

static WINE_VERSION: once_cell::sync::Lazy<Option<String>> = once_cell::sync::Lazy::new(|| {
    let w = paths::which("wine")?;
    let out = std::process::Command::new(w).arg("--version").output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
});

/// System Wine from the distro (e.g. Arch's wine or wine-staging).
fn wine_runners(out: &mut Vec<Runner>) {
    if let Some(w) = paths::which("wine") {
        let w = std::fs::canonicalize(&w).unwrap_or(w);
        if let Some(prefix) = w.parent().and_then(|b| b.parent()) {
            let ver = WINE_VERSION.clone().unwrap_or_else(|| "wine".into());
            out.push(Runner { id: "wine:system".into(), name: format!("System Wine ({ver})"), path: prefix.to_string_lossy().into(), source: "system".into(), removable: false, kind: "wine".into() });
        }
    }
}

/// Natural-ish version compare so GE-Proton10-3 < GE-Proton10-20.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let re = regex::Regex::new(r"\d+|\D+").unwrap();
    let ta: Vec<&str> = re.find_iter(a).map(|m| m.as_str()).collect();
    let tb: Vec<&str> = re.find_iter(b).map(|m| m.as_str()).collect();
    for (x, y) in ta.iter().zip(tb.iter()) {
        let o = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(i), Ok(j)) => i.cmp(&j),
            _ => x.cmp(y),
        };
        if o != std::cmp::Ordering::Equal { return o; }
    }
    ta.len().cmp(&tb.len())
}

pub fn list() -> Vec<Runner> {
    let mut out = Vec::new();
    push_dir(&mut out, &paths::runners_dir(), "managed", true);
    if let Some(root) = paths::steam_root() {
        push_dir(&mut out, &root.join("compatibilitytools.d"), "steam", false);
    }
    push_dir(&mut out, &paths::home().join(".steam/root/compatibilitytools.d"), "steam", false);
    push_dir(&mut out, Path::new("/usr/share/steam/compatibilitytools.d"), "system", false);
    for lib in steam::library_dirs() {
        let Ok(rd) = std::fs::read_dir(lib.join("common")) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("Proton") && is_proton_dir(&e.path()) {
                let id = format!("steam:{name}");
                if !out.iter().any(|r| r.id == id) {
                    out.push(Runner { id, name, path: e.path().to_string_lossy().into(), source: "steam".into(), removable: false, kind: "proton".into() });
                }
            }
        }
    }
    wine_runners(&mut out);
    // Proton before Wine, newest first inside each source.
    out.sort_by(|a, b| {
        let rank = |s: &str| match s { "managed" => 0, "steam" => 1, _ => 2 };
        (a.kind != "proton").cmp(&(b.kind != "proton")).then_with(||
        rank(&a.source).cmp(&rank(&b.source)).then_with(|| natural_cmp(&b.name, &a.name)))
    });
    out
}

/// Resolve a runner id to a runner: explicit → settings default → newest managed → anything.
pub fn resolve(id: &str, default: Option<&str>) -> Option<Runner> {
    let all = list();
    let find = |id: &str| all.iter().find(|r| r.id == id || r.name == id).cloned();
    if !id.is_empty() {
        if let Some(r) = find(id) { return Some(r); }
    }
    if let Some(d) = default {
        if let Some(r) = find(d) { return Some(r); }
    }
    all.iter().find(|r| r.name.starts_with("GE-Proton")).cloned()
        .or_else(|| all.iter().find(|r| r.kind == "proton").cloned())
        .or_else(|| all.first().cloned())
}

#[derive(serde::Deserialize)]
struct GhAsset { name: String, browser_download_url: String, size: u64 }
#[derive(serde::Deserialize)]
struct GhRelease { tag_name: String, name: Option<String>, published_at: Option<String>, html_url: String, assets: Vec<GhAsset>, prerelease: bool, draft: bool }

pub fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("Kestrel/", env!("CARGO_PKG_VERSION"), " (game launcher)"))
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()
        .expect("http client")
}

pub async fn releases(db: &crate::db::Db, source_id: &str, force: bool) -> Result<Vec<ReleaseInfo>> {
    let Some(src) = SOURCES.iter().find(|s| s.id == source_id) else { return msg("Unknown runner source") };
    let cache_key = format!("releases:{}", src.id);
    let now = chrono::Utc::now().timestamp();
    let cached: Option<(i64, String)> = db.kv_get(&cache_key).and_then(|s| serde_json::from_str(&s).ok());
    let body = match cached {
        Some((ts, body)) if !force && now - ts < 3600 => body,
        _ => {
            let url = format!("https://api.github.com/repos/{}/releases?per_page=20", src.repo);
            let resp = http().get(url).header("Accept", "application/vnd.github+json").send().await?;
            if !resp.status().is_success() {
                if let Some((_, body)) = cached { body } else {
                    return msg(format!("GitHub returned {} for {} — try again later", resp.status(), src.label));
                }
            } else {
                let body = resp.text().await?;
                let _ = db.kv_set(&cache_key, &serde_json::to_string(&(now, &body))?);
                body
            }
        }
    };
    let list: Vec<GhRelease> = serde_json::from_str(&body)?;
    let installed: Vec<String> = list_names_managed();
    let mut out = Vec::new();
    for r in list.into_iter().filter(|r| !r.draft && !r.prerelease) {
        let Some(asset) = r.assets.iter().find(|a| src.asset_suffixes.iter().any(|s| a.name.ends_with(s))) else { continue };
        let checksum = r.assets.iter().find(|a| a.name.ends_with(".sha512sum") && a.name.starts_with(asset.name.split(".tar").next().unwrap_or("")))
            .map(|a| a.browser_download_url.clone());
        let dir_guess = asset.name.split(".tar").next().unwrap_or(&asset.name).to_string();
        let is_installed = installed.iter().any(|n| *n == r.tag_name || *n == dir_guess);
        out.push(ReleaseInfo {
            source: src.id.into(),
            tag: r.tag_name.clone(),
            name: r.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or(r.tag_name.clone()),
            published_at: r.published_at.unwrap_or_default(),
            asset_url: asset.browser_download_url.clone(),
            asset_name: asset.name.clone(),
            size: asset.size,
            checksum_url: checksum,
            installed: is_installed,
            notes_url: r.html_url,
        });
    }
    Ok(out)
}

fn list_names_managed() -> Vec<String> {
    std::fs::read_dir(paths::runners_dir())
        .map(|rd| rd.flatten().filter(|e| is_proton_dir(&e.path())).map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default()
}

#[derive(Serialize, Clone)]
pub struct Progress { pub tag: String, pub stage: String, pub done: u64, pub total: u64 }

/// Download, verify and extract a release into the managed runners dir. Returns the runner id.
pub async fn install(app: &AppHandle, rel: ReleaseInfo) -> Result<String> {
    let emit = |stage: &str, done: u64, total: u64| {
        let _ = app.emit("runner-progress", Progress { tag: rel.tag.clone(), stage: stage.into(), done, total });
    };
    let client = http();
    let tmp_dir = paths::cache_dir().join("downloads");
    std::fs::create_dir_all(&tmp_dir)?;
    let archive = tmp_dir.join(&rel.asset_name);

    emit("download", 0, rel.size);
    let resp = client.get(&rel.asset_url).send().await?.error_for_status()?;
    let total = resp.content_length().unwrap_or(rel.size);
    let mut file = std::fs::File::create(&archive)?;
    let mut hasher = Sha512::new();
    let mut done = 0u64;
    let mut last = std::time::Instant::now();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk)?;
        hasher.update(&chunk);
        done += chunk.len() as u64;
        if last.elapsed().as_millis() > 120 { emit("download", done, total); last = std::time::Instant::now(); }
    }
    file.flush()?;
    drop(file);

    if let Some(url) = &rel.checksum_url {
        emit("verify", done, total);
        let expected = client.get(url).send().await?.text().await?;
        let expected = expected.split_whitespace().next().unwrap_or("").to_lowercase();
        let actual = hex::encode(hasher.finalize());
        if !expected.is_empty() && expected != actual {
            let _ = std::fs::remove_file(&archive);
            return msg("Checksum mismatch — the download was corrupted. Try again.");
        }
    }

    emit("extract", done, total);
    let dest_root = paths::runners_dir();
    let archive2 = archive.clone();
    let name = tokio::task::spawn_blocking(move || extract_runner(&archive2, &dest_root))
        .await
        .map_err(|e| crate::error::Error::Msg(e.to_string()))??;
    let _ = std::fs::remove_file(&archive);
    emit("done", total, total);
    Ok(format!("managed:{name}"))
}

/// Extract a .tar.{gz,xz,zst} with a single top-level dir into `dest_root`, atomically.
pub fn extract_runner(archive: &Path, dest_root: &Path) -> Result<String> {
    let staging = dest_root.join(format!(".staging-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    let f = std::fs::File::open(archive)?;
    let name = archive.to_string_lossy().to_string();
    let reader: Box<dyn Read> = if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        Box::new(flate2::read::GzDecoder::new(f))
    } else if name.ends_with(".tar.xz") {
        Box::new(xz2::read::XzDecoder::new(f))
    } else if name.ends_with(".tar.zst") {
        Box::new(zstd::stream::read::Decoder::new(f)?)
    } else {
        return msg("Unsupported archive format");
    };
    let mut ar = tar::Archive::new(reader);
    ar.set_preserve_permissions(true);
    ar.unpack(&staging)?;
    let top: Vec<PathBuf> = std::fs::read_dir(&staging)?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    let Some(top) = top.into_iter().find(|p| is_proton_dir(p)) else {
        let _ = std::fs::remove_dir_all(&staging);
        return msg("Archive doesn't contain a Proton build");
    };
    let dir_name = top.file_name().unwrap().to_string_lossy().to_string();
    let final_path = dest_root.join(&dir_name);
    if final_path.exists() { std::fs::remove_dir_all(&final_path)?; }
    std::fs::rename(&top, &final_path)?;
    let _ = std::fs::remove_dir_all(&staging);
    Ok(dir_name)
}

pub fn remove(id: &str) -> Result<()> {
    let Some(r) = list().into_iter().find(|r| r.id == id) else { return msg("Runner not found") };
    if !r.removable { return msg("Only runners installed by Kestrel can be removed here"); }
    let p = PathBuf::from(&r.path);
    if !p.starts_with(paths::runners_dir()) { return msg("Refusing to delete outside the runners folder"); }
    std::fs::remove_dir_all(p)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn extracts_runner_archive() {
        let tmp = std::env::temp_dir().join(format!("kestrel-rt-{}", std::process::id()));
        let src = tmp.join("src/GE-Proton10-99/files/bin");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(tmp.join("src/GE-Proton10-99/proton"), "#!/usr/bin/env python3\n").unwrap();
        std::fs::write(src.join("wine"), "x").unwrap();
        let archive = tmp.join("GE-Proton10-99.tar.gz");
        let f = std::fs::File::create(&archive).unwrap();
        let mut b = tar::Builder::new(flate2::write::GzEncoder::new(f, flate2::Compression::fast()));
        b.append_dir_all("GE-Proton10-99", tmp.join("src/GE-Proton10-99")).unwrap();
        b.into_inner().unwrap().finish().unwrap();
        let dest = tmp.join("runners");
        std::fs::create_dir_all(&dest).unwrap();
        assert_eq!(super::extract_runner(&archive, &dest).unwrap(), "GE-Proton10-99");
        assert!(dest.join("GE-Proton10-99/proton").is_file());
        assert!(dest.join("GE-Proton10-99/files/bin/wine").is_file());
        assert_eq!(std::fs::read_dir(&dest).unwrap().count(), 1, "staging dir cleaned up");
        assert_eq!(super::natural_cmp("GE-Proton10-3", "GE-Proton10-20"), std::cmp::Ordering::Less);
        let _ = std::fs::remove_dir_all(tmp);
    }
}

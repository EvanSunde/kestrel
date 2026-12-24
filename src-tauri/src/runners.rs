//! Proton runner discovery and management (GE-Proton, Proton-CachyOS, UMU-Proton, Steam's Proton).
use std::io::Read;
use std::path::{Path, PathBuf};

mod download;
pub use download::{cancel, install};

use crate::error::{msg, Result};
use crate::models::{ReleaseInfo, Runner};
use crate::{paths, steam};

pub struct Source {
    pub id: &'static str,
    pub label: &'static str,
    pub repo: &'static str,
    pub extension: &'static str,
}

pub const SOURCES: &[Source] = &[
    Source { id: "ge", label: "GE-Proton", repo: "GloriousEggroll/proton-ge-custom", extension: ".tar.gz" },
    Source { id: "cachyos", label: "Proton-CachyOS", repo: "CachyOS/proton-cachyos", extension: ".tar.xz" },
    Source { id: "umu", label: "UMU-Proton", repo: "Open-Wine-Components/umu-proton", extension: ".tar.gz" },
];

fn is_proton_dir(p: &Path) -> bool { p.join("proton").is_file() }

// A renamed or older build can have an unqualified directory name. Inspect the
// native ELF header without executing anything from a downloaded archive.
fn compatible(dir: &Path, arch: &str) -> bool {
    let name = dir.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    if arch != "aarch64" && (name.contains("arm64") || name.contains("aarch64")) { return false; }
    if arch != "x86_64" && (name.contains("x86_64") || name.contains("amd64")) { return false; }
    for bin in ["files/bin/wineserver", "files/bin/wine64", "files/bin/wine"] {
        let path = dir.join(bin);
        if !path.is_file() { continue; }
        let mut header = [0; 20];
        if std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut header)).is_err()
            || !header.starts_with(b"\x7fELF") { continue; }
        match u16::from_le_bytes([header[18], header[19]]) {
            183 if arch != "aarch64" => return false,
            62 if arch != "x86_64" => return false,
            _ => {}
        }
    }
    true
}

fn push_dir(out: &mut Vec<Runner>, dir: &Path, source: &str, removable: bool) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if !is_proton_dir(&p) { continue; }
        let name = e.file_name().to_string_lossy().to_string();
        let id = format!("{source}:{name}");
        if out.iter().any(|r| r.id == id) { continue; }
        out.push(Runner { id, name, path: p.to_string_lossy().into(), source: source.into(), compatible: compatible(&p, std::env::consts::ARCH), removable, kind: "proton".into() });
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
            out.push(Runner { id: "wine:system".into(), name: format!("System Wine ({ver})"), path: prefix.to_string_lossy().into(), source: "system".into(), compatible: true, removable: false, kind: "wine".into() });
        }
    }
}

/// Natural-ish version compare so GE-Proton10-3 < GE-Proton10-20.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    static PARTS: once_cell::sync::Lazy<regex::Regex> =
        once_cell::sync::Lazy::new(|| regex::Regex::new(r"\d+|\D+").unwrap());
    let mut left = PARTS.find_iter(a);
    let mut right = PARTS.find_iter(b);
    loop {
        let (x, y) = match (left.next(), right.next()) {
            (Some(x), Some(y)) => (x.as_str(), y.as_str()),
            (x, y) => return x.is_some().cmp(&y.is_some()),
        };
        let order = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(i), Ok(j)) => i.cmp(&j),
            _ => x.cmp(y),
        };
        if !order.is_eq() { return order; }
    }
}

pub fn list() -> Vec<Runner> {
    inventory().into_iter().filter(|r| r.compatible).collect()
}

/// Keep mismatched runners visible for removal, never for launching.
pub fn inventory() -> Vec<Runner> {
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
                    out.push(Runner { id, name, path: e.path().to_string_lossy().into(), source: "steam".into(), compatible: compatible(&e.path(), std::env::consts::ARCH), removable: false, kind: "proton".into() });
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

fn select_asset<'a>(src: &Source, release: &'a GhRelease, arch: &str) -> Option<&'a GhAsset> {
    let suffixes: &[&str] = match arch {
        "x86_64" => &["-x86_64", "-amd64"],
        "aarch64" => &["-aarch64", "-arm64"],
        _ => return None,
    };
    let stem = |a: &'a GhAsset| a.name.strip_suffix(src.extension);
    for suffix in suffixes {
        if let Some(asset) = release.assets.iter().find(|a| {
            stem(a).is_some_and(|s| s.ends_with(suffix)
                && (src.id == "cachyos" || s.strip_suffix(suffix) == Some(&release.tag_name)))
        }) { return Some(asset); }
    }
    // Before multi-arch releases GE and UMU published <tag>.tar.gz for x86-64.
    let tag = &release.tag_name;
    if arch == "x86_64" && src.id != "cachyos" && !tag.to_ascii_lowercase().contains("arm64")
        && !tag.to_ascii_lowercase().contains("aarch64") {
        return release.assets.iter().find(|a| stem(a) == Some(tag.as_str()));
    }
    None
}

fn checksum_url(release: &GhRelease, asset: &GhAsset, stem: &str) -> Option<String> {
    release.assets.iter().find(|a| a.name.strip_suffix(".sha512sum")
        .is_some_and(|n| n == stem || n == asset.name)).map(|a| a.browser_download_url.clone())
}

pub fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("Kestrel/", env!("CARGO_PKG_VERSION"), " (game launcher)"))
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(45))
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
            let resp = http().get(url).timeout(std::time::Duration::from_secs(30))
                .header("Accept", "application/vnd.github+json").send().await?;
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
        let Some(asset) = select_asset(src, &r, std::env::consts::ARCH) else { continue };
        let dir_guess = asset.name.strip_suffix(src.extension).unwrap();
        let Some(checksum) = checksum_url(&r, asset, dir_guess) else { continue };
        let Some(path) = download::partial_path(&asset.name) else { continue };
        let partial_size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let is_installed = installed.iter().any(|n| *n == r.tag_name || n == dir_guess);
        out.push(ReleaseInfo {
            source: src.id.into(),
            tag: r.tag_name.clone(),
            name: r.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or(r.tag_name.clone()),
            published_at: r.published_at.clone().unwrap_or_default(),
            asset_url: asset.browser_download_url.clone(),
            asset_name: asset.name.clone(),
            size: asset.size,
            checksum_url: checksum,
            partial_size,
            installed: is_installed,
            notes_url: r.html_url,
        });
    }
    Ok(out)
}

fn list_names_managed() -> Vec<String> {
    std::fs::read_dir(paths::runners_dir())
        .map(|rd| rd.flatten().filter(|e| is_proton_dir(&e.path()) && compatible(&e.path(), std::env::consts::ARCH)).map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default()
}

/// Extract a .tar.{gz,xz,zst} with a single top-level dir into `dest_root`, atomically.
pub fn extract_runner(archive: &Path, dest_root: &Path) -> Result<String> {
    std::fs::create_dir_all(dest_root)?;
    let staging = tempfile::Builder::new().prefix(".staging-").tempdir_in(dest_root)?;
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
    ar.unpack(staging.path())?;
    let mut dirs = std::fs::read_dir(staging.path())?.flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && is_proton_dir(&e.path()));
    let Some(top) = dirs.next() else { return msg("Archive doesn't contain a Proton build") };
    if dirs.next().is_some() { return msg("Archive contains multiple Proton builds"); }
    if !compatible(&top.path(), std::env::consts::ARCH) {
        return msg("This Proton build is for another CPU architecture.");
    }
    let dir_name = top.file_name().to_string_lossy().to_string();
    let final_path = dest_root.join(&dir_name);
    if final_path.exists() {
        return msg(format!("{dir_name} already exists. Remove it before reinstalling."));
    }
    std::fs::rename(top.path(), &final_path)?;
    Ok(dir_name)
}

pub fn remove(id: &str) -> Result<()> {
    let Some(r) = inventory().into_iter().find(|r| r.id == id) else { return msg("Runner not found") };
    if !r.removable { return msg("Only runners installed by Kestrel can be removed here"); }
    let p = PathBuf::from(&r.path);
    if !p.starts_with(paths::runners_dir()) { return msg("Refusing to delete outside the runners folder"); }
    std::fs::remove_dir_all(p)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, files: &[&str]) -> GhRelease {
        GhRelease {
            tag_name: tag.into(), name: None, published_at: None, html_url: String::new(),
            draft: false, prerelease: false,
            assets: files.iter().map(|n| GhAsset {
                name: n.to_string(), browser_download_url: n.to_string(), size: 100,
            }).collect(),
        }
    }

    #[test]
    fn selects_native_asset_and_exact_checksum_even_when_arm_is_first() {
        let r = release("GE-Proton11-19", &[
            "GE-Proton11-19-aarch64.tar.gz", "GE-Proton11-19-aarch64.sha512sum",
            "GE-Proton11-19.tar.gz", "GE-Proton11-19-x86_64.tar.gz",
            "GE-Proton11-19-x86_64_v3.sha512sum", "GE-Proton11-19-x86_64.sha512sum",
        ]);
        let a = select_asset(&SOURCES[0], &r, "x86_64").unwrap();
        assert_eq!(a.name, "GE-Proton11-19-x86_64.tar.gz");
        assert_eq!(checksum_url(&r, a, "GE-Proton11-19-x86_64").unwrap(), "GE-Proton11-19-x86_64.sha512sum");
        assert_eq!(select_asset(&SOURCES[0], &r, "aarch64").unwrap().name, r.assets[0].name);
        assert!(select_asset(&SOURCES[0], &r, "unknown").is_none());
    }

    #[test]
    fn legacy_umu_and_cachyos_do_not_cross_architectures() {
        let mut r = release("UMU-Proton-10", &["UMU-Proton-10-aarch64.tar.gz", "UMU-Proton-10.tar.gz"]);
        assert_eq!(select_asset(&SOURCES[2], &r, "x86_64").unwrap().name, "UMU-Proton-10.tar.gz");
        assert!(checksum_url(&r, &r.assets[1], "UMU-Proton-10").is_none());
        r.assets.pop();
        assert!(select_asset(&SOURCES[2], &r, "x86_64").is_none());
        let r = release("cachyos-11", &["proton-cachyos-11-arm64.tar.xz",
            "proton-cachyos-11-x86_64_v3.tar.xz", "proton-cachyos-11-x86_64.tar.xz"]);
        assert_eq!(select_asset(&SOURCES[1], &r, "x86_64").unwrap().name, r.assets[2].name);
        assert_eq!(select_asset(&SOURCES[1], &r, "aarch64").unwrap().name, r.assets[0].name);
    }

    #[test]
    fn detects_incompatible_named_and_renamed_builds() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!compatible(&tmp.path().join("GE-Proton11-19-aarch64"), "x86_64"));
        assert!(!compatible(&tmp.path().join("Proton-ARM64"), "x86_64"));
        let bin = tmp.path().join("files/bin");
        std::fs::create_dir_all(&bin).unwrap();
        let mut header = [0; 20];
        header[..4].copy_from_slice(b"\x7fELF");
        header[18] = 183;
        std::fs::write(bin.join("wineserver"), header).unwrap();
        assert!(!compatible(tmp.path(), "x86_64"));
        assert!(compatible(tmp.path(), "aarch64"));
    }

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
        assert!(super::extract_runner(&archive, &dest).is_err(), "preserve previous install");
        std::fs::write(&archive, "not gzip").unwrap();
        assert!(super::extract_runner(&archive, &dest).is_err());
        assert!(dest.join("GE-Proton10-99/proton").is_file());
        assert_eq!(std::fs::read_dir(&dest).unwrap().count(), 1, "staging dir cleaned up");
        assert_eq!(super::natural_cmp("GE-Proton10-3", "GE-Proton10-20"), std::cmp::Ordering::Less);
        let _ = std::fs::remove_dir_all(tmp);
    }
}

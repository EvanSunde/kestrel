//! Library folder scanning: turn folders on disk into games.
use std::path::{Path, PathBuf};

use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;

use crate::db::Db;
use crate::models::{Game, GameKind};

static BAD_EXE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(unins\d*|uninstall.*|setup.*|install(er)?|.*redist.*|vc_?redist.*|dxsetup|dxwebsetup|dotnet.*|ndp\d+.*|directx.*|.*crash.?(handler|report|pad|reporter|sender).*|unitycrashhandler(32|64)?|ue[45]?prereq.*|prereq.*|easyanticheat.*setup.*|easyanticheat_eos.*|battleye.*|be_service.*|beservice.*|cefsharp.*|unrealcefsubprocess|quicksfv|notification_helper|oalinst|physx.*|touchup|cleanup|.*report.*|.*helper.*|7z.*|python.*|pythonw|zsync.*|vrmonitor|vrserver|dxdiag|winetricks|steam_api.*|steamerrorreporter.*|steamservice|ffmpeg|update(r)?|patch(er)?|config(urator)?|settings|register|activation|gfwlivesetup|xnafx.*|wmp.*|launcherpatcher|crs-.*|createdump)$").unwrap()
});

static BAD_DIR: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(_?commonredist|redist|redistributables?|__installer|_installer|installers?|directx|dotnet|vcredist|support|prerequisites?|_redist|engine|easyanticheat|battleye|windows|system32|syswow64|\.git|__macosx|mono|monobleedingedge|jre|java|python|crashpad|tools|sdk|docs?|manuals?|soundtrack|ost|extras|artbook|bonus)$").unwrap()
});

/// Folders that usually contain several games rather than being one.
static CONTAINER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(games?|windows|win|linux|native|gog( games)?|epic( games)?|heroic|lutris|itch|bottles|installed|library|pc|steam|emulation)$").unwrap()
});

static TITLE_JUNK: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(\[[^\]]*\]|\([^)]*\)|\{[^}]*\}|\b(v|ver\.?|version)\s?\d[\w.\-]*|\bbuild\s?\d+|\b(gog|repack|fitgirl|dodi|elamigos|portable|x64|x86|win64|win32|multi\d+|goty|update\s?\d*|steamrip|rune|codex|plaza|skidrow|empress|tenoke|flt|razor1911)\b)").unwrap()
});

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub title: String,
    pub kind: GameKind,
    pub exe: String,
    pub install_dir: String,
    pub work_dir: String,
    pub args: String,
    pub prefix: String,
    pub gog_id: Option<String>,
    pub score: f64,
}

/// Turn a folder name like "Hollow_Knight-v1.5 [GOG]" into "Hollow Knight".
pub fn clean_title(raw: &str) -> String {
    // Strip junk first so version strings like v1.5.78 go as a whole, then normalise separators.
    let mut s = TITLE_JUNK.replace_all(&raw.replace('_', " "), " ").to_string();
    s = s.replace('.', " ");
    s = TITLE_JUNK.replace_all(&s, " ").to_string();
    s = s.replace(" - ", " — ").replace('-', " ").replace(" — ", " - ");
    // Split CamelCase when there are no spaces at all ("HollowKnight").
    if !s.trim().contains(' ') {
        let mut out = String::new();
        let chars: Vec<char> = s.trim().chars().collect();
        for (i, c) in chars.iter().enumerate() {
            if i > 0 && c.is_uppercase() && chars[i - 1].is_lowercase() { out.push(' '); }
            if i > 0 && c.is_ascii_digit() && chars[i - 1].is_alphabetic() { out.push(' '); }
            out.push(*c);
        }
        s = out;
    }
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_matches(|c: char| c == '-' || c == ' ').to_string();
    if s.is_empty() { raw.to_string() } else { s }
}

pub fn normalize(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn is_elf(p: &Path) -> bool {
    use std::io::Read;
    let mut buf = [0u8; 4];
    std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut buf)).map(|_| &buf == b"\x7fELF").unwrap_or(false)
}

fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata().map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

struct Scored { path: PathBuf, kind: GameKind, score: f64 }

fn score_exe(path: &Path, root: &Path, root_name: &str) -> Option<Scored> {
    let file = path.file_name()?.to_string_lossy().to_string();
    let lower = file.to_lowercase();
    let (stem, kind) = if lower.ends_with(".exe") {
        (file[..file.len() - 4].to_string(), GameKind::Windows)
    } else if lower.ends_with(".x86_64") || lower.ends_with(".appimage") || lower.ends_with(".sh") || lower.ends_with(".x86") {
        if !is_executable(path) && !lower.ends_with(".sh") { return None; }
        (file.rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or(file.clone()), GameKind::Native)
    } else if !lower.contains('.') && is_executable(path) && is_elf(path) {
        (file.clone(), GameKind::Native)
    } else {
        return None;
    };
    if BAD_EXE.is_match(&stem) { return None; }
    let size = path.metadata().map(|m| m.len()).unwrap_or(0);
    if kind == GameKind::Windows && size < 64 * 1024 { return None; }

    let rel = path.strip_prefix(root).ok()?;
    let depth = rel.components().count().saturating_sub(1) as f64;
    let mut score = 0.0;
    let ns = normalize(&stem.replace("-Win64-Shipping", "").replace("Win64-Shipping", ""));
    let nr = normalize(root_name);
    if !ns.is_empty() && !nr.is_empty() {
        score += strsim::jaro_winkler(&ns, &nr) * 50.0;
        if nr.contains(&ns) || ns.contains(&nr) { score += 15.0; }
    }
    score += ((size as f64).max(1.0).log2() - 16.0).clamp(0.0, 12.0) * 1.5;
    score -= depth * 3.0;
    let rel_l = rel.to_string_lossy().to_lowercase();
    if lower.contains("shipping") { score += 12.0; }
    if rel_l.contains("binaries/win64") || rel_l.contains("bin/x64") || rel_l.contains("bin64") { score += 4.0; }
    if lower.contains("launcher") { score -= 8.0; }
    if lower.contains("32") && !lower.contains("64") && kind == GameKind::Windows { score -= 2.0; }
    if lower.contains("dedicated") || lower.contains("server") || lower.contains("editor") || lower.contains("benchmark") { score -= 15.0; }
    if kind == GameKind::Native {
        if lower == "start.sh" && root.join("gameinfo").exists() { score += 30.0; }
        if lower.ends_with(".x86_64") || lower.ends_with(".appimage") { score += 6.0; }
        if lower.ends_with(".sh") && lower != "start.sh" { score -= 6.0; }
    }
    Some(Scored { path: path.to_path_buf(), kind, score })
}

fn walk_exes(root: &Path, max_depth: usize) -> Vec<PathBuf> {
    walkdir::WalkDir::new(root)
        .max_depth(max_depth)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 { return true; }
            let n = e.file_name().to_string_lossy();
            !(e.file_type().is_dir() && (BAD_DIR.is_match(&n) || n.starts_with('.')))
        })
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect()
}

#[derive(serde::Deserialize)]
struct GogInfo {
    #[serde(rename = "gameId")]
    game_id: Option<String>,
    name: Option<String>,
    #[serde(rename = "playTasks", default)]
    play_tasks: Vec<GogTask>,
}
#[derive(serde::Deserialize)]
struct GogTask {
    #[serde(rename = "isPrimary", default)]
    is_primary: bool,
    path: Option<String>,
    arguments: Option<String>,
    #[serde(rename = "workingDir")]
    working_dir: Option<String>,
    category: Option<String>,
}

fn gog_candidate(dir: &Path) -> Option<Candidate> {
    let info = std::fs::read_dir(dir).ok()?.flatten().find(|e| {
        let n = e.file_name().to_string_lossy().to_string();
        n.starts_with("goggame-") && n.ends_with(".info")
    })?;
    let data: GogInfo = serde_json::from_str(&std::fs::read_to_string(info.path()).ok()?).ok()?;
    let task = data.play_tasks.iter().find(|t| t.is_primary && t.category.as_deref() != Some("document"))
        .or_else(|| data.play_tasks.iter().find(|t| t.path.as_deref().map(|p| p.to_lowercase().ends_with(".exe")).unwrap_or(false)))?;
    let rel = task.path.as_ref()?.replace('\\', "/");
    let exe = dir.join(&rel);
    if !exe.exists() { return None; }
    let work = task.working_dir.as_ref().map(|w| dir.join(w.replace('\\', "/"))).unwrap_or_else(|| exe.parent().unwrap().to_path_buf());
    Some(Candidate {
        title: data.name.unwrap_or_else(|| clean_title(&dir.file_name().unwrap_or_default().to_string_lossy())),
        kind: GameKind::Windows,
        exe: exe.to_string_lossy().into(),
        install_dir: dir.to_string_lossy().into(),
        work_dir: work.to_string_lossy().into(),
        args: task.arguments.clone().unwrap_or_default(),
        prefix: String::new(),
        gog_id: data.game_id,
        score: 100.0,
    })
}

/// Look at one folder and decide whether it is a game and how to launch it.
pub fn detect_game(dir: &Path) -> Option<Candidate> {
    let name = dir.file_name()?.to_string_lossy().to_string();
    if let Some(c) = gog_candidate(dir) { return Some(c); }

    // A Wine prefix (Lutris/Bottles style): look for games inside drive_c and keep the prefix.
    if dir.join("drive_c").is_dir() {
        let dc = dir.join("drive_c");
        let mut best: Option<(Scored, PathBuf)> = None;
        for base in ["Program Files", "Program Files (x86)", "GOG Games", "Games", "games"] {
            let Ok(rd) = std::fs::read_dir(dc.join(base)) else { continue };
            for e in rd.flatten() {
                let gdir = e.path();
                if !gdir.is_dir() { continue; }
                let gname = e.file_name().to_string_lossy().to_string();
                if matches!(gname.to_lowercase().as_str(), "common files" | "windows nt" | "internet explorer" | "windows media player" | "microsoft.net" | "windowspowershell") { continue; }
                for p in walk_exes(&gdir, 4) {
                    if let Some(s) = score_exe(&p, &gdir, &gname) {
                        if best.as_ref().map(|(b, _)| s.score > b.score).unwrap_or(true) { best = Some((s, gdir.clone())); }
                    }
                }
            }
        }
        let (s, gdir) = best?;
        let gname = gdir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(name.clone());
        return Some(Candidate {
            title: clean_title(&gname),
            kind: GameKind::Windows,
            exe: s.path.to_string_lossy().into(),
            install_dir: gdir.to_string_lossy().into(),
            work_dir: s.path.parent()?.to_string_lossy().into(),
            args: String::new(),
            prefix: dir.to_string_lossy().into(),
            gog_id: None,
            score: s.score,
        });
    }

    let mut best: Option<Scored> = None;
    for p in walk_exes(dir, 5) {
        if let Some(s) = score_exe(&p, dir, &name) {
            if best.as_ref().map(|b| s.score > b.score).unwrap_or(true) { best = Some(s); }
        }
    }
    let s = best?;
    if s.score < 5.0 { return None; }
    Some(Candidate {
        title: clean_title(&name),
        kind: s.kind,
        exe: s.path.to_string_lossy().into(),
        install_dir: dir.to_string_lossy().into(),
        work_dir: s.path.parent()?.to_string_lossy().into(),
        args: String::new(),
        prefix: String::new(),
        gog_id: None,
        score: s.score,
    })
}

/// Does this folder look like a container of several games?
fn is_container(dir: &Path) -> bool {
    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if CONTAINER.is_match(&name) { return true; }
    if dir.join("drive_c").exists() { return false; }
    // No executables directly inside, but at least two children have their own.
    let direct = std::fs::read_dir(dir).map(|rd| rd.flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        e.path().is_file() && (n.ends_with(".exe") || n.ends_with(".x86_64") || n.starts_with("goggame-"))
    })).unwrap_or(false);
    if direct { return false; }
    let mut with_games = 0;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten().filter(|e| e.path().is_dir()) {
            let has = std::fs::read_dir(e.path()).map(|rd| rd.flatten().any(|f| {
                let n = f.file_name().to_string_lossy().to_lowercase();
                n.ends_with(".exe") || n.starts_with("goggame-") || n == "drive_c" || n == "gameinfo"
            })).unwrap_or(false);
            if has { with_games += 1; }
        }
    }
    with_games >= 2
}

/// Scan library folders; return candidates whose folders aren't in the library yet.
pub fn scan(db: &Db, folders: &[String]) -> Vec<Candidate> {
    let games = db.list_games().unwrap_or_default();
    let known_dir = |p: &Path| {
        let s = p.to_string_lossy();
        games.iter().any(|g| g.install_dir == s || (!g.prefix.is_empty() && g.prefix == s) || g.exe.starts_with(&format!("{s}/")))
    };
    let mut out = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = folders.iter().map(|f| (PathBuf::from(f), 0)).collect();
    while let Some((folder, level)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&folder) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() { continue; }
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with('.') || known_dir(&p) { continue; }
            if level < 2 && is_container(&p) {
                stack.push((p, level + 1));
                continue;
            }
            if let Some(c) = detect_game(&p) {
                if db.is_ignored(&c.exe) || db.find_by_exe(&c.exe).ok().flatten().is_some() { continue; }
                out.push(c);
            }
        }
    }
    out
}

/// Folders inside a prefix where installers put games (used to spot what an installer added).
pub fn prefix_install_dirs(prefix: &Path) -> Vec<PathBuf> {
    let dc = crate::launcher::drive_c(prefix);
    let mut out = Vec::new();
    for base in ["Program Files", "Program Files (x86)", "GOG Games", "Games", "games"] {
        if let Ok(rd) = std::fs::read_dir(dc.join(base)) {
            out.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
        }
    }
    out
}

/// Best game executable among folders an installer just created.
pub fn detect_in_dirs(dirs: &[PathBuf], title: &str) -> Option<Candidate> {
    let mut best: Option<(Scored, PathBuf)> = None;
    for d in dirs {
        let name = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if let Some(c) = gog_candidate(d) { return Some(c); }
        for p in walk_exes(d, 5) {
            let s1 = score_exe(&p, d, &name);
            let s2 = score_exe(&p, d, title);
            let s = match (s1, s2) { (Some(a), Some(b)) => Some(if a.score >= b.score { a } else { b }), (a, b) => a.or(b) };
            if let Some(s) = s { if best.as_ref().map(|(b, _)| s.score > b.score).unwrap_or(true) { best = Some((s, d.clone())); } }
        }
    }
    let (s, dir) = best?;
    Some(Candidate {
        title: title.to_string(), kind: s.kind, exe: s.path.to_string_lossy().into(), install_dir: dir.to_string_lossy().into(),
        work_dir: s.path.parent()?.to_string_lossy().into(), args: String::new(), prefix: String::new(), gog_id: None, score: s.score,
    })
}

pub fn candidate_to_game(c: &Candidate) -> Game {
    let mut g = Game::new(&c.title, c.kind.clone(), &c.exe, &c.install_dir);
    g.gog_id = c.gog_id.clone();
    g.origin = "scan".into();
    g.work_dir = c.work_dir.clone();
    g.args = c.args.clone();
    g.prefix = c.prefix.clone();
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles() {
        assert_eq!(clean_title("Hollow_Knight-v1.5.78 [GOG]"), "Hollow Knight");
        assert_eq!(clean_title("HollowKnight"), "Hollow Knight");
        assert_eq!(clean_title("The.Witcher.3.Wild.Hunt.GOTY"), "The Witcher 3 Wild Hunt");
        assert_eq!(clean_title("Hades II (Early Access)"), "Hades II");
    }
}

#[cfg(test)]
mod scan_tests {
    #[test]
    #[ignore]
    fn scan_fixture() {
        let root = std::env::var("GAMES").unwrap();
        let mut rd: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().collect();
        rd.sort_by_key(|e| e.file_name());
        for e in rd {
            if super::is_container(&e.path()) {
                for c in std::fs::read_dir(e.path()).unwrap().flatten() { println!("  [{}] {:?}", e.file_name().to_string_lossy(), super::detect_game(&c.path()).map(|c| (c.title, c.exe.replace(&root, ""), c.prefix.replace(&root, "")))); }
            } else {
                println!("{:?}", super::detect_game(&e.path()).map(|c| (c.title, c.kind, c.exe.replace(&root, ""), c.prefix.replace(&root, ""))));
            }
        }
    }
}

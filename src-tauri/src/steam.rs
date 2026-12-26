//! Minimal Valve KeyValues (VDF/ACF) reader + Steam library discovery.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::paths;

#[derive(Debug, Clone)]
pub enum Vdf {
    Str(String),
    Map(BTreeMap<String, Vdf>),
}

impl Vdf {
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(m) => m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? { Vdf::Str(s) => Some(s), _ => None }
    }
    pub fn map(&self) -> Option<&BTreeMap<String, Vdf>> {
        match self { Vdf::Map(m) => Some(m), _ => None }
    }
}

pub fn parse(text: &str) -> Vdf {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            '"' => {
                chars.next();
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => { if let Some(n) = chars.next() { s.push(match n { 'n' => '\n', 't' => '\t', o => o }); } }
                        '"' => break,
                        o => s.push(o),
                    }
                }
                tokens.push(Some(s));
            }
            '{' => { chars.next(); tokens.push(Some("{".into())); tokens.push(None); }
            '}' => { chars.next(); tokens.push(None); tokens.push(Some("}".into())); }
            '/' => { while let Some(c) = chars.next() { if c == '\n' { break; } } }
            _ => { chars.next(); }
        }
    }
    // tokens: Some(str) for strings; braces are encoded as Some("{")+None / None+Some("}")
    let mut pos = 0;
    fn block(t: &[Option<String>], pos: &mut usize) -> BTreeMap<String, Vdf> {
        let mut m = BTreeMap::new();
        while *pos < t.len() {
            match &t[*pos] {
                None if t.get(*pos + 1).map(|x| x.as_deref() == Some("}")).unwrap_or(false) => { *pos += 2; return m; }
                Some(k) => {
                    let key = k.clone();
                    *pos += 1;
                    match t.get(*pos) {
                        Some(Some(v)) if v == "{" && t.get(*pos + 1).map(|x| x.is_none()).unwrap_or(false) => {
                            *pos += 2;
                            let child = block(t, pos);
                            m.insert(key, Vdf::Map(child));
                        }
                        Some(Some(v)) => { m.insert(key, Vdf::Str(v.clone())); *pos += 1; }
                        _ => { *pos += 1; }
                    }
                }
                None => { *pos += 1; }
            }
        }
        m
    }
    Vdf::Map(block(&tokens, &mut pos))
}

/// All `steamapps` directories across Steam library folders.
pub fn library_dirs() -> Vec<PathBuf> {
    let Some(root) = paths::steam_root() else { return vec![] };
    let mut out = vec![root.join("steamapps")];
    if let Ok(txt) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
        let v = parse(&txt);
        if let Some(lf) = v.get("libraryfolders").and_then(|x| x.map()) {
            for (_, entry) in lf {
                if let Some(p) = entry.str("path") {
                    let sa = PathBuf::from(p).join("steamapps");
                    if sa.is_dir() && !out.iter().any(|o| same(o, &sa)) { out.push(sa); }
                }
            }
        }
    }
    out
}

fn same(a: &Path, b: &Path) -> bool {
    std::fs::canonicalize(a).ok() == std::fs::canonicalize(b).ok()
}

#[derive(Debug, Clone)]
pub struct SteamApp {
    pub appid: i64,
    pub name: String,
    pub install_dir: PathBuf,
}

/// Installed Steam games, excluding tools (Proton, runtimes, redistributables).
pub fn installed_apps() -> Vec<SteamApp> {
    let mut out = Vec::new();
    for lib in library_dirs() {
        let Ok(rd) = std::fs::read_dir(&lib) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) { continue; }
            let Ok(txt) = std::fs::read_to_string(e.path()) else { continue };
            let v = parse(&txt);
            let Some(state) = v.get("AppState") else { continue };
            let appid: i64 = state.str("appid").and_then(|s| s.parse().ok()).unwrap_or(0);
            let title = state.str("name").unwrap_or("").to_string();
            let dir = state.str("installdir").unwrap_or("").to_string();
            if appid == 0 || title.is_empty() || dir.is_empty() { continue; }
            // Steam keeps manifests during downloads and sometimes after removal.
            let flags = state.str("StateFlags").and_then(|s| s.parse::<u32>().ok());
            if flags.is_some_and(|f| f & 4 == 0) || !lib.join("common").join(&dir).is_dir() { continue; }
            let lower = title.to_lowercase();
            let is_tool = lower.starts_with("proton")
                || lower.starts_with("steam linux runtime")
                || lower.contains("steamworks common")
                || lower.contains("redistributable")
                || appid == 228980;
            if is_tool { continue; }
            out.push(SteamApp { appid, name: title, install_dir: lib.join("common").join(dir) });
        }
    }
    out
}

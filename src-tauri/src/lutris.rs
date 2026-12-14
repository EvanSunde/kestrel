//! Import games, playtime and art from Lutris (native or Flatpak).
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::db::Db;
use crate::error::{msg, Result};
use crate::models::{Game, GameKind};
use crate::{paths, scanner};

struct Root { data: PathBuf, configs: Vec<PathBuf> }

fn roots() -> Vec<Root> {
    let h = paths::home();
    let data = dirs::data_dir().unwrap_or(h.join(".local/share"));
    let config = dirs::config_dir().unwrap_or(h.join(".config"));
    let flat = h.join(".var/app/net.lutris.Lutris");
    vec![
        Root { data: data.join("lutris"), configs: vec![data.join("lutris/games"), config.join("lutris/games")] },
        Root { data: flat.join("data/lutris"), configs: vec![flat.join("data/lutris/games"), flat.join("config/lutris/games")] },
    ]
    .into_iter()
    .filter(|r| r.data.join("pga.db").is_file())
    .collect()
}

#[derive(Debug, Clone)]
struct LGame {
    id: i64,
    name: String,
    slug: String,
    runner: String,
    directory: String,
    lastplayed: Option<i64>,
    installed: bool,
    playtime: i64,
    configpath: String,
    service: String,
    service_id: String,
}

/// Lutris keeps playtime as hours (REAL); very old versions stored text like "2.5 hours".
fn playtime_secs(v: rusqlite::types::Value) -> i64 {
    use rusqlite::types::Value::*;
    let hours = match v {
        Real(f) => f,
        Integer(i) => i as f64,
        Text(t) => t.split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(0.0),
        _ => 0.0,
    };
    (hours * 3600.0).round() as i64
}

fn read_games(db: &Path) -> Result<Vec<LGame>> {
    // Copy first: Lutris may hold the database open, and we never want to touch the original.
    let tmp = paths::cache_dir().join("lutris-pga.db");
    std::fs::create_dir_all(paths::cache_dir())?;
    std::fs::copy(db, &tmp)?;
    for ext in ["-wal", "-shm"] {
        let side = PathBuf::from(format!("{}{ext}", db.display()));
        let dest = PathBuf::from(format!("{}{ext}", tmp.display()));
        if side.exists() { let _ = std::fs::copy(side, dest); } else { let _ = std::fs::remove_file(dest); }
    }
    let conn = rusqlite::Connection::open(&tmp)?;
    let mut st = conn.prepare("SELECT * FROM games")?;
    let cols: Vec<String> = st.column_names().into_iter().map(String::from).collect();
    let idx = |n: &str| cols.iter().position(|c| c == n);
    let rows = st.query_map([], |r| {
        let s = |n: &str| idx(n).and_then(|i| r.get::<_, Option<String>>(i).ok().flatten()).unwrap_or_default();
        let i = |n: &str| idx(n).and_then(|i| r.get::<_, Option<i64>>(i).ok().flatten());
        Ok(LGame {
            id: i("id").unwrap_or(0),
            name: s("name"),
            slug: s("slug"),
            runner: s("runner"),
            directory: s("directory"),
            lastplayed: i("lastplayed").filter(|t| *t > 0),
            installed: i("installed").unwrap_or(0) != 0,
            playtime: idx("playtime").and_then(|i| r.get::<_, rusqlite::types::Value>(i).ok()).map(playtime_secs).unwrap_or(0),
            configpath: s("configpath"),
            service: s("service"),
            service_id: s("service_id"),
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).filter(|g| g.id > 0 && !g.name.is_empty()).collect())
}

fn read_config(root: &Root, configpath: &str) -> Option<serde_yaml::Value> {
    if configpath.is_empty() { return None; }
    root.configs.iter().map(|d| d.join(format!("{configpath}.yml"))).find(|p| p.is_file())
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_yaml::from_str(&t).ok())
}

fn yaml_str(v: &serde_yaml::Value, a: &str, b: &str) -> String {
    v.get(a).and_then(|x| x.get(b)).map(|x| match x {
        serde_yaml::Value::String(s) => s.clone(),
        serde_yaml::Value::Number(n) => n.to_string(),
        _ => String::new(),
    }).unwrap_or_default()
}

fn resolve(path: &str, base: &str) -> String {
    if path.is_empty() { return String::new(); }
    let p = PathBuf::from(shellexpand_home(path));
    if p.is_absolute() || base.is_empty() { p.to_string_lossy().into() } else { Path::new(base).join(p).to_string_lossy().into() }
}

fn shellexpand_home(p: &str) -> String {
    if let Some(rest) = p.strip_prefix("~/") { paths::home().join(rest).to_string_lossy().into() } else { p.to_string() }
}

#[derive(Serialize)]
pub struct Status { pub found: bool, pub path: String, pub games: usize, pub installed: usize, pub hours: i64, pub imported: usize }

pub fn status(db: &Db) -> Status {
    let Some(root) = roots().into_iter().next() else { return Status { found: false, path: String::new(), games: 0, installed: 0, hours: 0, imported: 0 } };
    let games = read_games(&root.data.join("pga.db")).unwrap_or_default();
    let imported = games.iter().filter(|g| db.import_link("lutris", &g.id.to_string()).is_some()).count();
    Status {
        found: true,
        path: root.data.to_string_lossy().into(),
        installed: games.iter().filter(|g| g.installed).count(),
        hours: games.iter().map(|g| g.playtime).sum::<i64>() / 3600,
        games: games.len(),
        imported,
    }
}

#[derive(Serialize, Default)]
pub struct ImportResult { pub added: usize, pub linked: usize, pub updated: usize, pub playtime_added: i64, pub new_ids: Vec<i64> }

/// Import (or re-sync) everything from Lutris. Safe to run repeatedly: playtime is only added once.
pub fn import(db: &Db, keep_prefixes: bool) -> Result<ImportResult> {
    let Some(root) = roots().into_iter().next() else { return msg("Lutris wasn't found (looked for pga.db in ~/.local/share/lutris and the Flatpak folder)") };
    let lgames = read_games(&root.data.join("pga.db"))?;
    let mut existing = db.list_games()?;
    let mut res = ImportResult::default();

    for lg in lgames {
        let key = lg.id.to_string();
        let cfg = read_config(&root, &lg.configpath);
        let empty = serde_yaml::Value::Null;
        let cfg = cfg.as_ref().unwrap_or(&empty);
        let exe = resolve(&yaml_str(cfg, "game", "exe"), &lg.directory);
        let appid: Option<i64> = if lg.service == "steam" { lg.service_id.parse().ok() } else { None }
            .or_else(|| if lg.runner == "steam" { yaml_str(cfg, "game", "appid").parse().ok() } else { None });

        // Already linked from an earlier import?
        if let Some((gid, _)) = db.import_link("lutris", &key) {
            if let Ok(mut g) = db.get_game(gid) {
                let now_installed = lg.installed && (g.kind == GameKind::Steam || g.exe == "lutris" || Path::new(&g.exe).exists());
                if g.uninstalled == now_installed {
                    g.uninstalled = !now_installed;
                    if now_installed && g.exe.is_empty() && !exe.is_empty() { g.exe = exe.clone(); }
                    db.update_game(&g)?;
                    res.updated += 1;
                }
                res.playtime_added += db.apply_import("lutris", &key, gid, lg.playtime, lg.lastplayed)?;
                continue;
            }
        }

        // Same game already in Kestrel (found by a folder scan or Steam)? Link instead of duplicating.
        let norm = scanner::normalize(&lg.name);
        if let Some(g) = existing.iter().find(|g| {
            (!exe.is_empty() && g.exe == exe)
                || (appid.is_some() && g.steam_appid == appid)
                || (!lg.directory.is_empty() && g.install_dir == lg.directory)
                || scanner::normalize(&g.title) == norm
        }) {
            res.playtime_added += db.apply_import("lutris", &key, g.id, lg.playtime, lg.lastplayed)?;
            res.linked += 1;
            continue;
        }

        let (kind, exe, args) = match lg.runner.as_str() {
            "wine" => (GameKind::Windows, exe, yaml_str(cfg, "game", "args")),
            "linux" => (GameKind::Native, exe, yaml_str(cfg, "game", "args")),
            "steam" => (GameKind::Steam, format!("steam:{}", appid.unwrap_or(0)), String::new()),
            "" => match lg.service.as_str() {
                "steam" if appid.is_some() => (GameKind::Steam, format!("steam:{}", appid.unwrap()), String::new()),
                _ => (GameKind::Windows, String::new(), String::new()),
            },
            // Emulators and other runners: let Lutris launch them.
            _ => (GameKind::Native, "lutris".to_string(), format!("lutris:rungameid/{}", lg.id)),
        };
        let mut g = Game::new(&lg.name, kind.clone(), &exe, &lg.directory);
        g.args = args;
        g.work_dir = resolve(&yaml_str(cfg, "game", "working_dir"), &lg.directory);
        if g.work_dir.is_empty() && !g.exe.is_empty() && g.exe != "lutris" && !g.exe.starts_with("steam:") {
            g.work_dir = Path::new(&g.exe).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        }
        if kind == GameKind::Windows && keep_prefixes { g.prefix = resolve(&yaml_str(cfg, "game", "prefix"), ""); }
        if let Some(env) = cfg.get("system").and_then(|s| s.get("env")).and_then(|e| e.as_mapping()) {
            g.env = env.iter().filter_map(|(k, v)| Some((k.as_str()?.to_string(), match v { serde_yaml::Value::String(s) => s.clone(), other => serde_yaml::to_string(other).ok()?.trim().to_string() }))).collect();
        }
        g.steam_appid = appid;
        if lg.service == "gog" && !lg.service_id.is_empty() { g.gog_id = Some(lg.service_id.clone()); }
        if !matches!(lg.runner.as_str(), "wine" | "linux" | "steam" | "") { g.tags.push(format!("Lutris: {}", lg.runner)); }
        g.origin = "lutris".into();
        g.origin_ref = lg.id.to_string();
        let files_there = match kind { GameKind::Steam => true, _ => g.exe == "lutris" || (!g.exe.is_empty() && Path::new(&g.exe).exists()) };
        g.uninstalled = !lg.installed || !files_there;
        if g.exe.is_empty() { g.exe = format!("lutris-missing:{}", lg.id); }
        let id = db.insert_game(&g)?;
        g.id = id;
        if g.exe.starts_with("lutris-missing:") { g.exe.clear(); db.update_game(&g)?; }
        copy_art(&root, &lg.slug, &mut g);
        db.update_game(&g)?;
        res.playtime_added += db.apply_import("lutris", &key, id, lg.playtime, lg.lastplayed)?;
        res.added += 1;
        res.new_ids.push(id);
        existing.push(g);
    }
    let _ = db.kv_set("lutris_imported", &chrono::Utc::now().timestamp().to_string());
    Ok(res)
}

fn copy_art(root: &Root, slug: &str, g: &mut Game) {
    if slug.is_empty() { return; }
    let cache = dirs::cache_dir().unwrap_or(paths::home().join(".cache")).join("lutris");
    let dir = paths::images_dir().join(g.id.to_string());
    let _ = std::fs::create_dir_all(&dir);
    let find = |sub: &str| -> Option<PathBuf> {
        [root.data.join(sub), cache.join(sub)].iter().flat_map(|d| ["jpg", "png"].map(|e| d.join(format!("{slug}.{e}")))).find(|p| p.is_file())
    };
    if let Some(src) = find("coverart") {
        let dest = dir.join(format!("cover.{}", src.extension().unwrap_or_default().to_string_lossy()));
        if std::fs::copy(&src, &dest).is_ok() { g.cover = dest.to_string_lossy().into(); }
    }
    if let Some(src) = find("banners") {
        let dest = dir.join(format!("hero.{}", src.extension().unwrap_or_default().to_string_lossy()));
        if std::fs::copy(&src, &dest).is_ok() { g.hero = dest.to_string_lossy().into(); }
    }
}

/// Steam's own playtime per app (minutes) from the most recently used account.
pub fn steam_playtimes() -> HashMap<i64, (i64, Option<i64>)> {
    let mut out = HashMap::new();
    let Some(root) = paths::steam_root() else { return out };
    let newest = std::fs::read_dir(root.join("userdata")).ok().and_then(|rd| {
        rd.flatten()
            .map(|e| e.path().join("config/localconfig.vdf"))
            .filter(|p| p.is_file())
            .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
    });
    let Some(file) = newest else { return out };
    let Ok(text) = std::fs::read_to_string(file) else { return out };
    let v = crate::steam::parse(&text);
    let apps = v.get("UserLocalConfigStore").and_then(|x| x.get("Software")).and_then(|x| x.get("Valve")).and_then(|x| x.get("Steam")).and_then(|x| x.get("apps"));
    if let Some(m) = apps.and_then(|a| a.map()) {
        for (k, app) in m {
            let Ok(appid) = k.parse::<i64>() else { continue };
            let mins: i64 = app.str("Playtime").and_then(|s| s.parse().ok()).unwrap_or(0);
            let last: Option<i64> = app.str("LastPlayed").and_then(|s| s.parse().ok()).filter(|t: &i64| *t > 0);
            if mins > 0 { out.insert(appid, (mins, last)); }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_from_lutris_fixture() {
        let _env = crate::paths::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = std::env::temp_dir().join(format!("kestrel-lutris-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::env::set_var("HOME", &tmp);
        std::env::set_var("XDG_DATA_HOME", tmp.join(".local/share"));
        std::env::set_var("XDG_CONFIG_HOME", tmp.join(".config"));
        std::env::set_var("XDG_CACHE_HOME", tmp.join(".cache"));
        let ldata = tmp.join(".local/share/lutris");
        std::fs::create_dir_all(ldata.join("games")).unwrap();
        std::fs::create_dir_all(ldata.join("coverart")).unwrap();
        std::fs::write(ldata.join("coverart/celeste.jpg"), vec![0u8; 2000]).unwrap();
        let gdir = tmp.join("Games/celeste/drive_c/Celeste");
        std::fs::create_dir_all(&gdir).unwrap();
        std::fs::write(gdir.join("Celeste.exe"), "x").unwrap();
        let c = rusqlite::Connection::open(ldata.join("pga.db")).unwrap();
        c.execute_batch("CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, runner TEXT, executable TEXT, directory TEXT, lastplayed INTEGER, installed INTEGER, playtime REAL, configpath TEXT, service TEXT, service_id TEXT);").unwrap();
        c.execute("INSERT INTO games VALUES (1,'Celeste','celeste','wine','',?1,1700000000,1,12.5,'celeste-1','','')", [tmp.join("Games/celeste").to_string_lossy()]).unwrap();
        c.execute_batch("INSERT INTO games VALUES (2,'Some Gog Game','some-gog-game','','','',NULL,0,0,'','gog','1207658924');
                         INSERT INTO games VALUES (3,'Mario Kart','mario-kart','dolphin','','',1700000500,1,3.0,'mk-3','','');").unwrap();
        drop(c);
        std::fs::write(ldata.join("games/celeste-1.yml"), format!("game:\n  exe: drive_c/Celeste/Celeste.exe\n  prefix: {}\nsystem:\n  env:\n    DXVK_ASYNC: '1'\nwine:\n  version: lutris-GE\n", tmp.join("Games/celeste").display())).unwrap();

        crate::paths::ensure_all();
        let db = Db::open().unwrap();
        let st = status(&db);
        assert!(st.found && st.games == 3 && st.installed == 2 && st.hours == 15);
        let r = import(&db, true).unwrap();
        assert_eq!((r.added, r.linked), (3, 0));
        assert_eq!(r.playtime_added, (15.5 * 3600.0) as i64);
        let games = db.list_games().unwrap();
        let cel = games.iter().find(|g| g.title == "Celeste").unwrap();
        assert_eq!(cel.kind, GameKind::Windows);
        assert!(cel.exe.ends_with("drive_c/Celeste/Celeste.exe") && !cel.uninstalled);
        assert!(cel.prefix.ends_with("Games/celeste"));
        assert_eq!(cel.env, vec![("DXVK_ASYNC".to_string(), "1".to_string())]);
        assert_eq!(cel.playtime, 45000);
        assert!(cel.cover.ends_with("cover.jpg"));
        let gog = games.iter().find(|g| g.title == "Some Gog Game").unwrap();
        assert!(gog.uninstalled && gog.gog_id.as_deref() == Some("1207658924"));
        let mk = games.iter().find(|g| g.title == "Mario Kart").unwrap();
        assert_eq!((mk.exe.as_str(), mk.args.as_str()), ("lutris", "lutris:rungameid/3"));
        // Re-import adds nothing new.
        let r2 = import(&db, true).unwrap();
        assert_eq!((r2.added, r2.playtime_added), (0, 0));
        let _ = std::fs::remove_dir_all(tmp);
    }
}

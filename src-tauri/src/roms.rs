//! Import one emulator's library. Game lists supply metadata only, never commands.
use crate::{
    db::Db,
    error::{msg, Result},
    models::{Game, GameKind},
    paths,
    state::AppState,
};
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Default, Deserialize)]
#[serde(default)]
struct GameList {
    #[serde(rename = "game")]
    games: Vec<Entry>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Entry {
    path: String,
    name: String,
    desc: String,
    developer: String,
    publisher: String,
    releasedate: String,
    genre: String,
    image: String,
    thumbnail: String,
}

fn local(root: &Path, path: &str) -> Option<PathBuf> {
    let p = root.join(path.trim()).canonicalize().ok()?;
    (p.starts_with(root) && p.is_file()).then_some(p)
}

fn ext(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

fn supported(path: &Path) -> bool {
    matches!(
        ext(path).as_str(),
        "nes"
            | "fds"
            | "sfc"
            | "smc"
            | "gb"
            | "gbc"
            | "gba"
            | "nds"
            | "3ds"
            | "cia"
            | "n64"
            | "z64"
            | "v64"
            | "gcm"
            | "rvz"
            | "wbfs"
            | "nsp"
            | "xci"
            | "md"
            | "gen"
            | "sms"
            | "gg"
            | "pce"
            | "a26"
            | "a78"
            | "lnx"
            | "ngp"
            | "ngc"
            | "ws"
            | "wsc"
            | "iso"
            | "chd"
            | "cue"
            | "cso"
            | "pbp"
            | "rom"
            | "zip"
            | "7z"
    )
}

fn import(db: Db, folder: String, emulator: String, args: String) -> Result<usize> {
    let root = fs::canonicalize(folder)?;
    if !root.is_dir()
        || !Path::new(&emulator).is_absolute()
        || !Path::new(&emulator).is_file()
        || !crate::launcher::is_exec(Path::new(&emulator))
    {
        return msg("Choose a ROM folder and a runnable emulator executable.");
    }
    let mut metadata = HashMap::new();
    if let Some(path) = local(&root, "gamelist.xml") {
        if path.metadata()?.len() > 32 * 1024 * 1024 {
            return msg("Game list exceeds 32 MB");
        }
        let list: GameList =
            quick_xml::de::from_reader(std::io::BufReader::new(fs::File::open(path)?))
                .map_err(|e| crate::error::Error::Msg(format!("Invalid gamelist.xml: {e}")))?;
        for entry in list.games {
            if let Some(p) = local(&root, &entry.path) {
                metadata.insert(p, entry);
            }
        }
    }
    let mut added = 0;
    for file in walkdir::WalkDir::new(&root).min_depth(1).max_depth(6) {
        let file = file.map_err(anyhow::Error::from)?;
        let path = file.path();
        if !file.file_type().is_file() || !supported(path) {
            continue;
        }
        let Some(exe) = path.to_str() else { continue };
        if db.is_ignored(exe) || db.find_by_exe(exe)?.is_some() {
            continue;
        }
        let entry = metadata.remove(path).unwrap_or_default();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let name = if entry.name.trim().is_empty() {
            stem.split(['(', '['])
                .next()
                .unwrap_or(&stem)
                .trim()
                .replace('_', " ")
        } else {
            entry.name
        };
        let mut g = Game::new(
            &name,
            GameKind::Native,
            exe,
            &path.parent().unwrap().to_string_lossy(),
        );
        g.origin = "rom".into();
        g.origin_ref = emulator.clone();
        g.args = args.clone();
        if !entry.path.is_empty() {
            g.metadata_source = "gamelist".into();
            g.description = entry.desc;
            g.developer = entry.developer;
            g.publisher = entry.publisher;
            g.genres = entry
                .genre
                .split('/')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            g.release_date = chrono::NaiveDate::parse_from_str(
                entry.releasedate.split('T').next().unwrap_or(""),
                "%Y%m%d",
            )
            .map(|d| d.to_string())
            .unwrap_or(entry.releasedate);
        }
        g.id = db.insert_game(&g)?;
        added += 1;
        for art in [entry.image, entry.thumbnail] {
            let Some(src) = local(&root, &art) else {
                continue;
            };
            let suffix = ext(&src);
            if !matches!(suffix.as_str(), "png" | "jpg" | "jpeg" | "webp")
                || src.metadata()?.len() > 12 * 1024 * 1024
            {
                continue;
            }
            let dir = paths::images_dir().join(g.id.to_string());
            let dest = dir.join(format!("cover.{suffix}"));
            if fs::create_dir_all(&dir)
                .and_then(|_| fs::copy(&src, &dest))
                .is_ok()
            {
                g.cover = dest.to_string_lossy().into();
                db.update_game(&g)?;
                break;
            }
        }
    }
    Ok(added)
}

#[tauri::command]
pub async fn import_roms(
    state: tauri::State<'_, AppState>,
    folder: String,
    emulator: String,
    args: String,
) -> Result<usize> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || import(db, folder, emulator, args))
        .await
        .map_err(anyhow::Error::from)?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_on_disk_list_once_and_skips_missing_games() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("Demo.gba"), []).unwrap();
        fs::write(folder.path().join("Other (USA).gba"), []).unwrap();
        fs::write(folder.path().join("gamelist.xml"), r#"<gameList>
          <game><path>./Demo.gba</path><name>Example</name><releasedate>20010602T000000</releasedate>
          <genre>Puzzle / Platform</genre><developer>Example Studio</developer><desc>A test</desc></game>
          <game><path>./Missing.gba</path></game>
        </gameList>"#).unwrap();
        let db = Db::in_memory();
        let run = || {
            import(
                db.clone(),
                folder.path().to_string_lossy().into(),
                "/bin/true".into(),
                String::new(),
            )
            .unwrap()
        };
        assert_eq!(run(), 2);
        assert_eq!(run(), 0);
        let games = db.list_games().unwrap();
        assert_eq!(games[0].title, "Example");
        assert_eq!(games[0].genres, ["Puzzle", "Platform"]);
        assert_eq!(games[0].release_date, "2001-06-02");
        assert_eq!(games[0].origin_ref, "/bin/true");
        assert_eq!(games[1].title, "Other");
    }

    #[test]
    fn game_list_and_emulator_arguments() {
        let list: GameList = quick_xml::de::from_str("<gameList><game><path>./Test A.gba</path><name>A &amp; B</name><desc>Story</desc></game></gameList>").unwrap();
        assert_eq!(list.games[0].name, "A & B");
        assert!(supported(Path::new(&list.games[0].path)));
        assert!(!supported(Path::new("test.sh")));
        assert!(local(Path::new("/tmp"), "../etc/passwd").is_none());
        let mut g = Game::new("A", GameKind::Native, "/roms/Test A.gba", "/roms");
        g.origin = "rom".into();
        g.origin_ref = "/bin/true".into();
        g.args = "--fullscreen".into();
        let plan = crate::launcher::plan(&g, &Default::default(), None).unwrap();
        assert_eq!(plan.program, "/bin/true");
        assert_eq!(plan.args, ["--fullscreen", "/roms/Test A.gba"]);
    }
}

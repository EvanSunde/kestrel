//! On-demand ROM catalogues. Search locally, request only the selected system's art index.
use crate::{
    error::{msg, Error, Result},
    metadata::{fetch_first, urlencode, SearchHit},
    models::Game,
    paths,
    runners::http,
    scanner::normalize,
};
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const URL: &str = "https://github.com/OpenVGDB/OpenVGDB/releases/download/v29.0/openvgdb.zip";
const HASH: &str = "2441ff51ce4b8d942d342c057eaccc83bd3f4eba3118bc73bbc2ae269cb0f329";
const DB_SIZE: u64 = 42_288_128;
static FETCH: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn unpack(bytes: &[u8], dest: &Path) -> Result<()> {
    // This pinned release starts with a raw DEFLATE member. Never trust an
    // archive-supplied filename or inflate an unverified response.
    if hex::encode(Sha256::digest(bytes)) != HASH {
        return msg("OpenVGDB checksum mismatch. Try again later.");
    }
    let offset = 30
        + u16::from_le_bytes([bytes[26], bytes[27]]) as usize
        + u16::from_le_bytes([bytes[28], bytes[29]]) as usize;
    let mut output = tempfile::NamedTempFile::new_in(dest.parent().unwrap())?;
    let mut decoder = flate2::read::DeflateDecoder::new(&bytes[offset..]).take(DB_SIZE + 1);
    if std::io::copy(&mut decoder, &mut output)? != DB_SIZE {
        return msg("Incomplete OpenVGDB database");
    }
    output.persist(dest).map_err(|e| e.error)?;
    Ok(())
}

async fn database() -> Result<PathBuf> {
    let path = paths::cache_dir().join("openvgdb-29.sqlite");
    let _guard = FETCH.lock().await;
    if fs::metadata(&path).is_ok_and(|m| m.len() == DB_SIZE) {
        return Ok(path);
    }
    let mut response = http().get(URL).send().await?.error_for_status()?;
    let mut archive = Vec::with_capacity(9_118_645);
    while let Some(chunk) = response.chunk().await? {
        if archive.len() + chunk.len() > 9_118_645 {
            return msg("Unexpected OpenVGDB archive size");
        }
        archive.extend_from_slice(&chunk);
    }
    let dest = path.clone();
    tauri::async_runtime::spawn_blocking(move || unpack(&archive, &dest))
        .await
        .map_err(anyhow::Error::from)??;
    Ok(path)
}

fn connect(path: &Path) -> Result<Connection> {
    Ok(Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?)
}

fn releases(db: &Connection, term: &str, system: &str) -> Result<Vec<SearchHit>> {
    let mut q = db.prepare(
        "SELECT releaseID, releaseTitleName, TEMPsystemShortName, TEMPregionLocalizedName,
        releaseDate, releaseCoverFront FROM RELEASES
        WHERE instr(lower(releaseTitleName),lower(?1)) AND (?2='' OR TEMPsystemShortName=?2)
        GROUP BY releaseTitleName,TEMPsystemShortName,TEMPregionLocalizedName
        ORDER BY releaseTitleName=?1 COLLATE NOCASE DESC, length(releaseTitleName),releaseTitleName,
        TEMPregionLocalizedName='USA' DESC LIMIT 40",
    )?;
    let rows = q.query_map([term, system], |row| {
        let field = |i| {
            row.get::<_, Option<String>>(i)
                .map(Option::unwrap_or_default)
        };
        let image = field(5)?;
        Ok(SearchHit {
            source: "openvgdb".into(),
            id: row.get::<_, i64>(0)?.to_string(),
            name: field(1)?,
            image: if image.starts_with("https://") {
                image
            } else {
                String::new()
            },
            year: [field(2)?, field(3)?, field(4)?]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
            score: 1.0,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

#[derive(Deserialize)]
struct Tree {
    tree: Vec<Artwork>,
}
#[derive(Deserialize)]
struct Artwork {
    path: String,
}

fn art_url(repo: &str, file: &str) -> Result<String> {
    if repo.is_empty()
        || !repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        || !file.ends_with(".png")
        || file.contains(['/', '\\'])
    {
        return msg("Invalid Libretro box art");
    }
    Ok(format!(
        "https://raw.githubusercontent.com/libretro-thumbnails/{repo}/master/Named_Boxarts/{}",
        urlencode(file)
    ))
}

async fn box_art(term: &str, repo: &str) -> Result<Vec<SearchHit>> {
    art_url(repo, "test.png")?;
    let cache = paths::cache_dir().join(format!("covers-{repo}.json"));
    let prior = fs::metadata(&cache)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|d| d.elapsed().ok())
        .filter(|age| age.as_secs() < 7 * 86400)
        .and_then(|_| fs::read(&cache).ok())
        .and_then(|buf| serde_json::from_slice::<Vec<String>>(&buf).ok());
    let files = if let Some(files) = prior {
        files
    } else {
        let url=format!("https://api.github.com/repos/libretro-thumbnails/{repo}/git/trees/master:Named_Boxarts");
        let tree: Tree = http()
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let files: Vec<_> = tree
            .tree
            .into_iter()
            .map(|e| e.path)
            .filter(|f| f.ends_with(".png"))
            .collect();
        fs::write(cache, serde_json::to_vec(&files)?)?;
        files
    };
    let needle = normalize(term);
    let mut hits = Vec::new();
    for file in files {
        if !normalize(&file).contains(&needle) {
            continue;
        }
        let title = file.trim_end_matches(".png");
        hits.push(SearchHit {
            source: "libretro".into(),
            id: format!("{repo}/{file}"),
            name: title.into(),
            image: art_url(repo, &file)?,
            year: "Libretro · Box art only".into(),
            score: 0.0,
        });
        if hits.len() == 40 {
            break;
        }
    }
    Ok(hits)
}

#[tauri::command]
pub async fn search_roms(term: String, system: String, source: String) -> Result<Vec<SearchHit>> {
    if term.trim().is_empty() {
        return Ok(vec![]);
    }
    if source == "libretro" {
        return box_art(&term, &system).await;
    }
    let path = database().await?;
    tauri::async_runtime::spawn_blocking(move || releases(&connect(&path)?, term.trim(), &system))
        .await
        .map_err(anyhow::Error::from)?
}

pub async fn apply(game: &mut Game, source: &str, id: &str) -> Result<()> {
    let art_only = source == "libretro";
    let image = if art_only {
        let Some((repo, file)) = id.split_once('/') else {
            return msg("Invalid box art");
        };
        art_url(repo, file)?
    } else {
        let db = connect(&database().await?)?;
        db.query_row("SELECT releaseDescription,releaseDeveloper,releasePublisher,releaseGenre,releaseDate,releaseCoverFront
            FROM RELEASES WHERE releaseID=?1",[id],|row|{
            let field=|i|row.get::<_,Option<String>>(i).map(Option::unwrap_or_default);
            game.description=field(0)?;
            game.developer=field(1)?;
            game.publisher=field(2)?;
            game.genres=field(3)?.split(',').map(str::trim).filter(|s|!s.is_empty()).map(String::from).collect();
            game.release_date=field(4)?;
            game.metadata_source=format!("openvgdb:{id}");
            game.metacritic=None;
            field(5)
        })?
    };
    let dir = paths::images_dir().join(game.id.to_string());
    fs::create_dir_all(&dir)?;
    let cover = if image.starts_with("https://") {
        fetch_first(&[image], &dir.join("cover")).await
    } else {
        None
    };
    if let Some(path) = cover {
        game.cover = path.to_string_lossy().into();
    } else if art_only {
        return Err(Error::Msg(
            "Couldn't download this cover. Try another edition.".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_filter_and_region() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE RELEASES(releaseID INTEGER,releaseTitleName TEXT,TEMPsystemShortName TEXT,TEMPregionLocalizedName TEXT,releaseDate TEXT,releaseCoverFront TEXT);
            INSERT INTO RELEASES VALUES(1,'Test','GBA','Europe','2002',NULL),(2,'Test','NES','USA',NULL,NULL);").unwrap();
        assert_eq!(releases(&db, "test", "").unwrap().len(), 2);
        let result = releases(&db, "TEST", "GBA").unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].year, "GBA · Europe · 2002");
        assert!(art_url("../foo", "Bad.png").is_err());
        assert!(art_url("Nintendo_-_Game_Boy", "A #1.png")
            .unwrap()
            .ends_with("A%20%231.png"));
        assert!(unpack(b"incomplete", Path::new("unused")).is_err());
    }

    #[test]
    #[ignore = "requires a local copy of the pinned OpenVGDB archive"]
    fn real_catalogue() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test.sqlite");
        unpack(
            &fs::read(std::env::var("OPENVGDB_ARCHIVE").unwrap()).unwrap(),
            &file,
        )
        .unwrap();
        let db = connect(&file).unwrap();
        let hits = releases(&db, "Metroid Fusion", "GBA").unwrap();
        assert!(hits.len() >= 2);
        assert_eq!(hits[0].name, "Metroid Fusion");
    }
}

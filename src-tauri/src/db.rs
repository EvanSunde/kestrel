use std::sync::Arc;

use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::error::Result;
use crate::models::{Game, GameKind, LaunchOverrides, Session};

#[derive(Clone)]
pub struct Db(Arc<Mutex<Connection>>);

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS games (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'windows',
    exe TEXT NOT NULL DEFAULT '',
    work_dir TEXT NOT NULL DEFAULT '',
    args TEXT NOT NULL DEFAULT '',
    install_dir TEXT NOT NULL DEFAULT '',
    runner TEXT NOT NULL DEFAULT '',
    prefix TEXT NOT NULL DEFAULT '',
    env TEXT NOT NULL DEFAULT '[]',
    launch TEXT NOT NULL DEFAULT '{}',
    pre_launch TEXT NOT NULL DEFAULT '',
    post_exit TEXT NOT NULL DEFAULT '',
    steam_appid INTEGER,
    description TEXT NOT NULL DEFAULT '',
    developer TEXT NOT NULL DEFAULT '',
    publisher TEXT NOT NULL DEFAULT '',
    release_date TEXT NOT NULL DEFAULT '',
    genres TEXT NOT NULL DEFAULT '[]',
    tags TEXT NOT NULL DEFAULT '[]',
    cover TEXT NOT NULL DEFAULT '',
    hero TEXT NOT NULL DEFAULT '',
    logo TEXT NOT NULL DEFAULT '',
    icon TEXT NOT NULL DEFAULT '',
    protondb_tier TEXT NOT NULL DEFAULT '',
    metacritic INTEGER,
    favorite INTEGER NOT NULL DEFAULT 0,
    hidden INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'none',
    rating INTEGER,
    playtime INTEGER NOT NULL DEFAULT 0,
    last_played INTEGER,
    play_count INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    save_paths TEXT NOT NULL DEFAULT '[]',
    metadata_source TEXT NOT NULL DEFAULT 'none'
);
CREATE UNIQUE INDEX IF NOT EXISTS games_exe ON games(exe) WHERE exe <> '';
CREATE TABLE IF NOT EXISTS sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    started_at INTEGER NOT NULL,
    ended_at INTEGER NOT NULL,
    duration INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS sessions_game ON sessions(game_id);
CREATE INDEX IF NOT EXISTS sessions_start ON sessions(started_at);
CREATE TABLE IF NOT EXISTS ignored_paths (path TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS imports (
    source TEXT NOT NULL,
    source_id TEXT NOT NULL,
    game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    playtime INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (source, source_id)
);
"#;

/// Columns added after 0.1.0 (name, definition).
const MIGRATIONS: &[(&str, &str)] = &[
    ("gog_id", "TEXT"),
    ("vndb_id", "TEXT"),
    ("vndb_minutes", "INTEGER"),
    ("imported_playtime", "INTEGER NOT NULL DEFAULT 0"),
    ("uninstalled", "INTEGER NOT NULL DEFAULT 0"),
    ("origin", "TEXT NOT NULL DEFAULT ''"),
    ("origin_ref", "TEXT NOT NULL DEFAULT ''"),
];

const COLS: &str = "id,title,kind,exe,work_dir,args,install_dir,runner,prefix,env,launch,pre_launch,post_exit,steam_appid,description,developer,publisher,release_date,genres,tags,cover,hero,logo,icon,protondb_tier,metacritic,favorite,hidden,status,rating,playtime,last_played,play_count,added_at,notes,save_paths,metadata_source,gog_id,vndb_id,imported_playtime,uninstalled,origin,origin_ref,vndb_minutes";

fn json<T: serde::de::DeserializeOwned + Default>(s: String) -> T {
    serde_json::from_str(&s).unwrap_or_default()
}

fn row_to_game(r: &Row) -> rusqlite::Result<Game> {
    Ok(Game {
        id: r.get(0)?,
        title: r.get(1)?,
        kind: GameKind::parse(&r.get::<_, String>(2)?),
        exe: r.get(3)?,
        work_dir: r.get(4)?,
        args: r.get(5)?,
        install_dir: r.get(6)?,
        runner: r.get(7)?,
        prefix: r.get(8)?,
        env: json(r.get(9)?),
        launch: json::<LaunchOverrides>(r.get(10)?),
        pre_launch: r.get(11)?,
        post_exit: r.get(12)?,
        steam_appid: r.get(13)?,
        description: r.get(14)?,
        developer: r.get(15)?,
        publisher: r.get(16)?,
        release_date: r.get(17)?,
        genres: json(r.get(18)?),
        tags: json(r.get(19)?),
        cover: r.get(20)?,
        hero: r.get(21)?,
        logo: r.get(22)?,
        icon: r.get(23)?,
        protondb_tier: r.get(24)?,
        metacritic: r.get(25)?,
        favorite: r.get::<_, i64>(26)? != 0,
        hidden: r.get::<_, i64>(27)? != 0,
        status: r.get(28)?,
        rating: r.get(29)?,
        playtime: r.get(30)?,
        last_played: r.get(31)?,
        play_count: r.get(32)?,
        added_at: r.get(33)?,
        notes: r.get(34)?,
        save_paths: json(r.get(35)?),
        metadata_source: r.get(36)?,
        gog_id: r.get(37)?,
        vndb_id: r.get(38)?,
        imported_playtime: r.get(39)?,
        uninstalled: r.get::<_, i64>(40)? != 0,
        origin: r.get(41)?,
        origin_ref: r.get(42)?,
        vndb_minutes: r.get(43)?,
        installed: true,
    })
}

impl Db {
    pub fn open() -> anyhow::Result<Self> {
        Self::initialize(Connection::open(crate::paths::db_path())?)
    }

    #[cfg(test)]
    pub fn in_memory() -> Self {
        Self::initialize(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn initialize(conn: Connection) -> anyhow::Result<Self> {
        conn.execute_batch(SCHEMA)?;
        let existing: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info('games')")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for (name, def) in MIGRATIONS {
            if !existing.iter().any(|c| c == name) {
                conn.execute_batch(&format!("ALTER TABLE games ADD COLUMN {name} {def}"))?;
            }
        }
        Ok(Db(Arc::new(Mutex::new(conn))))
    }

    // Focus changes need only the launch targets, never artwork or descriptions.
    pub fn install_targets(&self) -> Result<Vec<(i64, GameKind, String, Option<i64>, bool)>> {
        let c = self.0.lock();
        let mut st = c.prepare("SELECT id,kind,exe,steam_appid,uninstalled FROM games")?;
        let rows = st.query_map([], |r| Ok((
            r.get(0)?, GameKind::parse(&r.get::<_, String>(1)?), r.get(2)?, r.get(3)?, r.get(4)?,
        )))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn list_games(&self) -> Result<Vec<Game>> {
        let c = self.0.lock();
        let mut st = c.prepare(&format!("SELECT {COLS} FROM games ORDER BY title COLLATE NOCASE"))?;
        let rows = st.query_map([], row_to_game)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_game(&self, id: i64) -> Result<Game> {
        let c = self.0.lock();
        Ok(c.query_row(&format!("SELECT {COLS} FROM games WHERE id=?1"), [id], row_to_game)?)
    }

    pub fn find_by_exe(&self, exe: &str) -> Result<Option<Game>> {
        let c = self.0.lock();
        Ok(c.query_row(&format!("SELECT {COLS} FROM games WHERE exe=?1"), [exe], row_to_game).optional()?)
    }

    pub fn find_by_steam_appid(&self, appid: i64, kind: &str) -> Result<Option<Game>> {
        let c = self.0.lock();
        Ok(c
            .query_row(&format!("SELECT {COLS} FROM games WHERE steam_appid=?1 AND kind=?2 LIMIT 1"), params![appid, kind], row_to_game)
            .optional()?)
    }

    pub fn insert_game(&self, g: &Game) -> Result<i64> {
        let c = self.0.lock();
        c.execute(
            "INSERT INTO games (title,kind,exe,work_dir,args,install_dir,runner,prefix,env,launch,pre_launch,post_exit,steam_appid,description,developer,publisher,release_date,genres,tags,cover,hero,logo,icon,protondb_tier,metacritic,favorite,hidden,status,rating,playtime,last_played,play_count,added_at,notes,save_paths,metadata_source,gog_id,vndb_id,imported_playtime,uninstalled,origin,origin_ref,vndb_minutes)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,?34,?35,?36,?37,?38,?39,?40,?41,?42,?43)",
            params![
                g.title, g.kind.as_str(), g.exe, g.work_dir, g.args, g.install_dir, g.runner, g.prefix,
                serde_json::to_string(&g.env)?, serde_json::to_string(&g.launch)?, g.pre_launch, g.post_exit,
                g.steam_appid, g.description, g.developer, g.publisher, g.release_date,
                serde_json::to_string(&g.genres)?, serde_json::to_string(&g.tags)?,
                g.cover, g.hero, g.logo, g.icon, g.protondb_tier, g.metacritic,
                g.favorite as i64, g.hidden as i64, g.status, g.rating, g.playtime, g.last_played, g.play_count,
                g.added_at, g.notes, serde_json::to_string(&g.save_paths)?, g.metadata_source,
                g.gog_id, g.vndb_id, g.imported_playtime, g.uninstalled as i64, g.origin, g.origin_ref, g.vndb_minutes
            ],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn update_game(&self, g: &Game) -> Result<()> {
        let c = self.0.lock();
        c.execute(
            "UPDATE games SET title=?2,kind=?3,exe=?4,work_dir=?5,args=?6,install_dir=?7,runner=?8,prefix=?9,env=?10,launch=?11,pre_launch=?12,post_exit=?13,steam_appid=?14,description=?15,developer=?16,publisher=?17,release_date=?18,genres=?19,tags=?20,cover=?21,hero=?22,logo=?23,icon=?24,protondb_tier=?25,metacritic=?26,favorite=?27,hidden=?28,status=?29,rating=?30,notes=?31,save_paths=?32,metadata_source=?33,gog_id=?34,vndb_id=?35,uninstalled=?36,origin=?37,origin_ref=?38,vndb_minutes=?39 WHERE id=?1",
            params![
                g.id, g.title, g.kind.as_str(), g.exe, g.work_dir, g.args, g.install_dir, g.runner, g.prefix,
                serde_json::to_string(&g.env)?, serde_json::to_string(&g.launch)?, g.pre_launch, g.post_exit,
                g.steam_appid, g.description, g.developer, g.publisher, g.release_date,
                serde_json::to_string(&g.genres)?, serde_json::to_string(&g.tags)?,
                g.cover, g.hero, g.logo, g.icon, g.protondb_tier, g.metacritic,
                g.favorite as i64, g.hidden as i64, g.status, g.rating, g.notes,
                serde_json::to_string(&g.save_paths)?, g.metadata_source,
                g.gog_id, g.vndb_id, g.uninstalled as i64, g.origin, g.origin_ref, g.vndb_minutes
            ],
        )?;
        Ok(())
    }

    pub fn delete_game(&self, id: i64, ignore_path: bool) -> Result<()> {
        let c = self.0.lock();
        if ignore_path {
            let exe: Option<String> = c.query_row("SELECT exe FROM games WHERE id=?1", [id], |r| r.get(0)).optional()?;
            if let Some(exe) = exe {
                c.execute("INSERT OR IGNORE INTO ignored_paths(path) VALUES (?1)", [exe])?;
            }
        }
        c.execute("DELETE FROM games WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn is_ignored(&self, path: &str) -> bool {
        let c = self.0.lock();
        c.query_row("SELECT 1 FROM ignored_paths WHERE path=?1", [path], |_| Ok(())).is_ok()
    }

    pub fn clear_ignored(&self) -> Result<usize> {
        Ok(self.0.lock().execute("DELETE FROM ignored_paths", [])?)
    }

    pub fn add_session(&self, game_id: i64, started: i64, ended: i64) -> Result<()> {
        let dur = (ended - started).max(0);
        let mut conn = self.0.lock();
        let c = conn.transaction()?;
        c.execute(
            "INSERT INTO sessions(game_id,started_at,ended_at,duration) VALUES (?1,?2,?3,?4)",
            params![game_id, started, ended, dur],
        )?;
        c.execute(
            "UPDATE games SET playtime = playtime + ?2, last_played = ?3, play_count = play_count + 1,
             status = CASE WHEN status = 'completed' THEN status ELSE 'none' END WHERE id=?1",
            params![game_id, dur, ended],
        )?;
        c.commit()?;
        Ok(())
    }

    pub fn sessions_for(&self, game_id: i64, limit: i64) -> Result<Vec<Session>> {
        let c = self.0.lock();
        let mut st = c.prepare("SELECT id,game_id,started_at,ended_at,duration FROM sessions WHERE game_id=?1 ORDER BY started_at DESC LIMIT ?2")?;
        let rows = st
            .query_map(params![game_id, limit], |r| {
                Ok(Session { id: r.get(0)?, game_id: r.get(1)?, started_at: r.get(2)?, ended_at: r.get(3)?, duration: r.get(4)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn all_sessions_since(&self, since: i64) -> Result<Vec<Session>> {
        self.sessions_between(since, i64::MAX, None)
    }

    pub fn sessions_between(&self, since: i64, until: i64, game_id: Option<i64>) -> Result<Vec<Session>> {
        let c = self.0.lock();
        let mut st = c.prepare("SELECT id,game_id,started_at,ended_at,duration FROM sessions WHERE ended_at >= ?1 AND started_at < ?2 AND (?3 IS NULL OR game_id = ?3) ORDER BY started_at")?;
        let rows = st
            .query_map(rusqlite::params![since, until, game_id], |r| {
                Ok(Session { id: r.get(0)?, game_id: r.get(1)?, started_at: r.get(2)?, ended_at: r.get(3)?, duration: r.get(4)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Manual playtime adjustment (e.g. importing hours from another launcher).
    pub fn adjust_playtime(&self, game_id: i64, seconds: i64) -> Result<()> {
        self.0.lock().execute("UPDATE games SET playtime = MAX(0, playtime + ?2) WHERE id=?1", params![game_id, seconds])?;
        Ok(())
    }

    /// Previously imported (game_id, playtime seconds) for an external entry.
    pub fn import_link(&self, source: &str, source_id: &str) -> Option<(i64, i64)> {
        self.0.lock().query_row(
            "SELECT i.game_id, i.playtime FROM imports i JOIN games g ON g.id = i.game_id WHERE i.source=?1 AND i.source_id=?2",
            params![source, source_id], |r| Ok((r.get(0)?, r.get(1)?)),
        ).ok()
    }

    /// Record an import and add only the playtime that's new since the last import.
    pub fn apply_import(&self, source: &str, source_id: &str, game_id: i64, playtime: i64, last_played: Option<i64>) -> Result<i64> {
        let prev = self.import_link(source, source_id).filter(|(g, _)| *g == game_id).map(|(_, p)| p).unwrap_or(0);
        let delta = (playtime - prev).max(0);
        let c = self.0.lock();
        c.execute(
            "INSERT INTO imports(source,source_id,game_id,playtime) VALUES(?1,?2,?3,?4) ON CONFLICT(source,source_id) DO UPDATE SET game_id=excluded.game_id, playtime=MAX(imports.playtime, excluded.playtime)",
            params![source, source_id, game_id, playtime],
        )?;
        c.execute(
            "UPDATE games SET playtime = playtime + ?2, imported_playtime = imported_playtime + ?2, last_played = MAX(COALESCE(last_played, 0), COALESCE(?3, 0)) WHERE id=?1",
            params![game_id, delta, last_played],
        )?;
        c.execute("UPDATE games SET last_played = NULL WHERE id=?1 AND last_played = 0", [game_id])?;
        Ok(delta)
    }

    pub fn kv_get(&self, key: &str) -> Option<String> {
        self.0.lock().query_row("SELECT value FROM kv WHERE key=?1", [key], |r| r.get(0)).ok()
    }

    pub fn kv_set(&self, key: &str, value: &str) -> Result<()> {
        self.0.lock().execute("INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, value])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_play_resumes_a_dropped_game_and_preserves_completion() {
        let db = Db::in_memory();
        let mut game = Game::new("Test", GameKind::Native, "/demo", "/");
        game.status = "dropped".into();
        let id = db.insert_game(&game).unwrap();
        assert_eq!(db.install_targets().unwrap(), vec![(id, GameKind::Native, "/demo".into(), None, false)]);
        db.add_session(id, 1000, 1300).unwrap();
        let mut resumed = db.get_game(id).unwrap();
        assert_eq!(resumed.status, "none");
        assert_eq!(resumed.last_played, Some(1300));
        resumed.status = "completed".into();
        db.update_game(&resumed).unwrap();
        db.add_session(id, 1500, 1800).unwrap();
        let replayed = db.get_game(id).unwrap();
        assert_eq!(replayed.status, "completed");
        assert_eq!(replayed.playtime, 600);
    }
}

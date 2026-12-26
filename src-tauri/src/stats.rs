//! Play statistics aggregated from sessions.
use std::collections::HashMap;

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use serde::Serialize;

use crate::db::Db;
use crate::error::Result;
use crate::models::Session;

#[derive(Serialize)]
pub struct Day { pub date: String, pub seconds: i64 }

#[derive(Serialize)]
pub struct GameTotal { pub game_id: i64, pub title: String, pub cover: String, pub seconds: i64, pub sessions: i64, pub last_played: Option<i64> }

#[derive(Serialize)]
pub struct GenreTotal { pub genre: String, pub seconds: i64 }

#[derive(Serialize)]
pub struct RecentSession { pub game_id: i64, pub title: String, pub cover: String, pub started_at: i64, pub duration: i64 }

#[derive(Serialize)]
pub struct Overview {
    pub total_playtime: i64,
    pub total_sessions: i64,
    pub games_played: i64,
    pub library_size: i64,
    pub completed: i64,
    pub backlog: i64,
    pub avg_session: i64,
    pub longest_session: Option<RecentSession>,
    pub current_streak: i64,
    pub longest_streak: i64,
    pub days: Vec<Day>,
    pub top_all_time: Vec<GameTotal>,
    pub top_range: Vec<GameTotal>,
    pub genres: Vec<GenreTotal>,
    pub hours: Vec<i64>,
    pub weekdays: Vec<i64>,
    pub range_days: i64,
    pub range_total: i64,
    pub prev_range_total: i64,
    pub range_sessions: i64,
    pub recent: Vec<RecentSession>,
}

/// Spread a session over local calendar hours so midnight-crossing sessions count on both days.
fn spread(s: &Session, mut f: impl FnMut(chrono::DateTime<Local>, i64)) {
    let mut t = s.started_at;
    while t < s.ended_at {
        let Some(dt) = Local.timestamp_opt(t, 0).single() else { break };
        let next_hour = t - (dt.minute() as i64 * 60 + dt.second() as i64) + 3600;
        let end = next_hour.min(s.ended_at);
        f(dt, end - t);
        t = end;
    }
}

pub fn overview(db: &Db, range_days: i64) -> Result<Overview> {
    let games = db.list_games()?;
    let by_id: HashMap<i64, &crate::models::Game> = games.iter().map(|g| (g.id, g)).collect();
    let today = Local::now().date_naive();
    let since_date = today - Duration::days(370);
    let since = Local.from_local_datetime(&since_date.and_hms_opt(0, 0, 0).unwrap()).single().map(|d| d.timestamp()).unwrap_or(0);
    let since = since.min(Local::now().timestamp() - range_days.max(1) * 2 * 86400);
    let all_sessions = db.all_sessions_since(0)?;

    let mut per_day: HashMap<NaiveDate, i64> = HashMap::new();
    let mut hours = vec![0i64; 24];
    let mut weekdays = vec![0i64; 7];
    let range_start = today - Duration::days(range_days.max(1) - 1);
    let prev_start = range_start - Duration::days(range_days.max(1));
    let (mut range_total, mut prev_total, mut range_sessions) = (0, 0, 0);
    let mut range_per_game: HashMap<i64, (i64, i64)> = HashMap::new();
    let mut genres: HashMap<String, i64> = HashMap::new();

    for s in all_sessions.iter().filter(|s| s.ended_at >= since) {
        let mut counted = false;
        spread(s, |dt, secs| {
            let d = dt.date_naive();
            *per_day.entry(d).or_default() += secs;
            if d >= range_start {
                hours[dt.hour() as usize] += secs;
                weekdays[dt.weekday().num_days_from_monday() as usize] += secs;
                range_total += secs;
                let e = range_per_game.entry(s.game_id).or_default();
                e.0 += secs;
                if !counted { e.1 += 1; range_sessions += 1; counted = true; }
                if let Some(g) = by_id.get(&s.game_id) { for gn in &g.genres { *genres.entry(gn.clone()).or_default() += secs; } }
            } else if d >= prev_start {
                prev_total += secs;
            }
        });
    }

    let mut days = Vec::new();
    let mut d = since_date;
    while d <= today {
        days.push(Day { date: d.format("%Y-%m-%d").to_string(), seconds: per_day.get(&d).copied().unwrap_or(0) });
        d += Duration::days(1);
    }

    // Streaks: consecutive days with at least 5 minutes played.
    let played = |d: NaiveDate| per_day.get(&d).copied().unwrap_or(0) >= 300;
    let mut current_streak = 0;
    let mut c = if played(today) { today } else { today - Duration::days(1) };
    while played(c) { current_streak += 1; c -= Duration::days(1); }
    let (mut longest, mut run) = (0, 0);
    let mut d = since_date;
    while d <= today { if played(d) { run += 1; longest = longest.max(run); } else { run = 0; } d += Duration::days(1); }

    let mk = |id: i64, secs: i64, n: i64| {
        let g = by_id.get(&id);
        GameTotal { game_id: id, title: g.map(|g| g.title.clone()).unwrap_or_default(), cover: g.map(|g| g.cover.clone()).unwrap_or_default(), seconds: secs, sessions: n, last_played: g.and_then(|g| g.last_played) }
    };
    let mut session_counts: HashMap<i64, i64> = HashMap::new();
    for s in &all_sessions { *session_counts.entry(s.game_id).or_default() += 1; }
    let mut top_all: Vec<GameTotal> = games.iter().filter(|g| g.playtime > 0).map(|g| mk(g.id, g.playtime, session_counts.get(&g.id).copied().unwrap_or(0))).collect();
    top_all.sort_by(|a, b| b.seconds.cmp(&a.seconds));
    top_all.truncate(10);
    let mut top_range: Vec<GameTotal> = range_per_game.iter().map(|(id, (s, n))| mk(*id, *s, *n)).collect();
    top_range.sort_by(|a, b| b.seconds.cmp(&a.seconds));
    top_range.truncate(10);
    let mut genres: Vec<GenreTotal> = genres.into_iter().map(|(genre, seconds)| GenreTotal { genre, seconds }).collect();
    genres.sort_by(|a, b| b.seconds.cmp(&a.seconds));

    let rs = |s: &Session| {
        let g = by_id.get(&s.game_id);
        RecentSession { game_id: s.game_id, title: g.map(|g| g.title.clone()).unwrap_or_default(), cover: g.map(|g| g.cover.clone()).unwrap_or_default(), started_at: s.started_at, duration: s.duration }
    };
    let longest_session = all_sessions.iter().max_by_key(|s| s.duration).map(rs);
    let recent = all_sessions.iter().rev().take(12).map(rs).collect();
    let total_sessions = all_sessions.len() as i64;
    let avg_session = if total_sessions > 0 { all_sessions.iter().map(|s| s.duration).sum::<i64>() / total_sessions } else { 0 };

    Ok(Overview {
        total_playtime: games.iter().map(|g| g.playtime).sum(),
        total_sessions,
        games_played: games.iter().filter(|g| !g.hidden && g.playtime > 0).count() as i64,
        library_size: games.iter().filter(|g| !g.hidden).count() as i64,
        completed: games.iter().filter(|g| !g.hidden && g.status == "completed").count() as i64,
        backlog: games.iter().filter(|g| !g.hidden && g.status == "backlog").count() as i64,
        avg_session,
        longest_session,
        current_streak,
        longest_streak: longest,
        days,
        top_all_time: top_all,
        top_range,
        genres,
        hours,
        weekdays,
        range_days,
        range_total,
        prev_range_total: prev_total,
        range_sessions,
        recent,
    })
}

#[derive(Serialize)]
pub struct GameStats {
    pub sessions: Vec<Session>,
    pub weeks: Vec<Day>,
    pub avg_session: i64,
    pub longest_session: i64,
    pub first_played: Option<i64>,
    pub this_week: i64,
    pub this_month: i64,
}

pub fn for_game(db: &Db, id: i64) -> Result<GameStats> {
    let sessions = db.sessions_for(id, 10_000)?;
    let today = Local::now().date_naive();
    let monday = today - Duration::days(today.weekday().num_days_from_monday() as i64);
    let first_week = monday - Duration::weeks(15);
    let mut per_week: HashMap<NaiveDate, i64> = HashMap::new();
    let (mut this_week, mut this_month) = (0, 0);
    for s in &sessions {
        spread(s, |dt, secs| {
            let d = dt.date_naive();
            let wk = d - Duration::days(d.weekday().num_days_from_monday() as i64);
            *per_week.entry(wk).or_default() += secs;
            if d >= monday { this_week += secs; }
            if d.year() == today.year() && d.month() == today.month() { this_month += secs; }
        });
    }
    let mut weeks = Vec::new();
    let mut w = first_week;
    while w <= monday { weeks.push(Day { date: w.format("%Y-%m-%d").to_string(), seconds: per_week.get(&w).copied().unwrap_or(0) }); w += Duration::weeks(1); }
    let n = sessions.len() as i64;
    Ok(GameStats {
        avg_session: if n > 0 { sessions.iter().map(|s| s.duration).sum::<i64>() / n } else { 0 },
        longest_session: sessions.iter().map(|s| s.duration).max().unwrap_or(0),
        first_played: sessions.iter().map(|s| s.started_at).min(),
        this_week,
        this_month,
        weeks,
        sessions: sessions.into_iter().take(40).collect(),
    })
}

#[derive(Serialize)]
pub struct SessionDetail {
    #[serde(flatten)]
    session: Session,
    seconds: i64,
}

#[tauri::command]
pub fn session_detail(
    state: tauri::State<'_, crate::state::AppState>,
    date: String, days: i64, game_id: Option<i64>, hour: Option<u32>, weekday: Option<u32>,
) -> Result<Vec<SessionDetail>> {
    detail(&state.db, &date, days, game_id, hour, weekday)
}

fn detail(db: &Db, date: &str, days: i64, game_id: Option<i64>, hour: Option<u32>, weekday: Option<u32>) -> Result<Vec<SessionDetail>> {
    if !(1..=366).contains(&days) { return crate::error::msg("Invalid date range"); }
    let first = NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(anyhow::Error::from)?;
    let Some(end) = first.checked_add_signed(Duration::days(days)) else { return crate::error::msg("Invalid end date"); };
    // Use broad UTC bounds, then apply the same local calendar split as the charts.
    let timestamp = |d: NaiveDate| d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp();
    let sessions = db.sessions_between(timestamp(first) - 86400, timestamp(end) + 86400, game_id)?;
    Ok(sessions.into_iter().rev().filter_map(|session| {
        let mut seconds = 0;
        spread(&session, |dt, s| {
            if (first..end).contains(&dt.date_naive())
                && hour.is_none_or(|h| dt.hour() == h)
                && weekday.is_none_or(|w| dt.weekday().num_days_from_monday() == w) {
                seconds += s;
            }
        });
        (seconds > 0).then_some(SessionDetail { session, seconds })
    }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimum_session_is_inclusive() {
        let mut settings = crate::settings::Settings::default();
        assert!(!settings.counts_session(179));
        assert!(settings.counts_session(180));
        settings.min_session_minutes = 5;
        assert!(!settings.counts_session(299));
        assert!(settings.counts_session(300));
    }

    #[test]
    fn session_rows_reconcile_with_charts() {
        use crate::models::{Game,GameKind};
        let db = Db::in_memory();
        let id = db.insert_game(&Game::new("Test",GameKind::Native,"/demo","/")).unwrap();
        let day = Local::now().date_naive() - Duration::days(1);
        let start = day.and_hms_opt(17,55,0).unwrap().and_local_timezone(Local).unwrap().timestamp();
        let mut game = db.get_game(id).unwrap();
        game.vndb_minutes = Some(123);
        db.update_game(&game).unwrap();
        assert_eq!(db.get_game(id).unwrap().vndb_minutes, Some(123));
        db.add_session(id,start,start+600).unwrap();
        let data = overview(&db,7).unwrap();
        let date = &day.to_string();
        let sessions = detail(&db,date,1,None,None,None).unwrap();
        assert_eq!(data.range_sessions, sessions.len() as i64);
        assert_eq!(data.range_total,sessions[0].seconds);
        assert_eq!(data.total_playtime,600);
        assert_eq!(data.hours[17],300);
        assert_eq!(detail(&db,date,1,Some(id),Some(17),None).unwrap()[0].seconds,300);
        assert_eq!(detail(&db,date,1,None,None,Some(day.weekday().num_days_from_monday())).unwrap()[0].seconds,600);
        assert!(detail(&db,date,1,Some(id+1),None,None).unwrap().is_empty());
    }

    #[test]
    fn local_midnight_splits_playtime() {
        let midnight = Local.with_ymd_and_hms(2026, 1, 13, 0, 0, 0).single().unwrap().timestamp();
        let session = Session { id: 1, game_id: 1, started_at: midnight-90, ended_at: midnight+120, duration: 210 };
        let mut parts = vec![];
        spread(&session, |dt, s| parts.push((dt.day(), dt.hour(), s)));
        assert_eq!(parts, [(12,23,90), (13,0,120)]);
    }
}

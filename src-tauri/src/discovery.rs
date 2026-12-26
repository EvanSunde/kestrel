//! Optional store lookups. Cache public results, never a player's profile.
use crate::{
    db::Db,
    error::{msg, Result},
    metadata::{gog_catalog, SearchHit},
    runners::http,
    scanner::normalize,
    state::AppState,
};
use regex::Regex;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;

fn cached<T: DeserializeOwned>(db: &Db, key: &str, ttl: i64) -> Option<T> {
    let (time, data): (i64, T) = serde_json::from_str(&db.kv_get(key)?).ok()?;
    (chrono::Utc::now().timestamp() - time < ttl).then_some(data)
}
fn remember(db: &Db, key: &str, data: &impl Serialize) -> Result<()> {
    db.kv_set(
        key,
        &serde_json::to_string(&(chrono::Utc::now().timestamp(), data))?,
    )
}

fn capsules(html: &str) -> Vec<SearchHit> {
    let pattern = Regex::new(r#"class="similar_grid_capsule"[^>]*href="https://store\.steampowered\.com/app/(\d+)/([^/"]+)/[^"]*">\s*<img src="(https://[a-zA-Z0-9.-]+\.steamstatic\.com/[^"]+)""#).unwrap();
    pattern
        .captures_iter(html)
        .take(24)
        .map(|cap| SearchHit {
            source: "steam".into(),
            id: cap[1].into(),
            name: cap[2]
                .replace('_', " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            image: cap[3].into(),
            year: String::new(),
            score: 0.0,
        })
        .collect()
}

#[tauri::command]
pub async fn similar_games(state: State<'_, AppState>, appid: u32) -> Result<Vec<SearchHit>> {
    let key = format!("similar:{appid}");
    if let Some(hits) = cached(&state.db, &key, 86400) {
        return Ok(hits);
    }
    let html = http()
        .get(format!(
            "https://store.steampowered.com/recommended/morelike/app/{appid}/?l=english"
        ))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let hits = capsules(&html);
    if hits.is_empty() {
        return msg("Steam returned no similar titles. Try searching by name.");
    }
    remember(&state.db, &key, &hits)?;
    Ok(hits)
}

#[derive(Serialize, Deserialize)]
pub struct Estimate {
    source: String,
    url: String,
    times: Vec<(String, i64)>,
}

fn parse_times(html: &str) -> Vec<(String, i64)> {
    let re = Regex::new(r#"howlongtobeat-box__time">\s*([\d.]+)\s*h\s*</span>\s*<span class="howlongtobeat-box__name">([^<]+)</span>"#).unwrap();
    let mut times = Vec::new();
    for cap in re.captures_iter(html) {
        let Ok(hours) = cap[1].parse::<f64>() else {
            continue;
        };
        let label = cap[2].trim().to_string();
        if hours > 0.0 && !times.iter().any(|(l, _)| l == &label) {
            times.push((label, (hours * 60.0).round() as i64));
        }
    }
    times
}

#[tauri::command]
pub async fn beat_times(
    state: State<'_, AppState>,
    id: i64,
    lookup: bool,
) -> Result<Option<Estimate>> {
    let g = state.db.get_game(id)?;
    let key = format!(
        "beat:{}:{:?}:{:?}",
        normalize(&g.title),
        g.gog_id,
        g.vndb_id
    );
    let prior = cached(&state.db, &key, 30 * 86400);
    if !lookup || prior.is_some() {
        return Ok(prior);
    }
    let estimate = if let Some(vn) = g.vndb_id {
        let body = json!({"filters":["id","=",vn],"fields":"length_minutes"});
        let data: Value = http()
            .post("https://api.vndb.org/kana/vn")
            .json(&body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let Some(minutes) = data["results"][0]["length_minutes"]
            .as_i64()
            .filter(|m| *m > 0)
        else {
            return Ok(None);
        };
        Estimate {
            source: "VNDB".into(),
            url: format!("https://vndb.org/{vn}"),
            times: vec![("Reading time".into(), minutes)],
        }
    } else {
        let data = gog_catalog(&g.title).await?;
        let title = normalize(&g.title);
        let slug = data["products"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| {
                if let Some(ref id) = g.gog_id {
                    p["id"].as_str() == Some(id.as_str())
                } else {
                    !title.is_empty() && p["title"].as_str().is_some_and(|t| normalize(t) == title)
                }
            })
            .and_then(|p| p["slug"].as_str());
        let Some(slug) = slug else { return Ok(None) };
        let url = format!("https://www.gog.com/en/game/{slug}");
        let html = http()
            .get(&url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        let times = parse_times(&html);
        if times.is_empty() {
            return Ok(None);
        }
        Estimate {
            source: "HowLongToBeat via GOG".into(),
            url,
            times,
        }
    };
    remember(&state.db, &key, &estimate)?;
    Ok(Some(estimate))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_estimates_and_deduplicates_mobile_markup() {
        let html = r#"<span class="howlongtobeat-box__time"> 41.5 h </span><span class="howlongtobeat-box__name">Main + Sides</span>"#;
        assert_eq!(
            parse_times(&html.repeat(2)),
            vec![("Main + Sides".to_string(), 2490)]
        );
        assert!(parse_times("Unavailable").is_empty());
    }
    #[test]
    fn only_store_capsules() {
        let html = r#"<a class="similar_grid_capsule" data-ds-appid="42" href="https://store.steampowered.com/app/42/Test_A/?snr=x">
        <img src="https://shared.fastly.steamstatic.com/art.jpg"></a>"#;
        assert_eq!(capsules(html)[0].name, "Test A");
        assert!(capsules(&html.replace("steamstatic.com", "example.org")).is_empty());
    }
}

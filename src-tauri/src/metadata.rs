//! Metadata + artwork: Steam store (no key needed), ProtonDB tiers, optional SteamGridDB.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{msg, Result};
use crate::models::Game;
use crate::paths;
use crate::runners::http;
use crate::scanner::normalize;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SearchHit {
    /// steam | gog | vndb
    pub source: String,
    pub id: String,
    pub name: String,
    pub image: String,
    pub year: String,
    pub score: f64,
}

fn similarity(a: &str, b: &str) -> f64 {
    let (na, nb) = (normalize(a), normalize(b));
    if na.is_empty() || nb.is_empty() { return 0.0; }
    if na == nb { return 1.0; }
    let mut s = strsim::jaro_winkler(&na, &nb);
    // Roman/arabic numeral and edition differences shouldn't sink a match.
    let strip = |s: &str| s.replace("goty", "").replace("definitiveedition", "").replace("remastered", "").replace("enhancededition", "").replace("gameoftheyearedition", "").replace("directorscut", "");
    if strip(&na) == strip(&nb) { s = s.max(0.97); }
    s
}

pub async fn search_steam(term: &str) -> Result<Vec<SearchHit>> {
    let resp: Value = http()
        .get("https://store.steampowered.com/api/storesearch/")
        .query(&[("term", term), ("l", "english"), ("cc", "US")])
        .send().await?.json().await?;
    let mut hits: Vec<SearchHit> = resp["items"].as_array().cloned().unwrap_or_default().iter().filter_map(|it| {
        let appid = it["id"].as_i64()?;
        let name = it["name"].as_str()?.to_string();
        Some(SearchHit { source: "steam".into(), id: appid.to_string(), score: similarity(term, &name), name, image: it["tiny_image"].as_str().unwrap_or("").to_string(), year: String::new() })
    }).collect();
    hits.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    Ok(hits)
}

/// Simpler forms of a title for store search: Steam's search chokes on long subtitles.
fn query_variants(title: &str) -> Vec<String> {
    let mut v = vec![title.to_string()];
    let editions = regex::Regex::new(r"(?i)\b(goty|game of the year|definitive|deluxe|complete|enhanced|remastered|ultimate|gold|premium|anniversary|director'?s cut|final cut)( edition)?\b").unwrap();
    let no_ed = editions.replace_all(title, "").trim().trim_end_matches(['-', ':', ' ']).to_string();
    if !no_ed.is_empty() { v.push(no_ed); }
    for sep in [" - ", ": ", " – "] {
        if let Some((main, _)) = title.split_once(sep) { v.push(main.trim().to_string()); }
    }
    v.dedup();
    v
}

fn is_extra(name: &str, query: &str) -> bool {
    let re = regex::Regex::new(r"(?i)\b(soundtrack|ost|artbook|art book|demo|playtest|dlc|season pass|expansion pack|wallpaper)\b").unwrap();
    re.is_match(name) && !re.is_match(query)
}

/// Best automatic match for a title, only when we're confident.
pub async fn auto_match(title: &str) -> Result<Option<SearchHit>> {
    for q in query_variants(title) {
        let hits = search_steam(&q).await?;
        let best = hits
            .into_iter()
            .filter(|h| !is_extra(&h.name, title))
            .map(|mut h| { h.score = similarity(title, &h.name).max(similarity(&q, &h.name) - 0.04); h })
            .max_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal));
        if let Some(h) = best.filter(|h| h.score >= 0.90) { return Ok(Some(h)); }
    }
    Ok(None)
}

// ---------- GOG ----------

pub(crate) async fn gog_catalog(term: &str) -> Result<Value> {
    Ok(http()
        .get("https://catalog.gog.com/v1/catalog")
        .query(&[("limit", "10"), ("query", &format!("like:{term}")), ("order", "desc:score"), ("productType", "in:game,pack"), ("countryCode", "US"), ("locale", "en-US"), ("currencyCode", "USD")])
        .send().await?.error_for_status()?.json().await?)
}

pub async fn search_gog(term: &str) -> Result<Vec<SearchHit>> {
    let v = gog_catalog(term).await?;
    let mut hits: Vec<SearchHit> = v["products"].as_array().cloned().unwrap_or_default().iter().filter_map(|p| {
        let name = p["title"].as_str()?.to_string();
        Some(SearchHit {
            source: "gog".into(),
            id: p["id"].as_str().map(String::from).or_else(|| p["id"].as_i64().map(|i| i.to_string()))?,
            score: similarity(term, &name),
            image: p["coverHorizontal"].as_str().unwrap_or("").to_string(),
            year: p["releaseDate"].as_str().unwrap_or("").chars().take(4).collect(),
            name,
        })
    }).collect();
    hits.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    Ok(hits)
}

fn strip_html(s: &str) -> String {
    let tags = regex::Regex::new(r"(?s)<[^>]*>").unwrap();
    let breaks = s.replace("<br>", "\n").replace("<br/>", "\n").replace("</p>", "\n");
    let text = html_unescape(&tags.replace_all(&breaks, ""));
    let ws = regex::Regex::new(r"\n\s*\n+").unwrap();
    ws.replace_all(text.trim(), "\n\n").to_string()
}

fn first_paragraphs(s: &str, max: usize) -> String {
    let mut out = String::new();
    for p in s.split("\n\n") {
        if out.len() + p.len() > max && !out.is_empty() { break; }
        if !out.is_empty() { out.push_str("\n\n"); }
        out.push_str(p.trim());
    }
    out
}

pub async fn apply_gog(game: &mut Game, id: &str) -> Result<()> {
    let v: Value = http().get(format!("https://api.gog.com/v2/games/{id}")).query(&[("locale", "en-US")]).send().await?.json().await?;
    let e = &v["_embedded"];
    if e["product"]["title"].is_null() { return msg("GOG has no product with that id"); }
    game.gog_id = Some(id.to_string());
    let desc = strip_html(v["description"].as_str().or(v["overview"].as_str()).unwrap_or(""));
    if !desc.is_empty() { game.description = first_paragraphs(&desc, 600); }
    game.developer = e["developers"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    game.publisher = e["publisher"]["name"].as_str().unwrap_or("").to_string();
    if let Some(d) = e["product"]["globalReleaseDate"].as_str() {
        game.release_date = chrono::DateTime::parse_from_rfc3339(d).map(|d| d.format("%b %-d, %Y").to_string()).unwrap_or_default();
    }
    let tags: Vec<String> = e["tags"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    if !tags.is_empty() { game.genres = tags.into_iter().take(4).collect(); }

    let dir = paths::images_dir().join(game.id.to_string());
    std::fs::create_dir_all(&dir)?;
    let l = &v["_links"];
    let href = |k: &str| l[k]["href"].as_str().map(|h| h.replace("{formatter}", "").replace("_.", "."));
    if let Some(p) = fetch_first(&href("boxArtImage").into_iter().collect::<Vec<_>>(), &dir.join("cover")).await { game.cover = p.to_string_lossy().into(); }
    let heroes: Vec<String> = [href("galaxyBackgroundImage"), href("backgroundImage")].into_iter().flatten().collect();
    if let Some(p) = fetch_first(&heroes, &dir.join("hero")).await { game.hero = p.to_string_lossy().into(); }
    if let Some(p) = fetch_first(&href("logo").into_iter().collect::<Vec<_>>(), &dir.join("logo")).await { game.logo = p.to_string_lossy().into(); }
    game.metadata_source = "gog".into();
    Ok(())
}

// ---------- VNDB (visual novels) ----------

pub async fn search_vndb(term: &str) -> Result<Vec<SearchHit>> {
    let body = serde_json::json!({ "filters": ["search", "=", term], "fields": "title, alttitle, image.thumbnail, released", "results": 10, "sort": "searchrank" });
    let v: Value = http().post("https://api.vndb.org/kana/vn").json(&body).send().await?.json().await?;
    let mut hits: Vec<SearchHit> = v["results"].as_array().cloned().unwrap_or_default().iter().filter_map(|r| {
        let name = r["title"].as_str()?.to_string();
        let alt = r["alttitle"].as_str().unwrap_or("");
        Some(SearchHit {
            source: "vndb".into(),
            id: r["id"].as_str()?.to_string(),
            score: similarity(term, &name).max(similarity(term, alt)),
            image: r["image"]["thumbnail"].as_str().unwrap_or("").to_string(),
            year: r["released"].as_str().unwrap_or("").chars().take(4).collect(),
            name,
        })
    }).collect();
    hits.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    Ok(hits)
}

pub async fn apply_vndb(game: &mut Game, id: &str) -> Result<()> {
    let body = serde_json::json!({
        "filters": ["id", "=", id],
        "fields": "title, image.url, screenshots.url, screenshots.sexual, description, released, developers.name, tags.name, tags.rating, tags.spoiler, length_minutes, rating",
    });
    let v: Value = http().post("https://api.vndb.org/kana/vn").json(&body).send().await?.json().await?;
    let r = &v["results"][0];
    if r.is_null() { return msg("VNDB has no entry with that id"); }
    game.vndb_id = Some(id.to_string());
    game.vndb_minutes = r["length_minutes"].as_i64().filter(|n| *n > 0);
    // VNDB descriptions use BBCode: [url=...]text[/url], [b], [i], [spoiler].
    let bb = regex::Regex::new(r"(?s)\[spoiler\].*?\[/spoiler\]|\[/?[a-z]+(=[^\]]*)?\]").unwrap();
    let desc = bb.replace_all(r["description"].as_str().unwrap_or(""), "").trim().to_string();
    if !desc.is_empty() { game.description = first_paragraphs(&desc, 700); }
    game.developer = r["developers"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str()).take(2).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    game.release_date = r["released"].as_str().unwrap_or("").to_string();
    let mut tags: Vec<(f64, String)> = r["tags"].as_array().map(|a| a.iter().filter(|t| t["spoiler"].as_i64().unwrap_or(0) == 0).filter_map(|t| Some((t["rating"].as_f64()?, t["name"].as_str()?.to_string()))).collect()).unwrap_or_default();
    tags.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    game.genres = std::iter::once("Visual Novel".to_string()).chain(tags.into_iter().take(3).map(|t| t.1)).collect();
    if let Some(r) = r["rating"].as_f64() { game.metacritic = Some(r.round() as i64); }

    let dir = paths::images_dir().join(game.id.to_string());
    std::fs::create_dir_all(&dir)?;
    if let Some(u) = r["image"]["url"].as_str() {
        if let Some(p) = fetch_first(&[u.to_string()], &dir.join("cover")).await { game.cover = p.to_string_lossy().into(); }
    }
    // First safe-for-work screenshot as the background.
    let shots: Vec<String> = r["screenshots"].as_array().map(|a| a.iter().filter(|x| x["sexual"].as_f64().unwrap_or(0.0) < 0.5).filter_map(|x| x["url"].as_str().map(String::from)).take(2).collect()).unwrap_or_default();
    if let Some(p) = fetch_first(&shots, &dir.join("hero")).await { game.hero = p.to_string_lossy().into(); }
    game.metadata_source = "vndb".into();
    Ok(())
}

pub async fn search(term: &str, source: &str) -> Result<Vec<SearchHit>> {
    match source {
        "gog" => search_gog(term).await,
        "vndb" => search_vndb(term).await,
        _ => search_steam(term).await,
    }
}

pub async fn apply(game: &mut Game, source: &str, id: &str, sgdb_key: &str) -> Result<()> {
    match source {
        "openvgdb" | "libretro" => crate::rom_metadata::apply(game,source,id).await,
        "gog" => apply_gog(game, id).await,
        "vndb" => apply_vndb(game, id).await,
        _ => apply_steam(game, id.parse().map_err(|_| crate::error::Error::Msg("Bad Steam app id".into()))?, sgdb_key).await,
    }
}

/// Automatic matching: known ids first, then Steam, then GOG, then (strict) VNDB.
pub async fn auto_enrich(game: &mut Game, sgdb_key: &str) -> bool {
    use crate::models::GameKind;
    if let Some(id) = game.metadata_source.strip_prefix("openvgdb:").map(str::to_owned) {
        return crate::rom_metadata::apply(game,"openvgdb",&id).await.is_ok();
    }
    if game.origin == "rom" && matches!(game.metadata_source.as_str(),"gamelist"|"none"|"libretro") { return false; }
    if let Some(a) = game.steam_appid { return apply_steam(game, a, sgdb_key).await.is_ok(); }
    if let Some(id) = game.gog_id.clone() { if apply_gog(game, &id).await.is_ok() { return true; } }
    if let Some(id) = game.vndb_id.clone() { if apply_vndb(game, &id).await.is_ok() { return true; } }
    let rename = game.kind != GameKind::Steam;
    if let Ok(Some(h)) = auto_match(&game.title).await {
        if rename { game.title = h.name.clone(); }
        if apply_steam(game, h.id.parse().unwrap_or(0), sgdb_key).await.is_ok() { return true; }
    }
    if let Ok(hits) = search_gog(&game.title).await {
        if let Some(h) = hits.into_iter().find(|h| h.score >= 0.92) {
            if rename { game.title = h.name.clone(); }
            if apply_gog(game, &h.id).await.is_ok() { return true; }
        }
    }
    if let Ok(hits) = search_vndb(&game.title).await {
        if let Some(h) = hits.into_iter().find(|h| h.score >= 0.97) {
            if apply_vndb(game, &h.id).await.is_ok() { return true; }
        }
    }
    apply_sgdb_only(game, sgdb_key).await.unwrap_or(false)
}

#[derive(Default, Debug)]
struct Assets { cover: Vec<String>, hero: Vec<String>, logo: Vec<String>, header: Vec<String> }

async fn steam_assets(appid: i64) -> Assets {
    let mut a = Assets::default();
    let input = serde_json::json!({
        "ids": [{"appid": appid}],
        "context": {"language": "english", "country_code": "US"},
        "data_request": {"include_assets": true}
    });
    let url = "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/";
    if let Ok(resp) = http().get(url).query(&[("input_json", input.to_string())]).send().await {
        if let Ok(v) = resp.json::<Value>().await {
            let assets = &v["response"]["store_items"][0]["assets"];
            if let Some(fmt) = assets["asset_url_format"].as_str() {
                let mk = |key: &str| assets[key].as_str().map(|f| format!("https://shared.akamai.steamstatic.com/store_item_assets/{}", fmt.replace("${FILENAME}", f)));
                a.cover.extend(mk("library_capsule_2x"));
                a.cover.extend(mk("library_capsule"));
                a.hero.extend(mk("library_hero_2x"));
                a.hero.extend(mk("library_hero"));
                a.logo.extend(mk("library_logo_2x"));
                a.logo.extend(mk("library_logo"));
                a.header.extend(mk("header"));
            }
        }
    }
    let legacy = |f: &str| vec![
        format!("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{appid}/{f}"),
        format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/{f}"),
    ];
    a.cover.extend(legacy("library_600x900_2x.jpg"));
    a.cover.extend(legacy("library_600x900.jpg"));
    a.hero.extend(legacy("library_hero.jpg"));
    a.logo.extend(legacy("logo.png"));
    a.header.extend(legacy("header.jpg"));
    a
}

/// Download the first URL that works to `dest` (extension taken from the URL).
pub(crate) async fn fetch_first(urls: &[String], dest_stem: &Path) -> Option<PathBuf> {
    for url in urls {
        let Ok(resp) = http().get(url).send().await else { continue };
        if !resp.status().is_success() { continue; }
        let ct = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        if !ct.starts_with("image/") { continue; }
        let Ok(bytes) = resp.bytes().await else { continue };
        if bytes.len() < 1024 { continue; }
        let ext = if ct.contains("png") { "png" } else if ct.contains("webp") { "webp" } else { "jpg" };
        let path = dest_stem.with_extension(ext);
        if std::fs::write(&path, &bytes).is_ok() { return Some(path); }
    }
    None
}

async fn sgdb(key: &str, kind: &str, appid: Option<i64>, title: &str, extra: &str) -> Vec<String> {
    if key.is_empty() { return vec![]; }
    let client = http();
    let auth = format!("Bearer {key}");
    let id_path = match appid {
        Some(id) => format!("steam/{id}"),
        None => {
            let url = format!("https://www.steamgriddb.com/api/v2/search/autocomplete/{}", urlencode(title));
            let Ok(r) = client.get(url).header("Authorization", &auth).send().await else { return vec![] };
            let Ok(v) = r.json::<Value>().await else { return vec![] };
            match v["data"][0]["id"].as_i64() { Some(id) => format!("game/{id}"), None => return vec![] }
        }
    };
    let url = format!("https://www.steamgriddb.com/api/v2/{kind}/{id_path}{extra}");
    let Ok(r) = client.get(url).header("Authorization", &auth).send().await else { return vec![] };
    let Ok(v) = r.json::<Value>().await else { return vec![] };
    v["data"].as_array().map(|a| a.iter().filter_map(|x| x["url"].as_str().map(String::from)).take(3).collect()).unwrap_or_default()
}

pub(crate) fn urlencode(s: &str) -> String {
    s.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}

pub async fn protondb_tier(appid: i64) -> Option<String> {
    let url = format!("https://www.protondb.com/api/v1/reports/summaries/{appid}.json");
    let v: Value = http().get(url).send().await.ok()?.json().await.ok()?;
    v["tier"].as_str().map(String::from)
}

/// Fill in a game's metadata from a Steam app id and download its artwork.
pub async fn apply_steam(game: &mut Game, appid: i64, sgdb_key: &str) -> Result<()> {
    let v: Value = http()
        .get("https://store.steampowered.com/api/appdetails")
        .query(&[("appids", appid.to_string()), ("l", "english".into()), ("cc", "US".into())])
        .send().await?.json().await?;
    let entry = &v[appid.to_string()];
    if entry["success"].as_bool() != Some(true) {
        return msg("Steam has no store page for that app");
    }
    let d = &entry["data"];
    game.steam_appid = Some(appid);
    if let Some(desc) = d["short_description"].as_str() { game.description = html_unescape(desc); }
    game.developer = d["developers"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    game.publisher = d["publishers"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    game.release_date = d["release_date"]["date"].as_str().unwrap_or("").to_string();
    game.genres = d["genres"].as_array().map(|a| a.iter().filter_map(|x| x["description"].as_str().map(String::from)).collect()).unwrap_or_default();
    game.metacritic = d["metacritic"]["score"].as_i64();
    if game.tags.is_empty() {
        let cats: Vec<String> = d["categories"].as_array().map(|a| a.iter().filter_map(|x| x["description"].as_str().map(String::from)).collect()).unwrap_or_default();
        let keep = ["Single-player", "Multi-player", "Co-op", "Online Co-op", "Full controller support", "Partial Controller Support", "Steam Cloud"];
        game.tags = cats.into_iter().filter(|c| keep.contains(&c.as_str())).collect();
    }

    let dir = paths::images_dir().join(game.id.to_string());
    std::fs::create_dir_all(&dir)?;
    let mut assets = steam_assets(appid).await;
    if let Some(h) = d["header_image"].as_str() { assets.header.insert(0, h.to_string()); }

    let mut cover_urls = assets.cover.clone();
    if !sgdb_key.is_empty() { cover_urls.extend(sgdb(sgdb_key, "grids", Some(appid), &game.title, "?dimensions=600x900").await); }
    if let Some(p) = fetch_first(&cover_urls, &dir.join("cover")).await { game.cover = p.to_string_lossy().into(); }
    if let Some(p) = fetch_first(&assets.hero, &dir.join("hero")).await { game.hero = p.to_string_lossy().into(); }
    if game.hero.is_empty() {
        if let Some(p) = fetch_first(&assets.header, &dir.join("hero")).await { game.hero = p.to_string_lossy().into(); }
    }
    if let Some(p) = fetch_first(&assets.logo, &dir.join("logo")).await { game.logo = p.to_string_lossy().into(); }
    if game.cover.is_empty() {
        if let Some(p) = fetch_first(&assets.header, &dir.join("cover")).await { game.cover = p.to_string_lossy().into(); }
    }
    if let Some(t) = protondb_tier(appid).await { game.protondb_tier = t; }
    game.metadata_source = "steam".into();
    Ok(())
}

/// Art-only fallback for games Steam doesn't sell (needs a SteamGridDB key).
pub async fn apply_sgdb_only(game: &mut Game, key: &str) -> Result<bool> {
    if key.is_empty() { return Ok(false); }
    let dir = paths::images_dir().join(game.id.to_string());
    std::fs::create_dir_all(&dir)?;
    let covers = sgdb(key, "grids", None, &game.title, "?dimensions=600x900").await;
    let heroes = sgdb(key, "heroes", None, &game.title, "").await;
    let logos = sgdb(key, "logos", None, &game.title, "").await;
    let mut any = false;
    if let Some(p) = fetch_first(&covers, &dir.join("cover")).await { game.cover = p.to_string_lossy().into(); any = true; }
    if let Some(p) = fetch_first(&heroes, &dir.join("hero")).await { game.hero = p.to_string_lossy().into(); any = true; }
    if let Some(p) = fetch_first(&logos, &dir.join("logo")).await { game.logo = p.to_string_lossy().into(); any = true; }
    if any { game.metadata_source = "steamgriddb".into(); }
    Ok(any)
}

/// Copy a user-chosen image in as cover/hero/logo.
pub fn set_custom_art(game: &mut Game, kind: &str, src: &Path) -> Result<()> {
    let dir = paths::images_dir().join(game.id.to_string());
    std::fs::create_dir_all(&dir)?;
    let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into());
    let stamp = chrono::Utc::now().timestamp();
    let dest = dir.join(format!("{kind}-custom-{stamp}.{ext}"));
    std::fs::copy(src, &dest)?;
    let v = dest.to_string_lossy().to_string();
    match kind {
        "cover" => game.cover = v,
        "hero" => game.hero = v,
        "logo" => game.logo = v,
        "icon" => game.icon = v,
        _ => return msg("Unknown art type"),
    }
    Ok(())
}

fn html_unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&amp;", "&").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">")
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    #[ignore]
    async fn live_match() {
        for t in ["Disco Elysium - The Final Cut", "The Witcher 3 Wild Hunt", "Hades", "Hollow Knight", "Stray", "Cyberpunk 2077 Ultimate Edition", "Baldurs Gate 3"] {
            println!("{t:40} -> {:?}", super::auto_match(t).await.unwrap().map(|h| (h.id, h.name, (h.score * 100.0).round())));
        }
        println!("GOG: {:?}", super::search_gog("Witcher 3").await.unwrap().into_iter().take(2).map(|h| (h.id, h.name, h.year)).collect::<Vec<_>>());
        println!("VNDB: {:?}", super::search_vndb("Steins;Gate").await.unwrap().into_iter().take(2).map(|h| (h.id, h.name, h.year)).collect::<Vec<_>>());
        let tmp = std::env::temp_dir().join("kestrel-meta-test");
        std::env::set_var("XDG_DATA_HOME", &tmp);
        let mut g = crate::models::Game::new("x", crate::models::GameKind::Windows, "", "");
        g.id = 990001;
        super::apply_gog(&mut g, "1640424747").await.unwrap();
        println!("GOG apply: {} | {} | {:?} | cover={} hero={} logo={}\n  {}", g.developer, g.release_date, g.genres, !g.cover.is_empty(), !g.hero.is_empty(), !g.logo.is_empty(), &g.description[..120.min(g.description.len())]);
        let mut g = crate::models::Game::new("y", crate::models::GameKind::Windows, "", "");
        g.id = 990002;
        super::apply_vndb(&mut g, "v2002").await.unwrap();
        println!("VNDB apply: {} | {} | {:?} | cover={} hero={}\n  {}", g.developer, g.release_date, g.genres, !g.cover.is_empty(), !g.hero.is_empty(), &g.description[..120.min(g.description.len())]);
        let _ = std::fs::remove_dir_all(tmp);
    }
}

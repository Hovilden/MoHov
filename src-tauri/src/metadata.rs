use crate::models::{
    AppSettings, CastMember, Episode, MediaItem, MediaKind, OnlineDetail, OnlineSearchResult,
    ProviderEpisode, ScanProgress,
};
use crate::util::{similarity, unix_now, write_atomic};
use reqwest::blocking::Client;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::time::Duration;

const USER_AGENT: &str = "MoHov/1.0 (Windows; biblioteca multimedia local)";

fn http_client() -> Result<Client, String> {
    Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(25))
        .connect_timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| format!("No se pudo iniciar el cliente HTTP: {e}"))
}

fn value_str(v: &Value, key: &str) -> Option<String> {
    match v.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn value_f64(v: &Value, key: &str) -> Option<f64> {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn value_str_list(v: &Value, keys: &[&str]) -> Vec<String> {
    for key in keys {
        if let Some(arr) = v.get(*key).and_then(|x| x.as_array()) {
            let out: Vec<String> = arr
                .iter()
                .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect();
            if !out.is_empty() {
                return out;
            }
        }
        if let Some(s) = v.get(*key).and_then(|x| x.as_str()) {
            let out: Vec<String> = s.split('|').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
            if !out.is_empty() {
                return out;
            }
        }
    }
    Vec::new()
}

pub(crate) fn parse_year_from_text(s: &str) -> Option<i32> {
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 4 {
        if let Ok(y) = digits[..4].parse::<i32>() {
            if (1880..=2100).contains(&y) {
                return Some(y);
            }
        }
    }
    let re = regex::Regex::new(r"(19|20)\d{2}").ok()?;
    re.find(s).and_then(|m| m.as_str().parse::<i32>().ok())
}

fn parse_runtime_min(v: &Value, key: &str) -> Option<i32> {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_i64().map(|x| x as i32).filter(|x| *x > 0),
        Some(Value::String(s)) => {
            let re = regex::Regex::new(r"\d+").ok()?;
            re.find(s).and_then(|m| m.as_str().parse::<i32>().ok()).filter(|x| *x > 0)
        }
        _ => None,
    }
}

fn metahub(kind: &str, id: &str) -> String {
    format!("https://images.metahub.space/{kind}/medium/{id}/img")
}

// ───────────────────────── Cinemeta (Stremio) ─────────────────────────

pub fn search_online(query: &str, kind: Option<&str>) -> Result<Vec<OnlineSearchResult>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let client = http_client()?;
    search_online_with(&client, q, kind)
}

fn search_online_with(client: &Client, query: &str, kind: Option<&str>) -> Result<Vec<OnlineSearchResult>, String> {
    let kinds: Vec<&str> = match kind {
        Some("movie") | Some("movies") => vec!["movie"],
        Some("series") | Some("tv") => vec!["series"],
        _ => vec!["movie", "series"],
    };
    let mut out: Vec<OnlineSearchResult> = Vec::new();
    let mut last_err = String::new();
    for k in kinds {
        let url = format!(
            "https://v3-cinemeta.strem.io/catalog/{}/top/search={}.json",
            k,
            urlencoding::encode(query)
        );
        let resp = match client.get(&url).send() {
            Ok(r) => r,
            Err(err) => {
                last_err = format!("No se pudo consultar el catálogo en línea: {err}");
                continue;
            }
        };
        if !resp.status().is_success() {
            last_err = format!("El catálogo en línea respondió HTTP {}", resp.status());
            continue;
        }
        let body: Value = match resp.json() {
            Ok(v) => v,
            Err(err) => {
                last_err = format!("Respuesta inválida del catálogo en línea: {err}");
                continue;
            }
        };
        let Some(metas) = body.get("metas").and_then(|m| m.as_array()) else { continue };
        let mut count = 0usize;
        for meta in metas {
            let Some(id) = value_str(meta, "id") else { continue };
            if !id.starts_with("tt") {
                continue;
            }
            let Some(name) = value_str(meta, "name") else { continue };
            let year = value_str(meta, "releaseInfo").and_then(|s| parse_year_from_text(&s));
            let poster = value_str(meta, "poster").map(|p| p.replace("/small/", "/medium/"));
            let backdrop = value_str(meta, "background").map(|p| p.replace("/small/", "/medium/"));
            out.push(OnlineSearchResult {
                id,
                kind: k.to_string(),
                title: name,
                year: year.map(|y| y.to_string()),
                poster,
                backdrop,
            });
            count += 1;
            if count >= 10 {
                break;
            }
        }
    }
    if out.is_empty() && !last_err.is_empty() {
        Err(last_err)
    } else {
        Ok(out)
    }
}

fn cinemeta_meta(client: &Client, kind: &str, id: &str) -> Result<Value, String> {
    let kind = if kind == "movie" || kind == "movies" { "movie" } else { "series" };
    let url = format!("https://v3-cinemeta.strem.io/meta/{kind}/{id}.json");
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| format!("No se pudo consultar Cinemeta: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Cinemeta respondió HTTP {}", resp.status()));
    }
    let body: Value = resp.json().map_err(|e| format!("Respuesta inválida de Cinemeta: {e}"))?;
    body.get("meta").cloned().ok_or_else(|| "Cinemeta no devolvió metadatos".to_string())
}

fn cinemeta_to_detail(meta: &Value, kind: &str, id: &str) -> OnlineDetail {
    let title = value_str(meta, "name").unwrap_or_else(|| id.to_string());
    let year = value_str(meta, "year")
        .and_then(|s| parse_year_from_text(&s))
        .or_else(|| value_str(meta, "releaseInfo").and_then(|s| parse_year_from_text(&s)));
    let genres = value_str_list(meta, &["genres", "genre"]);
    let cast = value_str_list(meta, &["cast"]);
    let overview = value_str(meta, "description");
    let rating = value_f64(meta, "imdbRating").map(|r| r as f32);
    let runtime_min = parse_runtime_min(meta, "runtime");
    OnlineDetail {
        id: id.to_string(),
        kind: kind.to_string(),
        title,
        year: year.map(|y| y.to_string()),
        overview,
        poster: Some(metahub("poster", id)),
        backdrop: Some(metahub("background", id)),
        logo: Some(metahub("logo", id)),
        genres,
        rating,
        runtime_min,
        cast,
    }
}

pub fn get_online_detail(id: &str, kind: &str) -> Result<OnlineDetail, String> {
    let client = http_client()?;
    let meta = cinemeta_meta(&client, kind, id)?;
    Ok(cinemeta_to_detail(&meta, if kind.starts_with("ser") { "series" } else { "movie" }, id))
}

pub fn apply_online_match(
    client: &Client,
    item: &mut MediaItem,
    online_id: &str,
    online_kind: &str,
    images_dir: &Path,
) -> Result<(), String> {
    let meta = cinemeta_meta(client, online_kind, online_id)?;
    let parsed = parse_cinemeta_meta(&meta, online_kind, online_id)?;
    apply_metadata(item, parsed, images_dir, client);
    Ok(())
}

// ───────────────────────── Metadatos normalizados ─────────────────────────

#[derive(Clone, Debug, Default)]
struct FetchedMetadata {
    source: String,
    title: String,
    original_title: Option<String>,
    year: Option<i32>,
    overview: Option<String>,
    tagline: Option<String>,
    rating: Option<f32>,
    content_rating: Option<String>,
    runtime_min: Option<i32>,
    genres: Vec<String>,
    cast: Vec<CastMember>,
    directors: Vec<String>,
    studios: Vec<String>,
    provider_ids: BTreeMap<String, String>,
    poster_url: Option<String>,
    backdrop_url: Option<String>,
    logo_url: Option<String>,
}

fn parse_cinemeta_meta(meta: &Value, kind: &str, id: &str) -> Result<FetchedMetadata, String> {
    let _ = kind;
    let title = value_str(meta, "name").ok_or_else(|| "El resultado en línea no tiene título".to_string())?;
    let year = value_str(meta, "year")
        .and_then(|s| parse_year_from_text(&s))
        .or_else(|| value_str(meta, "releaseInfo").and_then(|s| parse_year_from_text(&s)))
        .or_else(|| value_str(meta, "released").and_then(|s| parse_year_from_text(&s)));
    let overview = value_str(meta, "description");
    let rating = value_f64(meta, "imdbRating").map(|r| ((r as f32) * 10.0).round() / 10.0);
    let runtime_min = parse_runtime_min(meta, "runtime");
    let genres = value_str_list(meta, &["genres", "genre"]);
    let cast: Vec<CastMember> = value_str_list(meta, &["cast"])
        .into_iter()
        .take(12)
        .map(|name| CastMember { name, role: String::new(), photo: None })
        .collect();
    let directors = value_str_list(meta, &["director"]);
    let studios = value_str_list(meta, &["studio", "network"]);
    let mut provider_ids = BTreeMap::new();
    provider_ids.insert("imdb".into(), id.to_string());
    if let Some(tmdb) = value_str(meta, "moviedb_id") {
        provider_ids.insert("tmdb".into(), tmdb);
    }
    if let Some(tvdb) = value_str(meta, "tvdb_id") {
        provider_ids.insert("tvdb".into(), tvdb);
    }
    let poster_url = Some(metahub("poster", id));
    let backdrop_url = Some(metahub("background", id));
    let logo_url = Some(metahub("logo", id));
    Ok(FetchedMetadata {
        source: "cinemeta".into(),
        title,
        original_title: None,
        year,
        overview,
        tagline: None,
        rating,
        content_rating: None,
        runtime_min,
        genres,
        cast,
        directors,
        studios,
        provider_ids,
        poster_url,
        backdrop_url,
        logo_url,
    })
}

fn score_candidate(query_title: &str, query_year: Option<i32>, cand_title: &str, cand_year: Option<i32>) -> f64 {
    let mut score = similarity(query_title, cand_title) * 100.0;
    if let (Some(a), Some(b)) = (query_year, cand_year) {
        let diff = (a - b).abs();
        if diff == 0 {
            score += 22.0;
        } else if diff == 1 {
            score += 8.0;
        } else if diff > 3 {
            score -= 25.0;
        } else {
            score -= 6.0;
        }
    } else if let Some(y) = cand_year {
        // Sin año en el archivo, favorecer títulos más recientes solo levemente.
        score += (y as f64 - 2000.0).min(30.0) * 0.08;
    }
    score
}

fn fetch_cinemeta_for_item(client: &Client, item: &MediaItem) -> Result<FetchedMetadata, String> {
    let kind = match item.kind {
        MediaKind::Movie => "movie",
        MediaKind::Series => "series",
    };
    if let Some(imdb) = item.provider_ids.get("imdb").filter(|s| s.starts_with("tt")) {
        if let Ok(meta) = cinemeta_meta(client, kind, imdb) {
            return parse_cinemeta_meta(&meta, kind, imdb);
        }
    }
    let results = search_online_with(client, &item.title, Some(kind))?;
    let mut best: Option<(f64, &OnlineSearchResult)> = None;
    for r in &results {
        let cand_year = r.year.as_ref().and_then(|y| parse_year_from_text(y));
        let score = score_candidate(&item.title, item.year, &r.title, cand_year);
        if best.as_ref().map_or(true, |(s, _)| score > *s) {
            best = Some((score, r));
        }
    }
    let Some((score, best)) = best else {
        return Err(format!("Sin coincidencias en línea para «{}»", item.title));
    };
    if score < 45.0 {
        return Err(format!("La mejor coincidencia para «{}» no es suficientemente fiable ({:.0})", item.title, score));
    }
    let meta = cinemeta_meta(client, &best.kind, &best.id)?;
    parse_cinemeta_meta(&meta, &best.kind, &best.id)
}

// ───────────────────────── TMDB (opcional, metadatos en español) ─────────────────────────

fn tmdb_get(client: &Client, api_key: &str, path: &str, query: &[(&str, String)]) -> Result<Value, String> {
    let key = api_key.trim();
    let url = format!("https://api.themoviedb.org/3{path}");
    let mut req = client.get(&url);
    let is_bearer = key.starts_with("eyJ");
    if is_bearer {
        req = req.bearer_auth(key);
        let owned: Vec<(String, String)> = query.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        req = req.query(&owned);
    } else {
        let mut owned: Vec<(String, String)> = query.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        owned.push(("api_key".into(), key.to_string()));
        req = req.query(&owned);
    }
    let resp = req.send().map_err(|e| format!("TMDB: error de red: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("TMDB respondió HTTP {}", status));
    }
    resp.json::<Value>().map_err(|e| format!("TMDB: respuesta inválida: {e}"))
}

fn tmdb_fetch(client: &Client, item: &MediaItem, settings: &AppSettings) -> Result<FetchedMetadata, String> {
    let key = settings.tmdb_api_key.trim();
    if key.is_empty() {
        return Err("Sin clave de TMDB".into());
    }
    let lang = if settings.metadata_language.trim().is_empty() { "es-MX" } else { settings.metadata_language.trim() };
    let (search_path, detail_path, _kind_key) = match item.kind {
        MediaKind::Movie => ("/search/movie", "/movie/{}", "movie"),
        MediaKind::Series => ("/search/tv", "/tv/{}", "tv"),
    };
    let mut params: Vec<(&str, String)> = vec![("query", item.title.clone()), ("language", lang.to_string()), ("include_adult", "false".into())];
    if let Some(y) = item.year {
        let key_name = if item.kind == MediaKind::Movie { "year" } else { "first_air_date_year" };
        params.push((key_name, y.to_string()));
    }
    let search = tmdb_get(client, key, search_path, &params)?;
    let results = search.get("results").and_then(|r| r.as_array()).cloned().unwrap_or_default();
    let title_key = if item.kind == MediaKind::Movie { "title" } else { "name" };
    let date_key = if item.kind == MediaKind::Movie { "release_date" } else { "first_air_date" };
    let mut best: Option<(f64, i64)> = None;
    for r in &results {
        let Some(id) = r.get("id").and_then(|v| v.as_i64()) else { continue };
        let title = value_str(r, title_key).or_else(|| value_str(r, "original_title")).unwrap_or_default();
        let year = value_str(r, date_key).and_then(|s| parse_year_from_text(&s));
        let score = score_candidate(&item.title, item.year, &title, year);
        if best.as_ref().map_or(true, |(s, _)| score > *s) {
            best = Some((score, id));
        }
    }
    let Some((score, tmdb_id)) = best else {
        return Err(format!("TMDB no encontró coincidencias para «{}»", item.title));
    };
    if score < 45.0 {
        return Err(format!("La coincidencia de TMDB para «{}» no es fiable", item.title));
    }
    let append = if item.kind == MediaKind::Movie {
        "credits,external_ids,release_dates"
    } else {
        "credits,external_ids,content_ratings"
    };
    let detail = tmdb_get(
        client,
        key,
        &detail_path.replace("{}", &tmdb_id.to_string()),
        &[("language", lang.to_string()), ("append_to_response", append.to_string())],
    )?;
    let title = value_str(&detail, title_key).ok_or_else(|| "TMDB no devolvió título".to_string())?;
    let original_title = value_str(&detail, if item.kind == MediaKind::Movie { "original_title" } else { "original_name" });
    let year = value_str(&detail, date_key).and_then(|s| parse_year_from_text(&s));
    let overview = value_str(&detail, "overview");
    let tagline = value_str(&detail, "tagline");
    let rating = value_f64(&detail, "vote_average").map(|r| ((r as f32) * 10.0).round() / 10.0).filter(|r| *r > 0.0);
    let runtime_min = match item.kind {
        MediaKind::Movie => detail.get("runtime").and_then(|v| v.as_i64()).map(|v| v as i32).filter(|v| *v > 0),
        MediaKind::Series => detail
            .get("episode_run_time")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .filter(|v| *v > 0),
    };
    let genres: Vec<String> = detail
        .get("genres")
        .and_then(|g| g.as_array())
        .map(|arr| arr.iter().filter_map(|g| value_str(g, "name")).collect())
        .unwrap_or_default();
    let mut cast = Vec::new();
    if let Some(arr) = detail.get("credits").and_then(|c| c.get("cast")).and_then(|c| c.as_array()) {
        for c in arr.iter().take(12) {
            if let Some(name) = value_str(c, "name") {
                let photo = value_str(c, "profile_path").map(|p| format!("https://image.tmdb.org/t/p/w185{p}"));
                cast.push(CastMember { name, role: value_str(c, "character").unwrap_or_default(), photo });
            }
        }
    }
    let mut directors: Vec<String> = Vec::new();
    if item.kind == MediaKind::Movie {
        if let Some(crew) = detail.get("credits").and_then(|c| c.get("crew")).and_then(|c| c.as_array()) {
            for c in crew {
                if value_str(c, "job").as_deref() == Some("Director") {
                    if let Some(name) = value_str(c, "name") {
                        if !directors.iter().any(|x| x.eq_ignore_ascii_case(&name)) {
                            directors.push(name);
                        }
                    }
                }
            }
        }
    } else if let Some(created) = detail.get("created_by").and_then(|c| c.as_array()) {
        for c in created {
            if let Some(name) = value_str(c, "name") {
                directors.push(name);
            }
        }
    }
    let mut studios: Vec<String> = Vec::new();
    for key_name in ["production_companies", "networks"] {
        if let Some(arr) = detail.get(key_name).and_then(|c| c.as_array()) {
            for c in arr {
                if let Some(name) = value_str(c, "name") {
                    if !studios.iter().any(|x| x.eq_ignore_ascii_case(&name)) {
                        studios.push(name);
                    }
                }
            }
        }
    }
    // Clasificación por edades (AR, MX, ES, US)
    let mut content_rating: Option<String> = None;
    if let Some(results) = detail.get("results").and_then(|r| r.as_array()) {
        for country in ["AR", "MX", "ES", "US"] {
            if let Some(entry) = results.iter().find(|r| value_str(r, "iso_3166_1").as_deref() == Some(country)) {
                if let Some(releases) = entry.get("release_dates").and_then(|r| r.as_array()) {
                    for rel in releases {
                        if let Some(cert) = value_str(rel, "certification") {
                            content_rating = Some(cert);
                            break;
                        }
                    }
                }
            }
            if content_rating.is_some() {
                break;
            }
        }
    }
    if content_rating.is_none() {
        if let Some(results) = detail.get("results").and_then(|r| r.as_array()) {
            for country in ["AR", "MX", "ES", "US"] {
                if let Some(entry) = results.iter().find(|r| value_str(r, "iso_3166_1").as_deref() == Some(country)) {
                    if let Some(rate) = value_str(entry, "rating") {
                        content_rating = Some(rate);
                        break;
                    }
                }
            }
        }
    }
    let mut provider_ids = BTreeMap::new();
    provider_ids.insert("tmdb".into(), tmdb_id.to_string());
    if let Some(imdb) = detail
        .get("external_ids")
        .and_then(|e| e.get("imdb_id"))
        .and_then(|v| v.as_str())
        .or_else(|| detail.get("imdb_id").and_then(|v| v.as_str()))
    {
        if !imdb.is_empty() {
            provider_ids.insert("imdb".into(), imdb.to_string());
        }
    }
    if let Some(tvdb) = detail.get("external_ids").and_then(|e| e.get("tvdb_id")).and_then(|v| v.as_i64()) {
        provider_ids.insert("tvdb".into(), tvdb.to_string());
    }
    let poster_url = value_str(&detail, "poster_path").map(|p| format!("https://image.tmdb.org/t/p/w780{p}"));
    let backdrop_url = value_str(&detail, "backdrop_path").map(|p| format!("https://image.tmdb.org/t/p/w1280{p}"));
    let mut logo_url: Option<String> = None;
    if let Some(logos) = detail.get("images").and_then(|i| i.get("logos")).and_then(|i| i.as_array()) {
        let pick = logos
            .iter()
            .find(|l| value_str(l, "iso_639_1").as_deref() == Some("es"))
            .or_else(|| logos.iter().find(|l| value_str(l, "iso_639_1").as_deref() == Some("en")))
            .or_else(|| logos.first());
        if let Some(l) = pick {
            if let Some(file) = value_str(l, "file_path") {
                logo_url = Some(format!("https://image.tmdb.org/t/p/w500{file}"));
            }
        }
    }
    Ok(FetchedMetadata {
        source: "tmdb".into(),
        title,
        original_title,
        year,
        overview,
        tagline,
        rating,
        content_rating,
        runtime_min,
        genres,
        cast,
        directors,
        studios,
        provider_ids,
        poster_url,
        backdrop_url,
        logo_url,
    })
}

// ───────────────────────── TVmaze (respaldo para series) ─────────────────────────

fn tvmaze_fetch(client: &Client, item: &MediaItem) -> Result<FetchedMetadata, String> {
    let url = "https://api.tvmaze.com/search/shows";
    let resp = client
        .get(url)
        .query(&[("q", item.title.as_str())])
        .send()
        .map_err(|e| format!("TVmaze: error de red: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("TVmaze respondió HTTP {}", resp.status()));
    }
    let arr: Vec<Value> = resp.json().map_err(|e| format!("TVmaze: respuesta inválida: {e}"))?;
    let mut best: Option<(f64, &Value)> = None;
    for entry in &arr {
        let Some(show) = entry.get("show") else { continue };
        let name = value_str(show, "name").unwrap_or_default();
        let year = value_str(show, "premiered").and_then(|s| parse_year_from_text(&s));
        let score = score_candidate(&item.title, item.year, &name, year);
        if best.as_ref().map_or(true, |(s, _)| score > *s) {
            best = Some((score, show));
        }
    }
    let Some((score, show)) = best else {
        return Err(format!("TVmaze no encontró «{}»", item.title));
    };
    if score < 55.0 {
        return Err("La coincidencia de TVmaze no es fiable".into());
    }
    let title = value_str(show, "name").unwrap_or_else(|| item.title.clone());
    let overview = value_str(show, "summary").map(|s| {
        let tag = regex::Regex::new(r"<[^>]+>").unwrap();
        crate::util::xml_unescape(&tag.replace_all(&s, " ").to_string())
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    });
    // summary viene con entidades HTML; el unescape de xml cubre las más comunes.
    let genres = value_str_list(show, &["genres"]);
    let rating = value_f64(show.get("rating").unwrap_or(&Value::Null), "average").map(|r| (r as f32 * 10.0).round() / 10.0);
    let runtime_min = value_f64(show, "averageRuntime")
        .or_else(|| value_f64(show, "runtime"))
        .map(|r| r as i32)
        .filter(|r| *r > 0);
    let year = value_str(show, "premiered").and_then(|s| parse_year_from_text(&s));
    let poster_url = show.get("image").and_then(|i| value_str(i, "original")).or_else(|| show.get("image").and_then(|i| value_str(i, "medium")));
    let mut provider_ids = BTreeMap::new();
    if let Some(ext) = show.get("externals") {
        if let Some(imdb) = value_str(ext, "imdb") {
            provider_ids.insert("imdb".into(), imdb);
        }
        if let Some(tvdb) = ext.get("thetvdb").and_then(|v| v.as_i64()) {
            provider_ids.insert("tvdb".into(), tvdb.to_string());
        }
    }
    Ok(FetchedMetadata {
        source: "tvmaze".into(),
        title,
        original_title: None,
        year,
        overview,
        tagline: None,
        rating,
        content_rating: None,
        runtime_min,
        genres,
        cast: Vec::new(),
        directors: Vec::new(),
        studios: Vec::new(),
        provider_ids,
        poster_url,
        backdrop_url: None,
        logo_url: None,
    })
}

// ───────────────────────── Descarga de imágenes ─────────────────────────

pub(crate) fn download_image(client: &Client, url: &str, images_dir: &Path, item_id: &str, name: &str) -> Option<String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return None;
    }
    let resp = client.get(url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    if !content_type.starts_with("image/") && !content_type.contains("octet-stream") && !content_type.is_empty() {
        return None;
    }
    let bytes = resp.bytes().ok()?;
    if bytes.len() < 600 || bytes.len() > 30 * 1024 * 1024 {
        return None;
    }
    let ext = if content_type.contains("png") {
        "png"
    } else if content_type.contains("webp") {
        "webp"
    } else {
        "jpg"
    };
    let dir = images_dir.join(item_id);
    fs::create_dir_all(&dir).ok()?;
    let dest = dir.join(format!("{name}.{ext}"));
    if let Ok(rd) = fs::read_dir(&dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.file_stem().and_then(|s| s.to_str()) == Some(name) && p != dest {
                let _ = fs::remove_file(p);
            }
        }
    }
    fs::write(&dest, &bytes).ok()?;
    Some(dest.to_string_lossy().to_string())
}

fn normalize_person_name(name: &str) -> String {
    crate::util::normalize_title(name).replace(' ', "")
}

/// Obtiene las fotos del reparto de una serie desde TVmaze (sin clave de API).
/// Se usa como refuerzo cuando los metadatos vienen de Cinemeta u otra fuente sin imágenes.
fn tvmaze_cast_photos(client: &Client, title: &str, year: Option<i32>) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let Ok(resp) = client
        .get("https://api.tvmaze.com/search/shows")
        .query(&[("q", title)])
        .send()
    else {
        return out;
    };
    if !resp.status().is_success() {
        return out;
    }
    let Ok(arr) = resp.json::<Vec<Value>>() else {
        return out;
    };
    let mut best: Option<(f64, i64)> = None;
    for entry in &arr {
        let Some(show) = entry.get("show") else { continue };
        let Some(id) = show.get("id").and_then(|v| v.as_i64()) else { continue };
        let name = value_str(show, "name").unwrap_or_default();
        let premiered = value_str(show, "premiered").and_then(|s| parse_year_from_text(&s));
        let score = score_candidate(title, year, &name, premiered);
        if best.as_ref().map_or(true, |(s, _)| score > *s) {
            best = Some((score, id));
        }
    }
    let Some((score, show_id)) = best else { return out };
    if score < 55.0 {
        return out;
    }
    let Ok(resp) = client.get(format!("https://api.tvmaze.com/shows/{show_id}/cast")).send() else {
        return out;
    };
    if !resp.status().is_success() {
        return out;
    }
    let Ok(list) = resp.json::<Vec<Value>>() else {
        return out;
    };
    for entry in &list {
        let Some(person) = entry.get("person") else { continue };
        let Some(name) = value_str(person, "name") else { continue };
        let url = person
            .get("image")
            .and_then(|img| value_str(img, "medium").or_else(|| value_str(img, "original")));
        if let Some(url) = url {
            out.entry(normalize_person_name(&name)).or_insert(url);
        }
    }
    out
}

fn apply_metadata(item: &mut MediaItem, meta: FetchedMetadata, images_dir: &Path, client: &Client) {
    let now = unix_now();
    item.title = meta.title;
    if meta.original_title.is_some() {
        item.original_title = meta.original_title;
    }
    if meta.year.is_some() {
        item.year = meta.year;
    }
    if meta.overview.is_some() {
        item.overview = meta.overview;
    }
    if meta.tagline.is_some() {
        item.tagline = meta.tagline;
    }
    if meta.rating.is_some() {
        item.rating = meta.rating;
    }
    if meta.content_rating.is_some() {
        item.content_rating = meta.content_rating;
    }
    if meta.runtime_min.is_some() {
        item.runtime_min = meta.runtime_min;
    }
    if !meta.genres.is_empty() {
        item.genres = meta.genres;
    }
    if !meta.cast.is_empty() {
        // Las fotos de actores de TMDB llegan como URL temporal; se descargan a la caché local.
        let people_dir = people_cache_dir(images_dir);
        let mut cast = meta.cast;
        // Series sin TMDB: TVmaze aporta fotos del reparto cuando están disponibles.
        let tvmaze_photos = if item.kind == MediaKind::Series && cast.iter().any(|c| c.photo.is_none()) {
            tvmaze_cast_photos(client, &item.title, item.year)
        } else {
            HashMap::new()
        };
        for member in &mut cast {
            if member.photo.is_none() {
                if let Some(url) = tvmaze_photos.get(&normalize_person_name(&member.name)) {
                    member.photo = Some(url.clone());
                }
            }
            if let Some(url) = member.photo.clone() {
                if url.starts_with("http") {
                    let pid = crate::util::stable_id("pp", &member.name.to_lowercase());
                    member.photo = download_image(client, &url, &people_dir, &pid, "photo");
                }
            }
        }
        item.cast = cast;
    }
    if !meta.directors.is_empty() {
        item.directors = meta.directors;
    }
    if !meta.studios.is_empty() {
        item.studios = meta.studios;
    }
    for (k, v) in meta.provider_ids {
        item.provider_ids.insert(k, v);
    }
    if let Some(url) = &meta.poster_url {
        if let Some(path) = download_image(client, url, images_dir, &item.id, "poster") {
            item.poster = Some(path);
        }
    }
    if let Some(url) = &meta.backdrop_url {
        if let Some(path) = download_image(client, url, images_dir, &item.id, "backdrop") {
            item.backdrop = Some(path);
        }
    }
    if let Some(url) = &meta.logo_url {
        if let Some(path) = download_image(client, url, images_dir, &item.id, "logo") {
            item.logo = Some(path);
        }
    }
    item.metadata_source = meta.source;
    item.metadata_updated_at = Some(now);
    item.updated_at = now;
}

fn fetch_best_metadata(client: &Client, item: &MediaItem, settings: &AppSettings) -> Result<FetchedMetadata, String> {
    let mut errors: Vec<String> = Vec::new();
    if !settings.tmdb_api_key.trim().is_empty() {
        match tmdb_fetch(client, item, settings) {
            Ok(m) => return Ok(m),
            Err(e) => errors.push(e),
        }
    }
    match fetch_cinemeta_for_item(client, item) {
        Ok(m) => return Ok(m),
        Err(e) => errors.push(e),
    }
    if item.kind == MediaKind::Series {
        if let Ok(m) = tvmaze_fetch(client, item) {
            return Ok(m);
        }
    }
    Err(if errors.is_empty() { "Sin proveedor disponible".into() } else { errors.join(" · ") })
}

fn needs_metadata(item: &MediaItem) -> bool {
    let src = item.metadata_source.as_str();
    src.is_empty() || src == "local" || src == "none"
}

fn needs_art(item: &MediaItem) -> bool {
    item.poster.is_none() || item.backdrop.is_none()
}

pub fn people_cache_dir(images_dir: &Path) -> std::path::PathBuf {
    images_dir
        .parent()
        .map(|p| p.join("people"))
        .unwrap_or_else(|| images_dir.join("people"))
}

// ───────────────────────── Remapeo de episodios por número absoluto ─────────────────────────

/// Detecta numeración correlativa global dentro de una única carpeta de temporada
/// (p. ej. 224 archivos «Serie - 001» … «- 224» en «Season 1»). En ese caso los
/// números de archivo son el número absoluto de episodio, no temporada/episodio.
pub fn is_absolute_episode_numbering(episodes: &[Episode]) -> bool {
    if episodes.len() < 60 {
        return false;
    }
    if episodes.iter().any(|e| e.season != 1) {
        return false;
    }
    let mut nums: Vec<i32> = episodes.iter().map(|e| e.episode).collect();
    nums.sort_unstable();
    let unique = {
        let mut n = nums.clone();
        n.dedup();
        n.len() == nums.len()
    };
    unique && nums.first() == Some(&1) && nums.last().copied().unwrap_or(0) >= 50
        && nums.windows(2).all(|w| w[1] == w[0] + 1)
}

pub fn episode_cache_key(item: &MediaItem) -> String {
    item.provider_ids
        .get("imdb")
        .filter(|v| v.starts_with("tt"))
        .cloned()
        .unwrap_or_else(|| item.id.clone())
}

pub fn load_episode_cache(path: &Path) -> HashMap<String, Vec<ProviderEpisode>> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_episode_cache(path: &Path, cache: &HashMap<String, Vec<ProviderEpisode>>) -> Result<(), String> {
    let raw = serde_json::to_vec(cache).map_err(|e| e.to_string())?;
    write_atomic(path, &raw)
}

/// Descarga como caché temporal la imagen de un episodio desde el proveedor de
/// metadatos (Cinemeta/Metahub o TVmaze). Se usa cuando no hay miniatura local ni
/// se pudo extraer un fotograma del video (p. ej. peticiones de la app Android).
pub fn download_provider_episode_still(
    episode_cache_file: &Path,
    stills_dir: &Path,
    item: &crate::models::MediaItem,
    season: i32,
    episode: i32,
    episode_id: &str,
) -> Option<String> {
    let client = http_client().ok()?;
    let key = episode_cache_key(item);
    let mut cache = load_episode_cache(episode_cache_file);
    let mut list = cache
        .get(&key)
        .or_else(|| cache.get(&item.id))
        .cloned()
        .unwrap_or_default();
    let has_image = list
        .iter()
        .any(|p| p.image.as_deref().map(|u| u.starts_with("http")).unwrap_or(false));
    if !has_image {
        if let Ok(fetched) = fetch_series_provider_episodes(&client, item) {
            if fetched
                .iter()
                .any(|p| p.image.as_deref().map(|u| u.starts_with("http")).unwrap_or(false))
            {
                cache.insert(key, fetched.clone());
                cache.insert(item.id.clone(), fetched.clone());
                let _ = save_episode_cache(episode_cache_file, &cache);
                list = fetched;
            }
        }
    }
    let pe = list.iter().find(|p| p.season == season && p.episode == episode)?;
    let url = pe.image.as_deref().filter(|u| u.starts_with("http"))?;
    download_image(&client, url, stills_dir, episode_id, "still")
}

fn is_generic_episode_title(title: &str) -> bool {
    let t = title.trim().to_lowercase();
    if t.is_empty() {
        return true;
    }
    let prefixes = ["episodio ", "episode ", "capítulo ", "capitulo ", "ep ", "cap "];
    prefixes.iter().any(|p| t.starts_with(p))
        && t.chars().last().map(|c| c.is_ascii_digit()).unwrap_or(false)
}

fn provider_episodes_from_cinemeta(meta: &Value) -> Vec<ProviderEpisode> {
    let mut out: Vec<ProviderEpisode> = Vec::new();
    let Some(videos) = meta.get("videos").and_then(|v| v.as_array()) else {
        return out;
    };
    for v in videos {
        let season = v.get("season").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let episode = v.get("episode").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        if season <= 0 || episode <= 0 {
            continue;
        }
        let name = value_str(v, "name")
            .or_else(|| value_str(v, "title"))
            .unwrap_or_default();
        let overview = value_str(v, "overview").or_else(|| value_str(v, "description"));
        let image = value_str(v, "thumbnail").filter(|u| u.starts_with("http"));
        out.push(ProviderEpisode { season, episode, name, overview, image });
    }
    out.sort_by_key(|e| (e.season, e.episode));
    out.dedup_by_key(|e| (e.season, e.episode));
    out
}

fn tvmaze_provider_episodes(client: &Client, item: &MediaItem) -> Result<Vec<ProviderEpisode>, String> {
    let resp = client
        .get("https://api.tvmaze.com/search/shows")
        .query(&[("q", item.title.as_str())])
        .send()
        .map_err(|e| format!("TVmaze: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("TVmaze respondió HTTP {}", resp.status()));
    }
    let arr: Vec<Value> = resp.json().map_err(|e| format!("TVmaze inválido: {e}"))?;
    let mut best: Option<(f64, i64)> = None;
    for entry in &arr {
        let Some(show) = entry.get("show") else { continue };
        let Some(id) = show.get("id").and_then(|v| v.as_i64()) else { continue };
        let name = value_str(show, "name").unwrap_or_default();
        let year = value_str(show, "premiered").and_then(|s| parse_year_from_text(&s));
        let score = score_candidate(&item.title, item.year, &name, year);
        if best.as_ref().map_or(true, |(s, _)| score > *s) {
            best = Some((score, id));
        }
    }
    let Some((score, show_id)) = best else {
        return Err(format!("TVmaze no encontró «{}»", item.title));
    };
    if score < 55.0 {
        return Err("TVmaze: coincidencia poco fiable".into());
    }
    let resp = client
        .get(format!("https://api.tvmaze.com/shows/{show_id}/episodes"))
        .send()
        .map_err(|e| format!("TVmaze episodios: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("TVmaze episodios respondió HTTP {}", resp.status()));
    }
    let eps: Vec<Value> = resp.json().map_err(|e| format!("TVmaze episodios inválido: {e}"))?;
    let tag = regex::Regex::new(r"<[^>]+>").unwrap();
    let mut out: Vec<ProviderEpisode> = Vec::new();
    for e in &eps {
        let season = e.get("season").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let number = e.get("number").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        if season <= 0 || number <= 0 {
            continue;
        }
        let name = value_str(e, "name").unwrap_or_default();
        let overview = value_str(e, "summary").map(|s| {
            crate::util::xml_unescape(&tag.replace_all(&s, " ").to_string().split_whitespace().collect::<Vec<_>>().join(" "))
        });
        let image = e
            .get("image")
            .and_then(|img| value_str(img, "medium").or_else(|| value_str(img, "original")))
            .filter(|u| u.starts_with("http"));
        out.push(ProviderEpisode { season, episode: number, name, overview, image });
    }
    out.sort_by_key(|e| (e.season, e.episode));
    Ok(out)
}

fn fetch_series_provider_episodes(client: &Client, item: &MediaItem) -> Result<Vec<ProviderEpisode>, String> {
    let mut errors: Vec<String> = Vec::new();
    // 1) Cinemeta por IMDb directo (rápido y sin búsqueda).
    if let Some(imdb) = item.provider_ids.get("imdb").filter(|s| s.starts_with("tt")) {
        match cinemeta_meta(client, "series", imdb) {
            Ok(meta) => {
                let eps = provider_episodes_from_cinemeta(&meta);
                if eps.len() >= 2 {
                    return Ok(eps);
                }
                errors.push("Cinemeta no devolvió episodios".into());
            }
            Err(e) => errors.push(e),
        }
    }
    // 2) Cinemeta por búsqueda de título.
    if let Ok(results) = search_online_with(client, &item.title, Some("series")) {
        for r in results.iter().take(3) {
            if let Ok(meta) = cinemeta_meta(client, &r.kind, &r.id) {
                let eps = provider_episodes_from_cinemeta(&meta);
                if eps.len() >= 2 {
                    return Ok(eps);
                }
            }
        }
    }
    // 3) TVmaze.
    match tvmaze_provider_episodes(client, item) {
        Ok(eps) if eps.len() >= 2 => Ok(eps),
        Ok(_) => Err("Los proveedores no devolvieron episodios".into()),
        Err(e) => {
            errors.push(e);
            Err(errors.join(" · "))
        }
    }
}

/// Reasigna temporada/episodio reales a los episodios usando la lista ordenada del proveedor.
/// Conserva los títulos ya localizados (p. ej. español de Jellyfin) y completa los genéricos.
pub fn apply_episode_layout(episodes: &mut Vec<Episode>, provider: &[ProviderEpisode]) -> bool {
    if provider.is_empty() || episodes.is_empty() {
        return false;
    }
    let mut order: Vec<usize> = (0..episodes.len()).collect();
    order.sort_by_key(|&i| (episodes[i].episode, episodes[i].id.clone()));
    let mut changed = false;
    for (pos, idx) in order.into_iter().enumerate() {
        let abs = episodes[idx].episode;
        let provider_idx = if abs >= 1 && (abs as usize) <= provider.len() {
            (abs - 1) as usize
        } else {
            pos
        };
        let Some(pe) = provider.get(provider_idx) else { continue };
        let ep = &mut episodes[idx];
        ep.season = pe.season;
        ep.episode = pe.episode;
        if !pe.name.trim().is_empty() && is_generic_episode_title(&ep.title) {
            ep.title = pe.name.clone();
        }
        if ep.overview.is_none() {
            ep.overview = pe.overview.clone();
        }
        changed = true;
    }
    episodes.sort_by(|a, b| {
        let sa = if a.season == 0 { 10_000 } else { a.season };
        let sb = if b.season == 0 { 10_000 } else { b.season };
        sa.cmp(&sb).then(a.episode.cmp(&b.episode)).then(a.title.cmp(&b.title))
    });
    changed
}

/// Completa títulos y sinopsis de episodios genéricos emparejando por temporada y
/// número de episodio (sin alterar la numeración local).
pub fn apply_provider_metadata_by_code(episodes: &mut [Episode], provider: &[ProviderEpisode]) -> bool {
    let mut changed = false;
    for ep in episodes.iter_mut() {
        let Some(pe) = provider.iter().find(|p| p.season == ep.season && p.episode == ep.episode) else {
            continue;
        };
        if !pe.name.trim().is_empty() && is_generic_episode_title(&ep.title) {
            ep.title = pe.name.clone();
            changed = true;
        }
        if ep.overview.is_none() {
            if let Some(overview) = pe.overview.as_ref().filter(|s| !s.trim().is_empty()) {
                ep.overview = Some(overview.clone());
                changed = true;
            }
        }
    }
    changed
}

/// Aplica la caché de episodios del proveedor si la serie usa numeración absoluta.
pub fn apply_episode_cache_to_item(item: &mut MediaItem, cache: &HashMap<String, Vec<ProviderEpisode>>) -> bool {
    if item.kind != MediaKind::Series || !is_absolute_episode_numbering(&item.episodes) {
        return false;
    }
    let provider = cache
        .get(&episode_cache_key(item))
        .or_else(|| cache.get(&item.id))
        .cloned();
    match provider {
        Some(list) => apply_episode_layout(&mut item.episodes, &list),
        None => false,
    }
}

/// Completa metadatos e imágenes que falten. Devuelve la cantidad de títulos actualizados.
pub fn fill_missing_metadata(
    items: &mut [MediaItem],
    settings: &AppSettings,
    images_dir: &Path,
    stills_dir: &Path,
    episode_cache: &mut HashMap<String, Vec<ProviderEpisode>>,
    mut on_progress: impl FnMut(ScanProgress),
) -> (usize, Vec<String>) {
    let client = match http_client() {
        Ok(c) => c,
        Err(e) => return (0, vec![e]),
    };
    let candidates: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            if needs_metadata(item) {
                return settings.auto_download_metadata;
            }
            // Títulos ya identificados (p. ej. importados de Jellyfin) a los que les falte arte.
            needs_art(item) && (item.provider_ids.contains_key("imdb") || item.provider_ids.contains_key("tmdb"))
        })
        .map(|(i, _)| i)
        .collect();
    let total = candidates.len();
    let mut updated = 0usize;
    let mut warnings: Vec<String> = Vec::new();
    for (n, idx) in candidates.into_iter().enumerate() {
        let title = items[idx].title.clone();
        on_progress(ScanProgress {
            stage: "metadata".into(),
            message: format!("Buscando metadatos e imágenes para «{}»…", title),
            current: n,
            total,
            done: false,
            error: None,
        });
        let item_snapshot = items[idx].clone();
        let had_meta = !needs_metadata(&item_snapshot);
        let missing_art = needs_art(&item_snapshot);
        match fetch_best_metadata(&client, &item_snapshot, settings) {
            Ok(meta) => {
                // Si solo faltaba arte, no reemplazar metadatos ya existentes por otros en otro idioma.
                if had_meta {
                    if let Some(url) = meta.poster_url.as_ref().filter(|_| item_snapshot.poster.is_none()) {
                        if let Some(path) = download_image(&client, url, images_dir, &item_snapshot.id, "poster") {
                            items[idx].poster = Some(path);
                            items[idx].updated_at = unix_now();
                        }
                    }
                    if let Some(url) = meta.backdrop_url.as_ref().filter(|_| item_snapshot.backdrop.is_none()) {
                        if let Some(path) = download_image(&client, url, images_dir, &item_snapshot.id, "backdrop") {
                            items[idx].backdrop = Some(path);
                            items[idx].updated_at = unix_now();
                        }
                    }
                    if let Some(url) = meta.logo_url.as_ref().filter(|_| item_snapshot.logo.is_none()) {
                        if let Some(path) = download_image(&client, url, images_dir, &item_snapshot.id, "logo") {
                            items[idx].logo = Some(path);
                            items[idx].updated_at = unix_now();
                        }
                    }
                    if !needs_art(&items[idx]) {
                        updated += 1;
                    } else if missing_art {
                        warnings.push(format!("«{}»: no se encontraron todas las imágenes", title));
                    }
                } else {
                    let fetched_source = meta.source.clone();
                    apply_metadata(&mut items[idx], meta, images_dir, &client);
                    updated += 1;
                    let _ = fetched_source;
                }
            }
            Err(err) => {
                warnings.push(format!("«{}»: {}", title, err));
            }
        }
    }
    // ── Series con numeración absoluta en una sola carpeta (p. ej. Yu-Gi-Oh! - 001…224) ──
    // Se consulta la lista real de temporadas/episodios del proveedor y se recolocan.
    let absolute_series: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.kind == MediaKind::Series && is_absolute_episode_numbering(&item.episodes))
        .map(|(i, _)| i)
        .collect();
    let has_absolute_series = !absolute_series.is_empty();
    for idx in absolute_series {
        let title = items[idx].title.clone();
        let key = episode_cache_key(&items[idx]);
        if !episode_cache.contains_key(&key) {
            on_progress(ScanProgress {
                stage: "metadata".into(),
                message: format!("Ordenando temporadas y episodios de «{}»…", title),
                current: 0,
                total: 0,
                done: false,
                error: None,
            });
            match fetch_series_provider_episodes(&client, &items[idx]) {
                Ok(list) => {
                    let id_key = items[idx].id.clone();
                    episode_cache.insert(key.clone(), list.clone());
                    episode_cache.insert(id_key, list);
                }
                Err(err) => {
                    warnings.push(format!("«{}»: no se pudieron ordenar los episodios ({})", title, err));
                    continue;
                }
            }
        }
        if let Some(list) = episode_cache.get(&key).cloned().or_else(|| episode_cache.get(&items[idx].id).cloned()) {
            if apply_episode_layout(&mut items[idx].episodes, &list) {
                updated += 1;
            }
        }
        items[idx].episodes_remapped = true;
        // Tras remapear una serie, las miniaturas locales de Jellyfin pueden no
        // corresponder al episodio: solo se conservan las de cache/episode-stills.
        for ep in &mut items[idx].episodes {
            if let Some(still) = ep.still.as_deref() {
                if !Path::new(still).starts_with(stills_dir) {
                    ep.still = None;
                }
            }
        }
    }

    // Series con episodios detectados localmente pero con títulos genéricos
    // ("Episodio N"): se consulta la lista del proveedor y se completan por
    // temporada/episodio sin tocar la numeración.
    let generic_series: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            item.kind == MediaKind::Series
                && !item.episodes.is_empty()
                && !is_absolute_episode_numbering(&item.episodes)
                && item.episodes.iter().any(|e| is_generic_episode_title(&e.title))
                && !episode_cache.contains_key(&episode_cache_key(item))
                && !episode_cache.contains_key(&item.id)
        })
        .map(|(i, _)| i)
        .collect();
    let mut fetched_generic = false;
    for idx in generic_series {
        let title = items[idx].title.clone();
        on_progress(ScanProgress {
            stage: "metadata".into(),
            message: format!("Completando títulos de episodios de «{}».", title),
            current: 0,
            total: 0,
            done: false,
            error: None,
        });
        match fetch_series_provider_episodes(&client, &items[idx]) {
            Ok(list) => {
                let key = episode_cache_key(&items[idx]);
                let id_key = items[idx].id.clone();
                episode_cache.insert(key, list.clone());
                episode_cache.insert(id_key, list);
                fetched_generic = true;
            }
            Err(err) => {
                warnings.push(format!("«{}»: no se pudieron obtener los títulos de episodios ({})", title, err));
            }
        }
    }
    for item in items.iter_mut() {
        if item.kind != MediaKind::Series || item.episodes.is_empty() {
            continue;
        }
        let list = episode_cache
            .get(&episode_cache_key(item))
            .or_else(|| episode_cache.get(&item.id))
            .cloned();
        if let Some(list) = list {
            if apply_provider_metadata_by_code(&mut item.episodes, &list) {
                updated += 1;
            }
        }
    }

    // Imágenes de referencia de episodios: se intenta primero la URL del
    // proveedor (Cinemeta/Metahub o TVmaze) y se guarda en cache/episode-stills.
    // Los episodios que se queden sin imagen se resolverán al vuelo con un
    // fotograma del punto medio (ver stills.rs y el comando ensure_episode_still).
    let stills_needed: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            item.kind == MediaKind::Series
                && !item.episodes_remapped
                && item
                    .episodes
                    .iter()
                    .any(|e| e.still.as_deref().map(|p| !Path::new(p).is_file()).unwrap_or(true))
        })
        .map(|(i, _)| i)
        .collect();
    let mut downloaded_stills = false;
    for idx in stills_needed {
        let title = items[idx].title.clone();
        let key = episode_cache_key(&items[idx]);
        let id_key = items[idx].id.clone();
        let has_provider_images = episode_cache
            .get(&key)
            .or_else(|| episode_cache.get(&id_key))
            .map(|list| list.iter().any(|p| p.image.as_deref().is_some()))
            .unwrap_or(false);
        // Cachés antiguas sin campo `image`: se refresca la lista del proveedor.
        if !has_provider_images {
            match fetch_series_provider_episodes(&client, &items[idx]) {
                Ok(list) if list.iter().any(|p| p.image.as_deref().is_some()) => {
                    episode_cache.insert(key.clone(), list.clone());
                    episode_cache.insert(id_key.clone(), list);
                }
                Ok(_) => {}
                Err(err) => {
                    warnings.push(format!("«{}»: no se pudieron obtener imágenes de episodios ({})", title, err));
                }
            }
        }
        let list = episode_cache
            .get(&key)
            .or_else(|| episode_cache.get(&id_key))
            .cloned()
            .unwrap_or_default();
        let missing: Vec<usize> = items[idx]
            .episodes
            .iter()
            .enumerate()
            .filter(|(_, e)| e.still.as_deref().map(|p| !Path::new(p).is_file()).unwrap_or(true))
            .map(|(i, _)| i)
            .collect();
        let total_missing = missing.len();
        for (n, ep_idx) in missing.into_iter().enumerate() {
            let (season, episode) = {
                let ep = &items[idx].episodes[ep_idx];
                (ep.season, ep.episode)
            };
            let Some(pe) = list.iter().find(|p| p.season == season && p.episode == episode) else {
                continue;
            };
            let Some(url) = pe.image.as_deref().filter(|u| u.starts_with("http")) else {
                continue;
            };
            on_progress(ScanProgress {
                stage: "metadata".into(),
                message: format!("Descargando imágenes de episodios de «{}» ({}/{})…", title, n + 1, total_missing),
                current: n,
                total: total_missing,
                done: false,
                error: None,
            });
            let ep_id = items[idx].episodes[ep_idx].id.clone();
            if let Some(path) = download_image(&client, url, stills_dir, &ep_id, "still") {
                items[idx].episodes[ep_idx].still = Some(path);
                updated += 1;
                downloaded_stills = true;
            }
        }
    }

    if total > 0 || has_absolute_series || fetched_generic || downloaded_stills {
        on_progress(ScanProgress {
            stage: "metadata".into(),
            message: "Metadatos actualizados".into(),
            current: 1,
            total: 1,
            done: true,
            error: None,
        });
    }
    (updated, warnings)
}

/// Descarga una imagen remota (usado por pruebas y por la importación de arte).
pub fn image_client() -> Result<Client, String> {
    http_client()
}

/// Aplica la mejor coincidencia de TMDB (en el idioma configurado) al título indicado.
pub fn apply_tmdb_by_title(
    client: &Client,
    item: &mut MediaItem,
    settings: &AppSettings,
    images_dir: &Path,
) -> Result<(), String> {
    let meta = tmdb_fetch(client, item, settings)?;
    apply_metadata(item, meta, images_dir, client);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_absolute(count: i32) -> Vec<Episode> {
        (1..=count)
            .map(|n| {
                let title = if n <= 2 { format!("Título doblado {n}") } else { format!("Episodio {n}") };
                Episode {
                    id: format!("ep-{n}"),
                    title,
                    season: 1,
                    episode: n,
                    ..Default::default()
                }
            })
            .collect()
    }

    #[test]
    fn detects_absolute_episode_numbering_in_single_folder() {
        let eps = sample_absolute(60);
        assert!(is_absolute_episode_numbering(&eps));
        let mut with_gap = eps.clone();
        with_gap[10].episode = 99;
        assert!(!is_absolute_episode_numbering(&with_gap));
        let mut split = eps.clone();
        split[0].season = 2;
        assert!(!is_absolute_episode_numbering(&split));
    }

    #[test]
    fn remaps_absolute_numbers_to_real_seasons_and_keeps_local_titles() {
        let mut eps = sample_absolute(60);
        let provider: Vec<ProviderEpisode> = (1..=60)
            .map(|n| ProviderEpisode {
                season: if n <= 2 { 1 } else { 2 },
                episode: if n <= 2 { n } else { n - 2 },
                name: format!("Provider {n}"),
                overview: Some(format!("Sinopsis {n}")),
                image: None,
            })
            .collect();
        assert!(apply_episode_layout(&mut eps, &provider));
        let first = eps.iter().find(|e| e.id == "ep-1").unwrap();
        assert_eq!((first.season, first.episode), (1, 1));
        assert_eq!(first.title, "Título doblado 1");
        let mid = eps.iter().find(|e| e.id == "ep-3").unwrap();
        assert_eq!((mid.season, mid.episode), (2, 1));
        assert_eq!(mid.title, "Provider 3");
        let last = eps.iter().find(|e| e.id == "ep-60").unwrap();
        assert_eq!((last.season, last.episode), (2, 58));
        assert_eq!(last.overview.as_deref(), Some("Sinopsis 60"));
        assert!(!is_absolute_episode_numbering(&eps));
    }
}


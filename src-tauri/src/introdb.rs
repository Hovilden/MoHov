use crate::models::{MediaSegments, SegmentRange};
use crate::util::{unix_now, write_atomic};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Duration;

const CACHE_TTL_SECS: i64 = 7 * 24 * 3600;
const CACHE_MISS_TTL_SECS: i64 = 12 * 3600;
const USER_AGENT: &str = "MoHov/1.0 (reproductor local; segmentos IntroDB)";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedSegments {
    fetched_at: i64,
    segments: MediaSegments,
}

fn load_cache(path: &Path) -> HashMap<String, CachedSegments> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_cache(path: &Path, cache: &HashMap<String, CachedSegments>) {
    if let Ok(raw) = serde_json::to_vec(cache) {
        let _ = write_atomic(path, &raw);
    }
}

fn parse_range(value: &Value, key: &str) -> Option<SegmentRange> {
    let obj = value.get(key)?;
    if obj.is_null() {
        return None;
    }
    let start = obj
        .get("start_sec")
        .and_then(|x| x.as_f64())
        .or_else(|| obj.get("start_ms").and_then(|x| x.as_f64()).map(|m| m / 1000.0))?;
    let end = obj
        .get("end_sec")
        .and_then(|x| x.as_f64())
        .or_else(|| obj.get("end_ms").and_then(|x| x.as_f64()).map(|m| m / 1000.0))?;
    if start.is_finite() && end.is_finite() && start >= 0.0 && end > start + 1.0 {
        Some(SegmentRange { start, end })
    } else {
        None
    }
}

pub fn parse_segments(value: &Value) -> MediaSegments {
    let intro = parse_range(value, "intro");
    let recap = parse_range(value, "recap");
    let outro = parse_range(value, "outro");
    let post_credits = parse_range(value, "post_credits");
    let no_intro = value.get("no_intro").and_then(|x| x.as_bool()).unwrap_or(false);
    let no_recap = value.get("no_recap").and_then(|x| x.as_bool()).unwrap_or(false);
    let no_outro = value.get("no_outro").and_then(|x| x.as_bool()).unwrap_or(false);
    let available = intro.is_some() || recap.is_some() || outro.is_some() || post_credits.is_some() || no_intro || no_recap || no_outro;
    MediaSegments {
        available,
        source: "introdb".into(),
        intro,
        recap,
        outro,
        post_credits,
        no_intro,
        no_recap,
        no_outro,
    }
}

fn is_valid_imdb(id: &str) -> bool {
    let t = id.trim();
    t.starts_with("tt") && t.len() >= 9 && t[2..].chars().all(|c| c.is_ascii_digit())
}

/// Consulta los segmentos (resumen, introducción, ending/créditos) de un episodio
/// o película en IntroDB (API pública sin clave) con caché local.
pub fn segments_for(
    imdb_id: &str,
    season: Option<i32>,
    episode: Option<i32>,
    is_movie: bool,
    cache_file: &Path,
) -> Result<MediaSegments, String> {
    let imdb = imdb_id.trim();
    if !is_valid_imdb(imdb) {
        return Ok(MediaSegments::default());
    }
    let (key, query): (String, Vec<(&str, String)>) = if is_movie {
        (format!("{imdb}:movie"), vec![("imdb_id", imdb.to_string()), ("is_movie", "true".into())])
    } else {
        let (Some(season), Some(episode)) = (season, episode) else {
            return Ok(MediaSegments::default());
        };
        if season <= 0 || episode <= 0 {
            return Ok(MediaSegments::default());
        }
        (
            format!("{imdb}:{season}:{episode}"),
            vec![
                ("imdb_id", imdb.to_string()),
                ("season", season.to_string()),
                ("episode", episode.to_string()),
            ],
        )
    };

    let mut cache = load_cache(cache_file);
    let now = unix_now();
    if let Some(entry) = cache.get(&key) {
        let ttl = if entry.segments.available { CACHE_TTL_SECS } else { CACHE_MISS_TTL_SECS };
        if now - entry.fetched_at < ttl {
            return Ok(entry.segments.clone());
        }
    }

    let client = Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(8))
        .connect_timeout(Duration::from_secs(4))
        .build()
        .map_err(|e| format!("No se pudo iniciar el cliente HTTP: {e}"))?;

    let fetched = (|| -> Result<MediaSegments, String> {
        let resp = client
            .get("https://api.introdb.app/segments")
            .query(&query)
            .send()
            .map_err(|e| format!("IntroDB: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("IntroDB respondió HTTP {}", resp.status()));
        }
        let value: Value = resp.json().map_err(|e| format!("IntroDB inválido: {e}"))?;
        Ok(parse_segments(&value))
    })();

    match fetched {
        Ok(segments) => {
            cache.insert(key, CachedSegments { fetched_at: now, segments: segments.clone() });
            save_cache(cache_file, &cache);
            Ok(segments)
        }
        Err(err) => {
            if let Some(stale) = cache.get(&key) {
                return Ok(stale.segments.clone());
            }
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_intro_recap_and_outro_segments() {
        let value = json!({
            "intro": { "start_sec": 2.5, "end_sec": 58.0 },
            "recap": null,
            "outro": { "start_sec": 1254.8, "end_sec": 1323.7 },
            "post_credits": null,
            "no_intro": false, "no_recap": true, "no_outro": false
        });
        let seg = parse_segments(&value);
        assert!(seg.available);
        assert_eq!(seg.intro, Some(SegmentRange { start: 2.5, end: 58.0 }));
        assert!(seg.recap.is_none());
        assert!(seg.no_recap);
        assert_eq!(seg.outro.unwrap().start, 1254.8);
    }

    #[test]
    fn ignores_invalid_or_inverted_ranges() {
        let value = json!({
            "intro": { "start_sec": 30.0, "end_sec": 10.0 },
            "outro": { "start_sec": 100.0, "end_sec": "nan" }
        });
        let seg = parse_segments(&value);
        assert!(!seg.available);
        assert!(seg.intro.is_none());
        assert!(seg.outro.is_none());
        assert!(!is_valid_imdb("bad"));
        assert!(is_valid_imdb("tt0247902"));
    }
}

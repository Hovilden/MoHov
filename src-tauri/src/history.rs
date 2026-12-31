use crate::images::cache_local_image;
use crate::models::{HistoryEntry, HistorySeason, LibraryData, MediaItem, MediaKind, ProgressEntry};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

fn copy_history_poster(history_dir: &Path, item: &MediaItem, previous: Option<&HistoryEntry>) -> Option<String> {
    if let Some(src) = item.poster.as_deref() {
        if let Some(dest) = cache_local_image(Path::new(src), history_dir, &item.id, "poster") {
            return Some(dest);
        }
    }
    previous.and_then(|p| p.poster.clone()).filter(|p| Path::new(p).is_file())
}

fn build_seasons(
    item: &MediaItem,
    progress: &HashMap<String, ProgressEntry>,
    previous: Option<&HistoryEntry>,
) -> Vec<HistorySeason> {
    let mut last_episode: HashMap<i32, i32> = HashMap::new();
    for ep in &item.episodes {
        let slot = last_episode.entry(ep.season).or_insert(i32::MIN);
        if ep.episode > *slot {
            *slot = ep.episode;
        }
    }
    // (total, terminados, último episodio terminado)
    let mut map: HashMap<i32, (i32, i32, bool)> = HashMap::new();
    for ep in &item.episodes {
        let slot = map.entry(ep.season).or_insert((0, 0, false));
        slot.0 += 1;
        if progress.get(&ep.id).map(|p| p.finished).unwrap_or(false) {
            slot.1 += 1;
            if last_episode.get(&ep.season) == Some(&ep.episode) {
                slot.2 = true;
            }
        }
    }
    let mut out: Vec<HistorySeason> = map
        .into_iter()
        .map(|(season, (total, watched, last_finished))| {
            let prev = previous.and_then(|p| p.seasons.iter().find(|s| s.season == season));
            // Una temporada está vista si se terminaron todos sus episodios o si se
            // llegó al último (el final de temporada): ahí se pide su calificación.
            let computed_watched = (total > 0 && watched >= total) || last_finished;
            // El historial es acumulativo: volver a ver un episodio no hace que una
            // temporada ya vista deje de estarlo.
            let (episodes_watched, season_watched) = match prev {
                Some(old) => (watched.max(old.episodes_watched), computed_watched || old.watched),
                None => (watched, computed_watched),
            };
            HistorySeason {
                season,
                episodes_total: total,
                episodes_watched,
                watched: season_watched,
                rating: prev.and_then(|s| s.rating),
            }
        })
        .collect();
    out.sort_by_key(|s| s.season);
    out
}

/// Construye (sin guardar) la ficha de historial de un título vivo. Conserva la
/// calificación y la imagen previas; `deleted` queda en false.
pub fn build_entry(
    item: &MediaItem,
    progress: &HashMap<String, ProgressEntry>,
    history_dir: &Path,
    previous: Option<&HistoryEntry>,
    now: i64,
) -> HistoryEntry {
    let is_movie = item.kind == MediaKind::Movie;
    let seasons = if is_movie {
        Vec::new()
    } else {
        build_seasons(item, progress, previous)
    };
    let watched_now = progress.get(&item.id).map(|p| p.finished).unwrap_or(false);
    // Una película ya vista sigue siendo «Vista» en el historial aunque se empiece a rever.
    let was_watched = previous.map(|p| p.watched).unwrap_or(false);
    let watched = if is_movie {
        watched_now || was_watched
    } else {
        seasons.iter().any(|s| s.watched) || was_watched
    };
    HistoryEntry {
        id: item.id.clone(),
        kind: item.kind.clone(),
        title: item.title.clone(),
        year: item.year,
        poster: copy_history_poster(history_dir, item, previous),
        deleted: false,
        manual: false,
        watched,
        rating: if is_movie { previous.and_then(|p| p.rating) } else { None },
        seasons,
        size_bytes: item.file_size.or_else(|| previous.and_then(|p| p.size_bytes)),
        updated_at: now,
        deleted_at: None,
    }
}

/// Actualiza el historial tras cambiar el progreso o marcar como visto.
/// Las películas entran al historial al terminar; las series, cuando se completa
/// al menos una temporada (o si ya tenían una ficha creada).
pub fn sync_after_progress(history_dir: &Path, lib: &mut LibraryData, media_id: &str) {
    let Some(item) = lib.items.iter().find(|i| i.id == media_id).cloned() else {
        return;
    };
    let existing_idx = lib.history.iter().position(|h| h.id == media_id);
    let previous = existing_idx.map(|i| lib.history[i].clone());
    let entry = build_entry(&item, &lib.progress, history_dir, previous.as_ref(), crate::util::unix_now());
    let should_store = match item.kind {
        MediaKind::Movie => entry.watched || existing_idx.is_some(),
        MediaKind::Series => entry.seasons.iter().any(|s| s.watched) || existing_idx.is_some(),
    };
    if !should_store {
        return;
    }
    match existing_idx {
        Some(i) => lib.history[i] = entry,
        None => lib.history.push(entry),
    }
}

/// Guarda una calificación de 0 a 10 (en pasos de 0.5) para una película o una
/// temporada concreta de una serie. Funciona también con títulos ya eliminados o
/// añadidos manualmente al historial.
pub fn rate_entry(
    history_dir: &Path,
    lib: &mut LibraryData,
    media_id: &str,
    season: Option<i32>,
    rating: f32,
    now: i64,
) -> Result<HistoryEntry, String> {
    if !rating.is_finite() {
        return Err("Calificación inválida.".into());
    }
    let rating = ((rating.clamp(0.0, 10.0)) * 2.0).round() / 2.0;
    let idx = lib.history.iter().position(|h| h.id == media_id);
    let previous = idx.map(|i| lib.history[i].clone());
    let item = lib.items.iter().find(|i| i.id == media_id).cloned();
    let mut entry = if let Some(item) = &item {
        build_entry(item, &lib.progress, history_dir, previous.as_ref(), now)
    } else if let Some(prev) = previous.clone() {
        prev
    } else {
        return Err("El título ya no está en la biblioteca ni en el historial.".into());
    };
    match entry.kind {
        MediaKind::Movie => entry.rating = Some(rating),
        MediaKind::Series => {
            let season_num = season.ok_or_else(|| "Indica qué temporada quieres calificar.".to_string())?;
            if let Some(s) = entry.seasons.iter_mut().find(|s| s.season == season_num) {
                s.rating = Some(rating);
            } else {
                entry.seasons.push(HistorySeason {
                    season: season_num,
                    episodes_total: 0,
                    episodes_watched: 0,
                    watched: false,
                    rating: Some(rating),
                });
                entry.seasons.sort_by_key(|s| s.season);
            }
        }
    }
    entry.updated_at = now;
    match idx {
        Some(i) => lib.history[i] = entry.clone(),
        None => lib.history.push(entry.clone()),
    }
    Ok(entry)
}

/// Crea la instantánea que queda en el historial antes de borrar un título:
/// conserva una copia del póster y el estado visto / no visto por temporadas.
pub fn snapshot_for_deletion(
    history_dir: &Path,
    item: &MediaItem,
    progress: &HashMap<String, ProgressEntry>,
    previous: Option<&HistoryEntry>,
    now: i64,
) -> HistoryEntry {
    let mut entry = build_entry(item, progress, history_dir, previous, now);
    entry.deleted = true;
    entry.deleted_at = Some(now);
    entry.updated_at = now;
    entry
}

pub fn remove_entry(history_dir: &Path, lib: &mut LibraryData, id: &str) -> bool {
    let before = lib.history.len();
    lib.history.retain(|h| h.id != id);
    if lib.history.len() == before {
        return false;
    }
    let dir = history_dir.join(id);
    if dir.is_dir() {
        let _ = fs::remove_dir_all(dir);
    }
    true
}

/// Historial ordenado del más reciente al más antiguo.
pub fn sorted(history: &[HistoryEntry]) -> Vec<HistoryEntry> {
    let mut out = history.to_vec();
    out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.title.cmp(&b.title)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Episode;

    fn test_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("mohov_history_test_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn series_item() -> MediaItem {
        MediaItem {
            id: "sr_test".into(),
            kind: MediaKind::Series,
            title: "Serie de prueba".into(),
            episodes: vec![
                Episode { id: "e1".into(), title: "Uno".into(), season: 1, episode: 1, ..Default::default() },
                Episode { id: "e2".into(), title: "Dos".into(), season: 1, episode: 2, ..Default::default() },
                Episode { id: "e3".into(), title: "Tres".into(), season: 2, episode: 1, ..Default::default() },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn history_keeps_one_entry_per_series_with_seasons() {
        let dir = test_dir("series");
        let item = series_item();
        let mut progress = HashMap::new();
        progress.insert(
            "e1".into(),
            ProgressEntry { media_id: "sr_test".into(), episode_id: Some("e1".into()), finished: true, position: 100.0, duration: 100.0, ..Default::default() },
        );
        let entry = build_entry(&item, &progress, &dir, None, 10);
        assert_eq!(entry.seasons.len(), 2);
        assert!(!entry.watched, "una temporada a medias no marca la serie como vista");
        assert_eq!(entry.seasons[0].episodes_total, 2);
        assert_eq!(entry.seasons[0].episodes_watched, 1);
        assert!(!entry.seasons[0].watched);
        progress.insert(
            "e2".into(),
            ProgressEntry { media_id: "sr_test".into(), episode_id: Some("e2".into()), finished: true, position: 100.0, duration: 100.0, ..Default::default() },
        );
        let entry = build_entry(&item, &progress, &dir, Some(&entry), 20);
        assert!(entry.watched);
        assert!(entry.seasons[0].watched);
        assert!(!entry.seasons[1].watched);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn finishing_season_finale_marks_season_watched() {
        let dir = test_dir("finale");
        let item = series_item();
        let mut progress = HashMap::new();
        progress.insert(
            "e2".into(),
            ProgressEntry { media_id: "sr_test".into(), episode_id: Some("e2".into()), finished: true, position: 100.0, duration: 100.0, ..Default::default() },
        );
        let entry = build_entry(&item, &progress, &dir, None, 10);
        assert!(entry.watched);
        assert!(entry.seasons[0].watched, "llegar al último episodio marca la temporada como vista");
        assert_eq!(entry.seasons[0].episodes_watched, 1);
        assert!(!entry.seasons[1].watched);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rating_is_preserved_and_deleted_series_stay_in_history() {
        let dir = test_dir("rating");
        let item = series_item();
        let mut lib = LibraryData { items: vec![item.clone()], ..Default::default() };
        lib.progress.insert(
            "e1".into(),
            ProgressEntry { media_id: "sr_test".into(), episode_id: Some("e1".into()), finished: true, position: 100.0, duration: 100.0, ..Default::default() },
        );
        let rated = rate_entry(&dir, &mut lib, "sr_test", Some(1), 8.0, 100).unwrap();
        assert_eq!(rated.seasons[0].rating, Some(8.0));
        assert_eq!(lib.history.len(), 1);

        let prev = lib.history[0].clone();
        let snapshot = snapshot_for_deletion(&dir, &item, &lib.progress, Some(&prev), 200);
        assert!(snapshot.deleted);
        assert_eq!(snapshot.seasons[0].rating, Some(8.0));
        lib.items.clear();
        lib.history[0] = snapshot;

        let again = rate_entry(&dir, &mut lib, "sr_test", Some(1), 8.5, 300).unwrap();
        assert!(again.deleted);
        assert_eq!(again.seasons[0].rating, Some(8.5));
        assert_eq!(again.seasons.len(), 2);
        assert!(remove_entry(&dir, &mut lib, "sr_test"));
        assert!(lib.history.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rating_scale_is_clamped_to_ten_stars() {
        let dir = test_dir("clamp");
        let item = MediaItem { id: "mv_ten".into(), kind: MediaKind::Movie, title: "Diez".into(), ..Default::default() };
        let mut lib = LibraryData { items: vec![item], ..Default::default() };
        let top = rate_entry(&dir, &mut lib, "mv_ten", None, 14.0, 10).unwrap();
        assert_eq!(top.rating, Some(10.0));
        let half = rate_entry(&dir, &mut lib, "mv_ten", None, 6.74, 20).unwrap();
        assert_eq!(half.rating, Some(6.5));
        let zero = rate_entry(&dir, &mut lib, "mv_ten", None, -3.0, 30).unwrap();
        assert_eq!(zero.rating, Some(0.0));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rewatching_does_not_clear_watched_history() {
        let dir = test_dir("rewatch");
        let item = MediaItem { id: "mv_re".into(), kind: MediaKind::Movie, title: "Peli".into(), ..Default::default() };
        let mut lib = LibraryData { items: vec![item.clone()], ..Default::default() };
        lib.progress.insert(
            "mv_re".into(),
            ProgressEntry { media_id: "mv_re".into(), finished: true, position: 100.0, duration: 100.0, ..Default::default() },
        );
        let first = rate_entry(&dir, &mut lib, "mv_re", None, 5.0, 10).unwrap();
        assert!(first.watched);
        // El usuario empieza a verla de nuevo y se guarda un progreso sin terminar.
        lib.progress.insert(
            "mv_re".into(),
            ProgressEntry { media_id: "mv_re".into(), finished: false, position: 12.0, duration: 100.0, ..Default::default() },
        );
        sync_after_progress(&dir, &mut lib, "mv_re");
        let after = &lib.history[0];
        assert!(after.watched, "una película ya vista no vuelve a No visto al reverla");
        assert_eq!(after.rating, Some(5.0));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unwatched_movie_is_saved_as_not_watched_on_delete() {
        let dir = test_dir("movie");
        let item = MediaItem { id: "mv_test".into(), kind: MediaKind::Movie, title: "Película".into(), ..Default::default() };
        let snapshot = snapshot_for_deletion(&dir, &item, &HashMap::new(), None, 55);
        assert!(snapshot.deleted);
        assert!(!snapshot.watched, "una película sin terminar queda como no vista");
        assert_eq!(snapshot.kind, MediaKind::Movie);
        let _ = fs::remove_dir_all(&dir);
    }
}

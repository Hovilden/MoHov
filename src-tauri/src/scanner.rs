use crate::images::{cache_cast_photos, cache_local_image, find_episode_still, find_local_art};
use crate::jellyfin::{cache_jellyfin_art, JellyfinSnapshot, JfEpisode, JfTitle};
use crate::models::{Episode, LibraryFolder, MediaItem, MediaKind, ProviderEpisode, ScanProgress};
use crate::util::{
    clean_episode_title, is_sample_or_extra, is_video_file, mtime_secs, normalize_key_path,
    parse_episode_code, parse_season_dir, parse_title_from_filename, path_to_string, stable_id,
    unix_now,
};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub struct ScanOutcome {
    pub items: Vec<MediaItem>,
    pub warnings: Vec<String>,
    pub matched_movies: usize,
    pub matched_series: usize,
    pub matched_episodes: usize,
    pub images_cached: usize,
}

fn is_generic_episode_title(title: &str, series_title: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?i)^\s*(?:episodio|episode|cap[ií]tulo|cap)\s*\d+\s*$").unwrap());
    let t = title.trim();
    t.is_empty() || re.is_match(t) || t.eq_ignore_ascii_case(series_title)
}

fn meaningful_episode_name(title: &str, series_title: &str) -> Option<String> {
    if is_generic_episode_title(title, series_title) {
        None
    } else {
        Some(title.trim().to_string())
    }
}

fn choose_jf_episode<'a>(cands: &'a [JfEpisode], season: i32, episode: i32, series_title: &str) -> Option<&'a JfEpisode> {
    // Solo se aceptan episodios cuyo número de temporada y episodio coincidan con
    // lo deducido del sistema de archivos. Así se evita aplicar títulos de Jellyfin
    // mal emparejados cuando el nombre del archivo usa numeración correlativa.
    let mut best: Option<(i32, &JfEpisode)> = None;
    for c in cands {
        if c.episode != Some(episode) || c.season != Some(season) {
            continue;
        }
        let mut score = 0;
        if meaningful_episode_name(&c.title, series_title).is_some() {
            score += 12;
        }
        if c.overview.is_some() {
            score += 2;
        }
        if c.runtime_min.is_some() {
            score += 1;
        }
        if best.as_ref().map_or(true, |(s, _)| score > *s) {
            best = Some((score, c));
        }
    }
    best.map(|(_, c)| c)
}

fn has_video_recursive(dir: &Path, depth: usize) -> usize {
    if depth > 6 {
        return 0;
    }
    let mut count = 0usize;
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if is_sample_or_extra(name) || name.starts_with('.') {
                    continue;
                }
                count += has_video_recursive(&p, depth + 1);
                if count > 50 {
                    return count;
                }
            } else if p.is_file() && is_video_file(&p) {
                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if !is_sample_or_extra(stem) {
                    count += 1;
                }
            }
        }
    }
    count
}

fn looks_like_series_dir(dir: &Path) -> bool {
    let strong_episode_re = Regex::new(r"(?i)(?:^|[^a-z0-9])(?:s\d{1,2}[ ._-]*e\d{1,3}|t\d{1,2}[ ._-]*e\d{1,3}|\d{1,2}x\d{1,3})(?:[^a-z0-9]|$)").unwrap();
    let mut has_season_subdir = false;
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if parse_season_dir(name).is_some() {
                    has_season_subdir = true;
                }
                if has_video_recursive(&p, 0) > 0 {
                    // ¿Hay episodios con código SxxExx dentro de subcarpetas?
                    if let Ok(rd2) = fs::read_dir(&p) {
                        for f in rd2.flatten() {
                            let fp = f.path();
                            if fp.is_file() && is_video_file(&fp) {
                                let stem = fp.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                                if strong_episode_re.is_match(stem) {
                                    return true;
                                }
                            }
                        }
                    }
                }
            } else if p.is_file() && is_video_file(&p) {
                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if strong_episode_re.is_match(stem) {
                    return true;
                }
            }
        }
    }
    if has_season_subdir {
        return true;
    }
    // >= 3 videos suele indicar una serie; 2 podrían ser dos películas en la misma carpeta.
    has_video_recursive(dir, 0) >= 3
}

fn apply_jf_title(item: &mut MediaItem, jf: &JfTitle) {
    let now = unix_now();
    if !jf.title.trim().is_empty() {
        item.title = jf.title.clone();
    }
    if jf.original_title.is_some() {
        item.original_title = jf.original_title.clone();
    }
    if jf.year.is_some() {
        item.year = jf.year;
    }
    if jf.overview.is_some() {
        item.overview = jf.overview.clone();
    }
    if jf.tagline.is_some() {
        item.tagline = jf.tagline.clone();
    }
    if jf.rating.is_some() {
        item.rating = jf.rating;
    }
    if jf.content_rating.is_some() {
        item.content_rating = jf.content_rating.clone();
    }
    if jf.runtime_min.is_some() {
        item.runtime_min = jf.runtime_min;
    }
    if !jf.genres.is_empty() {
        item.genres = jf.genres.clone();
    }
    if !jf.cast.is_empty() {
        item.cast = jf.cast.clone();
    }
    if !jf.directors.is_empty() {
        item.directors = jf.directors.clone();
    }
    if !jf.studios.is_empty() {
        item.studios = jf.studios.clone();
    }
    if !jf.provider_ids.is_empty() {
        item.provider_ids = jf.provider_ids.clone();
    }
    if jf.width.is_some() && item.width.is_none() {
        item.width = jf.width;
    }
    if jf.height.is_some() && item.height.is_none() {
        item.height = jf.height;
    }
    if jf.video_codec.is_some() && item.video_codec.is_none() {
        item.video_codec = jf.video_codec.clone();
    }
    if jf.audio_codec.is_some() && item.audio_codec.is_none() {
        item.audio_codec = jf.audio_codec.clone();
    }
    item.metadata_source = "jellyfin".into();
    item.metadata_updated_at = Some(now);
}

fn existing_has_metadata(item: &MediaItem) -> bool {
    !matches!(item.metadata_source.as_str(), "" | "local" | "none" | "jellyfin")
}

fn existing_is_local(item: &MediaItem) -> bool {
    matches!(item.metadata_source.as_str(), "" | "local" | "none")
}

fn valid_existing_art(path: &Option<String>) -> Option<String> {
    path.as_ref().filter(|p| Path::new(p).is_file()).cloned()
}

fn metadata_from_existing(existing: Option<&MediaItem>, folder_id: &str) -> MediaItem {
    match existing {
        Some(old) => {
            let mut item = old.clone();
            item.library_folder_id = folder_id.to_string();
            item.poster = valid_existing_art(&old.poster);
            item.backdrop = valid_existing_art(&old.backdrop);
            item.logo = valid_existing_art(&old.logo);
            item
        }
        None => MediaItem {
            library_folder_id: folder_id.to_string(),
            metadata_source: "local".into(),
            ..Default::default()
        },
    }
}

fn collect_video_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 8 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            if is_sample_or_extra(name) || name.eq_ignore_ascii_case("bdmv") || name.eq_ignore_ascii_case("certificate") {
                continue;
            }
            collect_video_files(&path, out, depth + 1);
        } else if path.is_file() && is_video_file(&path) {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if !is_sample_or_extra(stem) {
                out.push(path);
            }
        }
    }
}

fn file_added_hint(meta: &fs::Metadata, fallback: i64) -> i64 {
    let m = mtime_secs(meta);
    if m > 0 {
        m
    } else {
        fallback
    }
}

/// Detecta carpetas compartidas por varias películas (sagas/colecciones): una carpeta
/// distinta de la raíz de la biblioteca que contiene directamente 2 o más películas.
/// Los archivos sueltos en la raíz de la biblioteca nunca forman colección.
fn collections_by_dir(files: &[PathBuf], root: &Path) -> HashMap<PathBuf, (String, String)> {
    let root_norm = normalize_key_path(&path_to_string(root));
    let mut counts: HashMap<PathBuf, usize> = HashMap::new();
    for f in files {
        let Some(parent) = f.parent() else { continue };
        if normalize_key_path(&path_to_string(parent)) == root_norm {
            continue;
        }
        *counts.entry(parent.to_path_buf()).or_insert(0) += 1;
    }
    let mut out = HashMap::new();
    for (dir, count) in counts {
        if count < 2 {
            continue;
        }
        let dir_norm = normalize_key_path(&path_to_string(&dir));
        let title = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        out.insert(dir, (stable_id("col", &dir_norm), title));
    }
    out
}

struct ScanCtx<'a> {
    folder: &'a LibraryFolder,
    existing_by_id: &'a HashMap<String, &'a MediaItem>,
    snapshot: &'a JellyfinSnapshot,
    images_dir: &'a Path,
    stills_dir: &'a Path,
    episode_cache: &'a HashMap<String, Vec<ProviderEpisode>>,
    jellyfin_people_dir: Option<&'a Path>,
    people_cache_dir: &'a Path,
    outcome: ScanOutcome,
    seen_ids: HashSet<String>,
}

impl<'a> ScanCtx<'a> {
    fn copy_jf_art(&mut self, item: &mut MediaItem, jf: &JfTitle) {
        let (poster, backdrop, logo, _copied) = cache_jellyfin_art(
            self.images_dir,
            &item.id,
            &jf.poster_src,
            &jf.backdrop_src,
            &jf.logo_src,
        );
        if poster.is_some() {
            item.poster = poster;
        }
        if backdrop.is_some() {
            item.backdrop = backdrop;
        }
        if logo.is_some() {
            item.logo = logo;
        }
    }

    fn fill_local_art(&mut self, item: &mut MediaItem, dir: &Path, stem: Option<&str>, multi: bool) {
        if item.poster.is_some() && item.backdrop.is_some() && item.logo.is_some() {
            return;
        }
        let art = find_local_art(dir, stem, multi);
        if item.poster.is_none() {
            if let Some(src) = &art.poster {
                if let Some(dest) = cache_local_image(src, self.images_dir, &item.id, "poster") {
                    item.poster = Some(dest);
                }
            }
        }
        if item.backdrop.is_none() {
            if let Some(src) = &art.backdrop {
                if let Some(dest) = cache_local_image(src, self.images_dir, &item.id, "backdrop") {
                    item.backdrop = Some(dest);
                }
            }
        }
        if item.logo.is_none() {
            if let Some(src) = &art.logo {
                if let Some(dest) = cache_local_image(src, self.images_dir, &item.id, "logo") {
                    item.logo = Some(dest);
                }
            }
        }
    }

    fn scan_movie_file(
        &mut self,
        file: &Path,
        multi_cache: &HashMap<PathBuf, usize>,
        collection: Option<&(String, String)>,
    ) {
        let path_str = path_to_string(file);
        let norm_path = normalize_key_path(&path_str);
        let id = stable_id("mv", &norm_path);
        if self.seen_ids.contains(&id) {
            return;
        }
        self.seen_ids.insert(id.clone());
        let dir = file.parent().unwrap_or_else(|| Path::new(""));
        let dir_str = path_to_string(dir);
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let (local_title, local_year) = parse_title_from_filename(stem);
        let meta = fs::metadata(file).ok();
        let now = unix_now();
        let existing = self.existing_by_id.get(&id).copied();
        let jf = self.snapshot.movies_by_path.get(&norm_path);

        let mut item = metadata_from_existing(existing, &self.folder.id);
        item.id = id;
        item.kind = MediaKind::Movie;
        item.file_path = Some(path_str);
        item.file_size = meta.as_ref().map(|m| m.len());
        item.folder_path = dir_str;
        item.collection_id = collection.map(|(id, _)| id.clone());
        item.collection_title = collection.map(|(_, title)| title.clone());
        item.added_at = existing.map(|e| e.added_at).filter(|a| *a > 0).unwrap_or_else(|| meta.as_ref().map(|m| file_added_hint(m, now)).unwrap_or(now));
        item.updated_at = now;
        item.width = None;
        item.height = None;
        item.video_codec = None;
        item.audio_codec = None;
        if item.episodes.is_empty() {
            item.episodes = Vec::new();
        }
        if item.title.trim().is_empty() {
            item.title = local_title.clone();
        }
        if item.year.is_none() {
            item.year = local_year;
        }
        if item.metadata_source.trim().is_empty() {
            item.metadata_source = "local".into();
        }

        if let Some(jf) = jf {
            // Jellyfin tiene prioridad si el título aún no fue enriquecido por un proveedor en línea.
            if existing.is_none() || existing_is_local(&item) {
                apply_jf_title(&mut item, jf);
                if existing.is_none() || existing_is_local(existing.unwrap()) {
                    // Título base si Jellyfin no lo tenía.
                }
                item.year = jf.year.or(item.year);
            } else if existing_has_metadata(&item) {
                // Conservar metadatos enriquecidos, pero completar datos técnicos.
                if item.width.is_none() {
                    item.width = jf.width;
                }
                if item.height.is_none() {
                    item.height = jf.height;
                }
                if item.video_codec.is_none() {
                    item.video_codec = jf.video_codec.clone();
                }
                if item.audio_codec.is_none() {
                    item.audio_codec = jf.audio_codec.clone();
                }
                if item.provider_ids.is_empty() {
                    item.provider_ids = jf.provider_ids.clone();
                }
            }
            if item.poster.is_none() || item.backdrop.is_none() || item.logo.is_none() {
                if existing.is_some() && !existing_is_local(existing.unwrap()) {
                    let clone = jf.clone();
                    self.copy_jf_art(&mut item, &clone);
                } else if jf.poster_src.is_some() || jf.backdrop_src.is_some() || jf.logo_src.is_some() {
                    let clone = jf.clone();
                    self.copy_jf_art(&mut item, &clone);
                }
            }
            self.outcome.matched_movies += 1;
        }

        let multi = multi_cache.get(dir).copied().unwrap_or(1) > 1;
        self.fill_local_art(&mut item, dir, Some(stem), multi);
        if item.title.trim().is_empty() {
            item.title = local_title;
        }
        if item.year.is_none() {
            item.year = local_year;
        }
        if jf.is_some() {
            let n = [&item.poster, &item.backdrop, &item.logo].iter().filter(|x| x.is_some()).count();
            self.outcome.images_cached += n;
        }
        cache_cast_photos(&mut item, self.jellyfin_people_dir, self.people_cache_dir);
        self.outcome.items.push(item);
    }

    fn scan_series_dir(&mut self, sdir: &Path) {
        let dir_str = path_to_string(sdir);
        let norm_dir = normalize_key_path(&dir_str);
        let id = stable_id("sr", &norm_dir);
        if self.seen_ids.contains(&id) {
            return;
        }
        self.seen_ids.insert(id.clone());
        let dir_name = sdir.file_name().and_then(|n| n.to_str()).unwrap_or("Serie");
        let (local_title, local_year) = parse_title_from_filename(dir_name);
        let now = unix_now();
        let existing = self.existing_by_id.get(&id).copied();
        let jf = self.snapshot.series_by_folder.get(&norm_dir);

        let mut item = metadata_from_existing(existing, &self.folder.id);
        item.id = id;
        item.kind = MediaKind::Series;
        item.file_path = None;
        item.file_size = None;
        item.folder_path = dir_str;
        item.added_at = existing.map(|e| e.added_at).filter(|a| *a > 0).unwrap_or(now);
        item.updated_at = now;
        item.episodes = Vec::new();
        if item.title.trim().is_empty() {
            item.title = local_title.clone();
        }
        if item.year.is_none() {
            item.year = local_year;
        }
        if item.metadata_source.trim().is_empty() {
            item.metadata_source = "local".into();
        }
        let existing_is_local_flag = existing.map(existing_is_local).unwrap_or(true);
        if let Some(jf) = jf {
            if existing_is_local_flag {
                apply_jf_title(&mut item, jf);
            }
            if item.poster.is_none() || item.backdrop.is_none() || item.logo.is_none() {
                if existing_is_local_flag || jf.poster_src.is_some() || jf.backdrop_src.is_some() || jf.logo_src.is_some() {
                    let clone = jf.clone();
                    self.copy_jf_art(&mut item, &clone);
                }
            }
            self.outcome.matched_series += 1;
        }
        self.fill_local_art(&mut item, sdir, None, false);
        if item.title.trim().is_empty() {
            item.title = local_title;
        }

        // Episodios
        let mut files: Vec<PathBuf> = Vec::new();
        collect_video_files(sdir, &mut files, 0);
        let series_title = item.title.clone();
        let logical_candidates = self.snapshot.episodes_by_series.get(&norm_dir);
        let mut episodes: Vec<Episode> = Vec::new();
        let mut ep_seen: HashSet<String> = HashSet::new();
        let mut earliest_mtime: Option<i64> = None;
        let mut total_size: u64 = 0;
        for file in &files {
            let Some(stem) = file.file_stem().and_then(|s| s.to_str()) else { continue };
            let Some((season_in_name, ep_num)) = parse_episode_code(stem) else { continue };
            let parent = file.parent().unwrap_or(sdir);
            let season_in_dir = if parent != sdir {
                parent.file_name().and_then(|n| n.to_str()).and_then(parse_season_dir)
            } else {
                None
            };
            let season = season_in_dir.or(season_in_name).unwrap_or(1);
            let fpath = path_to_string(file);
            let norm_path = normalize_key_path(&fpath);
            let ep_id = stable_id("ep", &norm_path);
            if !ep_seen.insert(ep_id.clone()) {
                continue;
            }
            let meta = fs::metadata(file).ok();
            let mtime = meta.as_ref().map(mtime_secs).unwrap_or(0);
            if mtime > 0 {
                earliest_mtime = Some(earliest_mtime.map_or(mtime, |m| m.min(mtime)));
            }
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            total_size += size;
            let old_ep = existing.and_then(|e| e.episodes.iter().find(|x| x.id == ep_id));
            let db_ep = logical_candidates
                .and_then(|cands| choose_jf_episode(cands, season, ep_num, &series_title))
                .or_else(|| {
                    self.snapshot
                        .episodes_by_path
                        .get(&norm_path)
                        .and_then(|cands| choose_jf_episode(cands, season, ep_num, &series_title))
                });
            if db_ep.is_some() {
                self.outcome.matched_episodes += 1;
            }
            let db_meaningful = db_ep.and_then(|d| meaningful_episode_name(&d.title, &series_title));
            let local_clean = {
                let t = clean_episode_title(stem, &series_title);
                if is_generic_episode_title(&t, &series_title) || t.is_empty() {
                    None
                } else {
                    Some(t)
                }
            };
            let title = db_meaningful
                .or(local_clean)
                .unwrap_or_else(|| format!("Episodio {}", ep_num));
            let overview = db_ep.and_then(|d| d.overview.clone());
            let runtime_min = db_ep.and_then(|d| d.runtime_min).or_else(|| old_ep.and_then(|e| e.runtime_min));
            let rating = db_ep.and_then(|d| d.rating).or_else(|| old_ep.and_then(|e| e.rating));
            // Priorizar una miniatura ya cacheada por MoHov (proveedor o fotograma
            // extraído) frente a los "-thumb.jpg" locales de Jellyfin, que pueden
            // corresponder a otro episodio cuando Jellyfin numeró mal la serie.
            let cached_old_still = old_ep
                .and_then(|e| e.still.as_deref())
                .filter(|p| Path::new(p).starts_with(self.stills_dir) && Path::new(p).is_file())
                .map(str::to_string);
            let still = cached_old_still
                .or_else(|| find_episode_still(file))
                .or_else(|| old_ep.and_then(|e| e.still.clone()).filter(|p| Path::new(p).is_file()));
            episodes.push(Episode {
                id: ep_id,
                title,
                season,
                episode: ep_num,
                overview,
                runtime_min,
                rating,
                air_date: None,
                file_path: Some(fpath),
                file_size: Some(size),
                still,
            });
        }
        episodes.sort_by(|a, b| {
            let sa = if a.season == 0 { 10_000 } else { a.season };
            let sb = if b.season == 0 { 10_000 } else { b.season };
            sa.cmp(&sb).then(a.episode.cmp(&b.episode)).then(a.title.cmp(&b.title))
        });
        if episodes.is_empty() && existing.is_none() {
            item.added_at = fs::metadata(sdir).map(|m| mtime_secs(&m)).unwrap_or(now).max(1);
        }
        if let Some(m) = earliest_mtime {
            if existing.is_none() {
                item.added_at = m;
            }
        }
        item.episodes = episodes;
        // Si la carpeta usa numeración correlativa global (1…N) y ya existe la lista
        // real de temporadas/episodios del proveedor, se aplica desde el escaneo.
        let remapped = crate::metadata::apply_episode_cache_to_item(&mut item, self.episode_cache);
        item.episodes_remapped = remapped;
        if remapped {
            // Las miniaturas locales de Jellyfin no son fiables tras un remapeo:
            // se descartan y se usarán las del proveedor o un fotograma real.
            for ep in &mut item.episodes {
                if let Some(still) = ep.still.as_deref() {
                    if !Path::new(still).starts_with(self.stills_dir) {
                        ep.still = None;
                    }
                }
            }
        }
        if item.runtime_min.is_none() {
            let avg = item
                .episodes
                .iter()
                .filter_map(|e| e.runtime_min)
                .collect::<Vec<_>>();
            if !avg.is_empty() {
                item.runtime_min = Some((avg.iter().sum::<i32>() as f64 / avg.len() as f64).round() as i32);
            }
        }
        if item.file_size.is_none() && total_size > 0 {
            item.file_size = Some(total_size);
        }
        if jf.is_some() {
            let n = [&item.poster, &item.backdrop, &item.logo].iter().filter(|x| x.is_some()).count();
            self.outcome.images_cached += n;
        }
        cache_cast_photos(&mut item, self.jellyfin_people_dir, self.people_cache_dir);
        self.outcome.items.push(item);
    }
}

pub fn scan_library(
    folders: &[LibraryFolder],
    existing_items: &[MediaItem],
    snapshot: &JellyfinSnapshot,
    images_dir: &Path,
    stills_dir: &Path,
    episode_cache: &HashMap<String, Vec<ProviderEpisode>>,
    jellyfin_people_dir: Option<&Path>,
    people_cache_dir: &Path,
    mut on_progress: impl FnMut(ScanProgress),
) -> ScanOutcome {
    let existing_by_id: HashMap<String, &MediaItem> = existing_items.iter().map(|i| (i.id.clone(), i)).collect();
    let mut outcome = ScanOutcome {
        items: Vec::new(),
        warnings: Vec::new(),
        matched_movies: 0,
        matched_series: 0,
        matched_episodes: 0,
        images_cached: 0,
    };
    let mut seen_ids: HashSet<String> = HashSet::new();
    let total_folders = folders.len();

    for (fi, folder) in folders.iter().enumerate() {
        on_progress(ScanProgress {
            stage: "scanning".into(),
            message: format!("Explorando «{}»…", folder.path),
            current: fi,
            total: total_folders.max(1),
            done: false,
            error: None,
        });
        let root = PathBuf::from(&folder.path);
        if !root.is_dir() {
            outcome.warnings.push(format!("La carpeta {} no está disponible.", folder.path));
            continue;
        }
        let mut ctx = ScanCtx {
            folder,
            existing_by_id: &existing_by_id,
            snapshot,
            images_dir,
            stills_dir,
            episode_cache,
            jellyfin_people_dir,
            people_cache_dir,
            outcome,
            seen_ids: std::mem::take(&mut seen_ids),
        };

        match folder.kind {
            crate::models::FolderKind::Movies => {
                let mut files = Vec::new();
                collect_video_files(&root, &mut files, 0);
                let mut counts: HashMap<PathBuf, usize> = HashMap::new();
                for f in &files {
                    if let Some(p) = f.parent() {
                        *counts.entry(p.to_path_buf()).or_insert(0) += 1;
                    }
                }
                let collections = collections_by_dir(&files, &root);
                for f in &files {
                    let collection = f.parent().and_then(|p| collections.get(p));
                    ctx.scan_movie_file(f, &counts, collection);
                }
            }
            crate::models::FolderKind::Series => {
                let mut dirs: Vec<PathBuf> = Vec::new();
                if let Ok(rd) = fs::read_dir(&root) {
                    for e in rd.flatten() {
                        let p = e.path();
                        if p.is_dir() {
                            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                            if !name.starts_with('.') && !is_sample_or_extra(name) {
                                dirs.push(p);
                            }
                        }
                    }
                }
                dirs.sort();
                for d in &dirs {
                    ctx.scan_series_dir(d);
                }
            }
            crate::models::FolderKind::Mixed => {
                let mut series_dirs: Vec<PathBuf> = Vec::new();
                let mut movie_dirs: Vec<PathBuf> = Vec::new();
                let mut root_files: Vec<PathBuf> = Vec::new();
                if let Ok(rd) = fs::read_dir(&root) {
                    for e in rd.flatten() {
                        let p = e.path();
                        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                        if name.starts_with('.') || is_sample_or_extra(&name) {
                            continue;
                        }
                        if p.is_dir() {
                            if looks_like_series_dir(&p) {
                                series_dirs.push(p);
                            } else {
                                movie_dirs.push(p);
                            }
                        } else if p.is_file() && is_video_file(&p) {
                            root_files.push(p);
                        }
                    }
                }
                series_dirs.sort();
                movie_dirs.sort();
                for d in &series_dirs {
                    ctx.scan_series_dir(d);
                }
                let mut files: Vec<PathBuf> = Vec::new();
                for f in &root_files {
                    if !is_sample_or_extra(f.file_stem().and_then(|s| s.to_str()).unwrap_or("")) {
                        files.push(f.clone());
                    }
                }
                for d in &movie_dirs {
                    let before = files.len();
                    collect_video_files(d, &mut files, 0);
                    let _ = before;
                }
                let mut counts: HashMap<PathBuf, usize> = HashMap::new();
                for f in &files {
                    if let Some(p) = f.parent() {
                        *counts.entry(p.to_path_buf()).or_insert(0) += 1;
                    }
                }
                let collections = collections_by_dir(&files, &root);
                for f in &files {
                    let collection = f.parent().and_then(|p| collections.get(p));
                    ctx.scan_movie_file(f, &counts, collection);
                }
            }
        }
        outcome = ctx.outcome;
        seen_ids = ctx.seen_ids;
    }

    // Orden alfabético estable para la biblioteca
    outcome.items.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jellyfin::JellyfinSnapshot;
    use crate::models::FolderKind;
    use std::fs;

    fn temp_dir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("mohov_scan_{}_{}_{}", tag, std::process::id(), unix_now()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn touch(path: &Path, bytes: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, vec![1u8; bytes]).unwrap();
    }

    #[test]
    fn scans_movies_series_and_local_art() {
        let root = temp_dir("basic");
        let movies = root.join("Movies");
        let series = root.join("Series");
        fs::create_dir_all(&movies).unwrap();
        fs::create_dir_all(&series).unwrap();
        touch(&movies.join("Klaus (2019)").join("Klaus (2019).mp4"), 128);
        touch(&movies.join("Klaus (2019)").join("Klaus (2019)-poster.jpg"), 32);
        touch(&movies.join("Klaus (2019)").join("Klaus (2019)-backdrop.jpg"), 32);
        touch(&movies.join("Backrooms.Sin.Salida.2026.1080P-Dual-Lat").join("Backrooms.Sin.Salida.2026.1080P-Dual-Lat.mkv"), 64);
        touch(&series.join("Gravity Falls (2012)").join("Season 01").join("Gravity Falls T01-E01.mp4"), 64);
        touch(&series.join("Gravity Falls (2012)").join("Season 01").join("Gravity Falls T01-E02.mp4"), 64);
        touch(&series.join("Gravity Falls (2012)").join("Season 2").join("Gravity Falls T02-E01.mp4"), 64);
        touch(&series.join("Empty Show").join("folder.jpg"), 20);

        let folders = vec![
            LibraryFolder { id: "fd_movies".into(), path: path_to_string(&movies), kind: FolderKind::Movies, added_at: 1, available: true, item_count: 0 },
            LibraryFolder { id: "fd_series".into(), path: path_to_string(&series), kind: FolderKind::Series, added_at: 1, available: true, item_count: 0 },
        ];
        let images = root.join("images");
        let snap = JellyfinSnapshot::default();
        let outcome = scan_library(&folders, &[], &snap, &images, &images.join("episode-stills"), &HashMap::new(), None, &images.join("people"), |_| {});
        assert_eq!(outcome.items.len(), 4);
        let klaus = outcome.items.iter().find(|i| i.title == "Klaus").unwrap();
        assert_eq!(klaus.year, Some(2019));
        assert!(klaus.poster.is_some());
        assert!(klaus.backdrop.is_some());
        let backrooms = outcome.items.iter().find(|i| i.title == "Backrooms Sin Salida").unwrap();
        assert_eq!(backrooms.year, Some(2026));
        let gf = outcome.items.iter().find(|i| i.title.starts_with("Gravity Falls")).unwrap();
        assert_eq!(gf.kind, MediaKind::Series);
        assert_eq!(gf.episodes.len(), 3);
        assert_eq!(gf.episodes[0].season, 1);
        assert_eq!(gf.episodes[0].episode, 1);
        assert_eq!(gf.episodes[2].season, 2);
        let empty = outcome.items.iter().find(|i| i.title == "Empty Show").unwrap();
        assert_eq!(empty.episodes.len(), 0);
        assert!(empty.poster.is_some());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn seeds_from_jellyfin_snapshot_by_path() {
        let root = temp_dir("jellyfin");
        let movies = root.join("Movies");
        let file = movies.join("Backrooms.Sin.salida.2026.1080p-Dual-Lat").join("Backrooms.Sin.Salida.2026.1080P-Dual-Lat.mkv");
        touch(&file, 64);
        let art = movies.join("Backrooms.Sin.salida.2026.1080p-Dual-Lat").join("folder.jpg");
        touch(&art, 32);

        let mut snap = JellyfinSnapshot::default();
        snap.movies_by_path.insert(
            normalize_key_path(&path_to_string(&file)),
            JfTitle {
                title: "Backrooms".into(),
                year: Some(2026),
                overview: Some("Sinopsis en español".into()),
                rating: Some(7.1),
                genres: vec!["Terror".into()],
                poster_src: Some(path_to_string(&art)),
                ..Default::default()
            },
        );
        let folders = vec![LibraryFolder { id: "fd1".into(), path: path_to_string(&movies), kind: FolderKind::Movies, added_at: 1, available: true, item_count: 0 }];
        let outcome = scan_library(&folders, &[], &snap, &root.join("images"), &root.join("episode-stills"), &HashMap::new(), None, &root.join("people"), |_| {});
        assert_eq!(outcome.matched_movies, 1);
        let item = &outcome.items[0];
        assert_eq!(item.title, "Backrooms");
        assert_eq!(item.metadata_source, "jellyfin");
        assert_eq!(item.overview.as_deref(), Some("Sinopsis en español"));
        assert!(item.poster.is_some());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn preserves_online_metadata_across_scans() {
        let root = temp_dir("preserve");
        let movies = root.join("Movies");
        touch(&movies.join("Film").join("Film (2020).mp4"), 64);
        let folders = vec![LibraryFolder { id: "fd".into(), path: path_to_string(&movies), kind: FolderKind::Movies, added_at: 1, available: true, item_count: 0 }];
        let snap = JellyfinSnapshot::default();
        let first = scan_library(&folders, &[], &snap, &root.join("images"), &root.join("episode-stills"), &HashMap::new(), None, &root.join("people"), |_| {});
        let mut existing = first.items[0].clone();
        existing.title = "Film enriquecida".into();
        existing.metadata_source = "tmdb".into();
        existing.overview = Some("Overview TMDB".into());
        let second = scan_library(&folders, &[existing], &snap, &root.join("images"), &root.join("episode-stills"), &HashMap::new(), None, &root.join("people"), |_| {});
        assert_eq!(second.items[0].title, "Film enriquecida");
        assert_eq!(second.items[0].metadata_source, "tmdb");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn groups_shared_movie_folders_as_collections() {
        let root = temp_dir("sagas");
        let movies = root.join("Movies");
        let saga = movies.join("Crepúsculo");
        for n in 1..=5 {
            touch(&saga.join(format!("Crepúsculo-{n}.mp4")), 32);
        }
        let it = movies.join("IT");
        touch(&it.join("IT Chapter One (2017).mp4"), 32);
        touch(&it.join("IT Chapter Two (2019).mkv"), 32);
        touch(&movies.join("Klaus").join("Klaus (2019).mp4"), 32);
        touch(&movies.join("Suelta (2020).mp4"), 32);

        let folders = vec![LibraryFolder {
            id: "fd".into(),
            path: path_to_string(&movies),
            kind: FolderKind::Movies,
            added_at: 1,
            available: true,
            item_count: 0,
        }];
        let outcome = scan_library(
            &folders,
            &[],
            &JellyfinSnapshot::default(),
            &root.join("images"),
            &root.join("episode-stills"),
            &HashMap::new(),
            None,
            &root.join("people"),
            |_| {},
        );
        assert_eq!(outcome.items.len(), 9);

        let twilight: Vec<_> = outcome.items.iter().filter(|i| i.folder_path == path_to_string(&saga)).collect();
        assert_eq!(twilight.len(), 5);
        let twilight_id = twilight[0].collection_id.clone().expect("Crepúsculo debe ser colección");
        assert!(twilight_id.starts_with("col_"));
        assert!(twilight.iter().all(|i| i.collection_id.as_deref() == Some(twilight_id.as_str())));
        assert!(twilight.iter().all(|i| i.collection_title.as_deref() == Some("Crepúsculo")));

        let it_items: Vec<_> = outcome.items.iter().filter(|i| i.folder_path == path_to_string(&it)).collect();
        assert_eq!(it_items.len(), 2);
        let it_id = it_items[0].collection_id.clone().expect("IT debe ser colección");
        assert_ne!(it_id, twilight_id);
        assert!(it_items.iter().all(|i| i.collection_id.as_deref() == Some(it_id.as_str())));
        assert!(it_items.iter().all(|i| i.collection_title.as_deref() == Some("IT")));

        let solo_folder = outcome.items.iter().find(|i| i.title.starts_with("Klaus")).unwrap();
        assert!(solo_folder.collection_id.is_none());
        let solo_root = outcome.items.iter().find(|i| i.file_path.as_deref().unwrap_or("").ends_with("Suelta (2020).mp4")).unwrap();
        assert!(solo_root.collection_id.is_none());
        let _ = fs::remove_dir_all(&root);
    }
}

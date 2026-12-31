use crate::config::Paths;
use crate::images::cache_local_image;
use crate::models::{CastMember, FolderKind, JellyfinReport, LibraryFolder};
use crate::util::{
    normalize_key_path, path_to_string, unix_now, write_atomic, xml_unescape,
};
use regex::Regex;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

// ───────────────────────── Detección de la instalación ─────────────────────────

#[derive(Clone, Debug, Default)]
pub struct JellyfinDetection {
    pub found: bool,
    pub data_dir: Option<PathBuf>,
    pub db_path: Option<PathBuf>,
    pub server_name: Option<String>,
    pub preferred_language: Option<String>,
    pub folders: Vec<(PathBuf, FolderKind)>,
}

fn candidate_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(custom) = std::env::var("MOHOV_JELLYFIN_DIR") {
        if !custom.trim().is_empty() {
            out.push(PathBuf::from(custom));
        }
    }
    if let Ok(program_data) = std::env::var("PROGRAMDATA") {
        out.push(Path::new(&program_data).join("Jellyfin").join("Server"));
        out.push(Path::new(&program_data).join("Jellyfin"));
    }
    if let Some(local) = dirs::data_local_dir() {
        out.push(local.join("Jellyfin").join("Server"));
    }
    if let Some(roaming) = dirs::data_dir() {
        out.push(roaming.join("Jellyfin").join("Server"));
    }
    out
}

fn looks_like_server_dir(dir: &Path) -> bool {
    dir.join("config").join("system.xml").is_file()
        || dir.join("data").join("jellyfin.db").is_file()
        || dir.join("root").join("default").is_dir()
}

fn extract_tag(xml: &str, tag: &str) -> Option<String> {
    let re = Regex::new(&format!(r"(?s)<{}>(.*?)</{}>", regex::escape(tag), regex::escape(tag))).ok()?;
    let value = re.captures(xml)?.get(1)?.as_str().trim().to_string();
    if value.is_empty() {
        None
    } else {
        Some(xml_unescape(&value))
    }
}

pub fn discover() -> JellyfinDetection {
    for base in candidate_dirs() {
        if !looks_like_server_dir(&base) {
            continue;
        }
        // Si apuntamos a ...\Jellyfin en lugar de ...\Jellyfin\Server, bajar un nivel.
        let data_dir = if base.join("config").is_dir() || base.join("root").is_dir() || base.join("data").is_dir() {
            base.clone()
        } else if base.join("Server").is_dir() {
            base.join("Server")
        } else {
            base.clone()
        };
        let mut detection = JellyfinDetection {
            found: true,
            data_dir: Some(data_dir.clone()),
            db_path: None,
            server_name: None,
            preferred_language: None,
            folders: Vec::new(),
        };
        let db = data_dir.join("data").join("jellyfin.db");
        if db.is_file() {
            detection.db_path = Some(db);
        }
        if let Ok(xml) = fs::read_to_string(data_dir.join("config").join("system.xml")) {
            detection.server_name = extract_tag(&xml, "ServerName");
            detection.preferred_language = extract_tag(&xml, "PreferredMetadataLanguage");
        }
        let root_default = data_dir.join("root").join("default");
        if let Ok(rd) = fs::read_dir(&root_default) {
            let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            dirs.sort();
            let path_re = Regex::new(r"(?s)<MediaPathInfo>\s*<Path>(.*?)</Path>\s*</MediaPathInfo>").unwrap();
            for lib_dir in dirs {
                let Some(options) = fs::read_to_string(lib_dir.join("options.xml")).ok() else { continue };
                if options.contains("<Enabled>false</Enabled>") {
                    continue;
                }
                let has_movie = options.contains("<Type>Movie</Type>");
                let has_series = options.contains("<Type>Series</Type>");
                let dir_name = lib_dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
                let kind = if has_movie && has_series {
                    FolderKind::Mixed
                } else if has_series || dir_name.contains("serie") || dir_name.contains("show") || dir_name.contains("tv") {
                    FolderKind::Series
                } else if has_movie || dir_name.contains("pelic") || dir_name.contains("movie") || dir_name.contains("film") {
                    FolderKind::Movies
                } else {
                    FolderKind::Mixed
                };
                for caps in path_re.captures_iter(&options) {
                    if let Some(m) = caps.get(1) {
                        let raw = xml_unescape(m.as_str().trim());
                        if raw.is_empty() {
                            continue;
                        }
                        let p = PathBuf::from(&raw);
                        if p.is_dir() {
                            let norm = normalize_key_path(&path_to_string(&p));
                            if !detection.folders.iter().any(|(existing, _)| normalize_key_path(&path_to_string(existing)) == norm) {
                                detection.folders.push((p, kind.clone()));
                            }
                        } else {
                            eprintln!("[MoHov] Carpeta de Jellyfin no disponible: {}", p.display());
                        }
                    }
                }
            }
        }
        return detection;
    }
    JellyfinDetection::default()
}

pub fn folders_from_detection(detection: &JellyfinDetection) -> Vec<LibraryFolder> {
    detection
        .folders
        .iter()
        .map(|(path, kind)| {
            let text = path_to_string(path);
            LibraryFolder {
                id: crate::util::stable_id("fd", &text),
                path: text,
                kind: kind.clone(),
                added_at: unix_now(),
                available: true,
                item_count: 0,
            }
        })
        .collect()
}

// ───────────────────────── Snapshot de metadatos ─────────────────────────

pub const SNAPSHOT_SCHEMA: u32 = 2;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct JellyfinSnapshot {
    pub schema: u32,
    pub db_mtime: u64,
    pub db_size: u64,
    pub imported_at: i64,
    pub movies_by_path: HashMap<String, JfTitle>,
    pub series_by_folder: HashMap<String, JfTitle>,
    pub episodes_by_path: HashMap<String, Vec<JfEpisode>>,
    /// Episodios de cada serie indexados por la carpeta de la serie y numerados
    /// según Jellyfin (temporada/episodio). Sirve para remapear títulos cuando el
    /// nombre del archivo usa numeración correlativa simple (p. ej. "Serie - 001").
    pub episodes_by_series: HashMap<String, Vec<JfEpisode>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct JfTitle {
    pub title: String,
    pub original_title: Option<String>,
    pub year: Option<i32>,
    pub overview: Option<String>,
    pub rating: Option<f32>,
    pub content_rating: Option<String>,
    pub runtime_min: Option<i32>,
    pub genres: Vec<String>,
    pub tagline: Option<String>,
    pub studios: Vec<String>,
    pub directors: Vec<String>,
    pub cast: Vec<CastMember>,
    pub provider_ids: BTreeMap<String, String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub poster_src: Option<String>,
    pub backdrop_src: Option<String>,
    pub logo_src: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct JfEpisode {
    pub title: String,
    pub overview: Option<String>,
    pub season: Option<i32>,
    pub episode: Option<i32>,
    pub runtime_min: Option<i32>,
    pub rating: Option<f32>,
}

fn split_pipe(value: Option<String>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(raw) = value {
        for part in raw.split('|') {
            let p = part.trim();
            if !p.is_empty() && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(p)) {
                out.push(p.to_string());
            }
        }
    }
    out
}

fn ticks_to_minutes(ticks: Option<i64>) -> Option<i32> {
    let t = ticks?;
    if t <= 0 {
        return None;
    }
    let mins = ((t as f64) / 600_000_000.0).round() as i32;
    if mins > 0 {
        Some(mins)
    } else {
        None
    }
}

fn file_stamp(path: &Path) -> (u64, u64) {
    match fs::metadata(path) {
        Ok(m) => {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            (mtime, m.len())
        }
        Err(_) => (0, 0),
    }
}

pub fn load_or_import_snapshot(paths: &Paths, detection: &JellyfinDetection) -> JellyfinSnapshot {
    let Some(db_path) = &detection.db_path else {
        return JellyfinSnapshot::default();
    };
    let (mtime, size) = file_stamp(db_path);
    if let Ok(raw) = fs::read_to_string(&paths.jellyfin_snapshot_file) {
        if let Ok(snap) = serde_json::from_str::<JellyfinSnapshot>(&raw) {
            if snap.schema == SNAPSHOT_SCHEMA
                && snap.db_mtime == mtime
                && snap.db_size == size
                && (!snap.movies_by_path.is_empty() || !snap.series_by_folder.is_empty())
            {
                return snap;
            }
        }
    }
    match import_snapshot(db_path, &paths.cache_dir, mtime, size) {
        Ok(snap) => {
            if let Ok(bytes) = serde_json::to_vec(&snap) {
                let _ = write_atomic(&paths.jellyfin_snapshot_file, &bytes);
            }
            snap
        }
        Err(err) => {
            eprintln!("[MoHov] No se pudo importar la base de Jellyfin: {err}");
            JellyfinSnapshot::default()
        }
    }
}

fn import_snapshot(db_path: &Path, cache_dir: &Path, mtime: u64, size: u64) -> Result<JellyfinSnapshot, String> {
    let temp = cache_dir.join(format!("jf_import_{}_{}", std::process::id(), unix_now()));
    fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let db_copy = temp.join("jellyfin.db");
    // Copiar base + WAL garantiza una foto consistente aunque Jellyfin esté en ejecución.
    for (suffix, required) in [("", true), ("-wal", false), ("-shm", false)] {
        let src = PathBuf::from(format!("{}{}", db_path.display(), suffix));
        if src.is_file() {
            let dst = PathBuf::from(format!("{}{}", db_copy.display(), suffix));
            let mut last_err = None;
            for _ in 0..3 {
                match fs::copy(&src, &dst) {
                    Ok(_) => {
                        last_err = None;
                        break;
                    }
                    Err(e) => {
                        last_err = Some(e);
                        std::thread::sleep(std::time::Duration::from_millis(120));
                    }
                }
            }
            if required {
                if let Some(e) = last_err {
                    let _ = fs::remove_dir_all(&temp);
                    return Err(format!("No se pudo copiar jellyfin.db: {e}"));
                }
            }
        }
    }
    let result = (|| -> Result<JellyfinSnapshot, String> {
        let conn = Connection::open_with_flags(&db_copy, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| format!("No se pudo abrir la copia de jellyfin.db: {e}"))?;
        read_snapshot(&conn, mtime, size)
    })();
    let _ = fs::remove_dir_all(&temp);
    result
}

fn read_snapshot(conn: &Connection, mtime: u64, size: u64) -> Result<JellyfinSnapshot, String> {
    let mut snap = JellyfinSnapshot {
        schema: SNAPSHOT_SCHEMA,
        db_mtime: mtime,
        db_size: size,
        imported_at: unix_now(),
        ..Default::default()
    };

    // Proveedores externos (IMDb / TMDB / TVDB)
    let mut providers: HashMap<String, BTreeMap<String, String>> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT ItemId, ProviderId, ProviderValue FROM BaseItemProviders") {
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        }) {
            for row in rows.flatten() {
                let (item, pid, value) = row;
                let Some(value) = value else { continue };
                let key = match pid.to_lowercase().as_str() {
                    "imdb" => "imdb",
                    "tmdb" => "tmdb",
                    "tvdb" => "tvdb",
                    _ => continue,
                };
                providers.entry(item).or_default().insert(key.to_string(), value);
            }
        }
    }

    // Reparto y directores
    let mut cast_map: HashMap<String, Vec<CastMember>> = HashMap::new();
    let mut directors_map: HashMap<String, Vec<String>> = HashMap::new();
    let crew_jobs = [
        "director", "producer", "executive producer", "writer", "screenplay", "story", "creator",
        "editor", "director of photography", "original music composer", "composer", "novel",
        "teleplay", "author", "production design", "art direction", "costume design", "sound",
        "casting", "co-producer", "associate producer", "line producer", "supervising producer",
    ];
    if let Ok(mut stmt) = conn.prepare(
        "SELECT m.ItemId, p.Name, m.Role, p.PersonType FROM PeopleBaseItemMap m JOIN Peoples p ON p.Id = m.PeopleId",
    ) {
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        }) {
            for (item, name, role, ptype) in rows.flatten() {
                let role = role.unwrap_or_default();
                let role_lc = role.to_lowercase();
                let ptype = ptype.unwrap_or_default();
                let is_job = crew_jobs.contains(&role_lc.as_str());
                if ptype.eq_ignore_ascii_case("Director") || (role_lc == "director" && !name.trim().is_empty()) {
                    let entry = directors_map.entry(item.clone()).or_default();
                    if !entry.iter().any(|x| x.eq_ignore_ascii_case(&name)) {
                        entry.push(name.clone());
                    }
                }
                if (ptype.eq_ignore_ascii_case("Actor") || ptype.is_empty()) && !is_job && !role_lc.contains("producer") && !name.trim().is_empty() {
                    let entry = cast_map.entry(item).or_default();
                    if entry.len() < 12 && !entry.iter().any(|c| c.name.eq_ignore_ascii_case(&name)) {
                        entry.push(CastMember { name, role, photo: None });
                    }
                }
            }
        }
    }

    // Imágenes locales registradas por Jellyfin
    let mut images: HashMap<String, (Option<String>, Option<String>, Option<String>)> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT ItemId, ImageType, Path FROM BaseItemImageInfos") {
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        }) {
            for (item, itype, path) in rows.flatten() {
                let Some(path) = path else { continue };
                let entry = images.entry(item).or_default();
                match itype {
                    0 => {
                        if entry.0.is_none() {
                            entry.0 = Some(path);
                        }
                    }
                    2 => entry.1 = Some(path),
                    5 => {
                        if entry.1.is_none() {
                            entry.1 = Some(path);
                        }
                    }
                    4 => {
                        if entry.2.is_none() {
                            entry.2 = Some(path);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    // Códigos de video/audio
    let mut codecs: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT ItemId, StreamType, Codec, IsDefault FROM MediaStreamInfos") {
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<i64>>(3)?,
            ))
        }) {
            for (item, stype, codec, is_default) in rows.flatten() {
                let Some(codec) = codec else { continue };
                // StreamType 1 = Video, 0 = Audio
                let entry = codecs.entry(item).or_default();
                let preferred = is_default.unwrap_or(1) == 1;
                if stype == 1 && (entry.0.is_none() || preferred) {
                    entry.0 = Some(codec);
                } else if stype == 0 && (entry.1.is_none() || preferred) {
                    entry.1 = Some(codec);
                }
            }
        }
    }

    // Películas
    if let Ok(mut stmt) = conn.prepare(
        "SELECT Id, Name, OriginalTitle, ProductionYear, Overview, CommunityRating, OfficialRating, Genres, RunTimeTicks, Tagline, Studios, Path, Width, Height FROM BaseItems WHERE Type LIKE '%Movies.Movie'",
    ) {
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<i64>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<f64>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<i64>>(8)?,
                row.get::<_, Option<String>>(9)?,
                row.get::<_, Option<String>>(10)?,
                row.get::<_, Option<String>>(11)?,
                row.get::<_, Option<i64>>(12)?,
                row.get::<_, Option<i64>>(13)?,
            ))
        }) {
            for row in rows.flatten() {
                let (id, name, original, year, overview, rating, content_rating, genres, ticks, tagline, studios, path, width, height) = row;
                let Some(path) = path else { continue };
                let Some(name) = name else { continue };
                let img = images.get(&id).cloned().unwrap_or_default();
                let (vcodec, acodec) = codecs.get(&id).cloned().unwrap_or_default();
                let title = JfTitle {
                    title: name,
                    original_title: original.filter(|s| !s.trim().is_empty()),
                    year: year.map(|y| y as i32).filter(|y| *y > 1800),
                    overview: overview.filter(|s| !s.trim().is_empty()),
                    rating: rating.map(|r| (r as f32 * 10.0).round() / 10.0),
                    content_rating: content_rating.filter(|s| !s.trim().is_empty()),
                    runtime_min: ticks_to_minutes(ticks),
                    genres: split_pipe(genres),
                    tagline: tagline.filter(|s| !s.trim().is_empty()),
                    studios: split_pipe(studios),
                    directors: directors_map.get(&id).cloned().unwrap_or_default(),
                    cast: cast_map.get(&id).cloned().unwrap_or_default(),
                    provider_ids: providers.get(&id).cloned().unwrap_or_default(),
                    width: width.map(|w| w as i32).filter(|w| *w > 0),
                    height: height.map(|h| h as i32).filter(|h| *h > 0),
                    video_codec: vcodec,
                    audio_codec: acodec,
                    poster_src: img.0,
                    backdrop_src: img.1,
                    logo_src: img.2,
                };
                snap.movies_by_path.insert(normalize_key_path(&path), title);
            }
        }
    }

    // Series
    let mut series_path_by_id: HashMap<String, String> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT Id, Name, OriginalTitle, ProductionYear, Overview, CommunityRating, OfficialRating, Genres, RunTimeTicks, Tagline, Studios, Path FROM BaseItems WHERE Type LIKE '%TV.Series'",
    ) {
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<i64>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<f64>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<i64>>(8)?,
                row.get::<_, Option<String>>(9)?,
                row.get::<_, Option<String>>(10)?,
                row.get::<_, Option<String>>(11)?,
            ))
        }) {
            for row in rows.flatten() {
                let (id, name, original, year, overview, rating, content_rating, genres, ticks, tagline, studios, path) = row;
                let Some(path) = path else { continue };
                let Some(name) = name else { continue };
                let img = images.get(&id).cloned().unwrap_or_default();
                let title = JfTitle {
                    title: name,
                    original_title: original.filter(|s| !s.trim().is_empty()),
                    year: year.map(|y| y as i32).filter(|y| *y > 1800),
                    overview: overview.filter(|s| !s.trim().is_empty()),
                    rating: rating.map(|r| (r as f32 * 10.0).round() / 10.0),
                    content_rating: content_rating.filter(|s| !s.trim().is_empty()),
                    runtime_min: ticks_to_minutes(ticks),
                    genres: split_pipe(genres),
                    tagline: tagline.filter(|s| !s.trim().is_empty()),
                    studios: split_pipe(studios),
                    directors: directors_map.get(&id).cloned().unwrap_or_default(),
                    cast: cast_map.get(&id).cloned().unwrap_or_default(),
                    provider_ids: providers.get(&id).cloned().unwrap_or_default(),
                    width: None,
                    height: None,
                    video_codec: None,
                    audio_codec: None,
                    poster_src: img.0,
                    backdrop_src: img.1,
                    logo_src: img.2,
                };
                series_path_by_id.insert(id.clone(), normalize_key_path(&path));
                snap.series_by_folder.insert(normalize_key_path(&path), title);
            }
        }
    }

    // Episodios
    if let Ok(mut stmt) = conn.prepare(
        "SELECT Name, Overview, ParentIndexNumber, IndexNumber, RunTimeTicks, CommunityRating, Path, SeriesId FROM BaseItems WHERE Type LIKE '%TV.Episode'",
    ) {
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<i64>>(3)?,
                row.get::<_, Option<i64>>(4)?,
                row.get::<_, Option<f64>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
            ))
        }) {
            for (name, overview, season, episode, ticks, rating, path, series_id) in rows.flatten() {
                let Some(path) = path else { continue };
                let Some(name) = name else { continue };
                let ep = JfEpisode {
                    title: name,
                    overview: overview.filter(|s| !s.trim().is_empty()),
                    season: season.map(|s| s as i32),
                    episode: episode.map(|e| e as i32),
                    runtime_min: ticks_to_minutes(ticks),
                    rating: rating.map(|r| (r as f32 * 10.0).round() / 10.0),
                };
                snap.episodes_by_path.entry(normalize_key_path(&path)).or_default().push(ep.clone());
                if let Some(sid) = series_id {
                    if let Some(series_path) = series_path_by_id.get(&sid) {
                        snap.episodes_by_series.entry(series_path.clone()).or_default().push(ep);
                    }
                }
            }
        }
    }

    Ok(snap)
}

/// Copia a la caché de MoHov las imágenes que Jellyfin descargó para un título.
pub fn cache_jellyfin_art(
    images_dir: &Path,
    item_id: &str,
    poster_src: &Option<String>,
    backdrop_src: &Option<String>,
    logo_src: &Option<String>,
) -> (Option<String>, Option<String>, Option<String>, usize) {
    let mut copied = 0usize;
    let copy = |src: &Option<String>, name: &str, copied: &mut usize| -> Option<String> {
        let src = src.as_ref()?;
        let path = Path::new(src);
        if !path.is_file() {
            return None;
        }
        let existed = images_dir.join(item_id).join(format!("{name}.{}", path.extension().and_then(|e| e.to_str()).unwrap_or("jpg"))).is_file();
        let dest = cache_local_image(path, images_dir, item_id, name)?;
        if !existed {
            *copied += 1;
        }
        Some(dest)
    };
    let poster = copy(poster_src, "poster", &mut copied);
    let backdrop = copy(backdrop_src, "backdrop", &mut copied);
    let logo = copy(logo_src, "logo", &mut copied);
    (poster, backdrop, logo, copied)
}

pub fn build_report(
    detection: &JellyfinDetection,
    _snapshot: &JellyfinSnapshot,
    folders: &[LibraryFolder],
    matched_movies: usize,
    matched_series: usize,
    matched_episodes: usize,
    images_cached: usize,
) -> JellyfinReport {
    if !detection.found {
        return JellyfinReport {
            detected: false,
            message: "Jellyfin no está instalado o no se detectó en este equipo. MoHov funciona igual sin él: añade tus carpetas de películas y series y la app identificará los títulos y descargará sus portadas.".into(),
            ..Default::default()
        };
    }
    let server = detection.server_name.clone().unwrap_or_else(|| "Jellyfin".into());
    let folder_count = folders.len();
    let message = if matched_movies + matched_series > 0 {
        format!(
            "Configuración de Jellyfin «{}» leída: {} carpeta(s), {} película(s), {} serie(s) y {} episodio(s) con metadatos importados.",
            server, folder_count, matched_movies, matched_series, matched_episodes
        )
    } else if folder_count > 0 {
        format!("Se detectó Jellyfin «{}» y se añadieron {} carpeta(s) de medios.", server, folder_count)
    } else {
        format!("Se detectó Jellyfin «{}», pero no se encontraron carpetas de biblioteca configuradas.", server)
    };
    JellyfinReport {
        detected: true,
        server_name: detection.server_name.clone(),
        data_dir: detection.data_dir.as_ref().map(|p| path_to_string(p)),
        folder_count,
        matched_movies,
        matched_series,
        matched_episodes,
        images_cached,
        message,
    }
}

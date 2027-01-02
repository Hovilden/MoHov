use crate::config::{save_library, save_settings};
use crate::jellyfin::{
    build_report, discover, folders_from_detection, load_or_import_snapshot, JellyfinDetection,
};
use crate::metadata;
use crate::models::{
    Bootstrap, FolderKind, HistoryEntry, JellyfinReport, LibraryFolder, LibraryPayload, LibraryStats,
    MediaItem, MediaKind, ProgressEntry, ScanProgress, ScanResult,
};
use crate::player::enhancement_catalog;
use crate::scanner::{scan_library, ScanOutcome};
use crate::state::AppState;
use crate::tray;
use crate::util::{normalize_key_path, path_to_string, stable_id, unix_now};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, Runtime};

// ───────────────────────── Utilidades de estado ─────────────────────────

pub fn emit_progress<R: Runtime>(app: &AppHandle<R>, progress: ScanProgress) {
    let _ = app.emit("mohov://scan-progress", progress);
}

pub fn emit_library<R: Runtime>(app: &AppHandle<R>, payload: &LibraryPayload) {
    let _ = app.emit("mohov://library-updated", payload.clone());
}

pub fn build_payload(state: &AppState) -> LibraryPayload {
    let settings = state.settings.lock().map(|g| g.clone()).unwrap_or_default();
    let lib = state.library.lock().map(|g| g.clone()).unwrap_or_default();
    let items: Vec<_> = lib.items.iter().map(|i| i.to_summary()).collect();

    let mut counts: HashMap<String, usize> = HashMap::new();
    for item in &lib.items {
        *counts.entry(item.library_folder_id.clone()).or_insert(0) += 1;
    }
    let folders: Vec<LibraryFolder> = settings
        .folders
        .iter()
        .map(|f| {
            let mut f = f.clone();
            f.available = Path::new(&f.path).is_dir();
            f.item_count = counts.get(&f.id).copied().unwrap_or(0);
            f
        })
        .collect();

    let movies = items.iter().filter(|i| matches!(i.kind, crate::models::MediaKind::Movie)).count();
    let series = items.iter().filter(|i| matches!(i.kind, crate::models::MediaKind::Series)).count();
    let episodes: usize = items.iter().map(|i| i.episode_count).sum();
    let mut genres: HashSet<String> = HashSet::new();
    for i in &items {
        for g in &i.genres {
            let n = crate::util::normalize_title(g);
            if !n.is_empty() {
                genres.insert(n);
            }
        }
    }
    let mut total_runtime: i64 = 0;
    let mut size_bytes: u64 = 0;
    for item in &lib.items {
        match item.kind {
            crate::models::MediaKind::Movie => {
                total_runtime += item.runtime_min.unwrap_or(0) as i64;
                size_bytes += item.file_size.unwrap_or(0);
            }
            crate::models::MediaKind::Series => {
                for ep in &item.episodes {
                    total_runtime += ep.runtime_min.unwrap_or(0) as i64;
                    size_bytes += ep.file_size.unwrap_or(0);
                }
            }
        }
    }
    let stats = LibraryStats {
        movies,
        series,
        episodes,
        genres: genres.len(),
        total_runtime_min: total_runtime,
        size_bytes,
        folders_available: folders.iter().filter(|f| f.available).count(),
    };

    // Las etiquetas de progreso se recalculan con la temporada/episodio actuales:
    // así "Continuar viendo" refleja el orden real aunque el archivo haya cambiado de sitio.
    let mut progress = lib.progress.clone();
    for entry in progress.values_mut() {
        let Some(item) = lib.items.iter().find(|i| i.id == entry.media_id) else { continue };
        let label = match item.kind {
            crate::models::MediaKind::Movie => Some(item.title.clone()),
            crate::models::MediaKind::Series => entry.episode_id.as_ref().and_then(|id| {
                item.episodes.iter().find(|e| &e.id == id).map(|ep| {
                    let season = if ep.season == 0 { "Especiales".to_string() } else { format!("T{}", ep.season) };
                    format!("{} · {} E{} · {}", item.title, season, ep.episode, ep.title)
                })
            }),
        };
        if let Some(label) = label {
            entry.label = label;
        }
    }

    LibraryPayload {
        items,
        progress,
        folders,
        stats,
        scanning: state.scanning.load(Ordering::SeqCst) || state.initializing.load(Ordering::SeqCst),
        last_scan_at: lib.last_scan_at,
        jellyfin: lib.jellyfin.clone(),
        history: crate::history::sorted(&lib.history),
    }
}

pub fn bootstrap(state: &AppState) -> Bootstrap {
    let settings = state.settings.lock().map(|g| g.clone()).unwrap_or_default();
    let api = unsafe { libmpv2_sys::mpv_client_api_version() };
    Bootstrap {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        settings,
        library: build_payload(state),
        autostart_enabled: tray::is_autostart_enabled(),
        autostart_supported: tray::autostart_supported(),
        paths: state.paths.info(),
        mpv_version: format!("libmpv {}.{}", api >> 16, api & 0xffff),
        enhancements: enhancement_catalog(),
    }
}

// ───────────────────────── Inicialización y escaneo ─────────────────────────

fn detect_and_seed_folders(state: &AppState) -> bool {
    let detection = discover();
    if !detection.found || detection.folders.is_empty() {
        return false;
    }
    let settings_snapshot = state.settings.lock().map(|g| g.clone()).unwrap_or_default();
    if !settings_snapshot.folders.is_empty() {
        return false;
    }
    let new_folders = folders_from_detection(&detection);
    if new_folders.is_empty() {
        return false;
    }
    if let Ok(mut settings) = state.settings.lock() {
        settings.folders = new_folders;
        let _ = save_settings(&state.paths, &settings);
    }
    true
}

pub fn init_background(app: AppHandle) {
    let state = app.state::<AppState>();
    let paths = state.paths.clone();

    // Servidor local (Wi-Fi) si quedó activado en una sesión anterior.
    let (server_enabled, server_port) = {
        let s = state.settings.lock().map(|g| g.clone()).unwrap_or_default();
        (s.local_server_enabled, s.local_server_port)
    };
    if server_enabled {
        if let Err(err) = crate::server::start(&app, &state, server_port) {
            eprintln!("[MoHov] No se pudo iniciar el servidor local: {err}");
        }
    }

    let seeded = detect_and_seed_folders(&state);

    // Asegurar que el inicio automático apunte al ejecutable actual.
    let (autostart, scan_on_startup) = {
        let s = state.settings.lock().map(|g| g.clone()).unwrap_or_default();
        (s.autostart, s.scan_on_startup)
    };
    if autostart {
        if let Err(err) = tray::apply_autostart(true) {
            eprintln!("[MoHov] Inicio automático no disponible: {err}");
        }
    }

    let library_empty = state.library.lock().map(|l| l.items.is_empty()).unwrap_or(true);
    let result = if seeded || scan_on_startup || library_empty {
        run_scan(&app, true)
    } else {
        Ok(ScanResult { payload: build_payload(&state), warnings: vec![] })
    };

    state.initializing.store(false, Ordering::SeqCst);
    match result {
        Ok(_res) => {
            let payload = build_payload(&state);
            emit_library(&app, &payload);
        }
        Err(err) => {
            eprintln!("[MoHov] Error en el escaneo inicial: {err}");
            emit_progress(
                &app,
                ScanProgress {
                    stage: "error".into(),
                    message: "No se pudo completar el escaneo inicial".into(),
                    current: 0,
                    total: 0,
                    done: true,
                    error: Some(err),
                },
            );
            let payload = build_payload(&state);
            emit_library(&app, &payload);
        }
    }
    let _ = paths;
}

pub fn run_scan(app: &AppHandle, fill_missing: bool) -> Result<ScanResult, String> {
    let state = app.state::<AppState>();
    if state
        .scanning
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Ya hay un escaneo en curso. Espera a que termine.".into());
    }
    let mut result = run_scan_inner(app, &state, fill_missing);
    state.scanning.store(false, Ordering::SeqCst);
    if let Ok(res) = &mut result {
        res.payload = build_payload(&state);
    }
    match &result {
        Ok(res) => {
            emit_library(app, &res.payload);
            emit_progress(
                app,
                ScanProgress {
                    stage: "done".into(),
                    message: format!(
                        "Biblioteca actualizada: {} películas, {} series y {} episodios.",
                        res.payload.stats.movies, res.payload.stats.series, res.payload.stats.episodes
                    ),
                    current: res.payload.items.len(),
                    total: res.payload.items.len(),
                    done: true,
                    error: None,
                },
            );
        }
        Err(err) => {
            emit_progress(
                app,
                ScanProgress {
                    stage: "error".into(),
                    message: "El escaneo falló".into(),
                    current: 0,
                    total: 0,
                    done: true,
                    error: Some(err.clone()),
                },
            );
        }
    }
    result
}

fn run_scan_inner(app: &AppHandle, state: &AppState, fill_missing: bool) -> Result<ScanResult, String> {
    emit_progress(
        app,
        ScanProgress {
            stage: "discovering".into(),
            message: "Explorando tus carpetas de medios y preparando la biblioteca…".into(),
            current: 0,
            total: 0,
            done: false,
            error: None,
        },
    );

    let settings = state.settings.lock().map(|g| g.clone()).unwrap_or_default();
    let folders = settings.folders.clone();

    // Permitir que el protocolo de assets lea las carpetas de la biblioteca.
    for folder in &folders {
        if Path::new(&folder.path).is_dir() {
            let _ = app.asset_protocol_scope().allow_directory(&folder.path, true);
        }
    }
    let _ = app.asset_protocol_scope().allow_directory(&state.paths.data_dir, true);

    let detection: JellyfinDetection = discover();
    let snapshot = load_or_import_snapshot(&state.paths, &detection);

    let existing_items: Vec<MediaItem> = state
        .library
        .lock()
        .map(|l| l.items.clone())
        .unwrap_or_default();

    let mut warnings: Vec<String> = Vec::new();
    let mut episode_cache = metadata::load_episode_cache(&state.paths.episode_cache_file);
    let jellyfin_people_dir = detection
        .data_dir
        .as_ref()
        .map(|d| d.join("metadata").join("People"))
        .filter(|p| p.is_dir());
    let outcome: ScanOutcome = scan_library(
        &folders,
        &existing_items,
        &snapshot,
        &state.paths.images_dir,
        &state.paths.episode_stills_dir,
        &episode_cache,
        jellyfin_people_dir.as_deref(),
        &state.paths.people_dir,
        |p| {
            emit_progress(app, p);
        },
    );
    warnings.extend(outcome.warnings.clone());

    let mut items = outcome.items;
    let fill = fill_missing && settings.auto_download_metadata;
    let needs_episode_layout = items.iter().any(|i| {
        i.kind == crate::models::MediaKind::Series
            && metadata::is_absolute_episode_numbering(&i.episodes)
            && !episode_cache.contains_key(&metadata::episode_cache_key(i))
            && !episode_cache.contains_key(&i.id)
    });
    if fill || needs_episode_layout || items.iter().any(|i| i.poster.is_none() || i.backdrop.is_none()) {
        let (_, meta_warnings) = metadata::fill_missing_metadata(
            &mut items,
            &settings,
            &state.paths.images_dir,
            &state.paths.episode_stills_dir,
            &mut episode_cache,
            |p| emit_progress(app, p),
        );
        warnings.extend(meta_warnings);
        let _ = metadata::save_episode_cache(&state.paths.episode_cache_file, &episode_cache);
    }

    let now = unix_now();
    let report: JellyfinReport = build_report(
        &detection,
        &snapshot,
        &folders,
        outcome.matched_movies,
        outcome.matched_series,
        outcome.matched_episodes,
        outcome.images_cached,
    );

    // Fusionar progreso existente y descartar entradas huérfanas.
    let mut progress = state.library.lock().map(|l| l.progress.clone()).unwrap_or_default();
    let valid_media: HashSet<String> = items.iter().map(|i| i.id.clone()).collect();
    let mut valid_episodes: HashSet<String> = HashSet::new();
    for item in &items {
        for ep in &item.episodes {
            valid_episodes.insert(ep.id.clone());
        }
    }
    progress.retain(|_, entry| {
        let media_ok = valid_media.contains(&entry.media_id);
        let ep_ok = entry.episode_id.as_ref().map(|id| valid_episodes.contains(id)).unwrap_or(true);
        media_ok && ep_ok
    });

    let item_sizes: HashMap<String, u64> = items
        .iter()
        .filter_map(|i| i.file_size.map(|s| (i.id.clone(), s)))
        .collect();
    let saved_payload = {
        let mut lib = state.library.lock().map_err(|_| "Estado de biblioteca bloqueado".to_string())?;
        lib.items = items;
        // Mantener actualizado el peso de los títulos presentes en el historial.
        for entry in lib.history.iter_mut() {
            if !entry.deleted {
                if let Some(size) = item_sizes.get(&entry.id) {
                    entry.size_bytes = Some(*size);
                }
            }
        }
        lib.progress = progress;
        lib.last_scan_at = Some(now);
        lib.jellyfin = report;
        lib.version = 1;
        save_library(&state.paths, &lib)?;
        // Construimos el payload con la biblioteca ya actualizada.
        drop(lib);
        build_payload(state)
    };

    Ok(ScanResult { payload: saved_payload, warnings })
}

// ───────────────────────── Gestión de carpetas ─────────────────────────

pub fn add_folder(app: &AppHandle, raw_path: &str, kind: FolderKind) -> Result<ScanResult, String> {
    let state = app.state::<AppState>();
    let trimmed = raw_path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err("La ruta de la carpeta está vacía.".into());
    }
    let path = Path::new(trimmed);
    if !path.is_dir() {
        return Err(format!("La carpeta no existe o no es un directorio: {trimmed}"));
    }
    let canonical = path_to_string(path);
    let norm = normalize_key_path(&canonical);
    {
        let mut settings = state.settings.lock().map_err(|_| "Ajustes bloqueados".to_string())?;
        if settings
            .folders
            .iter()
            .any(|f| normalize_key_path(&f.path) == norm)
        {
            return Err("Esa carpeta ya está en la biblioteca.".into());
        }
        settings.folders.push(LibraryFolder {
            id: stable_id("fd", &canonical),
            path: canonical,
            kind,
            added_at: unix_now(),
            available: true,
            item_count: 0,
        });
        let _ = save_settings(&state.paths, &settings);
    }
    let _ = app.asset_protocol_scope().allow_directory(path, true);
    run_scan(app, true)
}

pub fn remove_folder(app: &AppHandle, folder_id: &str) -> Result<LibraryPayload, String> {
    let state = app.state::<AppState>();
    let removed_path: String;
    {
        let mut settings = state.settings.lock().map_err(|_| "Ajustes bloqueados".to_string())?;
        let Some(pos) = settings.folders.iter().position(|f| f.id == folder_id) else {
            return Err("La carpeta ya no existe en la biblioteca.".into());
        };
        removed_path = settings.folders.remove(pos).path;
        let _ = save_settings(&state.paths, &settings);
    }
    {
        let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        let base = normalize_key_path(&removed_path);
        let prefix = format!("{}\\", base.trim_end_matches('\\'));
        let belongs = |folder_id_item: &str, folder_path: &str| -> bool {
            if folder_id_item == folder_id {
                return true;
            }
            let p = normalize_key_path(folder_path);
            p == base || p.starts_with(&prefix)
        };
        let removed_media: HashSet<String> = lib
            .items
            .iter()
            .filter(|i| belongs(&i.library_folder_id, &i.folder_path))
            .map(|i| i.id.clone())
            .collect();
        lib.items.retain(|i| !belongs(&i.library_folder_id, &i.folder_path));
        lib.progress.retain(|_, p| !removed_media.contains(&p.media_id));
        save_library(&state.paths, &lib)?;
    }
    let payload = build_payload(&state);
    emit_library(app, &payload);
    Ok(payload)
}

// ───────────────────────── Ajustes ─────────────────────────

pub fn save_user_settings(state: &AppState, incoming: crate::models::AppSettings) -> Result<crate::models::AppSettings, String> {
    let (current_folders, previous_autostart, current_volume) = {
        let current = state
            .settings
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        (current.folders, current.autostart, current.volume)
    };
    let mut next = incoming;
    next.folders = current_folders;
    // El volumen lo controla el reproductor (player_set_volume) y se persiste al
    // instante; la copia que envía el frontend puede estar desactualizada y no debe
    // sobrescribirlo al guardar otros ajustes (apariencia, mejora por serie, etc.).
    next.volume = current_volume.clamp(0.0, 100.0);
    next.appearance.brightness = next.appearance.brightness.clamp(75, 125);
    next.appearance.accent = sanitize_hex_color(&next.appearance.accent).unwrap_or_else(|| "#8f1418".into());
    if next.appearance.theme != "dark" && next.appearance.theme != "light" && next.appearance.theme != "auto" {
        next.appearance.theme = "dark".into();
    }
    if next.appearance.card_size != "compact" && next.appearance.card_size != "normal" && next.appearance.card_size != "large" {
        next.appearance.card_size = "normal".into();
    }
    if !next.tmdb_api_key.trim().is_empty() && next.tmdb_api_key.trim().len() < 12 {
        return Err("La clave de TMDB parece demasiado corta.".into());
    }
    next.tmdb_api_key = next.tmdb_api_key.trim().to_string();
    if next.autostart != previous_autostart {
        if let Err(err) = tray::apply_autostart(next.autostart) {
            return Err(err);
        }
    }
    next.first_run_done = true;
    {
        let mut settings = state.settings.lock().map_err(|_| "Ajustes bloqueados".to_string())?;
        *settings = next.clone();
        save_settings(&state.paths, &settings)?;
    }
    Ok(next)
}

fn sanitize_hex_color(input: &str) -> Option<String> {
    let t = input.trim();
    let hex = t.strip_prefix('#').unwrap_or(t);
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(format!("#{}", hex.to_lowercase()))
    } else if hex.len() == 3 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        let expanded: String = hex.chars().flat_map(|c| [c, c]).collect();
        Some(format!("#{}", expanded.to_lowercase()))
    } else {
        None
    }
}

// ───────────────────────── Metadatos online ─────────────────────────

pub fn complete_metadata(app: &AppHandle) -> Result<ScanResult, String> {
    let state = app.state::<AppState>();
    if state
        .scanning
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Ya hay una tarea en curso. Espera a que termine.".into());
    }
    let mut finish_warnings: Vec<String> = Vec::new();
    let mut finish_count = 0usize;
    let result = (|| -> Result<(), String> {
        let settings = state.settings.lock().map(|g| g.clone()).unwrap_or_default();
        let mut items = state.library.lock().map(|l| l.items.clone()).unwrap_or_default();
        let mut episode_cache = metadata::load_episode_cache(&state.paths.episode_cache_file);
        let (count, warnings) = metadata::fill_missing_metadata(
            &mut items,
            &settings,
            &state.paths.images_dir,
            &state.paths.episode_stills_dir,
            &mut episode_cache,
            |p| emit_progress(app, p),
        );
        let _ = metadata::save_episode_cache(&state.paths.episode_cache_file, &episode_cache);
        finish_count = count;
        finish_warnings = warnings;
        {
            let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
            lib.items = items;
            save_library(&state.paths, &lib)?;
        }
        Ok(())
    })();
    state.scanning.store(false, Ordering::SeqCst);
    result?;
    if finish_count == 0 && finish_warnings.is_empty() {
        finish_warnings.push("Todos los títulos ya tienen metadatos e imágenes disponibles.".into());
    }
    let payload = build_payload(&state);
    emit_library(app, &payload);
    Ok(ScanResult { payload, warnings: finish_warnings })
}

pub fn apply_match(app: &AppHandle, item_id: &str, online_id: &str, online_kind: &str) -> Result<LibraryPayload, String> {
    let state = app.state::<AppState>();
    let settings = state.settings.lock().map(|g| g.clone()).unwrap_or_default();
    let client = metadata::image_client()?;
    // Trabajar sobre una copia: las peticiones de red y descargas de imágenes no deben
    // retener el lock de la biblioteca (bloquearía la ficha, el escaneo o el progreso).
    let mut item = {
        let lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        lib.items
            .iter()
            .find(|i| i.id == item_id)
            .cloned()
            .ok_or_else(|| "El título ya no existe en la biblioteca.".to_string())?
    };
    // Con clave de TMDB intentamos primero la ficha en español; si no hay coincidencia,
    // aplicamos exactamente el resultado elegido en Cinemeta.
    let mut applied_tmdb = false;
    if !settings.tmdb_api_key.trim().is_empty() {
        let mut probe = item.clone();
        if metadata::apply_tmdb_by_title(&client, &mut probe, &settings, &state.paths.images_dir).is_ok() {
            item = probe;
            applied_tmdb = true;
        }
    }
    if !applied_tmdb {
        metadata::apply_online_match(&client, &mut item, online_id, online_kind, &state.paths.images_dir)?;
    }
    {
        let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        let Some(slot) = lib.items.iter_mut().find(|i| i.id == item_id) else {
            return Err("El título ya no existe en la biblioteca.".to_string());
        };
        *slot = item;
        save_library(&state.paths, &lib)?;
    }
    let payload = build_payload(&state);
    emit_library(app, &payload);
    Ok(payload)
}

// ───────────────────────── Progreso de reproducción ─────────────────────────

pub fn save_progress_for(
    state: &AppState,
    media_id: &str,
    episode_id: Option<&str>,
    label: &str,
    position: f64,
    duration: f64,
) -> Result<Option<ProgressEntry>, String> {
    if !position.is_finite() || !duration.is_finite() || duration <= 1.0 {
        return Ok(None);
    }
    let key = episode_id.unwrap_or(media_id).to_string();
    let finished = position >= duration * 0.92 || (duration - position) <= 15.0 && position > 60.0;
    let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
    // Salir en los primeros segundos no debe borrar un estado «visto» ya guardado
    // (p. ej. abrir una película vista y volver atrás antes de los 3 s).
    if !finished && position < 3.0 {
        if let Some(existing) = lib.progress.get(&key) {
            if existing.finished {
                return Ok(Some(existing.clone()));
            }
        }
        if lib.progress.remove(&key).is_none() {
            return Ok(None);
        }
        crate::history::sync_after_progress(&state.paths.history_images_dir, &mut lib, media_id);
        save_library(&state.paths, &lib)?;
        return Ok(None);
    }
    let entry = ProgressEntry {
        media_id: media_id.to_string(),
        episode_id: episode_id.map(|s| s.to_string()),
        label: label.to_string(),
        position: if finished { duration } else { position.max(0.0) },
        duration,
        updated_at: unix_now(),
        finished,
        hidden_from_continue: false,
    };
    lib.progress.insert(key, entry.clone());
    crate::history::sync_after_progress(&state.paths.history_images_dir, &mut lib, media_id);
    save_library(&state.paths, &lib)?;
    Ok(Some(entry))
}

pub fn save_progress_from_snapshot(state: &AppState, snap: &crate::player::ProgressSnapshot) -> Result<Option<ProgressEntry>, String> {
    let req = &snap.request;
    save_progress_for(
        state,
        &req.media_id,
        req.episode_id.as_deref(),
        &req.progress_label(),
        snap.position,
        snap.duration,
    )
}

pub fn sync_video_surface(state: &AppState) {
    // Solo toca atómicos y Win32: nunca espera al hilo del reproductor ni a libmpv.
    state.player.surface().sync();
}

pub fn hide_video_surface(state: &AppState) {
    state.player.surface().hide();
}

/// Guarda el progreso de una sesión detenida y notifica a la interfaz. Lo usan tanto
/// el comando `player_stop` como la bandeja/borrado.
pub fn complete_stop<R: Runtime>(app: &AppHandle<R>, state: &AppState, snap: Option<crate::player::ProgressSnapshot>) -> crate::models::PlayerState {
    if let Some(s) = snap {
        if let Err(err) = save_progress_from_snapshot(state, &s) {
            eprintln!("[MoHov] No se pudo guardar el progreso al detener: {err}");
        }
        let payload = build_payload(state);
        emit_library(app, &payload);
    }
    crate::models::PlayerState::default()
}

pub fn stop_player_on_exit<R: Runtime>(_app: &AppHandle<R>, state: &AppState) {
    let snap = state.player.shutdown_blocking(std::time::Duration::from_secs(3));
    if let Some(s) = snap {
        let _ = save_progress_from_snapshot(state, &s);
    }
}

pub fn stop_player<R: Runtime>(app: &AppHandle<R>, state: &AppState) -> crate::models::PlayerState {
    let snap = state.player.stop_urgent_blocking(std::time::Duration::from_secs(4));
    complete_stop(app, state, snap)
}

pub fn set_watched(
    app: &AppHandle,
    state: &AppState,
    media_id: &str,
    episode_id: Option<&str>,
    label: &str,
    watched: bool,
) -> Result<LibraryPayload, String> {
    let key = episode_id.unwrap_or(media_id).to_string();
    {
        let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        if watched {
            lib.progress.insert(
                key,
                ProgressEntry {
                    media_id: media_id.to_string(),
                    episode_id: episode_id.map(|s| s.to_string()),
                    label: label.to_string(),
                    position: 1.0,
                    duration: 1.0,
                    updated_at: unix_now(),
                    finished: true,
                    hidden_from_continue: false,
                },
            );
        } else {
            lib.progress.remove(&key);
        }
        crate::history::sync_after_progress(&state.paths.history_images_dir, &mut lib, media_id);
        save_library(&state.paths, &lib)?;
    }
    let payload = build_payload(state);
    emit_library(app, &payload);
    Ok(payload)
}

/// Quita un título de «Continuar viendo» sin borrar su progreso ni marcarlo como visto.
/// Se ocultan todas sus entradas (película o cualquier episodio de la serie); si el
/// usuario vuelve a reproducirlo, el siguiente guardado de progreso lo hace reaparecer.
pub fn dismiss_continue(
    app: &AppHandle,
    state: &AppState,
    media_id: &str,
) -> Result<LibraryPayload, String> {
    let payload = dismiss_continue_in_state(state, media_id)?;
    emit_library(app, &payload);
    Ok(payload)
}

/// Lógica de `dismiss_continue` sin notificar a la interfaz (testable sin AppHandle).
pub fn dismiss_continue_in_state(state: &AppState, media_id: &str) -> Result<LibraryPayload, String> {
    {
        let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        for entry in lib.progress.values_mut() {
            if entry.media_id == media_id {
                entry.hidden_from_continue = true;
            }
        }
        save_library(&state.paths, &lib)?;
    }
    Ok(build_payload(state))
}

// ───────────────────────── Historial, calificaciones y borrado ─────────────────────────

pub fn rate_media(
    app: &AppHandle,
    state: &AppState,
    media_id: &str,
    season: Option<i32>,
    rating: f32,
) -> Result<LibraryPayload, String> {
    {
        let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        crate::history::rate_entry(
            &state.paths.history_images_dir,
            &mut lib,
            media_id,
            season,
            rating,
            unix_now(),
        )?;
        save_library(&state.paths, &lib)?;
    }
    let payload = build_payload(state);
    emit_library(app, &payload);
    Ok(payload)
}

pub fn remove_history_entry(app: &AppHandle, state: &AppState, id: &str) -> Result<LibraryPayload, String> {
    {
        let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        crate::history::remove_entry(&state.paths.history_images_dir, &mut lib, id);
        save_library(&state.paths, &lib)?;
    }
    let payload = build_payload(state);
    emit_library(app, &payload);
    Ok(payload)
}

/// Añade al historial una película encontrada en la búsqueda web (Cinemeta).
/// Descarga su póster a `cache/history/<id>/poster.*` y evita duplicados por id en línea.
pub fn add_online_history(
    app: &AppHandle,
    online_id: &str,
    online_kind: &str,
    rating: Option<f32>,
) -> Result<LibraryPayload, String> {
    let state = app.state::<AppState>();
    let online_id = online_id.trim();
    if !online_id.starts_with("tt") || online_id.len() < 5 {
        return Err("Selecciona una película válida de los resultados.".into());
    }
    if !matches!(online_kind, "movie" | "movies") {
        return Err("Solo se pueden añadir películas al historial.".into());
    }
    let rating = match rating {
        Some(r) if r.is_finite() => Some(((r.clamp(0.0, 10.0)) * 2.0).round() / 2.0),
        Some(_) => return Err("Calificación inválida.".into()),
        None => None,
    };
    let detail = metadata::get_online_detail(online_id, "movie")?;
    let title = detail.title.trim().to_string();
    if title.is_empty() || title.chars().count() > 200 {
        return Err("El catálogo en línea no devolvió un título válido.".into());
    }
    let year = detail
        .year
        .as_deref()
        .and_then(metadata::parse_year_from_text)
        .filter(|y| (1888..=2100).contains(y));
    let id = stable_id("hs", &format!("online|movie|{online_id}"));
    let mut poster = None;
    if let Ok(client) = metadata::image_client() {
        let mut candidates: Vec<String> = Vec::new();
        if let Some(url) = detail.poster.as_deref() {
            candidates.push(url.to_string());
            if url.contains("/poster/medium/") {
                candidates.push(url.replace("/poster/medium/", "/poster/small/"));
            }
        }
        for url in candidates {
            poster = metadata::download_image(&client, &url, &state.paths.history_images_dir, &id, "poster");
            if poster.is_some() {
                break;
            }
        }
    }
    let now = unix_now();
    {
        let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        let existing = lib.history.iter().find(|h| h.id == id).cloned();
        let entry = HistoryEntry {
            id: id.clone(),
            kind: MediaKind::Movie,
            title,
            year,
            poster: poster.or_else(|| existing.as_ref().and_then(|e| e.poster.clone())),
            deleted: true,
            manual: true,
            watched: true,
            rating: rating.or_else(|| existing.as_ref().and_then(|e| e.rating)),
            seasons: Vec::new(),
            size_bytes: None,
            updated_at: now,
            deleted_at: None,
        };
        if let Some(pos) = lib.history.iter().position(|h| h.id == id) {
            lib.history[pos] = entry;
        } else {
            lib.history.push(entry);
        }
        save_library(&state.paths, &lib)?;
    }
    let payload = build_payload(&state);
    emit_library(app, &payload);
    Ok(payload)
}

/// Devuelve la imagen de referencia de un episodio. Si no existe todavía,
/// extrae un fotograma del punto medio del archivo con libmpv y lo cachea.
pub fn ensure_episode_still(app: &AppHandle, media_id: &str, episode_id: &str) -> Result<Option<String>, String> {
    let state = app.state::<AppState>();
    let (file_path, runtime_min, existing) = {
        let lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        let item = lib
            .items
            .iter()
            .find(|i| i.id == media_id)
            .ok_or_else(|| "El título ya no existe en la biblioteca.".to_string())?;
        let ep = item
            .episodes
            .iter()
            .find(|e| e.id == episode_id)
            .ok_or_else(|| "El episodio ya no existe en la biblioteca.".to_string())?;
        (ep.file_path.clone(), ep.runtime_min, ep.still.clone())
    };
    if let Some(still) = existing {
        if Path::new(&still).is_file() {
            return Ok(Some(still));
        }
    }
    let Some(file) = file_path.filter(|p| Path::new(p).is_file()) else {
        return Ok(None);
    };
    let still = crate::stills::extract_mid_frame(
        Path::new(&file),
        runtime_min,
        &state.paths.episode_stills_dir,
        episode_id,
    )?;
    {
        let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        if let Some(item) = lib.items.iter_mut().find(|i| i.id == media_id) {
            if let Some(ep) = item.episodes.iter_mut().find(|e| e.id == episode_id) {
                ep.still = Some(still.clone());
            }
        }
        let _ = save_library(&state.paths, &lib);
    }
    Ok(Some(still))
}

/// `true` si `target` está estrictamente dentro de `root` (no es la propia raíz).
fn is_strict_child(target: &Path, root: &Path) -> bool {
    let t = normalize_key_path(&path_to_string(target));
    let r = normalize_key_path(&path_to_string(root));
    let prefix = format!("{}\\", r.trim_end_matches('\\'));
    t.starts_with(&prefix)
}

fn library_root_for(state: &AppState, item: &MediaItem) -> Result<std::path::PathBuf, String> {
    let settings = state.settings.lock().map(|s| s.clone()).map_err(|_| "Ajustes bloqueados".to_string())?;
    let target = if item.kind == MediaKind::Series {
        Path::new(&item.folder_path)
    } else {
        item.file_path.as_deref().map(Path::new).unwrap_or(Path::new(&item.folder_path))
    };
    settings
        .folders
        .iter()
        .find(|f| is_strict_child(target, Path::new(&f.path)))
        .map(|f| std::path::PathBuf::from(&f.path))
        .ok_or_else(|| "El título no está dentro de una carpeta de la biblioteca; no se borró nada.".to_string())
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    let mut total = 0u64;
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total += dir_size_bytes(&p);
        } else if let Ok(meta) = entry.metadata() {
            total += meta.len();
        }
    }
    total
}

fn is_known_movie_art_name(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".nfo")
        || matches!(
            n.as_str(),
            "poster.jpg" | "poster.jpeg" | "poster.png" | "poster.webp"
                | "folder.jpg" | "folder.jpeg" | "folder.png" | "folder.webp"
                | "backdrop.jpg" | "backdrop.png" | "fanart.jpg" | "landscape.jpg"
                | "landscape.png" | "logo.png" | "logo.jpg" | "clearlogo.png"
        )
}

fn estimate_movie_delete_bytes(item: &MediaItem, root: &Path) -> u64 {
    let Some(file) = item.file_path.as_ref().map(std::path::PathBuf::from) else { return 0 };
    if !is_strict_child(&file, root) {
        return 0;
    }
    let mut total = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    let Some(parent) = file.parent().map(|p| p.to_path_buf()) else { return total };
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let parent_is_root = normalize_key_path(&path_to_string(&parent)) == normalize_key_path(&path_to_string(root));
    let mut remaining = 0usize;
    let mut removable_art_keys: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&parent) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p == file {
                continue;
            }
            if p.is_file() {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
                let same_stem = !stem.is_empty()
                    && (name.starts_with(&format!("{stem}."))
                        || name.starts_with(&format!("{stem}-"))
                        || name.starts_with(&format!("{stem}_")));
                if same_stem {
                    total += entry.metadata().map(|m| m.len()).unwrap_or(0);
                } else if !parent_is_root && is_known_movie_art_name(&name) {
                    removable_art_keys.push(p);
                } else {
                    remaining += 1;
                }
            } else {
                remaining += 1;
            }
        }
    }
    if !parent_is_root && remaining == 0 {
        for p in removable_art_keys {
            total += std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        }
    }
    total
}

fn estimate_delete_bytes(item: &MediaItem, root: &Path) -> u64 {
    match item.kind {
        MediaKind::Movie => estimate_movie_delete_bytes(item, root),
        MediaKind::Series => {
            let dir = Path::new(&item.folder_path);
            if dir.is_dir() && is_strict_child(dir, root) {
                dir_size_bytes(dir)
            } else {
                item.file_size.unwrap_or(0)
            }
        }
    }
}

/// Calcula el espacio que se liberará al borrar un título del disco.
pub fn estimate_delete_size(state: &AppState, media_id: &str) -> Result<u64, String> {
    let item = {
        let lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        lib.items
            .iter()
            .find(|i| i.id == media_id)
            .cloned()
            .ok_or_else(|| "El título ya no está en la biblioteca.".to_string())?
    };
    let root = library_root_for(state, &item)?;
    Ok(estimate_delete_bytes(&item, &root))
}

fn delete_movie_files(item: &MediaItem, root: &Path) -> Result<(), String> {
    let Some(file) = item.file_path.as_ref().map(std::path::PathBuf::from) else {
        return Ok(());
    };
    if !is_strict_child(&file, root) {
        return Err("El archivo está fuera de la carpeta de la biblioteca; no se borró nada.".into());
    }
    let parent = file.parent().map(|p| p.to_path_buf());
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    if file.is_file() {
        std::fs::remove_file(&file).map_err(|e| format!("No se pudo borrar {}: {e}", file.display()))?;
    }
    if let Some(parent) = parent.as_deref() {
        let parent_is_root = normalize_key_path(&path_to_string(parent)) == normalize_key_path(&path_to_string(root));
        if let Ok(rd) = std::fs::read_dir(parent) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
                let same_stem = !stem.is_empty()
                    && (name.starts_with(&format!("{stem}."))
                        || name.starts_with(&format!("{stem}-"))
                        || name.starts_with(&format!("{stem}_")));
                if same_stem {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        if !parent_is_root {
            // Carpeta dedicada a una sola película: si solo quedan imágenes/NFO conocidos, se limpian y se elimina.
            let known = |name: &str| -> bool {
                let n = name.to_lowercase();
                n.ends_with(".nfo")
                    || matches!(
                        n.as_str(),
                        "poster.jpg" | "poster.jpeg" | "poster.png" | "poster.webp"
                            | "folder.jpg" | "folder.jpeg" | "folder.png" | "folder.webp"
                            | "backdrop.jpg" | "backdrop.png" | "fanart.jpg" | "landscape.jpg"
                            | "landscape.png" | "logo.png" | "logo.jpg" | "clearlogo.png"
                    )
            };
            let mut remaining = 0usize;
            let mut removable: Vec<std::path::PathBuf> = Vec::new();
            if let Ok(rd) = std::fs::read_dir(parent) {
                for entry in rd.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                        if known(name) {
                            removable.push(p);
                        } else {
                            remaining += 1;
                        }
                    } else {
                        remaining += 1;
                    }
                }
            }
            if remaining == 0 {
                for p in removable {
                    let _ = std::fs::remove_file(p);
                }
                let _ = std::fs::remove_dir(parent);
            }
        }
    }
    Ok(())
}

fn delete_series_files(item: &MediaItem, root: &Path) -> Result<(), String> {
    let dir = std::path::PathBuf::from(&item.folder_path);
    if !dir.is_dir() {
        return Ok(());
    }
    if !is_strict_child(&dir, root) {
        return Err("La carpeta de la serie está fuera de la biblioteca; no se borró nada.".into());
    }
    std::fs::remove_dir_all(&dir).map_err(|e| format!("No se pudo borrar la carpeta {}: {e}", dir.display()))
}

/// Elimina un título de la biblioteca (opcionalmente también del disco) y conserva
/// su ficha en el historial con una única imagen y su estado visto / no visto.
pub fn delete_media(app: &AppHandle, state: &AppState, media_id: &str, delete_files: bool) -> Result<LibraryPayload, String> {
    let item = {
        let lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        lib.items
            .iter()
            .find(|i| i.id == media_id)
            .cloned()
            .ok_or_else(|| "El título ya no está en la biblioteca.".to_string())?
    };
    let playing_this = state
        .player
        .current_media_id()
        .map(|m| m == media_id)
        .unwrap_or(false);
    if playing_this {
        let _ = stop_player(app, state);
    }
    let freed_bytes = if delete_files {
        let root = library_root_for(state, &item)?;
        let bytes = estimate_delete_bytes(&item, &root);
        match item.kind {
            MediaKind::Movie => delete_movie_files(&item, &root)?,
            MediaKind::Series => delete_series_files(&item, &root)?,
        }
        Some(bytes)
    } else {
        item.file_size
    };
    let now = unix_now();
    {
        let mut lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
        let previous = lib.history.iter().find(|h| h.id == media_id).cloned();
        let mut snapshot = crate::history::snapshot_for_deletion(
            &state.paths.history_images_dir,
            &item,
            &lib.progress,
            previous.as_ref(),
            now,
        );
        if let Some(bytes) = freed_bytes {
            snapshot.size_bytes = Some(bytes);
        }
        match lib.history.iter().position(|h| h.id == media_id) {
            Some(pos) => lib.history[pos] = snapshot,
            None => lib.history.push(snapshot),
        }
        lib.progress.retain(|_, p| p.media_id != media_id);
        lib.items.retain(|i| i.id != media_id);
        save_library(&state.paths, &lib)?;
    }
    let payload = build_payload(state);
    emit_library(app, &payload);
    Ok(payload)
}

// ───────────────────────── Pruebas unitarias ─────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppSettings, LibraryData};

    #[test]
    fn sanitizes_colors() {
        assert_eq!(sanitize_hex_color("#ABC"), Some("#aabbcc".into()));
        assert_eq!(sanitize_hex_color("840000"), Some("#840000".into()));
        assert_eq!(sanitize_hex_color("#zzzzzz"), None);
        assert_eq!(sanitize_hex_color(""), None);
    }

    fn test_app_state(tag: &str) -> AppState {
        let root = std::env::temp_dir().join(format!("mohov_lib_test_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = crate::config::Paths {
            data_dir: root.clone(),
            cache_dir: root.join("cache"),
            images_dir: root.join("cache/images"),
            people_dir: root.join("cache/people"),
            history_images_dir: root.join("cache/history"),
            episode_stills_dir: root.join("cache/episode-stills"),
            shaders_dir: root.join("shaders"),
            shader_cache_dir: root.join("cache/shader-cache"),
            logs_dir: root.join("logs"),
            config_file: root.join("config.json"),
            library_file: root.join("library.json"),
            jellyfin_snapshot_file: root.join("cache/jellyfin-snapshot.json"),
            episode_cache_file: root.join("cache/series-episodes.json"),
            segments_cache_file: root.join("cache/segments-cache.json"),
            settings_backup_file: root.join("config.backup.json"),
        };
        paths.ensure().unwrap();
        AppState {
            paths,
            settings: std::sync::Mutex::new(AppSettings::default()),
            library: std::sync::Mutex::new(LibraryData { version: 1, ..Default::default() }),
            player: crate::player::PlayerService::new(),
            server: crate::server::ServerControl::new(),
            scanning: std::sync::atomic::AtomicBool::new(false),
            initializing: std::sync::atomic::AtomicBool::new(false),
            shutting_down: std::sync::atomic::AtomicBool::new(false),
            tray_hidden: std::sync::atomic::AtomicBool::new(false),
            launch_minimized: false,
        }
    }

    #[test]
    fn leaving_early_keeps_finished_state() {
        let state = test_app_state("progress");
        let done = save_progress_for(&state, "mv_test", None, "Peli", 100.0, 100.0).unwrap().unwrap();
        assert!(done.finished);
        // Salir antes de 3 s de una película ya vista no debe borrar el estado visto.
        let early = save_progress_for(&state, "mv_test", None, "Peli", 1.2, 100.0).unwrap();
        assert!(early.as_ref().map(|e| e.finished).unwrap_or(false));
        let stored = state.library.lock().unwrap().progress.get("mv_test").cloned().unwrap();
        assert!(stored.finished);
        // Un título no visto que sale antes de 3 s no deja entrada de progreso.
        assert!(save_progress_for(&state, "mv_other", None, "Otra", 2.0, 100.0).unwrap().is_none());
        assert!(!state.library.lock().unwrap().progress.contains_key("mv_other"));
        let _ = std::fs::remove_dir_all(&state.paths.data_dir);
    }

    #[test]
    fn saving_settings_keeps_player_volume() {
        let state = test_app_state("settings");
        state.settings.lock().unwrap().volume = 55.0;
        let mut incoming = AppSettings::default();
        incoming.volume = 38.0; // copia desactualizada del frontend
        incoming.first_run_done = false;
        let saved = save_user_settings(&state, incoming).unwrap();
        assert_eq!(saved.volume, 55.0, "el volumen del reproductor no debe sobrescribirse");
        assert!(saved.first_run_done);
        assert_eq!(state.settings.lock().unwrap().volume, 55.0);
        let _ = std::fs::remove_dir_all(&state.paths.data_dir);
    }

    #[test]
    fn dismissing_continue_keeps_progress_and_reappears_when_played_again() {
        let state = test_app_state("dismiss");
        save_progress_for(&state, "sr_test", Some("ep1"), "Serie · T1 E1", 120.0, 1200.0).unwrap();
        save_progress_for(&state, "sr_test", Some("ep2"), "Serie · T1 E2", 60.0, 1200.0).unwrap();
        save_progress_for(&state, "mv_other", None, "Otra", 30.0, 100.0).unwrap();
        let payload = dismiss_continue_in_state(&state, "sr_test").unwrap();
        let sr: Vec<_> = payload.progress.values().filter(|p| p.media_id == "sr_test").collect();
        assert_eq!(sr.len(), 2, "el progreso se conserva");
        assert!(sr.iter().all(|p| p.hidden_from_continue && !p.finished));
        assert_eq!(sr.iter().find(|p| p.episode_id.as_deref() == Some("ep2")).unwrap().position, 60.0);
        // Otra película no se ve afectada.
        assert!(!payload.progress.values().find(|p| p.media_id == "mv_other").unwrap().hidden_from_continue);
        // Al volver a reproducir el título, el nuevo progreso vuelve a mostrarlo.
        save_progress_for(&state, "sr_test", Some("ep2"), "Serie · T1 E2", 90.0, 1200.0).unwrap();
        let again = state.library.lock().unwrap().progress.get("ep2").cloned().unwrap();
        assert!(!again.hidden_from_continue);
        assert_eq!(again.position, 90.0);
        let _ = std::fs::remove_dir_all(&state.paths.data_dir);
    }
}

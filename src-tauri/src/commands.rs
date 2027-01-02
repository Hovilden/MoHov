use crate::config::save_settings;
use crate::library;
use crate::models::{
    AppSettings, Bootstrap, FolderKind, LibraryPayload, OnlineDetail, OnlineSearchResult,
    PlaybackRequest, PlayerDiagnostics, PlayerState, ProgressEntry, ScanResult,
};
use crate::state::AppState;
use crate::tray;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use tauri::{AppHandle, Manager, State, WebviewWindow};

// ───────────────────────── Aplicación ─────────────────────────

#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> Bootstrap {
    library::bootstrap(&state)
}

/// El frontend llama cuando la interfaz ya está montada; recién entonces se
/// muestra la ventana (evita el destello blanco de WebView2 al arrancar).
#[tauri::command]
pub fn frontend_ready(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let force_show = std::env::var("MOHOV_FORCE_SHOW").is_ok();
    if !state.launch_minimized || force_show {
        tray::show_main(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn log_frontend_error(state: State<'_, AppState>, message: String) {
    let line = format!("[{}] {}\n", crate::util::unix_now(), message.replace('\n', " | "));
    let path = state.paths.logs_dir.join("frontend.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        use std::io::Write;
        let _ = f.write_all(line.as_bytes());
    }
}

// ───────────────────────── Biblioteca ─────────────────────────

#[tauri::command]
pub async fn rescan_library(app: AppHandle) -> Result<ScanResult, String> {
    tauri::async_runtime::spawn_blocking(move || library::run_scan(&app, true))
        .await
        .map_err(|e| format!("La tarea de escaneo falló: {e}"))?
}

#[tauri::command]
pub async fn add_library_folder(app: AppHandle, path: String, kind: FolderKind) -> Result<ScanResult, String> {
    tauri::async_runtime::spawn_blocking(move || library::add_folder(&app, &path, kind))
        .await
        .map_err(|e| format!("La tarea de escaneo falló: {e}"))?
}

#[tauri::command]
pub async fn remove_library_folder(app: AppHandle, folder_id: String) -> Result<LibraryPayload, String> {
    tauri::async_runtime::spawn_blocking(move || library::remove_folder(&app, &folder_id))
        .await
        .map_err(|e| format!("No se pudo quitar la carpeta: {e}"))?
}

#[tauri::command]
pub async fn complete_metadata(app: AppHandle) -> Result<ScanResult, String> {
    tauri::async_runtime::spawn_blocking(move || library::complete_metadata(&app))
        .await
        .map_err(|e| format!("La tarea de metadatos falló: {e}"))?
}

#[tauri::command]
pub fn get_item_detail(state: State<'_, AppState>, id: String) -> Result<crate::models::MediaItem, String> {
    let lib = state.library.lock().map_err(|_| "Biblioteca bloqueada".to_string())?;
    lib.items
        .iter()
        .find(|i| i.id == id)
        .cloned()
        .ok_or_else(|| "El título ya no está en la biblioteca.".to_string())
}

// ───────────────────────── Ajustes ─────────────────────────

#[tauri::command]
pub fn save_user_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<AppSettings, String> {
    library::save_user_settings(&state, settings)
}

// ───────────────────────── Búsqueda y metadatos online ─────────────────────────

#[tauri::command]
pub async fn search_online(query: String, kind: Option<String>) -> Result<Vec<OnlineSearchResult>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::metadata::search_online(&query, kind.as_deref()))
        .await
        .map_err(|e| format!("Búsqueda en línea falló: {e}"))?
}

#[tauri::command]
pub async fn get_online_detail(id: String, kind: String) -> Result<OnlineDetail, String> {
    tauri::async_runtime::spawn_blocking(move || crate::metadata::get_online_detail(&id, &kind))
        .await
        .map_err(|e| format!("No se pudo obtener el detalle en línea: {e}"))?
}

#[tauri::command]
pub async fn apply_online_match(
    app: AppHandle,
    item_id: String,
    online_id: String,
    online_kind: String,
) -> Result<LibraryPayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        library::apply_match(&app, &item_id, &online_id, &online_kind)
    })
    .await
    .map_err(|e| format!("No se pudieron aplicar los metadatos: {e}"))?
}

// ───────────────────────── Progreso ─────────────────────────

#[tauri::command]
pub async fn save_progress(
    app: AppHandle,
    media_id: String,
    episode_id: Option<String>,
    label: String,
    position: f64,
    duration: f64,
) -> Result<Option<ProgressEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        library::save_progress_for(&state, &media_id, episode_id.as_deref(), &label, position, duration)
    })
    .await
    .map_err(|e| format!("No se pudo guardar el progreso: {e}"))?
}

#[tauri::command]
pub async fn player_save_progress(
    state: State<'_, AppState>,
    client: u64,
    seq: u64,
) -> Result<Option<ProgressEntry>, String> {
    let rx = state.player.snapshot(client, seq);
    let snap = await_player(rx).await?;
    match snap {
        Some(s) => library::save_progress_from_snapshot(&state, &s),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn set_watched(
    app: AppHandle,
    media_id: String,
    episode_id: Option<String>,
    label: String,
    watched: bool,
) -> Result<LibraryPayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        library::set_watched(&app, &state, &media_id, episode_id.as_deref(), &label, watched)
    })
    .await
    .map_err(|e| format!("No se pudo actualizar el estado visto: {e}"))?
}

/// Quita un título de «Continuar viendo» conservando su progreso y su estado visto.
#[tauri::command]
pub async fn dismiss_continue_watching(
    app: AppHandle,
    media_id: String,
) -> Result<LibraryPayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        library::dismiss_continue(&app, &state, &media_id)
    })
    .await
    .map_err(|e| format!("No se pudo quitar de Continuar viendo: {e}"))?
}

#[tauri::command]
pub async fn rate_media(
    app: AppHandle,
    media_id: String,
    season: Option<i32>,
    rating: f32,
) -> Result<LibraryPayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        library::rate_media(&app, &state, &media_id, season, rating)
    })
    .await
    .map_err(|e| format!("No se pudo guardar la calificación: {e}"))?
}

#[tauri::command]
pub async fn add_online_history(
    app: AppHandle,
    online_id: String,
    online_kind: String,
    rating: Option<f32>,
) -> Result<LibraryPayload, String> {
    tauri::async_runtime::spawn_blocking(move || library::add_online_history(&app, &online_id, &online_kind, rating))
        .await
        .map_err(|e| format!("No se pudo añadir la película: {e}"))?
}

#[tauri::command]
pub async fn remove_history_entry(app: AppHandle, id: String) -> Result<LibraryPayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        library::remove_history_entry(&app, &state, &id)
    })
    .await
    .map_err(|e| format!("No se pudo quitar del historial: {e}"))?
}

#[tauri::command]
pub async fn delete_media(app: AppHandle, media_id: String, delete_files: bool) -> Result<LibraryPayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        library::delete_media(&app, &state, &media_id, delete_files)
    })
    .await
    .map_err(|e| format!("No se pudo borrar el título: {e}"))?
}

#[tauri::command]
pub async fn get_media_segments(
    state: State<'_, AppState>,
    imdb_id: Option<String>,
    season: Option<i32>,
    episode: Option<i32>,
    is_movie: bool,
) -> Result<crate::models::MediaSegments, String> {
    let cache_file = state.paths.segments_cache_file.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let id = imdb_id.unwrap_or_default();
        crate::introdb::segments_for(&id, season, episode, is_movie, &cache_file)
    })
    .await
    .map_err(|e| format!("No se pudieron consultar los segmentos: {e}"))?
}

// ───────────────────────── Servidor local (Wi-Fi) ─────────────────────────

#[tauri::command]
pub fn local_server_start(app: AppHandle, state: State<'_, AppState>, port: u16) -> Result<crate::models::ServerStatus, String> {
    let status = crate::server::start(&app, &state, port)?;
    if let Ok(mut settings) = state.settings.lock() {
        settings.local_server_enabled = true;
        settings.local_server_port = port;
        let saved = settings.clone();
        let _ = save_settings(&state.paths, &saved);
    }
    Ok(status)
}

#[tauri::command]
pub fn local_server_stop(state: State<'_, AppState>) -> crate::models::ServerStatus {
    crate::server::stop(&state);
    if let Ok(mut settings) = state.settings.lock() {
        settings.local_server_enabled = false;
        let saved = settings.clone();
        let _ = save_settings(&state.paths, &saved);
    }
    crate::server::status(&state)
}

#[tauri::command]
pub fn local_server_status(state: State<'_, AppState>) -> crate::models::ServerStatus {
    crate::server::status(&state)
}

// ───────────────────────── Reproducción (libmpv) ─────────────────────────

/// Espera la respuesta del hilo del reproductor sin bloquear el hilo principal ni un
/// hilo del pool async de Tauri.
async fn await_player<T: Send + 'static>(rx: Receiver<T>) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(|e| format!("El reproductor no respondió: {e}"))?
        .map_err(|_| "El reproductor no respondió (operación cancelada)".to_string())
}

#[tauri::command]
pub async fn player_open(
    app: AppHandle,
    state: State<'_, AppState>,
    window: WebviewWindow,
    request: PlaybackRequest,
    client: u64,
    seq: u64,
) -> Result<PlayerState, String> {
    // Si la ventana está oculta en la bandeja o la app se está cerrando, una orden
    // tardía del WebView (que ya se está destruyendo) no debe reabrir la reproducción.
    if state.tray_hidden.load(Ordering::SeqCst) || state.shutting_down.load(Ordering::SeqCst) {
        return Err("La ventana está oculta en la bandeja.".into());
    }
    let hwnd = window
        .hwnd()
        .map_err(|e| format!("No se pudo obtener la ventana: {e}"))?;
    let parent = hwnd.0 as isize;
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let paths = state.paths.clone();
    let rx = state.player.open(client, seq, app, parent, settings, paths, request);
    let reply = await_player(rx).await?;
    // Guardar el progreso de la sesión anterior antes de reemplazarla.
    if let Some(snap) = reply.previous {
        if let Err(err) = library::save_progress_from_snapshot(&state, &snap) {
            eprintln!("[MoHov] No se pudo guardar el progreso anterior: {err}");
        }
    }
    reply.result
}

#[tauri::command]
pub fn player_set_region(
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    scale: f64,
) -> Result<(), String> {
    let _ = (x, y, width, height, scale);
    state.player.surface().sync();
    Ok(())
}

#[tauri::command]
pub fn player_set_surface_visible(state: State<'_, AppState>, visible: bool) -> Result<(), String> {
    state.player.surface().set_visible(visible);
    Ok(())
}

/// Estado cacheado por el hilo del reproductor: respuesta inmediata, sin tocar libmpv
/// en el hilo principal (aunque el reproductor esté compilando shaders).
#[tauri::command]
pub fn player_get_state(state: State<'_, AppState>) -> PlayerState {
    state.player.cached_state()
}

#[tauri::command]
pub async fn player_pause(
    state: State<'_, AppState>,
    paused: Option<bool>,
    client: u64,
    seq: u64,
) -> Result<PlayerState, String> {
    let rx = state.player.pause(client, seq, paused);
    await_player(rx).await?
}

#[tauri::command]
pub async fn player_seek(
    state: State<'_, AppState>,
    seconds: f64,
    client: u64,
    seq: u64,
) -> Result<PlayerState, String> {
    let rx = state.player.seek(client, seq, seconds);
    await_player(rx).await?
}

#[tauri::command]
pub async fn player_set_volume(
    state: State<'_, AppState>,
    volume: f64,
    client: u64,
    seq: u64,
) -> Result<PlayerState, String> {
    let rx = state.player.set_volume(client, seq, volume);
    let result = await_player(rx).await?;
    if result.is_ok() {
        if let Ok(mut settings) = state.settings.lock() {
            settings.volume = volume.clamp(0.0, 100.0);
            let saved = settings.clone();
            let _ = save_settings(&state.paths, &saved);
        }
    }
    result
}

#[tauri::command]
pub async fn player_set_muted(
    state: State<'_, AppState>,
    muted: bool,
    client: u64,
    seq: u64,
) -> Result<PlayerState, String> {
    let rx = state.player.set_muted(client, seq, muted);
    await_player(rx).await?
}

#[tauri::command]
pub async fn player_set_track(
    state: State<'_, AppState>,
    kind: String,
    id: Option<i64>,
    client: u64,
    seq: u64,
) -> Result<PlayerState, String> {
    let rx = state.player.set_track(client, seq, kind, id);
    await_player(rx).await?
}

#[tauri::command]
pub async fn player_set_enhancement(
    state: State<'_, AppState>,
    preset: String,
    client: u64,
    seq: u64,
) -> Result<PlayerState, String> {
    let paths = state.paths.clone();
    let rx = state.player.set_enhancement(client, seq, preset, paths);
    await_player(rx).await?
}

#[tauri::command]
pub async fn player_stop(
    app: AppHandle,
    state: State<'_, AppState>,
    client: u64,
    seq: u64,
) -> Result<PlayerState, String> {
    let rx = state.player.stop(client, seq);
    let snap = await_player(rx).await.ok().flatten();
    Ok(library::complete_stop(&app, &state, snap))
}

#[tauri::command]
pub fn player_diagnostics(state: State<'_, AppState>) -> PlayerDiagnostics {
    state.player.cached_diagnostics()
}

/// Volumen predeterminado (Configuración → Reproducción). El volumen vivo del
/// reproductor lo fija `player_set_volume`; este comando guarda el ajuste general.
#[tauri::command]
pub fn set_volume_preference(state: State<'_, AppState>, volume: f64) -> Result<f64, String> {
    let v = volume.clamp(0.0, 100.0);
    let mut settings = state.settings.lock().map_err(|_| "Ajustes bloqueados".to_string())?;
    settings.volume = v;
    save_settings(&state.paths, &settings)?;
    Ok(v)
}

// ───────────────────────── Utilidades del sistema ─────────────────────────

#[tauri::command]
pub fn open_data_dir(state: State<'_, AppState>) -> Result<(), String> {
    open::that(&state.paths.data_dir).map_err(|e| format!("No se pudo abrir la carpeta: {e}"))
}

#[tauri::command]
pub fn open_in_explorer(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let target = std::path::Path::new(&path);
    if !target.exists() {
        return Err("La ruta ya no existe.".into());
    }
    let allowed = {
        let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
        let p = crate::util::normalize_key_path(&path);
        let in_library = settings
            .folders
            .iter()
            .any(|f| p.starts_with(&crate::util::normalize_key_path(&f.path)));
        let in_data = crate::util::normalize_key_path(&crate::util::path_to_string(&state.paths.data_dir));
        in_library || p.starts_with(&in_data)
    };
    if !allowed {
        return Err("Solo se pueden abrir rutas de la biblioteca o de datos de MoHov.".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        if target.is_file() {
            let arg = format!("/select,{}", target.to_string_lossy());
            std::process::Command::new("explorer.exe")
                .raw_arg(arg)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("No se pudo abrir el Explorador: {e}"))?;
        } else {
            std::process::Command::new("explorer.exe")
                .arg(target)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("No se pudo abrir el Explorador: {e}"))?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        open::that(target).map_err(|e| format!("No se pudo abrir la ruta: {e}"))
    }
}

#[tauri::command]
pub async fn ensure_episode_still(
    app: AppHandle,
    media_id: String,
    episode_id: String,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || library::ensure_episode_still(&app, &media_id, &episode_id))
        .await
        .map_err(|e| format!("No se pudo generar la miniatura: {e}"))?
}

#[tauri::command]
pub async fn estimate_delete_size(app: AppHandle, media_id: String) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        library::estimate_delete_size(&state, &media_id)
    })
    .await
    .map_err(|e| format!("No se pudo calcular el espacio a liberar: {e}"))?
}

#[tauri::command]
pub fn open_external(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Solo se pueden abrir enlaces http o https.".into());
    }
    open::that(trimmed).map_err(|e| format!("No se pudo abrir el enlace: {e}"))
}

#[tauri::command]
pub fn window_show(app: AppHandle) {
    tray::show_main(&app);
}

#[tauri::command]
pub fn window_hide_to_tray(app: AppHandle) {
    tray::hide_to_tray(&app);
}

#[tauri::command]
pub fn app_quit(app: AppHandle) {
    tray::quit_app(&app);
}

#[tauri::command]
pub fn is_shutting_down(state: State<'_, AppState>) -> bool {
    state.shutting_down.load(Ordering::SeqCst)
}

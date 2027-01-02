use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

// ───────────────────────────── Biblioteca ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Movie,
    Series,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FolderKind {
    Movies,
    Series,
    Mixed,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LibraryFolder {
    pub id: String,
    pub path: String,
    pub kind: FolderKind,
    pub added_at: i64,
    pub available: bool,
    pub item_count: usize,
}

impl Default for FolderKind {
    fn default() -> Self {
        FolderKind::Mixed
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CastMember {
    pub name: String,
    pub role: String,
    /// Ruta local de la foto del actor (caché de MoHov) o URL temporal de TMDB.
    pub photo: Option<String>,
}

/// Episodio tal como lo numera un proveedor externo (temporada/episodio reales).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderEpisode {
    pub season: i32,
    pub episode: i32,
    pub name: String,
    pub overview: Option<String>,
    /// URL de una imagen de referencia del episodio (Cinemeta/Metahub o TVmaze).
    #[serde(default)]
    pub image: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Episode {
    pub id: String,
    pub title: String,
    pub season: i32,
    pub episode: i32,
    pub overview: Option<String>,
    pub runtime_min: Option<i32>,
    pub rating: Option<f32>,
    pub air_date: Option<String>,
    pub file_path: Option<String>,
    pub file_size: Option<u64>,
    pub still: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MediaItem {
    pub id: String,
    pub kind: MediaKind,
    pub title: String,
    pub original_title: Option<String>,
    pub year: Option<i32>,
    pub overview: Option<String>,
    pub tagline: Option<String>,
    pub rating: Option<f32>,
    pub content_rating: Option<String>,
    pub runtime_min: Option<i32>,
    pub genres: Vec<String>,
    pub cast: Vec<CastMember>,
    pub directors: Vec<String>,
    pub studios: Vec<String>,
    pub provider_ids: BTreeMap<String, String>,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub logo: Option<String>,
    pub folder_path: String,
    pub library_folder_id: String,
    pub added_at: i64,
    pub updated_at: i64,
    pub metadata_source: String,
    pub metadata_updated_at: Option<i64>,
    // Datos técnicos del archivo (películas) o del primer episodio.
    pub file_path: Option<String>,
    pub file_size: Option<u64>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub episodes: Vec<Episode>,
    /// `true` si la serie se recolocó desde numeración absoluta (1..N) a temporadas reales.
    #[serde(default)]
    pub episodes_remapped: bool,
    /// Colección/saga cuando varias películas comparten una misma carpeta (p. ej. Crepúsculo).
    #[serde(default)]
    pub collection_id: Option<String>,
    #[serde(default)]
    pub collection_title: Option<String>,
}

impl Default for MediaKind {
    fn default() -> Self {
        MediaKind::Movie
    }
}

impl MediaItem {
    pub fn season_count(&self) -> usize {
        let mut seasons: Vec<i32> = self.episodes.iter().map(|e| e.season).collect();
        seasons.sort_unstable();
        seasons.dedup();
        seasons.len()
    }

    pub fn to_summary(&self) -> MediaSummary {
        MediaSummary {
            id: self.id.clone(),
            kind: self.kind.clone(),
            title: self.title.clone(),
            year: self.year,
            rating: self.rating,
            content_rating: self.content_rating.clone(),
            runtime_min: self.runtime_min,
            genres: self.genres.clone(),
            overview: self.overview.clone(),
            poster: self.poster.clone(),
            backdrop: self.backdrop.clone(),
            logo: self.logo.clone(),
            episode_count: self.episodes.len(),
            season_count: self.season_count(),
            width: self.width,
            height: self.height,
            video_codec: self.video_codec.clone(),
            added_at: self.added_at,
            metadata_source: self.metadata_source.clone(),
            folder_path: self.folder_path.clone(),
            art_version: self.metadata_updated_at.unwrap_or(self.added_at),
            file_size: self.file_size,
            collection_id: self.collection_id.clone(),
            collection_title: self.collection_title.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MediaSummary {
    pub id: String,
    pub kind: MediaKind,
    pub title: String,
    pub year: Option<i32>,
    pub rating: Option<f32>,
    pub content_rating: Option<String>,
    pub runtime_min: Option<i32>,
    pub genres: Vec<String>,
    pub overview: Option<String>,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub logo: Option<String>,
    pub episode_count: usize,
    pub season_count: usize,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub video_codec: Option<String>,
    pub added_at: i64,
    pub metadata_source: String,
    pub folder_path: String,
    pub art_version: i64,
    /// Peso en disco del video (película) o suma de videos (serie).
    pub file_size: Option<u64>,
    /// Colección/saga (películas que comparten carpeta): id y nombre de la carpeta.
    #[serde(default)]
    pub collection_id: Option<String>,
    #[serde(default)]
    pub collection_title: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProgressEntry {
    pub media_id: String,
    pub episode_id: Option<String>,
    pub label: String,
    pub position: f64,
    pub duration: f64,
    pub updated_at: i64,
    pub finished: bool,
    /// El usuario quitó este título de «Continuar viendo» sin borrar su progreso.
    /// Se limpia automáticamente la próxima vez que se guarda progreso del título.
    #[serde(default)]
    pub hidden_from_continue: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HistorySeason {
    pub season: i32,
    pub episodes_total: i32,
    pub episodes_watched: i32,
    pub watched: bool,
    pub rating: Option<f32>,
}

/// Ficha resumida que se conserva en el historial (una por título, nunca por episodio).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HistoryEntry {
    pub id: String,
    pub kind: MediaKind,
    pub title: String,
    pub year: Option<i32>,
    /// Una única imagen (póster) copiada a `cache/history/<id>/`.
    pub poster: Option<String>,
    pub deleted: bool,
    /// Añadida a mano al historial (película que el usuario ya no tiene).
    #[serde(default)]
    pub manual: bool,
    pub watched: bool,
    /// Calificación de 0 a 10 para películas.
    pub rating: Option<f32>,
    /// Resumen por temporadas para series (sin episodios individuales).
    pub seasons: Vec<HistorySeason>,
    /// Peso del título en disco (bytes); al eliminarlo se guarda el espacio liberado.
    #[serde(default)]
    pub size_bytes: Option<u64>,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LibraryData {
    pub version: u32,
    pub items: Vec<MediaItem>,
    pub progress: HashMap<String, ProgressEntry>,
    pub last_scan_at: Option<i64>,
    pub jellyfin: JellyfinReport,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct JellyfinReport {
    pub detected: bool,
    pub server_name: Option<String>,
    pub data_dir: Option<String>,
    pub folder_count: usize,
    pub matched_movies: usize,
    pub matched_series: usize,
    pub matched_episodes: usize,
    pub images_cached: usize,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LibraryStats {
    pub movies: usize,
    pub series: usize,
    pub episodes: usize,
    pub genres: usize,
    pub total_runtime_min: i64,
    pub size_bytes: u64,
    pub folders_available: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LibraryPayload {
    pub items: Vec<MediaSummary>,
    pub progress: HashMap<String, ProgressEntry>,
    pub folders: Vec<LibraryFolder>,
    pub stats: LibraryStats,
    pub scanning: bool,
    pub last_scan_at: Option<i64>,
    pub jellyfin: JellyfinReport,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
}

// ───────────────────────────── Ajustes ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppearanceSettings {
    pub theme: String,
    pub profile: String,
    pub accent: String,
    pub brightness: u8,
    pub card_size: String,
    pub show_ratings: bool,
    pub reduce_motion: bool,
    pub show_backdrops: bool,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            profile: "original".into(),
            accent: "#8f1418".into(),
            brightness: 100,
            card_size: "normal".into(),
            show_ratings: true,
            reduce_motion: false,
            show_backdrops: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub folders: Vec<LibraryFolder>,
    pub autostart: bool,
    pub start_minimized: bool,
    pub close_to_tray: bool,
    pub scan_on_startup: bool,
    pub auto_download_metadata: bool,
    pub tmdb_api_key: String,
    pub metadata_language: String,
    pub default_enhancement: String,
    /// Mejora elegida por el usuario para cada serie (id del título → preset).
    #[serde(default)]
    pub series_enhancements: BTreeMap<String, String>,
    pub hardware_decoding: bool,
    pub autoplay_next: bool,
    pub volume: f64,
    pub remember_position: bool,
    pub subtitles_enabled: bool,
    pub audio_language: String,
    pub subtitle_language: String,
    pub local_server_enabled: bool,
    pub local_server_port: u16,
    pub appearance: AppearanceSettings,
    pub first_run_done: bool,
    /// Oculta el gatito animado de donaciones (se activa desde el propio gatito o Configuración).
    #[serde(default)]
    pub hide_donation_cat: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            autostart: true,
            start_minimized: false,
            close_to_tray: true,
            scan_on_startup: true,
            auto_download_metadata: true,
            tmdb_api_key: String::new(),
            metadata_language: "es-MX".into(),
            default_enhancement: "off".into(),
            series_enhancements: BTreeMap::new(),
            hardware_decoding: true,
            autoplay_next: true,
            volume: 85.0,
            remember_position: true,
            subtitles_enabled: true,
            audio_language: "spa,es,lat,eng".into(),
            subtitle_language: "spa,es,lat,eng".into(),
            local_server_enabled: false,
            local_server_port: 17876,
            appearance: AppearanceSettings::default(),
            first_run_done: false,
            hide_donation_cat: false,
        }
    }
}

// ───────────────────────── Segmentos (intro / resumen / créditos) ─────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SegmentRange {
    pub start: f64,
    pub end: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MediaSegments {
    pub available: bool,
    pub source: String,
    pub intro: Option<SegmentRange>,
    pub recap: Option<SegmentRange>,
    pub outro: Option<SegmentRange>,
    pub post_credits: Option<SegmentRange>,
    pub no_intro: bool,
    pub no_recap: bool,
    pub no_outro: bool,
}

// ───────────────────────── Servidor local ─────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerStatus {
    pub running: bool,
    pub port: u16,
    pub urls: Vec<String>,
    pub message: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppPathsInfo {
    pub data_dir: String,
    pub cache_dir: String,
    pub logs_dir: String,
    pub config_file: String,
    pub library_file: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Bootstrap {
    pub app_version: String,
    pub settings: AppSettings,
    pub library: LibraryPayload,
    pub autostart_enabled: bool,
    pub autostart_supported: bool,
    pub paths: AppPathsInfo,
    pub mpv_version: String,
    pub enhancements: Vec<EnhancementInfo>,
}

// ───────────────────────────── Reproducción ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PlaybackRequest {
    pub media_id: String,
    pub episode_id: Option<String>,
    pub file_path: String,
    pub title: String,
    pub series_title: Option<String>,
    pub season: Option<i32>,
    pub episode: Option<i32>,
    pub resume_from: f64,
    pub enhancement: Option<String>,
    pub is_anime: bool,
}

impl PlaybackRequest {
    pub fn display_subtitle(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(series) = &self.series_title {
            parts.push(series.clone());
        }
        if let (Some(s), Some(e)) = (self.season, self.episode) {
            parts.push(format!("T{} E{}", s, e));
        }
        if parts.is_empty() {
            self.title.clone()
        } else {
            format!("{} · {}", parts.join(" · "), self.title)
        }
    }

    pub fn progress_label(&self) -> String {
        self.display_subtitle()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackInfo {
    pub id: i64,
    pub kind: String,
    pub label: String,
    pub title: String,
    pub language: String,
    pub codec: String,
    pub selected: bool,
    pub external: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerState {
    pub active: bool,
    pub starting: bool,
    pub paused: bool,
    pub buffering: bool,
    pub ended: bool,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub title: String,
    pub subtitle: String,
    pub media_id: String,
    pub episode_id: Option<String>,
    pub file_path: String,
    pub requested_enhancement: String,
    pub resolved_enhancement: String,
    /// API gráfica en uso (`vulkan` o `d3d11`).
    #[serde(default)]
    pub gpu_api: String,
    pub is_anime: bool,
    pub audio_tracks: Vec<TrackInfo>,
    pub subtitle_tracks: Vec<TrackInfo>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerDiagnostics {
    pub active: bool,
    pub resolved_enhancement: String,
    pub requested_enhancement: String,
    #[serde(default)]
    pub gpu_api: String,
    pub applied_shaders: Vec<String>,
    pub vo: String,
    pub hwdec: String,
    pub fps: f64,
    pub dropped_frames: i64,
    pub decoder_dropped_frames: i64,
    pub video_width: i64,
    pub video_height: i64,
    pub video_codec: String,
    pub audio_codec: String,
    pub pixel_format: String,
    pub frame_count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EnhancementInfo {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub gpu: String,
    pub anime: bool,
    pub recommended: bool,
    pub shaders: Vec<String>,
}

// ───────────────────────────── Búsqueda en línea ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OnlineSearchResult {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub year: Option<String>,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OnlineDetail {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub year: Option<String>,
    pub overview: Option<String>,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub logo: Option<String>,
    pub genres: Vec<String>,
    pub rating: Option<f32>,
    pub runtime_min: Option<i32>,
    pub cast: Vec<String>,
}

// ───────────────────────────── Eventos ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ScanProgress {
    pub stage: String,
    pub message: String,
    pub current: usize,
    pub total: usize,
    pub done: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ScanResult {
    pub payload: LibraryPayload,
    pub warnings: Vec<String>,
}

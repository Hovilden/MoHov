export type MediaKind = "movie" | "series";
export type FolderKind = "movies" | "series" | "mixed";

export interface LibraryFolder {
  id: string;
  path: string;
  kind: FolderKind;
  addedAt: number;
  available: boolean;
  itemCount: number;
}

export interface CastMember {
  name: string;
  role: string;
  /** Ruta local de la foto del actor (caché de MoHov) o URL remota. */
  photo?: string | null;
}

export interface Episode {
  id: string;
  title: string;
  season: number;
  episode: number;
  overview?: string | null;
  runtimeMin?: number | null;
  rating?: number | null;
  airDate?: string | null;
  filePath?: string | null;
  fileSize?: number | null;
  still?: string | null;
}

export interface MediaItem {
  id: string;
  kind: MediaKind;
  title: string;
  originalTitle?: string | null;
  year?: number | null;
  overview?: string | null;
  tagline?: string | null;
  rating?: number | null;
  contentRating?: string | null;
  runtimeMin?: number | null;
  genres: string[];
  cast: CastMember[];
  directors: string[];
  studios: string[];
  providerIds: Record<string, string>;
  poster?: string | null;
  backdrop?: string | null;
  logo?: string | null;
  folderPath: string;
  libraryFolderId: string;
  addedAt: number;
  updatedAt: number;
  metadataSource: string;
  metadataUpdatedAt?: number | null;
  filePath?: string | null;
  fileSize?: number | null;
  width?: number | null;
  height?: number | null;
  videoCodec?: string | null;
  audioCodec?: string | null;
  episodes: Episode[];
  /** Colección/saga cuando varias películas comparten carpeta (id y nombre de la carpeta). */
  collectionId?: string | null;
  collectionTitle?: string | null;
}

export interface MediaSummary {
  id: string;
  kind: MediaKind;
  title: string;
  year?: number | null;
  rating?: number | null;
  contentRating?: string | null;
  runtimeMin?: number | null;
  genres: string[];
  overview?: string | null;
  poster?: string | null;
  backdrop?: string | null;
  logo?: string | null;
  episodeCount: number;
  seasonCount: number;
  width?: number | null;
  height?: number | null;
  videoCodec?: string | null;
  addedAt: number;
  metadataSource: string;
  folderPath: string;
  artVersion: number;
  /** Peso en disco del video (película) o suma de videos (serie), en bytes. */
  fileSize?: number | null;
  /** Colección/saga cuando varias películas comparten carpeta (id y nombre de la carpeta). */
  collectionId?: string | null;
  collectionTitle?: string | null;
}

export interface ProgressEntry {
  mediaId: string;
  episodeId?: string | null;
  label: string;
  position: number;
  duration: number;
  updatedAt: number;
  finished: boolean;
  /** El usuario lo quitó de «Continuar viendo»; el progreso se conserva. */
  hiddenFromContinue?: boolean;
}

export interface JellyfinReport {
  detected: boolean;
  serverName?: string | null;
  dataDir?: string | null;
  folderCount: number;
  matchedMovies: number;
  matchedSeries: number;
  matchedEpisodes: number;
  imagesCached: number;
  message: string;
}

export interface LibraryStats {
  movies: number;
  series: number;
  episodes: number;
  genres: number;
  totalRuntimeMin: number;
  sizeBytes: number;
  foldersAvailable: number;
}

export interface HistorySeason {
  season: number;
  episodesTotal: number;
  episodesWatched: number;
  watched: boolean;
  rating?: number | null;
}

export interface HistoryEntry {
  id: string;
  kind: MediaKind;
  title: string;
  year?: number | null;
  poster?: string | null;
  deleted: boolean;
  /** Añadida manualmente al historial (película que ya no está en la biblioteca). */
  manual?: boolean;
  watched: boolean;
  rating?: number | null;
  seasons: HistorySeason[];
  /** Peso que ocupaba en disco (bytes); al eliminarlo es el espacio liberado. */
  sizeBytes?: number | null;
  updatedAt: number;
  deletedAt?: number | null;
}

export interface LibraryPayload {
  items: MediaSummary[];
  progress: Record<string, ProgressEntry>;
  folders: LibraryFolder[];
  stats: LibraryStats;
  scanning: boolean;
  lastScanAt?: number | null;
  jellyfin: JellyfinReport;
  history: HistoryEntry[];
}

export interface SegmentRange {
  start: number;
  end: number;
}

export interface MediaSegments {
  available: boolean;
  source: string;
  intro?: SegmentRange | null;
  recap?: SegmentRange | null;
  outro?: SegmentRange | null;
  postCredits?: SegmentRange | null;
  noIntro: boolean;
  noRecap: boolean;
  noOutro: boolean;
}

export interface ServerStatus {
  running: boolean;
  port: number;
  urls: string[];
  message?: string | null;
}

export interface AppearanceSettings {
  theme: "dark" | "light" | "auto";
  profile: string;
  accent: string;
  brightness: number;
  cardSize: "compact" | "normal" | "large";
  showRatings: boolean;
  reduceMotion: boolean;
  showBackdrops: boolean;
}

export interface AppSettings {
  folders: LibraryFolder[];
  autostart: boolean;
  startMinimized: boolean;
  closeToTray: boolean;
  scanOnStartup: boolean;
  autoDownloadMetadata: boolean;
  tmdbApiKey: string;
  metadataLanguage: string;
  defaultEnhancement: string;
  /** Mejora recordada por serie (id del título → preset). */
  seriesEnhancements: Record<string, string>;
  hardwareDecoding: boolean;
  autoplayNext: boolean;
  volume: number;
  rememberPosition: boolean;
  subtitlesEnabled: boolean;
  audioLanguage: string;
  subtitleLanguage: string;
  localServerEnabled: boolean;
  localServerPort: number;
  appearance: AppearanceSettings;
  firstRunDone: boolean;
  /** Oculta el gatito animado de donaciones. */
  hideDonationCat: boolean;
}

export interface AppPathsInfo {
  dataDir: string;
  cacheDir: string;
  logsDir: string;
  configFile: string;
  libraryFile: string;
}

export interface EnhancementInfo {
  id: string;
  name: string;
  tagline: string;
  description: string;
  gpu: string;
  anime: boolean;
  recommended: boolean;
  shaders: string[];
}

export interface Bootstrap {
  appVersion: string;
  settings: AppSettings;
  library: LibraryPayload;
  autostartEnabled: boolean;
  autostartSupported: boolean;
  paths: AppPathsInfo;
  mpvVersion: string;
  enhancements: EnhancementInfo[];
}

export interface PlaybackRequest {
  mediaId: string;
  episodeId?: string | null;
  filePath: string;
  title: string;
  seriesTitle?: string | null;
  season?: number | null;
  episode?: number | null;
  resumeFrom: number;
  enhancement?: string | null;
  isAnime: boolean;
}

export interface TrackInfo {
  id: number;
  kind: string;
  label: string;
  title: string;
  language: string;
  codec: string;
  selected: boolean;
  external: boolean;
}

export interface PlayerState {
  active: boolean;
  starting: boolean;
  paused: boolean;
  buffering: boolean;
  ended: boolean;
  position: number;
  duration: number;
  volume: number;
  muted: boolean;
  title: string;
  subtitle: string;
  mediaId: string;
  episodeId?: string | null;
  filePath: string;
  requestedEnhancement: string;
  resolvedEnhancement: string;
  /** API gráfica en uso (`vulkan` o `d3d11`). */
  gpuApi?: string;
  isAnime: boolean;
  audioTracks: TrackInfo[];
  subtitleTracks: TrackInfo[];
  error?: string | null;
}

export interface PlayerDiagnostics {
  active: boolean;
  resolvedEnhancement: string;
  requestedEnhancement: string;
  gpuApi?: string;
  appliedShaders: string[];
  vo: string;
  hwdec: string;
  fps: number;
  droppedFrames: number;
  decoderDroppedFrames: number;
  videoWidth: number;
  videoHeight: number;
  videoCodec: string;
  audioCodec: string;
  pixelFormat: string;
  frameCount: number;
}

export interface OnlineSearchResult {
  id: string;
  kind: string;
  title: string;
  year?: string | null;
  poster?: string | null;
  backdrop?: string | null;
}

export interface OnlineDetail {
  id: string;
  kind: string;
  title: string;
  year?: string | null;
  overview?: string | null;
  poster?: string | null;
  backdrop?: string | null;
  logo?: string | null;
  genres: string[];
  rating?: number | null;
  runtimeMin?: number | null;
  cast: string[];
}

export interface ScanProgress {
  stage: string;
  message: string;
  current: number;
  total: number;
  done: boolean;
  error?: string | null;
}

export interface ScanResult {
  payload: LibraryPayload;
  warnings: string[];
}

export type Route =
  | { name: "home" }
  | { name: "library"; kind?: "movie" | "series" | "all" }
  | { name: "search"; query?: string }
  | { name: "detail"; id: string }
  | { name: "collection"; id: string }
  | { name: "history" }
  | { name: "settings"; tab?: SettingsTab }
  | { name: "about" }
  | { name: "player" };

export type SettingsTab = "appearance" | "library" | "playback" | "system";

export interface ToastMessage {
  id: number;
  kind: "info" | "success" | "error";
  text: string;
}

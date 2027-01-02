import { invoke } from "@tauri-apps/api/core";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSettings,
  Bootstrap,
  FolderKind,
  LibraryPayload,
  MediaItem,
  MediaSegments,
  OnlineDetail,
  OnlineSearchResult,
  PlaybackRequest,
  PlayerDiagnostics,
  PlayerState,
  ProgressEntry,
  ScanProgress,
  ScanResult,
  ServerStatus,
} from "./types";

/** Convierte una ruta local en URL para <img>/<video> usando el protocolo de assets de Tauri. */
export function assetUrl(path?: string | null, version?: number | string | null): string {
  if (!path) return "";
  try {
    const url = convertFileSrc(path);
    return version ? `${url}?v=${version}` : url;
  } catch {
    return "";
  }
}

/**
 * Órdenes del reproductor: cada llamada lleva un id de cliente (esta carga del WebView)
 * y un número de secuencia creciente. El backend las ejecuta en un hilo dedicado
 * respetando ese orden aunque los IPC asíncronos lleguen desordenados.
 */
const playerClient = (() => {
  try {
    const buf = new Uint32Array(1);
    crypto.getRandomValues(buf);
    return buf[0] || 1;
  } catch {
    return Math.floor(Math.random() * 0xffffffff) || 1;
  }
})();
let playerSeq = 0;
function playerInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  return invoke<T>(cmd, { ...args, client: playerClient, seq: ++playerSeq });
}

export const api = {
  bootstrap: () => invoke<Bootstrap>("bootstrap"),
  frontendReady: () => invoke<void>("frontend_ready"),
  logFrontendError: (message: string) => invoke<void>("log_frontend_error", { message }).catch(() => undefined),

  rescanLibrary: () => invoke<ScanResult>("rescan_library"),
  addLibraryFolder: (path: string, kind: FolderKind) => invoke<ScanResult>("add_library_folder", { path, kind }),
  removeLibraryFolder: (folderId: string) => invoke<LibraryPayload>("remove_library_folder", { folderId }),
  getItemDetail: (id: string) => invoke<MediaItem>("get_item_detail", { id }),
  completeMetadata: () => invoke<ScanResult>("complete_metadata"),

  saveSettings: (settings: AppSettings) => invoke<AppSettings>("save_user_settings", { settings }),

  searchOnline: (query: string, kind?: string | null) =>
    invoke<OnlineSearchResult[]>("search_online", { query, kind: kind ?? null }),
  getOnlineDetail: (id: string, kind: string) => invoke<OnlineDetail>("get_online_detail", { id, kind }),
  applyOnlineMatch: (itemId: string, onlineId: string, onlineKind: string) =>
    invoke<LibraryPayload>("apply_online_match", { itemId, onlineId, onlineKind }),

  saveProgress: (mediaId: string, episodeId: string | null, label: string, position: number, duration: number) =>
    invoke<ProgressEntry | null>("save_progress", { mediaId, episodeId, label, position, duration }),
  playerSaveProgress: () => playerInvoke<ProgressEntry | null>("player_save_progress"),
  setWatched: (mediaId: string, episodeId: string | null, label: string, watched: boolean) =>
    invoke<LibraryPayload>("set_watched", { mediaId, episodeId, label, watched }),
  dismissContinue: (mediaId: string) => invoke<LibraryPayload>("dismiss_continue_watching", { mediaId }),
  rateMedia: (mediaId: string, season: number | null, rating: number) =>
    invoke<LibraryPayload>("rate_media", { mediaId, season, rating }),
  addOnlineHistory: (onlineId: string, onlineKind: string, rating: number | null = null) =>
    invoke<LibraryPayload>("add_online_history", { onlineId, onlineKind, rating }),
  deleteMedia: (mediaId: string, deleteFiles: boolean) =>
    invoke<LibraryPayload>("delete_media", { mediaId, deleteFiles }),
  removeHistoryEntry: (id: string) => invoke<LibraryPayload>("remove_history_entry", { id }),
  getMediaSegments: (imdbId: string | null, season: number | null, episode: number | null, isMovie: boolean) =>
    invoke<MediaSegments>("get_media_segments", { imdbId, season, episode, isMovie }),
  localServerStart: (port: number) => invoke<ServerStatus>("local_server_start", { port }),
  localServerStop: () => invoke<ServerStatus>("local_server_stop"),
  localServerStatus: () => invoke<ServerStatus>("local_server_status"),

  playerOpen: (request: PlaybackRequest) => playerInvoke<PlayerState>("player_open", { request }),
  playerSetRegion: (x: number, y: number, width: number, height: number, scale: number) =>
    invoke<void>("player_set_region", { x, y, width, height, scale }),
  playerSetSurfaceVisible: (visible: boolean) => invoke<void>("player_set_surface_visible", { visible }),
  playerGetState: () => invoke<PlayerState>("player_get_state"),
  playerPause: (paused: boolean | null) => playerInvoke<PlayerState>("player_pause", { paused }),
  playerSeek: (seconds: number) => playerInvoke<PlayerState>("player_seek", { seconds }),
  playerSetVolume: (volume: number) => playerInvoke<PlayerState>("player_set_volume", { volume }),
  playerSetMuted: (muted: boolean) => playerInvoke<PlayerState>("player_set_muted", { muted }),
  playerSetTrack: (kind: "audio" | "subtitle", id: number | null) =>
    playerInvoke<PlayerState>("player_set_track", { kind, id }),
  playerSetEnhancement: (preset: string) => playerInvoke<PlayerState>("player_set_enhancement", { preset }),
  playerStop: () => playerInvoke<PlayerState>("player_stop"),
  playerDiagnostics: () => invoke<PlayerDiagnostics>("player_diagnostics"),
  setVolumePreference: (volume: number) => invoke<number>("set_volume_preference", { volume }),

  ensureEpisodeStill: (mediaId: string, episodeId: string) =>
    invoke<string | null>("ensure_episode_still", { mediaId, episodeId }),
  estimateDeleteSize: (mediaId: string) => invoke<number>("estimate_delete_size", { mediaId }),
  openExternal: (url: string) => invoke<void>("open_external", { url }),
  openDataDir: () => invoke<void>("open_data_dir"),
  openInExplorer: (path: string) => invoke<void>("open_in_explorer", { path }),
  windowShow: () => invoke<void>("window_show"),
  windowHideToTray: () => invoke<void>("window_hide_to_tray"),
  appQuit: () => invoke<void>("app_quit"),
};

export function onLibraryUpdated(cb: (payload: LibraryPayload) => void): Promise<UnlistenFn> {
  return listen<LibraryPayload>("mohov://library-updated", (event) => cb(event.payload));
}

export function onScanProgress(cb: (progress: ScanProgress) => void): Promise<UnlistenFn> {
  return listen<ScanProgress>("mohov://scan-progress", (event) => cb(event.payload));
}

export function onWindowShown(cb: () => void): Promise<UnlistenFn> {
  return listen("mohov://window-shown", () => cb());
}

import type { Episode, MediaSummary, ProgressEntry } from "./types";

export function formatRuntime(minutes?: number | null): string {
  if (!minutes || minutes <= 0) return "—";
  const h = Math.floor(minutes / 60);
  const m = Math.round(minutes % 60);
  if (h <= 0) return `${m} min`;
  return `${h} h ${m.toString().padStart(2, "0")} min`;
}

export function formatLongRuntime(minutes?: number | null): string {
  if (!minutes || minutes <= 0) return "0 min";
  const h = Math.floor(minutes / 60);
  const m = Math.round(minutes % 60);
  if (h < 24) return `${h} h ${m} min`;
  const d = Math.floor(h / 24);
  return `${d} d ${h % 24} h`;
}

export function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) seconds = 0;
  const total = Math.floor(seconds);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return `${h}:${m.toString().padStart(2, "0")}:${s.toString().padStart(2, "0")}`;
  return `${m}:${s.toString().padStart(2, "0")}`;
}

export function formatRemaining(position: number, duration: number): string {
  const rem = Math.max(0, duration - position);
  if (rem >= 3600) return `${formatRuntime(Math.round(rem / 60))} restantes`;
  return `${Math.ceil(rem / 60)} min restantes`;
}

export function formatBytes(bytes?: number | null): string {
  if (!bytes || bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return `${value.toFixed(value >= 10 || i === 0 ? 0 : 1)} ${units[i]}`;
}

export function formatRating(rating?: number | null): string {
  if (!rating || rating <= 0) return "—";
  return rating.toFixed(1);
}

export function formatResolution(width?: number | null, height?: number | null): string {
  if (!width || !height) return "";
  if (width >= 3800 || height >= 2100) return "4K";
  if (width >= 1900 || height >= 1000) return "1080p";
  if (width >= 1260 || height >= 700) return "720p";
  return `${height}p`;
}

export function progressPercent(entry?: ProgressEntry | null): number {
  if (!entry || !entry.duration || entry.duration <= 0) return 0;
  if (entry.finished) return 100;
  return Math.max(0, Math.min(100, (entry.position / entry.duration) * 100));
}

/** El volumen se ajusta en saltos de 5 % (0, 5, 10, …, 100). */
export const VOLUME_STEP = 5;

/** Redondea un volumen al múltiplo de 5 % más cercano y lo limita a 0–100. */
export function snapVolume(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return Math.max(0, Math.min(100, Math.round(value / VOLUME_STEP) * VOLUME_STEP));
}

export function capitalize(s: string): string {
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** Color de respaldo determinista para carátulas ausentes. */
export function fallbackGradient(seed: string): { from: string; to: string } {
  let hash = 0;
  for (let i = 0; i < seed.length; i++) {
    hash = (hash * 31 + seed.charCodeAt(i)) >>> 0;
  }
  const palettes = [
    ["#3a1f24", "#16161a"],
    ["#1f2b3a", "#12161c"],
    ["#2e2a1f", "#17150f"],
    ["#253227", "#111a14"],
    ["#2f2138", "#17111e"],
    ["#3a2820", "#1a1310"],
    ["#1f3335", "#101b1c"],
    ["#33212b", "#1a1116"],
  ];
  const [from, to] = palettes[hash % palettes.length];
  return { from, to };
}

export function seasonCountOf(item: { episodes?: Episode[] | null }): number {
  const seasons = new Set((item.episodes || []).map((e) => e.season));
  return seasons.size;
}

export function episodeCode(ep: Pick<Episode, "season" | "episode">): string {
  return `T${ep.season} E${ep.episode}`;
}

export function episodeProgressKey(ep: Episode): string {
  return ep.id;
}

export function isAnimeGenres(genres: string[]): boolean {
  return genres.some((g) => {
    const n = g
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase();
    return n.includes("animacion") || n.includes("anime") || n.includes("animation");
  });
}

export function getNextEpisode(item: { episodes?: Episode[] | null }, currentEpisodeId?: string | null): Episode | null {
  const eps = item.episodes || [];
  if (!eps.length) return null;
  if (!currentEpisodeId) return eps[0];
  const idx = eps.findIndex((e) => e.id === currentEpisodeId);
  if (idx < 0) return eps[0];
  return eps[idx + 1] ?? null;
}

export function getPreviousEpisode(item: { episodes?: Episode[] | null }, currentEpisodeId?: string | null): Episode | null {
  const eps = item.episodes || [];
  if (!eps.length || !currentEpisodeId) return null;
  const idx = eps.findIndex((e) => e.id === currentEpisodeId);
  if (idx <= 0) return null;
  return eps[idx - 1] ?? null;
}

/** True si el episodio es el último de su temporada (ordenado por número). */
export function isLastEpisodeOfSeason(item: { episodes?: Episode[] | null }, episodeId?: string | null): boolean {
  const eps = item.episodes || [];
  const current = eps.find((e) => e.id === episodeId);
  if (!current) return false;
  return !eps.some((e) => e.season === current.season && e.episode > current.episode);
}

/** Texto de la calificación (0–10) para mostrar en el historial. */
export function formatStars(rating?: number | null): string {
  if (rating === null || rating === undefined) return "Sin calificar";
  return `${Math.round(rating * 10) / 10} / 10`;
}

export function findResumeEpisode(
  episodes: Episode[],
  progress: Record<string, ProgressEntry>,
): { episode: Episode; entry: ProgressEntry | null } | null {
  if (!episodes.length) return null;
  // 1) Episodio en curso más reciente
  const inProgress = episodes
    .map((ep) => ({ ep, entry: progress[ep.id] }))
    .filter((x) => x.entry && !x.entry.finished && x.entry.position > 5)
    .sort((a, b) => (b.entry!.updatedAt || 0) - (a.entry!.updatedAt || 0));
  if (inProgress.length) return { episode: inProgress[0].ep, entry: inProgress[0].entry! };
  // 2) Primer episodio no visto
  const firstUnwatched = episodes.find((ep) => !progress[ep.id]?.finished);
  if (firstUnwatched) return { episode: firstUnwatched, entry: progress[firstUnwatched.id] ?? null };
  // 3) Todo visto: volver a empezar por el primero
  return { episode: episodes[0], entry: null };
}

export function continueWatching(
  items: MediaSummary[],
  progress: Record<string, ProgressEntry>,
): Array<{ item: MediaSummary; entry: ProgressEntry; episode?: Episode }> {
  // En el payload no vienen episodios; usamos el label guardado en el progreso.
  const byId = new Map(items.map((i) => [i.id, i]));
  const latestPerMedia = new Map<string, ProgressEntry>();
  for (const entry of Object.values(progress)) {
    if (entry.finished || entry.position < 5 || entry.hiddenFromContinue) continue;
    if (!byId.has(entry.mediaId)) continue;
    const prev = latestPerMedia.get(entry.mediaId);
    if (!prev || entry.updatedAt > prev.updatedAt) {
      latestPerMedia.set(entry.mediaId, entry);
    }
  }
  return Array.from(latestPerMedia.values())
    .sort((a, b) => b.updatedAt - a.updatedAt)
    .map((entry) => ({ item: byId.get(entry.mediaId)!, entry }));
}

export function latestUnfinishedForMedia(
  progress: Record<string, ProgressEntry>,
  mediaId: string,
): ProgressEntry | null {
  let best: ProgressEntry | null = null;
  for (const entry of Object.values(progress)) {
    if (entry.mediaId !== mediaId || entry.finished || entry.position < 5) continue;
    if (!best || entry.updatedAt > best.updatedAt) best = entry;
  }
  return best;
}

export function mediaCountLabel(summary: Pick<MediaSummary, "kind" | "episodeCount" | "seasonCount" | "year">): string {
  const parts: string[] = [];
  if (summary.year) parts.push(String(summary.year));
  if (summary.kind === "series") {
    if (summary.seasonCount > 0) parts.push(`${summary.seasonCount} ${summary.seasonCount === 1 ? "temporada" : "temporadas"}`);
    if (summary.episodeCount > 0) parts.push(`${summary.episodeCount} ep.`);
  }
  return parts.join(" · ");
}

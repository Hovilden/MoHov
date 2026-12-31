import type { MediaSummary } from "./types";

export function normalizeSearch(input: string): string {
  return input
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim()
    .replace(/\s+/g, " ");
}

/** Puntuación de búsqueda local; 0 = no coincide. */
export function scoreMedia(item: MediaSummary, rawQuery: string): number {
  const query = normalizeSearch(rawQuery);
  if (!query) return 0;
  const title = normalizeSearch(item.title);
  const genres = normalizeSearch(item.genres.join(" "));
  const overview = normalizeSearch(item.overview || "");
  const year = item.year ? String(item.year) : "";
  const combined = `${title} ${genres} ${overview} ${year}`;
  const tokens = query.split(" ").filter(Boolean);
  // Todos los tokens deben aparecer en algún campo.
  if (!tokens.every((t) => combined.includes(t))) return 0;

  let score = 10;
  if (title === query) score += 120;
  else if (title.startsWith(query)) score += 85;
  else if (title.includes(query)) score += 65;
  else {
    const titleTokens = title.split(" ");
    const matched = tokens.filter((t) => titleTokens.some((tt) => tt.startsWith(t))).length;
    score += matched * 22;
  }
  // Año exacto como token
  if (year && tokens.includes(year)) score += 30;
  // Géneros
  for (const t of tokens) {
    if (genres.split(" ").includes(t)) score += 12;
  }
  // Popularidad/valoración leve para desempatar
  if (item.rating) score += Math.min(8, item.rating);
  if (item.kind === "movie") score += 1;
  return score;
}

export interface LocalSearchOptions {
  kind?: "movie" | "series" | "all";
  limit?: number;
}

export function searchLocal(items: MediaSummary[], rawQuery: string, options: LocalSearchOptions = {}): MediaSummary[] {
  const kind = options.kind ?? "all";
  const scored: Array<{ item: MediaSummary; score: number }> = [];
  for (const item of items) {
    if (kind !== "all" && item.kind !== kind) continue;
    const score = scoreMedia(item, rawQuery);
    if (score > 0) scored.push({ item, score });
  }
  scored.sort((a, b) => b.score - a.score || a.item.title.localeCompare(b.item.title, "es"));
  const limit = options.limit ?? 200;
  return scored.slice(0, limit).map((s) => s.item);
}

export function allGenres(items: MediaSummary[]): string[] {
  const set = new Set<string>();
  for (const item of items) {
    for (const g of item.genres) {
      if (g.trim()) set.add(g.trim());
    }
  }
  return Array.from(set).sort((a, b) => a.localeCompare(b, "es"));
}

export type SortKey = "title" | "year" | "rating" | "added" | "runtime";

export function sortItems(items: MediaSummary[], key: SortKey): MediaSummary[] {
  const arr = [...items];
  switch (key) {
    case "year":
      arr.sort((a, b) => (b.year ?? 0) - (a.year ?? 0) || a.title.localeCompare(b.title, "es"));
      break;
    case "rating":
      arr.sort((a, b) => (b.rating ?? 0) - (a.rating ?? 0) || a.title.localeCompare(b.title, "es"));
      break;
    case "added":
      arr.sort((a, b) => b.addedAt - a.addedAt || a.title.localeCompare(b.title, "es"));
      break;
    case "runtime":
      arr.sort((a, b) => (b.runtimeMin ?? 0) - (a.runtimeMin ?? 0) || a.title.localeCompare(b.title, "es"));
      break;
    default:
      arr.sort((a, b) => a.title.localeCompare(b.title, "es", { sensitivity: "base" }));
  }
  return arr;
}

export function pickFeatured(items: MediaSummary[]): MediaSummary | null {
  const candidates = items.filter((i) => !!i.backdrop && !!i.overview && (i.backdrop || "").length > 0);
  if (!candidates.length) return items[0] ?? null;
  // Elegir entre los mejor valorados con fondo, rotando por día.
  const ranked = [...candidates].sort(
    (a, b) => (b.rating ?? 0) * 10 + (b.kind === "movie" ? 4 : 0) - ((a.rating ?? 0) * 10 + (a.kind === "movie" ? 4 : 0)),
  );
  const pool = ranked.slice(0, Math.min(5, ranked.length));
  const day = Math.floor(Date.now() / 86_400_000);
  return pool[day % pool.length];
}

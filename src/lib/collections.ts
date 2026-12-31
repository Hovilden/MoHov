import { latestUnfinishedForMedia } from "./format.ts";
import { normalizeSearch, scoreMedia, type SortKey } from "./search.ts";
import type { MediaSummary, ProgressEntry } from "./types.ts";

/**
 * Colecciones/sagas: el escáner marca con `collectionId` las películas que comparten una
 * misma carpeta (p. ej. F:\Movies\Crepúsculo con sus 5 películas). Aquí se agrupan para
 * mostrarlas como una carpeta/colección en Inicio y Biblioteca, sin perder cada película
 * individual (que sigue existiendo para búsqueda, historial, progreso y borrado).
 */
export interface MediaCollection {
  id: string;
  title: string;
  /** Películas de la colección ordenadas cronológicamente (año y luego título). */
  items: MediaSummary[];
  poster: string | null;
  backdrop: string | null;
  artVersion: number;
  yearFrom: number | null;
  yearTo: number | null;
  totalSize: number;
  rating: number | null;
  addedAt: number;
  runtimeMin: number;
  genres: string[];
  overview: string;
}

export interface CollectionIndex {
  collections: MediaCollection[];
  byId: Map<string, MediaCollection>;
  /** id de película → colección a la que pertenece (solo colecciones con 2+ películas). */
  collectionOfItem: Map<string, MediaCollection>;
}

export function buildCollectionIndex(items: MediaSummary[]): CollectionIndex {
  const groups = new Map<string, MediaSummary[]>();
  for (const item of items) {
    if (item.kind !== "movie") continue;
    const id = item.collectionId?.trim();
    if (!id) continue;
    const arr = groups.get(id);
    if (arr) arr.push(item);
    else groups.set(id, [item]);
  }

  const collections: MediaCollection[] = [];
  const byId = new Map<string, MediaCollection>();
  const collectionOfItem = new Map<string, MediaCollection>();

  for (const [id, members] of groups) {
    if (members.length < 2) continue;
    const sorted = [...members].sort(
      (a, b) => (a.year ?? 9999) - (b.year ?? 9999) || a.title.localeCompare(b.title, "es", { sensitivity: "base" }),
    );
    const title = members.map((m) => m.collectionTitle?.trim()).find(Boolean) || sorted[0].title;
    const years = sorted.map((m) => m.year).filter((y): y is number => typeof y === "number" && y > 0);
    const rated = sorted.map((m) => m.rating).filter((r): r is number => typeof r === "number" && r > 0);
    const genres: string[] = [];
    for (const m of sorted) {
      for (const g of m.genres) {
        const clean = g.trim();
        if (clean && !genres.includes(clean)) genres.push(clean);
      }
    }
    const posterItem = sorted.find((m) => m.poster);
    const backdropItem = sorted.find((m) => m.backdrop) || posterItem;
    const collection: MediaCollection = {
      id,
      title,
      items: sorted,
      poster: posterItem?.poster ?? null,
      backdrop: backdropItem?.backdrop ?? backdropItem?.poster ?? null,
      artVersion: Math.max(...sorted.map((m) => m.artVersion)),
      yearFrom: years.length ? Math.min(...years) : null,
      yearTo: years.length ? Math.max(...years) : null,
      totalSize: sorted.reduce((n, m) => n + (m.fileSize ?? 0), 0),
      rating: rated.length ? Math.round((rated.reduce((a, b) => a + b, 0) / rated.length) * 10) / 10 : null,
      addedAt: Math.max(...sorted.map((m) => m.addedAt)),
      runtimeMin: sorted.reduce((n, m) => n + (m.runtimeMin ?? 0), 0),
      genres,
      overview: sorted
        .map((m) => m.overview?.trim())
        .filter(Boolean)
        .join(" "),
    };
    collections.push(collection);
    byId.set(id, collection);
    for (const m of sorted) collectionOfItem.set(m.id, collection);
  }

  collections.sort((a, b) => a.title.localeCompare(b.title, "es", { sensitivity: "base" }));
  return { collections, byId, collectionOfItem };
}

export type LibraryEntry =
  | { type: "item"; item: MediaSummary }
  | { type: "collection"; collection: MediaCollection };

/** Convierte la lista de títulos en tarjetas: películas sueltas + colecciones (si se piden). */
export function buildEntries(items: MediaSummary[], index: CollectionIndex, includeCollections = true): LibraryEntry[] {
  const entries: LibraryEntry[] = [];
  for (const item of items) {
    if (index.collectionOfItem.has(item.id)) continue;
    entries.push({ type: "item", item });
  }
  if (includeCollections) {
    for (const collection of index.collections) entries.push({ type: "collection", collection });
  }
  return entries;
}

export function entryTitle(entry: LibraryEntry): string {
  return entry.type === "item" ? entry.item.title : entry.collection.title;
}

export function entryGenres(entry: LibraryEntry): string[] {
  return entry.type === "item" ? entry.item.genres : entry.collection.genres;
}

export function entryAddedAt(entry: LibraryEntry): number {
  return entry.type === "item" ? entry.item.addedAt : entry.collection.addedAt;
}

export function entryRuntimeMin(entry: LibraryEntry): number {
  return entry.type === "item" ? entry.item.runtimeMin ?? 0 : entry.collection.runtimeMin;
}

export function entryRating(entry: LibraryEntry): number {
  return (entry.type === "item" ? entry.item.rating : entry.collection.rating) ?? 0;
}

export function entryYear(entry: LibraryEntry): number {
  return entry.type === "item" ? entry.item.year ?? 0 : entry.collection.yearTo ?? entry.collection.yearFrom ?? 0;
}

function collectionTitleMatch(collection: MediaCollection, rawQuery: string): number {
  const q = normalizeSearch(rawQuery);
  if (!q) return 0;
  const title = normalizeSearch(collection.title);
  const tokens = q.split(" ").filter(Boolean);
  const haystack = `${title} ${normalizeSearch(collection.genres.join(" "))}`;
  if (!tokens.every((t) => haystack.includes(t))) return 0;
  let score = 10;
  if (title === q) score += 120;
  else if (title.startsWith(q)) score += 85;
  else if (title.includes(q)) score += 65;
  else score += tokens.filter((t) => title.split(" ").some((w) => w.startsWith(t))).length * 22;
  for (const t of tokens) if (title.split(" ").includes(t)) score += 12;
  return score;
}

/** Puntuación de búsqueda de una tarjeta; una colección coincide por su nombre o por cualquiera de sus películas. */
export function scoreEntry(entry: LibraryEntry, rawQuery: string): number {
  if (entry.type === "item") return scoreMedia(entry.item, rawQuery);
  let best = collectionTitleMatch(entry.collection, rawQuery);
  for (const item of entry.collection.items) best = Math.max(best, scoreMedia(item, rawQuery));
  return best;
}

export function entryHasGenre(entry: LibraryEntry, genre: string): boolean {
  return entryGenres(entry).some((g) => g.trim() === genre);
}

export function sortEntries(entries: LibraryEntry[], key: SortKey): LibraryEntry[] {
  const byTitle = (a: LibraryEntry, b: LibraryEntry) => entryTitle(a).localeCompare(entryTitle(b), "es", { sensitivity: "base" });
  const arr = [...entries];
  switch (key) {
    case "year":
      arr.sort((a, b) => entryYear(b) - entryYear(a) || byTitle(a, b));
      break;
    case "rating":
      arr.sort((a, b) => entryRating(b) - entryRating(a) || byTitle(a, b));
      break;
    case "added":
      arr.sort((a, b) => entryAddedAt(b) - entryAddedAt(a) || byTitle(a, b));
      break;
    case "runtime":
      arr.sort((a, b) => entryRuntimeMin(b) - entryRuntimeMin(a) || byTitle(a, b));
      break;
    default:
      arr.sort(byTitle);
  }
  return arr;
}

export function collectionYearRange(collection: MediaCollection): string {
  const { yearFrom, yearTo } = collection;
  if (yearFrom && yearTo && yearFrom !== yearTo) return `${yearFrom}–${yearTo}`;
  if (yearFrom || yearTo) return String(yearFrom ?? yearTo);
  return "";
}

/** Progreso sin terminar más reciente entre las películas de la colección. */
export function collectionProgress(collection: MediaCollection, progress: Record<string, ProgressEntry>): ProgressEntry | null {
  let best: ProgressEntry | null = null;
  for (const item of collection.items) {
    const entry = latestUnfinishedForMedia(progress, item.id);
    if (entry && (!best || entry.updatedAt > best.updatedAt)) best = entry;
  }
  return best;
}

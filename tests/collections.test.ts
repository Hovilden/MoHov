import test from "node:test";
import assert from "node:assert/strict";
import {
  buildCollectionIndex,
  buildEntries,
  collectionProgress,
  collectionYearRange,
  entryHasGenre,
  scoreEntry,
  sortEntries,
} from "../src/lib/collections.ts";
import {
  forgetScroll,
  forgetSeason,
  recallScroll,
  recallSeason,
  rememberScroll,
  rememberSeason,
  routeScrollKey,
} from "../src/lib/navigationMemory.ts";
import type { MediaSummary, ProgressEntry } from "../src/lib/types.ts";

function movie(partial: Partial<MediaSummary> & { id: string; title: string }): MediaSummary {
  return {
    kind: "movie",
    genres: [],
    episodeCount: 0,
    seasonCount: 0,
    addedAt: 1,
    metadataSource: "tmdb",
    folderPath: "F:\\Movies",
    artVersion: 1,
    ...partial,
  };
}

const twilight = [
  movie({
    id: "mv_1",
    title: "Crepúsculo",
    year: 2008,
    rating: 5,
    fileSize: 1000,
    runtimeMin: 121,
    genres: ["Romance", "Fantasía"],
    poster: "/p1.jpg",
    addedAt: 10,
    collectionId: "col_tw",
    collectionTitle: "Crepúsculo",
  }),
  movie({
    id: "mv_2",
    title: "La saga Crepúsculo: Luna nueva",
    year: 2009,
    rating: 4,
    fileSize: 2000,
    runtimeMin: 130,
    genres: ["Romance"],
    poster: "/p2.jpg",
    addedAt: 11,
    collectionId: "col_tw",
    collectionTitle: "Crepúsculo",
  }),
  movie({
    id: "mv_3",
    title: "La saga Crepúsculo: Eclipse",
    year: 2010,
    rating: 6,
    poster: "/p3.jpg",
    addedAt: 12,
    collectionId: "col_tw",
    collectionTitle: "Crepúsculo",
  }),
];

const other = [
  movie({ id: "mv_it1", title: "It (Eso)", year: 2017, rating: 8, collectionId: "col_it", collectionTitle: "IT", addedAt: 5 }),
  movie({ id: "mv_it2", title: "It: Capítulo 2", year: 2019, rating: 7, collectionId: "col_it", collectionTitle: "IT", addedAt: 6 }),
  movie({ id: "mv_solo", title: "Klaus", year: 2019, rating: 9, genres: ["Animación"], addedAt: 3 }),
  movie({ id: "mv_orphan", title: "Única", year: 2020, collectionId: "col_single", collectionTitle: "Sola", addedAt: 2 }),
  {
    ...movie({ id: "sr_1", title: "Serie X", genres: ["Animación"], addedAt: 4 }),
    kind: "series" as const,
    collectionId: "col_it",
    collectionTitle: "IT",
  },
];

const all = [...twilight, ...other];

test("agrupa solo películas con colección de 2 o más miembros", () => {
  const index = buildCollectionIndex(all);
  assert.deepEqual(
    index.collections.map((c) => c.id).sort(),
    ["col_it", "col_tw"],
  );
  // La colección de un solo miembro y la serie no entran.
  assert.equal(index.collectionOfItem.has("mv_orphan"), false);
  assert.equal(index.collectionOfItem.has("sr_1"), false);
  assert.equal(index.collectionOfItem.get("mv_1")?.id, "col_tw");
  assert.equal(index.collectionOfItem.get("mv_it2")?.id, "col_it");
});

test("las películas se ordenan por año y la colección calcula sus datos", () => {
  const tw = buildCollectionIndex(all).byId.get("col_tw")!;
  assert.deepEqual(
    tw.items.map((m) => m.year),
    [2008, 2009, 2010],
  );
  assert.equal(tw.title, "Crepúsculo");
  assert.equal(tw.yearFrom, 2008);
  assert.equal(tw.yearTo, 2010);
  assert.equal(collectionYearRange(tw), "2008–2010");
  assert.equal(tw.totalSize, 3000);
  assert.equal(tw.rating, 5);
  assert.equal(tw.runtimeMin, 251);
  assert.equal(tw.poster, "/p1.jpg");
  assert.deepEqual(tw.genres, ["Romance", "Fantasía"]);
  // El miembro más reciente aporta addedAt y artVersion.
  assert.equal(tw.addedAt, 12);
});

test("buildEntries oculta las películas agrupadas y conserva las sueltas", () => {
  const index = buildCollectionIndex(all);
  const entries = buildEntries(all, index, true);
  const itemIds = entries.filter((e) => e.type === "item").map((e) => (e.type === "item" ? e.item.id : ""));
  assert.ok(!itemIds.includes("mv_1"));
  assert.ok(!itemIds.includes("mv_it2"));
  assert.ok(itemIds.includes("mv_solo"));
  assert.ok(itemIds.includes("mv_orphan"));
  assert.ok(itemIds.includes("sr_1"));
  assert.equal(entries.filter((e) => e.type === "collection").length, 2);

  const sinColecciones = buildEntries(all, index, false);
  assert.equal(sinColecciones.filter((e) => e.type === "collection").length, 0);
  // Solo quedan las tarjetas que no pertenecen a ninguna colección (3 películas/serie sueltas).
  assert.deepEqual(
    sinColecciones.map((e) => (e.type === "item" ? e.item.id : "")),
    ["mv_solo", "mv_orphan", "sr_1"],
  );
});

test("búsqueda y ordenación funcionan con colecciones y películas mezcladas", () => {
  const index = buildCollectionIndex(all);
  const entries = buildEntries(all, index, true);
  const twEntry = entries.find((e) => e.type === "collection" && e.collection.id === "col_tw")!;
  const itEntry = entries.find((e) => e.type === "collection" && e.collection.id === "col_it")!;
  const klaus = entries.find((e) => e.type === "item" && e.item.id === "mv_solo")!;

  assert.ok(scoreEntry(twEntry, "crepusculo") > 100);
  assert.ok(scoreEntry(twEntry, "luna nueva") > 0);
  assert.ok(scoreEntry(twEntry, "eclipse") > 0);
  assert.equal(scoreEntry(twEntry, "klaus"), 0);
  assert.ok(scoreEntry(itEntry, "it") > 0);
  assert.ok(entryHasGenre(twEntry, "Fantasía"));
  assert.equal(entryHasGenre(twEntry, "Animación"), false);

  const byTitle = sortEntries(entries, "title").map((e) => (e.type === "item" ? e.item.title : e.collection.title));
  assert.deepEqual(byTitle, ["Crepúsculo", "IT", "Klaus", "Serie X", "Única"]);
  const byRating = sortEntries(entries, "rating").map((e) => (e.type === "item" ? e.item.id : e.collection.id));
  assert.equal(byRating[0], "mv_solo");
  assert.equal(byRating[1], "col_it"); // media 7,5
  const byYear = sortEntries(entries, "year");
  assert.equal(byYear[0].type === "item" ? byYear[0].item.id : byYear[0].collection.id, "mv_orphan");
});

test("collectionProgress elige el progreso sin terminar más reciente de la colección", () => {
  const tw = buildCollectionIndex(all).byId.get("col_tw")!;
  const entry = (mediaId: string, updatedAt: number, finished = false): ProgressEntry => ({
    mediaId,
    label: mediaId,
    position: 300,
    duration: 6000,
    updatedAt,
    finished,
  });
  const progress: Record<string, ProgressEntry> = {
    mv_1: entry("mv_1", 50),
    mv_2: entry("mv_2", 80),
    mv_3: entry("mv_3", 90, true),
  };
  assert.equal(collectionProgress(tw, progress)?.mediaId, "mv_2");
  assert.equal(collectionProgress(tw, { mv_1: entry("mv_1", 1, true) }), null);
});

test("memoria de scroll y temporada por ruta", () => {
  assert.equal(routeScrollKey({ name: "home" }), "home");
  assert.equal(routeScrollKey({ name: "library", kind: "movie" }), "library:movie");
  assert.equal(routeScrollKey({ name: "detail", id: "sr_1" }), "detail:sr_1");
  assert.equal(routeScrollKey({ name: "collection", id: "col_tw" }), "collection:col_tw");
  assert.equal(routeScrollKey({ name: "player" }), null);

  rememberScroll("detail:mv_1", 1234.4);
  assert.equal(recallScroll("detail:mv_1"), 1234);
  rememberScroll("detail:mv_1", -5);
  assert.equal(recallScroll("detail:mv_1"), 0);
  forgetScroll("detail:mv_1");
  assert.equal(recallScroll("detail:mv_1"), 0);

  rememberSeason("sr_1", 3);
  assert.equal(recallSeason("sr_1"), 3);
  forgetSeason("sr_1");
  assert.equal(recallSeason("sr_1"), undefined);
});

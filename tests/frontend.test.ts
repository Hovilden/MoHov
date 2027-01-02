import test from "node:test";
import assert from "node:assert/strict";
import { normalizeSearch, searchLocal, sortItems, allGenres, scoreMedia } from "../src/lib/search.ts";
import {
  formatBytes,
  formatRating,
  formatResolution,
  formatRuntime,
  formatTime,
  findResumeEpisode,
  getNextEpisode,
  getPreviousEpisode,
  isLastEpisodeOfSeason,
  formatStars,
  continueWatching,
  latestUnfinishedForMedia,
  isAnimeGenres,
  seasonCountOf,
  progressPercent,
  mediaCountLabel,
  formatRemaining,
  snapVolume,
  VOLUME_STEP,
} from "../src/lib/format.ts";
import { ACCENT_PRESETS, PROFILE_TONES, THEME_PROFILES, mixHex } from "../src/lib/theme.ts";
import type { Episode, MediaSummary, ProgressEntry } from "../src/lib/types.ts";

function summary(partial: Partial<MediaSummary> & { id: string; title: string }): MediaSummary {
  return {
    kind: "movie",
    genres: [],
    episodeCount: 0,
    seasonCount: 0,
    addedAt: 0,
    metadataSource: "jellyfin",
    folderPath: "F:/Movies",
    artVersion: 1,
    ...partial,
  };
}

function episode(partial: Partial<Episode> & { id: string; title: string; season: number; episode: number }): Episode {
  return { ...partial };
}

const items: MediaSummary[] = [
  summary({ id: "1", title: "Yu-Gi-Oh! Duel Monsters", kind: "series", year: 2000, genres: ["Animación", "Action & Adventure"], episodeCount: 224, seasonCount: 1, rating: 7.2 }),
  summary({ id: "2", title: "El tiempo contigo", year: 2019, genres: ["Animación", "Drama", "Fantasía"], rating: 7.97 }),
  summary({ id: "3", title: "Backrooms", year: 2026, genres: ["Terror", "Misterio"], rating: 7.05, overview: "Una extraña puerta aparece en el sótano de una tienda de muebles." }),
  summary({ id: "4", title: "Blade Runner", year: 1982, genres: ["Ciencia ficción", "Drama"], rating: 7.93 }),
];

test("normalizeSearch quita acentos, mayúsculas y signos", () => {
  assert.equal(normalizeSearch("  Yu-Gi-Oh!  Duel  Mónsters "), "yu gi oh duel monsterson".replace("monsterson", "monsters"));
  assert.equal(normalizeSearch("Crepúsculo"), "crepusculo");
});

test("búsqueda local por título, género, año y sinopsis", () => {
  assert.equal(searchLocal(items, "yu gi oh")[0].id, "1");
  assert.equal(searchLocal(items, "backrooms")[0].id, "3");
  assert.equal(searchLocal(items, "terror")[0].id, "3");
  assert.equal(searchLocal(items, "1982")[0].id, "4");
  assert.equal(searchLocal(items, "sótano")[0].id, "3");
  assert.equal(searchLocal(items, "drama animacion").length, 1);
  assert.equal(searchLocal(items, "zzzz").length, 0);
  assert.equal(searchLocal(items, "drama", { kind: "series" }).length, 0);
});

test("los títulos exactos puntúan más que las coincidencias parciales", () => {
  const list = [
    summary({ id: "a", title: "El tiempo contigo" }),
    summary({ id: "b", title: "Tiempo" }),
    summary({ id: "c", title: "Contigo en la distancia" }),
  ];
  const res = searchLocal(list, "tiempo");
  assert.equal(res[0].id, "b");
  assert.ok(scoreMedia(list[2], "tiempo") === 0);
});

test("ordenamientos de biblioteca", () => {
  assert.deepEqual(sortItems(items, "rating").map((i) => i.id), ["2", "4", "1", "3"]);
  assert.deepEqual(sortItems(items, "year").map((i) => i.id), ["3", "2", "1", "4"]);
  assert.deepEqual(sortItems(items, "title").map((i) => i.id), ["3", "4", "2", "1"]);
  assert.deepEqual(allGenres(items), ["Action & Adventure", "Animación", "Ciencia ficción", "Drama", "Fantasía", "Misterio", "Terror"]);
});

test("formato de duración, tiempo, bytes y resolución", () => {
  assert.equal(formatRuntime(107), "1 h 47 min");
  assert.equal(formatRuntime(47), "47 min");
  assert.equal(formatRuntime(null), "—");
  assert.equal(formatTime(0), "0:00");
  assert.equal(formatTime(65), "1:05");
  assert.equal(formatTime(3723), "1:02:03");
  assert.equal(formatBytes(1536), "1.5 KB");
  assert.equal(formatBytes(0), "—");
  assert.equal(formatResolution(1920, 1080), "1080p");
  assert.equal(formatResolution(3840, 2160), "4K");
  assert.equal(formatResolution(640, 360), "360p");
  assert.equal(formatRating(7.057), "7.1");
  assert.equal(formatRemaining(120, 1000), "15 min restantes");
});

test("progreso, reanudación y siguiente episodio", () => {
  const eps = [
    episode({ id: "e1", title: "Uno", season: 1, episode: 1 }),
    episode({ id: "e2", title: "Dos", season: 1, episode: 2 }),
    episode({ id: "e3", title: "Tres", season: 2, episode: 1 }),
  ];
  assert.equal(getNextEpisode({ episodes: eps }, "e1")?.id, "e2");
  assert.equal(getNextEpisode({ episodes: eps }, "e3"), null);
  assert.equal(getNextEpisode({ episodes: eps }, null)?.id, "e1");
  assert.equal(getPreviousEpisode({ episodes: eps }, "e2")?.id, "e1");
  assert.equal(getPreviousEpisode({ episodes: eps }, "e3")?.id, "e2");
  assert.equal(getPreviousEpisode({ episodes: eps }, "e1"), null);
  assert.equal(getPreviousEpisode({ episodes: eps }, null), null);
  assert.equal(isLastEpisodeOfSeason({ episodes: eps }, "e2"), true);
  assert.equal(isLastEpisodeOfSeason({ episodes: eps }, "e1"), false);
  assert.equal(isLastEpisodeOfSeason({ episodes: eps }, "e3"), true);
  assert.equal(formatStars(4.5), "4.5 / 10");
  assert.equal(formatStars(8), "8 / 10");
  assert.equal(formatStars(null), "Sin calificar");

  const progress: Record<string, ProgressEntry> = {
    e1: { mediaId: "s", episodeId: "e1", label: "T1 E1", position: 100, duration: 1000, updatedAt: 10, finished: true },
    e2: { mediaId: "s", episodeId: "e2", label: "T1 E2", position: 300, duration: 1000, updatedAt: 20, finished: false },
  };
  assert.equal(findResumeEpisode(eps, progress)?.episode.id, "e2");
  assert.equal(findResumeEpisode(eps, {})?.episode.id, "e1");
  assert.equal(findResumeEpisode([], progress), null);
  assert.equal(progressPercent(progress.e2), 30);
  assert.equal(progressPercent(progress.e1), 100);
  assert.equal(progressPercent(null), 0);
  assert.equal(findResumeEpisode(eps, {})?.entry ?? null, null);
  assert.equal(seasonCountOf({ episodes: eps }), 2);
  assert.equal(isAnimeGenres(["Animación", "Drama"]), true);
  assert.equal(isAnimeGenres(["Terror"]), false);
  assert.match(mediaCountLabel({ kind: "series", episodeCount: 8, seasonCount: 2, year: 2022 }), /2 temporadas · 8 ep\./);
});

test("continuar viendo ordena por progreso reciente y omite finalizados", () => {
  const media = [summary({ id: "m1", title: "Película 1" }), summary({ id: "m2", title: "Película 2" })];
  const progress: Record<string, ProgressEntry> = {
    m1: { mediaId: "m1", label: "Película 1", position: 500, duration: 1000, updatedAt: 100, finished: false },
    m2: { mediaId: "m2", label: "Película 2", position: 400, duration: 1000, updatedAt: 200, finished: false },
    old: { mediaId: "m1", label: "viejo", position: 900, duration: 1000, updatedAt: 50, finished: true },
  };
  const list = continueWatching(media, progress);
  assert.deepEqual(list.map((c) => c.item.id), ["m2", "m1"]);
  assert.equal(latestUnfinishedForMedia(progress, "m1")?.position, 500);
  // Quitar de «Continuar viendo» oculta el título sin borrar su progreso.
  progress.m2.hiddenFromContinue = true;
  assert.deepEqual(continueWatching(media, progress).map((c) => c.item.id), ["m1"]);
  assert.equal(latestUnfinishedForMedia(progress, "m2")?.position, 400);
  progress.m2.hiddenFromContinue = false;
  progress.m2.finished = true;
  assert.equal(continueWatching(media, progress)[0].item.id, "m1");
});

test("el volumen se redondea a saltos de 5 %", () => {
  assert.equal(VOLUME_STEP, 5);
  assert.equal(snapVolume(0), 0);
  assert.equal(snapVolume(38), 40);
  assert.equal(snapVolume(57), 55);
  assert.equal(snapVolume(57.6), 60);
  assert.equal(snapVolume(100), 100);
  assert.equal(snapVolume(140), 100);
  assert.equal(snapVolume(-10), 0);
  assert.equal(snapVolume(Number.NaN), 0);
});

test("perfiles de color y paleta de acentos completos", () => {
  assert.equal(THEME_PROFILES.length, 8);
  for (const p of THEME_PROFILES) assert.ok(PROFILE_TONES[p.value], `falta tono para ${p.value}`);
  for (const a of ACCENT_PRESETS) assert.match(a.value, /^#[0-9a-f]{6}$/i);
  assert.equal(mixHex("#000000", "#ffffff", 0.5), "#808080");
  assert.equal(mixHex("#8f1418", "#ffffff", 0), "#8f1418");
});

import { assetUrl } from "./api";
import type { MediaSummary } from "./types";

/** Imágenes precargadas en memoria para que aparezcan al instante al navegar. */
const preloaded = new Map<string, HTMLImageElement>();

export function preloadImage(url: string) {
  if (!url || preloaded.has(url)) return;
  const img = new Image();
  img.decoding = "async";
  img.src = url;
  preloaded.set(url, img);
}

export function preloadLibraryPosters(items: MediaSummary[]) {
  for (const item of items) {
    const url = assetUrl(item.poster, item.artVersion);
    if (url) preloadImage(url);
  }
}

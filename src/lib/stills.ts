import { api } from "./api";

/** Cola con una sola extracción a la vez: el backend usa libmpv para generar
 *  el fotograma de los episodios que no tienen imagen de referencia. */
const cache = new Map<string, string | null>();
const pending = new Map<string, Promise<string | null>>();
const queue: Array<() => void> = [];
const MAX_ACTIVE = 1;
let active = 0;

function pump() {
  while (active < MAX_ACTIVE && queue.length > 0) {
    const job = queue.shift()!;
    active++;
    job();
  }
}

export function getEpisodeStill(mediaId: string, episodeId: string): Promise<string | null> {
  const key = `${mediaId}|${episodeId}`;
  if (cache.has(key)) return Promise.resolve(cache.get(key) ?? null);
  const existing = pending.get(key);
  if (existing) return existing;
  const promise = new Promise<string | null>((resolve) => {
    const run = () => {
      api
        .ensureEpisodeStill(mediaId, episodeId)
        .then((path) => {
          cache.set(key, path ?? null);
          resolve(path ?? null);
        })
        .catch(() => {
          cache.set(key, null);
          resolve(null);
        })
        .finally(() => {
          pending.delete(key);
          active--;
          pump();
        });
    };
    queue.push(run);
    pump();
  });
  pending.set(key, promise);
  return promise;
}

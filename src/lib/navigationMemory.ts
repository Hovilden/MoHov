import type { Route } from "./types";

/**
 * Memoria de navegación de la sesión:
 * - posición de desplazamiento por ruta (para volver al mismo punto al salir de un episodio
 *   o al usar atrás/adelante);
 * - última temporada seleccionada por serie en la ficha de detalle.
 *
 * Vive en memoria del WebView: al ocultarse en la bandeja la ventana se destruye y la
 * próxima apertura empieza limpia, que es lo deseable.
 */

const scrollPositions = new Map<string, number>();
const selectedSeasons = new Map<string, number>();

/** Clave estable de desplazamiento para una ruta; `null` en el reproductor (sin contenedor). */
export function routeScrollKey(route: Route): string | null {
  switch (route.name) {
    case "home":
      return "home";
    case "library":
      return `library:${route.kind ?? "all"}`;
    case "search":
      return `search:${route.query ?? ""}`;
    case "detail":
      return `detail:${route.id}`;
    case "collection":
      return `collection:${route.id}`;
    case "history":
      return "history";
    case "settings":
      return `settings:${route.tab ?? ""}`;
    case "about":
      return "about";
    case "player":
      return null;
    default:
      return null;
  }
}

export function rememberScroll(key: string, top: number): void {
  if (!key) return;
  scrollPositions.set(key, Math.max(0, Math.round(top)));
}

export function recallScroll(key: string): number {
  return scrollPositions.get(key) ?? 0;
}

export function forgetScroll(key: string): void {
  scrollPositions.delete(key);
}

export function rememberSeason(mediaId: string, season: number): void {
  if (!mediaId) return;
  selectedSeasons.set(mediaId, season);
}

export function recallSeason(mediaId: string): number | undefined {
  return selectedSeasons.get(mediaId);
}

export function forgetSeason(mediaId: string): void {
  selectedSeasons.delete(mediaId);
}

/**
 * Restaura `el.scrollTop = target` en cuanto el contenido tenga altura suficiente.
 * Las vistas de detalle cargan sus datos de forma asíncrona (primero esqueleto, luego
 * la ficha completa), así que se reintenta en cada fotograma hasta lograrlo, hasta que
 * el usuario intervenga (rueda, toque, tecla o clic) o pasen 2,5 s.
 *
 * Devuelve una función para cancelar la restauración (al desmontar la ruta).
 */
export function restoreContentScroll(el: HTMLElement, target: number, onFinish?: () => void): () => void {
  if (target <= 0) {
    el.scrollTop = 0;
    onFinish?.();
    return () => undefined;
  }
  let raf = 0;
  let stopped = false;
  const started = performance.now();

  const detach = () => {
    el.removeEventListener("wheel", interrupt);
    el.removeEventListener("touchstart", interrupt);
    el.removeEventListener("pointerdown", interrupt);
    el.removeEventListener("keydown", interrupt);
  };
  const stop = () => {
    if (stopped) return;
    stopped = true;
    if (raf) cancelAnimationFrame(raf);
    detach();
    onFinish?.();
  };
  const interrupt = () => stop();

  el.addEventListener("wheel", interrupt, { passive: true });
  el.addEventListener("touchstart", interrupt, { passive: true });
  el.addEventListener("pointerdown", interrupt, { passive: true });
  el.addEventListener("keydown", interrupt);

  const tick = () => {
    if (stopped) return;
    el.scrollTop = target;
    const reached = Math.abs(el.scrollTop - target) < 1;
    if (reached || performance.now() - started > 2500) {
      stop();
      return;
    }
    raf = requestAnimationFrame(tick);
  };
  tick();
  return stop;
}

import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Activity,
  ArrowLeft,
  AudioLines,
  Captions,
  Check,
  ChevronLeft,
  ChevronRight,
  Copy,
  Gauge,
  LoaderCircle,
  Maximize,
  Minimize,
  Minus,
  Pause,
  Play,
  RotateCcw,
  SkipBack,
  SkipForward,
  Sparkles,
  Square,
  TriangleAlert as AlertTriangle,
  Volume as Volume2,
  VolumeLow as Volume1,
  VolumeX,
  WandSparkles as Wand2,
  X,
} from "@keyline-icons/react";
import { useApp } from "../AppContext";
import { api } from "../lib/api";
import { Modal } from "../components/Modal";
import { SmartImage } from "../components/Artwork";
import { PosterFallback } from "../components/PosterCard";
import { StarRating } from "../components/StarRating";
import {
  episodeCode,
  formatRemaining,
  formatTime,
  getNextEpisode,
  getPreviousEpisode,
  isLastEpisodeOfSeason,
  snapVolume,
  VOLUME_STEP,
} from "../lib/format";
import type {
  EnhancementInfo,
  Episode,
  MediaItem,
  MediaSegments,
  PlaybackRequest,
  PlayerDiagnostics,
  PlayerState,
  SegmentRange,
  TrackInfo,
} from "../lib/types";

interface PlayerViewProps {
  playback: { item: MediaItem; request: PlaybackRequest };
  onBack: () => void;
  onFullscreenChange: (fullscreen: boolean) => void;
  /** Avisa cuando el video nativo está realmente visible detrás (para la ventana transparente). */
  onVideoLiveChange: (live: boolean) => void;
}

/** Espera a que el WebView pinte el fotograma en curso (doble rAF con respaldo). */
function waitForPaint(): Promise<void> {
  return new Promise((resolve) => {
    let done = false;
    const finish = () => {
      if (done) return;
      done = true;
      resolve();
    };
    try {
      window.requestAnimationFrame(() => window.requestAnimationFrame(finish));
    } catch {
      /* sin rAF */
    }
    window.setTimeout(finish, 90);
  });
}

type SegmentKind = "recap" | "intro" | "outro";

interface ActiveSegment {
  kind: SegmentKind;
  start: number;
  end: number;
  key: string;
}

interface EndedMeta {
  mediaId: string;
  season: number | null;
  episode: number | null;
  isLastOfSeason: boolean;
  title: string;
}

function enhancementName(catalog: EnhancementInfo[], id: string): string {
  return catalog.find((e) => e.id === id)?.name || id;
}

function sanitizeRange(range: SegmentRange | null | undefined, duration: number): { start: number; end: number } | null {
  if (!range || !Number.isFinite(range.start) || !Number.isFinite(range.end)) return null;
  if (duration > 0 && range.start >= duration - 1.5) return null;
  const end = duration > 0 ? Math.min(range.end, duration - 0.3) : range.end;
  if (end <= range.start + 1.5) return null;
  return { start: Math.max(0, range.start), end };
}

/** Devuelve el segmento activo (resumen, intro o ending/créditos) para la posición actual. */
function findActiveSegment(segments: MediaSegments | null, position: number, duration: number): ActiveSegment | null {
  if (!segments) return null;
  const order: Array<[SegmentKind, SegmentRange | null | undefined]> = [
    ["recap", segments.recap],
    ["intro", segments.intro],
    ["outro", segments.outro],
  ];
  for (const [kind, raw] of order) {
    const r = sanitizeRange(raw, duration);
    if (!r) continue;
    if (position >= r.start - 0.4 && position < r.end - 0.8) {
      return { kind, start: r.start, end: r.end, key: `${kind}:${Math.round(r.start)}` };
    }
  }
  return null;
}

function skipLabel(kind: SegmentKind, isMovie: boolean): string {
  if (kind === "recap") return "Saltar resumen";
  if (kind === "intro") return "Saltar introducción";
  return isMovie ? "Saltar créditos" : "Saltar créditos finales";
}

function Scrubber({
  position,
  duration,
  disabled,
  onCommit,
  onDraggingChange,
}: {
  position: number;
  duration: number;
  disabled?: boolean;
  onCommit: (seconds: number) => void;
  onDraggingChange?: (dragging: boolean) => void;
}) {
  const [drag, setDrag] = useState<number | null>(null);
  const [hover, setHover] = useState<{ pct: number; time: number } | null>(null);
  const barRef = useRef<HTMLDivElement>(null);
  const dragging = drag !== null;
  const safeDuration = duration > 0 ? duration : 0;

  useEffect(() => {
    onDraggingChange?.(dragging);
  }, [dragging, onDraggingChange]);

  useEffect(() => {
    if (!dragging) return;
    const onMove = (e: PointerEvent) => setDrag(valueFromClientXRef.current(e.clientX));
    const onUp = (e: PointerEvent) => {
      const value = valueFromClientXRef.current(e.clientX);
      setDrag(null);
      if (!disabledRef.current) onCommitRef.current(value);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
    };
  }, [dragging]);

  const valueFromClientX = useCallback(
    (clientX: number): number => {
      const el = barRef.current;
      if (!el || safeDuration <= 0) return 0;
      const rect = el.getBoundingClientRect();
      const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
      return ratio * safeDuration;
    },
    [safeDuration],
  );
  const valueFromClientXRef = useRef(valueFromClientX);
  valueFromClientXRef.current = valueFromClientX;
  const disabledRef = useRef(disabled);
  disabledRef.current = disabled;
  const onCommitRef = useRef(onCommit);
  onCommitRef.current = onCommit;

  const display = drag ?? position;
  const pct = safeDuration > 0 ? Math.max(0, Math.min(100, (display / safeDuration) * 100)) : 0;

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (disabled || safeDuration <= 0) return;
    let next: number | null = null;
    if (e.key === "ArrowRight") next = Math.min(safeDuration, display + 5);
    if (e.key === "ArrowLeft") next = Math.max(0, display - 5);
    if (e.key === "Home") next = 0;
    if (e.key === "End") next = Math.max(0, safeDuration - 2);
    if (next !== null) {
      e.preventDefault();
      e.stopPropagation();
      onCommit(next);
    }
  };

  return (
    <div
      ref={barRef}
      className={`scrubber ${disabled ? "disabled" : ""} ${dragging ? "dragging" : ""}`}
      role="slider"
      tabIndex={disabled ? -1 : 0}
      aria-label="Posición de reproducción"
      aria-valuemin={0}
      aria-valuemax={Math.round(safeDuration)}
      aria-valuenow={Math.round(display)}
      aria-valuetext={`${formatTime(display)} de ${formatTime(safeDuration)}`}
      onPointerDown={(e) => {
        if (disabled || safeDuration <= 0 || e.button !== 0) return;
        e.preventDefault();
        setDrag(valueFromClientX(e.clientX));
      }}
      onPointerMove={(e) => {
        if (safeDuration <= 0) return;
        const t = valueFromClientX(e.clientX);
        setHover({ pct: (t / safeDuration) * 100, time: t });
      }}
      onPointerLeave={() => setHover(null)}
      onKeyDown={onKeyDown}
    >
      <div className="scrub-track">
        <div className="scrub-fill" style={{ width: `${pct}%` }} />
      </div>
      <div className="scrub-thumb" style={{ left: `${pct}%` }} />
      {hover && safeDuration > 0 && !dragging && (
        <div className="scrub-tooltip" style={{ left: `${Math.max(3, Math.min(97, hover.pct))}%` }}>
          {formatTime(hover.time)}
        </div>
      )}
    </div>
  );
}

const HIDE_DELAY = 3000;

export function PlayerView({ playback, onBack, onFullscreenChange, onVideoLiveChange }: PlayerViewProps) {
  const { bootstrap, settings, library, notify, mergeProgress, updateSettings, syncVolume } = useApp();
  const { item } = playback;
  const catalog = bootstrap.enhancements;
  const isSeries = item.kind === "series";
  const anime = item.genres.some((g) => /animaci|anime|animation/i.test(g.normalize("NFD").replace(/[\u0300-\u036f]/g, "")));

  const [request, setRequest] = useState<PlaybackRequest>(playback.request);
  const requestRef = useRef<PlaybackRequest>(playback.request);
  const [state, setState] = useState<PlayerState | null>(null);
  const stateRef = useRef<PlayerState | null>(null);
  // Último preset distinto de «off» para que la tecla E pueda alternar y volver a él.
  const initialEnhancement = playback.request.enhancement || "off";
  const initialSeriesEnhancement = playback.item.kind === "series" ? settings.seriesEnhancements?.[playback.item.id] || "" : "";
  const lastNonOffEnhancementRef = useRef<string>(
    initialEnhancement !== "off" ? initialEnhancement : initialSeriesEnhancement !== "off" ? initialSeriesEnhancement : "",
  );
  const [error, setError] = useState<string | null>(null);
  const [ended, setEnded] = useState(false);
  const [endedInfo, setEndedInfo] = useState<{ title: string; subtitle: string } | null>(null);
  const [endedMeta, setEndedMeta] = useState<EndedMeta | null>(null);
  const [segments, setSegments] = useState<MediaSegments | null>(null);
  const sessionTokenRef = useRef(0);
  const pendingSeekRef = useRef<{ target: number; at: number } | null>(null);
  const [ratingBusy, setRatingBusy] = useState(false);
  const [nextEpisode, setNextEpisode] = useState<Episode | null>(null);
  const [countdown, setCountdown] = useState<number | null>(null);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [maximized, setMaximized] = useState(false);
  const [popover, setPopover] = useState<"audio" | "subs" | "enhance" | null>(null);
  const [enhancementBusy, setEnhancementBusy] = useState(false);
  const [diagOpen, setDiagOpen] = useState(false);
  const [diag, setDiag] = useState<PlayerDiagnostics | null>(null);
  const [diagError, setDiagError] = useState("");
  const [uiVisible, setUiVisible] = useState(true);
  const [scrubbing, setScrubbing] = useState(false);
  const [exiting, setExiting] = useState(false);
  const endedHandledRef = useRef(false);
  const openedOnceRef = useRef(false);
  const scrubCommitRef = useRef<(s: number) => void>(() => undefined);
  const handlersRef = useRef<Record<string, (() => void) | undefined>>({});
  const mountedRef = useRef(true);
  const hideTimerRef = useRef<number | null>(null);
  const clickTimerRef = useRef<number | null>(null);
  const blockHideRef = useRef(true);
  const volumeTimerRef = useRef<number | null>(null);
  const pendingVolumeRef = useRef<number | null>(null);
  // Valor ya enviado al reproductor cuya respuesta aún no llega (evita que un
  // sondeo intermedio devuelva el volumen anterior y haga rebotar el deslizador).
  const sentVolumeRef = useRef<number | null>(null);
  // Marca cada cambio de volumen/silencio para que un sondeo en vuelo no pise el
  // valor optimista del deslizador (causa del rebote al hacer clic).
  const volumeEpochRef = useRef(0);
  const flushVolumeRef = useRef<() => void>(() => undefined);
  const enhancementBusyRef = useRef(false);

  useEffect(() => {
    stateRef.current = state;
  }, [state]);

  useEffect(() => {
    requestRef.current = request;
  }, [request]);

  // ── Visibilidad automática de la interfaz flotante ──
  const blocked = !!popover || diagOpen || ended || !!error || !state?.active || !!state?.paused || scrubbing;
  blockHideRef.current = blocked;

  const wakeChrome = useCallback(() => {
    setUiVisible(true);
    if (hideTimerRef.current) window.clearTimeout(hideTimerRef.current);
    hideTimerRef.current = window.setTimeout(() => {
      hideTimerRef.current = null;
      if (!blockHideRef.current) setUiVisible(false);
    }, HIDE_DELAY);
  }, []);

  useEffect(() => {
    if (blocked) {
      if (hideTimerRef.current) {
        window.clearTimeout(hideTimerRef.current);
        hideTimerRef.current = null;
      }
      setUiVisible(true);
    } else {
      wakeChrome();
    }
  }, [blocked, wakeChrome]);

  useEffect(
    () => () => {
      if (hideTimerRef.current) window.clearTimeout(hideTimerRef.current);
      if (clickTimerRef.current) window.clearTimeout(clickTimerRef.current);
    },
    [],
  );

  // ── Segmentos de IntroDB (resumen, introducción, ending/créditos) ──
  const loadSegments = useCallback(
    (req: PlaybackRequest, token: number) => {
      setSegments(null);
      const imdb = item.providerIds?.imdb || null;
      if (!imdb) return;
      const movie = item.kind === "movie";
      api
        .getMediaSegments(imdb, movie ? null : req.season ?? null, movie ? null : req.episode ?? null, movie)
        .then((seg) => {
          if (!mountedRef.current || token !== sessionTokenRef.current) return;
          setSegments(seg);
        })
        .catch(() => undefined);
    },
    [item],
  );

  // ── Abrir/reabrir reproducción ──
  const openRequest = useCallback(
    async (req: PlaybackRequest) => {
      setError(null);
      setEnded(false);
      setEndedMeta(null);
      setNextEpisode(null);
      setCountdown(null);
      setPopover(null);
      setRatingBusy(false);
      endedHandledRef.current = false;
      pendingSeekRef.current = null;
      const token = ++sessionTokenRef.current;
      loadSegments(req, token);
      requestRef.current = req;
      if (req.enhancement && req.enhancement !== "off") lastNonOffEnhancementRef.current = req.enhancement;
      setRequest(req);
      setState((prev) =>
        prev
          ? { ...prev, active: true, starting: true, paused: false, ended: false, error: null, position: req.resumeFrom, title: req.title }
          : {
              active: true,
              starting: true,
              paused: false,
              buffering: false,
              ended: false,
              position: req.resumeFrom,
              duration: 0,
              volume: settings.volume,
              muted: false,
              title: req.title,
              subtitle: req.seriesTitle ? `${req.seriesTitle}${req.season != null ? ` · T${req.season} E${req.episode}` : ""}` : req.title,
              mediaId: req.mediaId,
              episodeId: req.episodeId,
              filePath: req.filePath,
              requestedEnhancement: req.enhancement || "auto",
              resolvedEnhancement: "",
              isAnime: req.isAnime,
              audioTracks: [],
              subtitleTracks: [],
              error: null,
            },
      );
      try {
        const st = await api.playerOpen(req);
        // Si mientras tanto se abrió otro episodio (siguiente/anterior rápido), la
        // respuesta de la apertura anterior no debe pisar el estado de la nueva.
        if (!mountedRef.current || token !== sessionTokenRef.current) return;
        // Normaliza el volumen heredado (p. ej. 57 → 55) para que todos los saltos
        // sean de 5 % y el deslizador y el valor real coincidan siempre.
        const snapped = snapVolume(st.volume);
        if (st.active && snapped !== st.volume) {
          pendingVolumeRef.current = snapped;
          volumeEpochRef.current++;
          st.volume = snapped;
          if (volumeTimerRef.current) window.clearTimeout(volumeTimerRef.current);
          volumeTimerRef.current = window.setTimeout(() => flushVolumeRef.current(), 20);
        }
        setState(st);
        stateRef.current = st;
      } catch (err) {
        if (!mountedRef.current || token !== sessionTokenRef.current) return;
        setError(String(err));
        setState(null);
        stateRef.current = null;
      }
    },
    [settings.volume, loadSegments],
  );

  useEffect(() => {
    mountedRef.current = true;
    if (!openedOnceRef.current) {
      openedOnceRef.current = true;
      void openRequest(playback.request);
    }
    return () => {
      mountedRef.current = false;
      onFullscreenChange(false);
      // Volcar un cambio de volumen pendiente antes de cerrar la sesión.
      if (volumeTimerRef.current) {
        window.clearTimeout(volumeTimerRef.current);
        volumeTimerRef.current = null;
      }
      const pendingVolume = pendingVolumeRef.current;
      pendingVolumeRef.current = null;
      if (pendingVolume !== null) {
        void api.playerSetVolume(pendingVolume).catch(() => undefined);
      }
      // Detener la reproducción y guardar progreso al salir del reproductor.
      api.playerStop().catch(() => undefined);
      getCurrentWindow()
        .setFullscreen(false)
        .catch(() => undefined);
    };
  }, []);

  // ── Estado de maximizado para los controles de ventana ──
  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    const win = getCurrentWindow();
    const sync = () => {
      win
        .isMaximized()
        .then((v) => {
          if (alive) setMaximized(v);
        })
        .catch(() => undefined);
    };
    sync();
    win
      .onResized(sync)
      .then((fn) => {
        if (alive) unlisten = fn;
        else fn();
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  // ── Sondeo del estado del reproductor ──
  const nextEpisodeRef = useRef<Episode | null>(null);
  useEffect(() => {
    nextEpisodeRef.current = nextEpisode;
  }, [nextEpisode]);

  const startNext = useCallback(() => {
    const ep = nextEpisodeRef.current;
    if (!ep?.filePath) return;
    const prev = requestRef.current;
    const req: PlaybackRequest = {
      mediaId: item.id,
      episodeId: ep.id,
      filePath: ep.filePath,
      title: ep.title,
      seriesTitle: item.title,
      season: ep.season,
      episode: ep.episode,
      resumeFrom: 0,
      enhancement: stateRef.current?.requestedEnhancement || prev.enhancement || settings.defaultEnhancement,
      isAnime: anime,
    };
    setCountdown(null);
    void openRequest(req);
  }, [item.id, item.title, anime, settings.defaultEnhancement, openRequest]);

  const handleEnded = useCallback(
    async (opts?: { viaCredits?: boolean }) => {
      if (endedHandledRef.current) return;
      endedHandledRef.current = true;
      const st = stateRef.current;
      const req = requestRef.current;
      const lastOfSeason = isSeries ? isLastEpisodeOfSeason(item, req.episodeId) : false;
      setEndedInfo({ title: st?.title || req.title, subtitle: st?.subtitle || req.title });
      setEndedMeta({
        mediaId: item.id,
        season: req.season ?? null,
        episode: req.episode ?? null,
        isLastOfSeason: lastOfSeason,
        title: req.title,
      });
      setPopover(null);
      setEnded(true);
      setState(null);
      stateRef.current = null;
      // La pantalla de fin ya está pintada (opaca) antes de ocultar la superficie de video.
      await waitForPaint();
      if (opts?.viaCredits) {
        // Llegada a los créditos (IntroDB): detener y marcar como visto aunque falte metraje.
        try {
          await api.playerStop();
        } catch {
          /* sin sesión */
        }
        try {
          await api.setWatched(item.id, null, item.title, true);
        } catch {
          /* sin sesión */
        }
      } else {
        try {
          await api.playerSaveProgress();
        } catch {
          /* el guardado en stop también cubre este caso */
        }
        try {
          await api.playerStop();
        } catch {
          /* sin sesión */
        }
      }
      const next = isSeries ? getNextEpisode(item, req.episodeId) : null;
      setNextEpisode(next);
      // En películas y finales de temporada se pide calificación: sin cuenta atrás automática.
      const needsRating = !isSeries || lastOfSeason;
      if (next?.filePath && settings.autoplayNext && !needsRating) {
        setCountdown(6);
      } else {
        setCountdown(null);
      }
    },
    [isSeries, item, settings.autoplayNext],
  );

  // Mientras un seek está en curso, las respuestas antiguas de mpv no deben hacer
  // retroceder la barra: se mantiene la posición pedida hasta que mpv la alcance.
  const reconcilePosition = useCallback((incoming: PlayerState): PlayerState => {
    const pending = pendingSeekRef.current;
    if (!pending) return incoming;
    if (Math.abs(incoming.position - pending.target) <= 1.5) {
      pendingSeekRef.current = null;
      return incoming;
    }
    if (performance.now() - pending.at > 1800) {
      pendingSeekRef.current = null;
      return incoming;
    }
    return { ...incoming, position: pending.target };
  }, []);

  useEffect(() => {
    if (!state?.active || ended) return;
    let cancelled = false;
    let timer: number | undefined;
    const schedule = (delay: number) => {
      if (cancelled) return;
      timer = window.setTimeout(() => void tick(), delay);
    };
    const tick = async () => {
      const epochAtStart = volumeEpochRef.current;
      try {
        const st = await api.playerGetState();
        if (cancelled || endedHandledRef.current) return;
        if (!st.active) {
          schedule(600);
          return;
        }
        if (st.error) {
          stateRef.current = null;
          setState(null);
          setError(st.error);
          void api.playerStop().catch(() => undefined);
          return;
        }
        if (st.ended) {
          stateRef.current = st;
          void handleEnded();
          return;
        }
        let effective = reconcilePosition(st);
        // Mientras haya un cambio de volumen/silencio pendiente (o el sondeo salió
        // antes de aplicarlo), se conserva el valor local para que el deslizador no rebote.
        const local = stateRef.current;
        if (
          local &&
          (pendingVolumeRef.current !== null || sentVolumeRef.current !== null || volumeEpochRef.current !== epochAtStart)
        ) {
          effective = { ...effective, volume: local.volume, muted: local.muted };
        } else if (effective.volume !== snapVolume(effective.volume)) {
          effective = { ...effective, volume: snapVolume(effective.volume) };
        }
        stateRef.current = effective;
        setState(effective);
      } catch {
        /* ignorar errores transitorios de sondeo */
      }
      schedule(stateRef.current?.paused ? 900 : 250);
    };
    // Sondeo secuencial (nunca se solapan dos peticiones); con el video en pausa
    // baja a ~1 vez por segundo.
    schedule(state?.paused ? 900 : 250);
    return () => {
      cancelled = true;
      if (timer) window.clearTimeout(timer);
    };
  }, [state?.active, state?.paused, ended, handleEnded, reconcilePosition]);

  // ── Guardado periódico del progreso ──
  useEffect(() => {
    if (!state?.active || ended) return;
    const id = window.setInterval(async () => {
      const st = stateRef.current;
      if (!st || st.paused || st.ended || endedHandledRef.current) return;
      try {
        const entry = await api.playerSaveProgress();
        if (entry) mergeProgress(entry);
      } catch {
        /* sin sesión */
      }
    }, 5000);
    return () => window.clearInterval(id);
  }, [state?.active, ended, mergeProgress]);

  // ── Cuenta atrás de autoplay ──
  useEffect(() => {
    if (countdown === null || !ended) return;
    if (countdown <= 0) {
      if (nextEpisode?.filePath) startNext();
      else setCountdown(null);
      return;
    }
    const t = window.setTimeout(() => setCountdown((c) => (c === null ? null : c - 1)), 1000);
    return () => window.clearTimeout(t);
  }, [countdown, ended, nextEpisode, startNext]);

  // ── Acciones ──
  const togglePause = useCallback(() => {
    const st = stateRef.current;
    if (!st?.active) return;
    api
      .playerPause(!st.paused)
      .then((next) => {
        stateRef.current = next;
        setState(next);
        if (next.paused) void api.playerSaveProgress().then((e) => e && mergeProgress(e)).catch(() => undefined);
      })
      .catch((err) => notify(String(err), "error"));
  }, [notify, mergeProgress]);

  const seekTo = useCallback(
    (seconds: number) => {
      const st = stateRef.current;
      if (!st?.active) return;
      const target = Math.max(0, Math.min(st.duration > 0 ? st.duration - 0.5 : seconds, seconds));
      // Actualización optimista: la barra salta al destino de inmediato y no rebota.
      pendingSeekRef.current = { target, at: performance.now() };
      stateRef.current = { ...st, position: target };
      setState((prev) => (prev ? { ...prev, position: target } : prev));
      api
        .playerSeek(target)
        .then((next) => {
          if (next.ended) return;
          const effective = reconcilePosition(next);
          stateRef.current = effective;
          setState(effective);
        })
        .catch((err) => {
          pendingSeekRef.current = null;
          notify(String(err), "error");
        });
    },
    [notify, reconcilePosition],
  );
  scrubCommitRef.current = seekTo;

  const seekBy = useCallback(
    (delta: number) => {
      const st = stateRef.current;
      if (!st) return;
      seekTo((st.position || 0) + delta);
    },
    [seekTo],
  );

  // Salta el segmento activo (resumen, introducción, ending o créditos de película).
  const skipSegment = useCallback(
    (seg: ActiveSegment) => {
      const st = stateRef.current;
      if (!st?.active) return;
      if (seg.kind === "outro" && item.kind === "movie") {
        void handleEnded({ viaCredits: true });
        return;
      }
      const duration = st.duration > 0 ? st.duration : 0;
      let target = seg.end + 0.2;
      if (seg.kind === "outro") {
        target = duration > 0 ? Math.min(duration - 0.25, seg.end + 0.15) : seg.end;
      } else if (duration > 0) {
        target = Math.min(duration - 0.3, seg.end + 0.25);
      }
      seekTo(Math.max(0, target));
    },
    [item.kind, handleEnded, seekTo],
  );

  const flushVolume = useCallback(() => {
    if (volumeTimerRef.current) {
      window.clearTimeout(volumeTimerRef.current);
      volumeTimerRef.current = null;
    }
    const value = pendingVolumeRef.current;
    pendingVolumeRef.current = null;
    if (value === null) return;
    sentVolumeRef.current = value;
    api
      .playerSetVolume(value)
      .then((next) => {
        volumeEpochRef.current++;
        // Llegó la respuesta de una orden antigua: hay otra más reciente en camino.
        if (sentVolumeRef.current !== value) return;
        sentVolumeRef.current = null;
        // Si mientras tanto hubo otro cambio esperando su turno, no pisarlo.
        if (pendingVolumeRef.current !== null) return;
        // Solo sincroniza los campos de volumen: no pisar pausa/posición más recientes.
        if (stateRef.current?.active) {
          stateRef.current = { ...stateRef.current, volume: snapVolume(next.volume), muted: next.muted };
        }
        // Mantener el volumen de la interfaz al día para que otros ajustes no lo pisen.
        syncVolume(snapVolume(next.volume));
      })
      .catch(() => {
        volumeEpochRef.current++;
        if (sentVolumeRef.current === value) sentVolumeRef.current = null;
      });
  }, [syncVolume]);
  flushVolumeRef.current = flushVolume;

  const changeVolume = useCallback(
    (value: number) => {
      const clamped = snapVolume(value);
      const st = stateRef.current;
      volumeEpochRef.current++;
      // Optimista: el deslizador y la lectura muestran ya el volumen final elegido.
      setState((prev) => (prev ? { ...prev, volume: clamped, muted: clamped <= 0 ? prev.muted : false } : prev));
      if (st) {
        stateRef.current = { ...st, volume: clamped, muted: clamped <= 0 ? st.muted : false };
        if (st.muted && clamped > 0) {
          void api.playerSetMuted(false).catch(() => undefined);
        }
      }
      // Arrastrar el deslizador dispara decenas de eventos: se agrupan en una sola
      // orden al hilo del reproductor (y una sola escritura de config.json).
      pendingVolumeRef.current = clamped;
      if (volumeTimerRef.current) window.clearTimeout(volumeTimerRef.current);
      volumeTimerRef.current = window.setTimeout(flushVolume, 110);
    },
    [flushVolume],
  );

  const volumeBy = useCallback(
    (delta: number) => {
      const st = stateRef.current;
      if (!st) return;
      changeVolume((st.volume || 0) + delta);
    },
    [changeVolume],
  );

  const toggleMute = useCallback(() => {
    const st = stateRef.current;
    if (!st?.active) return;
    const nextMuted = !st.muted;
    volumeEpochRef.current++;
    stateRef.current = { ...st, muted: nextMuted };
    setState((prev) => (prev ? { ...prev, muted: nextMuted } : prev));
    api
      .playerSetMuted(nextMuted)
      .then((next) => {
        volumeEpochRef.current++;
        const cur = stateRef.current;
        if (!cur?.active) return;
        // Si hay un volumen pendiente de aplicar, se conserva el valor local.
        const keepVolume = pendingVolumeRef.current !== null || sentVolumeRef.current !== null;
        const merged = { ...cur, muted: next.muted, volume: keepVolume ? cur.volume : snapVolume(next.volume) };
        stateRef.current = merged;
        setState((prev) => (prev ? { ...prev, muted: merged.muted, volume: merged.volume } : prev));
      })
      .catch((err) => notify(String(err), "error"));
  }, [notify]);

  const selectTrack = useCallback(
    (kind: "audio" | "subtitle", id: number | null) => {
      api
        .playerSetTrack(kind, id)
        .then((next) => {
          stateRef.current = next;
          setState(next);
          setPopover(null);
        })
        .catch((err) => notify(String(err), "error"));
    },
    [notify],
  );

  const setEnhancement = useCallback(
    async (preset: string) => {
      if (enhancementBusyRef.current) return;
      const current = stateRef.current;
      if (preset !== "auto" && current?.requestedEnhancement === preset) {
        setPopover(null);
        return;
      }
      enhancementBusyRef.current = true;
      setEnhancementBusy(true);
      try {
        const next = await api.playerSetEnhancement(preset);
        stateRef.current = next;
        setState(next);
        const effectivePreset = next.requestedEnhancement || preset;
        if (effectivePreset !== "off") lastNonOffEnhancementRef.current = effectivePreset;
        requestRef.current = { ...requestRef.current, enhancement: effectivePreset };
        setRequest((prev) => ({ ...prev, enhancement: effectivePreset }));
        // Solo las series recuerdan la mejora elegida para el resto de sus episodios.
        // En películas el cambio es temporal y el ajuste general no se toca.
        if (isSeries) {
          const seriesMap = { ...(settings.seriesEnhancements || {}), [item.id]: effectivePreset };
          void updateSettings({ seriesEnhancements: seriesMap }).catch(() => undefined);
        }
        setPopover(null);
        const slowCompile = next.resolvedEnhancement === "cine_sharp" && (next.gpuApi || "") !== "vulkan";
        notify(
          `Mejora gráfica: ${enhancementName(catalog, next.resolvedEnhancement)}${
            slowCompile ? " · compilando shaders (puede tardar unos segundos la primera vez)" : ""
          }`,
          "success",
        );
      } catch (err) {
        notify(String(err), "error");
      } finally {
        enhancementBusyRef.current = false;
        setEnhancementBusy(false);
      }
    },
    [catalog, notify, updateSettings, isSeries, item.id, settings.seriesEnhancements],
  );

  const toggleEnhancementQuick = useCallback(() => {
    const st = stateRef.current;
    if (!st?.active) return;
    let target: string;
    if (st.requestedEnhancement === "off") {
      const remembered = lastNonOffEnhancementRef.current;
      target = remembered && remembered !== "off" ? remembered : st.isAnime ? "anime_fast" : "cine_sharp";
    } else {
      target = "off";
    }
    void setEnhancement(target);
  }, [setEnhancement]);

  const toggleFullscreen = useCallback(async () => {
    const next = !isFullscreen;
    try {
      await getCurrentWindow().setFullscreen(next);
      setIsFullscreen(next);
      onFullscreenChange(next);
    } catch (err) {
      notify(String(err), "error");
    }
  }, [isFullscreen, onFullscreenChange, notify]);

  const handleBack = useCallback(async () => {
    setPopover(null);
    // Primero se pinta la ventana opaca: la superficie de video se oculta después,
    // así nunca se ve el escritorio a través de la ventana al salir del reproductor.
    setExiting(true);
    await waitForPaint();
    // No bloquear la salida más de 600 ms si libmpv está ocupado (p. ej. compilando
    // shaders en D3D11): la orden de parada queda encolada y se completa sola.
    try {
      await Promise.race([
        api.playerStop().catch(() => undefined),
        new Promise((resolve) => window.setTimeout(resolve, 600)),
      ]);
    } catch {
      /* sin sesión */
    }
    onBack();
  }, [onBack]);

  const openDiagnostics = useCallback(async () => {
    setPopover(null);
    setDiagOpen(true);
    setDiagError("");
    try {
      const d = await api.playerDiagnostics();
      setDiag(d);
    } catch (err) {
      setDiagError(String(err));
    }
  }, []);

  useEffect(() => {
    if (!diagOpen) return;
    api.playerSetSurfaceVisible(false).catch(() => undefined);
    const load = () => api.playerDiagnostics().then(setDiag).catch((e) => setDiagError(String(e)));
    void load();
    const id = window.setInterval(load, 800);
    return () => {
      window.clearInterval(id);
      api.playerSetSurfaceVisible(true).catch(() => undefined);
    };
  }, [diagOpen]);

  // ── Cambio manual de episodio (anterior / siguiente) ──
  const switchEpisode = useCallback(
    (ep: Episode | null | undefined) => {
      if (!ep?.filePath) return;
      const prev = requestRef.current;
      const entry = library.progress[ep.id];
      const resume = settings.rememberPosition && entry && !entry.finished && entry.position > 5 ? entry.position : 0;
      const req: PlaybackRequest = {
        mediaId: item.id,
        episodeId: ep.id,
        filePath: ep.filePath,
        title: ep.title,
        seriesTitle: item.title,
        season: ep.season,
        episode: ep.episode,
        resumeFrom: resume,
        enhancement: stateRef.current?.requestedEnhancement || prev.enhancement || settings.defaultEnhancement,
        isAnime: anime,
      };
      setCountdown(null);
      void openRequest(req);
    },
    [item.id, item.title, anime, settings.defaultEnhancement, settings.rememberPosition, library.progress, openRequest],
  );

  const stepEpisode = useCallback(
    (dir: -1 | 1) => {
      if (!isSeries) return;
      const cur = requestRef.current;
      const ep = dir < 0 ? getPreviousEpisode(item, cur.episodeId) : getNextEpisode(item, cur.episodeId);
      if (ep?.filePath) switchEpisode(ep);
    },
    [isSeries, item, switchEpisode],
  );

  // ── Atajos de teclado ──
  handlersRef.current = {
    togglePause,
    previousEpisode: () => stepEpisode(-1),
    nextEpisode: () => stepEpisode(1),
    seekBack: () => seekBy(-10),
    seekForward: () => seekBy(10),
    seekBackLarge: () => seekBy(-30),
    seekForwardLarge: () => seekBy(30),
    volumeUp: () => volumeBy(5),
    volumeDown: () => volumeBy(-5),
    toggleMute,
    toggleEnhancement: toggleEnhancementQuick,
    toggleFullscreen: () => void toggleFullscreen(),
    exitFullscreen: () => {
      if (isFullscreen) {
        void toggleFullscreen();
      } else {
        void handleBack();
      }
    },
    back: () => void handleBack(),
    closePopover: () => setPopover(null),
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "SELECT" || target.tagName === "TEXTAREA")) return;
      const h = handlersRef.current;
      if (diagOpen) return;
      setUiVisible(true);
      if (hideTimerRef.current) {
        window.clearTimeout(hideTimerRef.current);
        hideTimerRef.current = null;
      }
      if (!blockHideRef.current) wakeChrome();
      if (e.key === "Escape") {
        if (popover) {
          h.closePopover?.();
          return;
        }
        h.exitFullscreen?.();
        return;
      }
      if (ended) return;
      switch (e.key) {
        case " ":
        case "k":
          e.preventDefault();
          if (!e.repeat) h.togglePause?.();
          break;
        case "ArrowLeft":
          e.preventDefault();
          if (e.shiftKey) h.seekBackLarge?.();
          else h.seekBack?.();
          break;
        case "ArrowRight":
          e.preventDefault();
          if (e.shiftKey) h.seekForwardLarge?.();
          else h.seekForward?.();
          break;
        case "ArrowUp":
          e.preventDefault();
          h.volumeUp?.();
          break;
        case "ArrowDown":
          e.preventDefault();
          h.volumeDown?.();
          break;
        case "m":
        case "M":
          if (!e.repeat) h.toggleMute?.();
          break;
        case "e":
        case "E":
          if (!e.repeat) h.toggleEnhancement?.();
          break;
        case "f":
        case "F":
          if (!e.repeat) h.toggleFullscreen?.();
          break;
        case "PageUp":
          e.preventDefault();
          if (!e.repeat) h.previousEpisode?.();
          break;
        case "PageDown":
          e.preventDefault();
          if (!e.repeat) h.nextEpisode?.();
          break;
        default:
          break;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [popover, ended, diagOpen, wakeChrome]);

  // ── Clic simple: pausar/reanudar · doble clic: pantalla completa ──
  const onSurfaceClick = useCallback(() => {
    if (popover) {
      setPopover(null);
      return;
    }
    wakeChrome();
    if (clickTimerRef.current) window.clearTimeout(clickTimerRef.current);
    clickTimerRef.current = window.setTimeout(() => {
      clickTimerRef.current = null;
      togglePause();
    }, 220);
  }, [popover, togglePause, wakeChrome]);

  const onSurfaceDoubleClick = useCallback(() => {
    if (clickTimerRef.current) {
      window.clearTimeout(clickTimerRef.current);
      clickTimerRef.current = null;
    }
    void toggleFullscreen();
  }, [toggleFullscreen]);

  const togglePopover = useCallback((next: "audio" | "subs" | "enhance") => {
    setPopover((cur) => (cur === next ? null : next));
  }, []);

  // ── Derivados ──
  const activeEnhancement = state?.resolvedEnhancement || "";
  const requestedEnhancement = state?.requestedEnhancement || request.enhancement || "auto";
  const audioSelected = state?.audioTracks.find((t) => t.selected);
  const subSelected = state?.subtitleTracks.find((t) => t.selected);
  const displayTitle = ended ? endedInfo?.title || item.title : state?.title || request.title;
  const displayEyebrow = isSeries
    ? `${item.title}${request.season != null ? ` · ${episodeCode({ season: request.season, episode: request.episode ?? 0 })}` : ""}`
    : [item.year, "Película"].filter(Boolean).join(" · ");
  const prevDirect = isSeries ? getPreviousEpisode(item, request.episodeId) : null;
  const nextDirect = isSeries ? getNextEpisode(item, request.episodeId) : null;
  const canPrev = isSeries && !ended && !!prevDirect?.filePath;
  const canNext = isSeries && (ended ? !!nextEpisode?.filePath : !!nextDirect?.filePath);
  const replay = () => {
    const req = { ...requestRef.current, resumeFrom: 0 };
    void openRequest(req);
  };
  const playPrevDirect = () => stepEpisode(-1);
  const playNextDirect = () => stepEpisode(1);
  const endedBackdrop = item.backdrop || item.poster;
  const showEndedOverlay = ended || !!error;
  const isLoading = !ended && !error && !!state?.active && (state.starting || !state.duration);
  const showVeil = !showEndedOverlay && (exiting || !state?.active || isLoading);
  const showChrome = !showEndedOverlay;
  const chromeHidden = !uiVisible && !blocked;
  const volumeValue = snapVolume(state?.muted ? 0 : state?.volume ?? settings.volume);
  // El fondo de la ventana solo se vuelve transparente cuando el video nativo está
  // detrás (sesión activa, sin velo, sin pantalla de fin ni diagnóstico abierto).
  const videoLive = !exiting && !showEndedOverlay && !diagOpen && !!state?.active && !state.starting && (state.duration ?? 0) > 0;
  useEffect(() => {
    onVideoLiveChange(videoLive);
  }, [videoLive, onVideoLiveChange]);
  useEffect(() => () => onVideoLiveChange(false), [onVideoLiveChange]);

  // Segmento activo (resumen / introducción / ending / créditos) según IntroDB.
  const activeSegment = showEndedOverlay || !state?.active ? null : findActiveSegment(segments, state.position || 0, state.duration || 0);

  // Calificación al terminar una película o una temporada completa.
  const endedIsSeries = item.kind === "series";
  const ratingSeason = endedMeta?.season ?? null;
  const needsRatingPrompt = !!ended && !!endedMeta && (!endedIsSeries || endedMeta.isLastOfSeason);
  const historyEntry = endedMeta ? library.history.find((h) => h.id === endedMeta.mediaId) : undefined;
  const currentRating = endedMeta
    ? endedIsSeries
      ? historyEntry?.seasons.find((s) => s.season === ratingSeason)?.rating ?? null
      : historyEntry?.rating ?? null
    : null;
  const submitRating = (value: number) => {
    if (!endedMeta || ratingBusy) return;
    setRatingBusy(true);
    api
      .rateMedia(endedMeta.mediaId, endedIsSeries ? ratingSeason : null, value)
      .then(() => notify("Calificación guardada en tu historial", "success"))
      .catch((err) => notify(String(err), "error"))
      .finally(() => setRatingBusy(false));
  };

  return (
    <div
      className={`player-view ${isFullscreen ? "is-fullscreen" : ""} ${chromeHidden ? "is-idle" : ""} ${diagOpen ? "is-modal-open" : ""}`}
      onMouseMove={showChrome ? wakeChrome : undefined}
      onPointerDown={showChrome ? wakeChrome : undefined}
    >
      {showChrome && <div className="player-click-layer" onClick={onSurfaceClick} onDoubleClick={onSurfaceDoubleClick} aria-hidden="true" />}

      {showVeil && (
        <div className="player-veil">
          <LoaderCircle size={30} className="spin" />
          <span>{exiting ? "Volviendo…" : state?.starting ? "Cargando video…" : "Preparando la reproducción…"}</span>
        </div>
      )}

      {showChrome && (
        <>
          <header
            className={`player-top ${chromeHidden ? "is-hidden" : ""}`}
            data-tauri-drag-region="deep"
            onDoubleClick={(e) => {
              if ((e.target as HTMLElement).closest("button")) return;
              void getCurrentWindow().toggleMaximize().catch(() => undefined);
            }}
          >
            <div className="player-top-left">
              <button className="player-icon-btn player-back-btn" onClick={() => void handleBack()} title="Volver (Esc)" aria-label="Volver">
                <ArrowLeft size={20} />
              </button>
              <div className="player-titles" data-tauri-drag-region>
                <span className="player-eyebrow" data-tauri-drag-region>
                  {displayEyebrow}
                </span>
                <h1 data-tauri-drag-region>{displayTitle}</h1>
              </div>
            </div>
            <div className="player-top-right">
              {(isLoading || state?.buffering) && (
                <span className="player-chip player-chip-status">
                  <LoaderCircle size={14} className="spin" />
                  {state?.starting ? "Cargando" : state?.buffering ? "En búfer" : "Preparando"}
                </span>
              )}
              {state?.active && activeEnhancement && activeEnhancement !== "off" && (
                <button
                  className="player-chip player-chip-enhance"
                  onClick={() => togglePopover("enhance")}
                  title="Mejora gráfica activa. Pulsa E para activar o desactivar."
                >
                  <Sparkles size={14} />
                  <span>{enhancementName(catalog, activeEnhancement)}</span>
                </button>
              )}
              {!isFullscreen && (
                <div className="player-win-controls">
                  <button className="player-win-btn" onClick={() => void getCurrentWindow().minimize().catch(() => undefined)} aria-label="Minimizar" title="Minimizar">
                    <Minus size={16} />
                  </button>
                  <button
                    className="player-win-btn"
                    onClick={() => void getCurrentWindow().toggleMaximize().catch(() => undefined)}
                    aria-label={maximized ? "Restaurar" : "Maximizar"}
                    title={maximized ? "Restaurar" : "Maximizar"}
                  >
                    {maximized ? <Copy size={14} /> : <Square size={13} />}
                  </button>
                  <button className="player-win-btn player-win-close" onClick={() => void getCurrentWindow().close().catch(() => undefined)} aria-label="Cerrar" title="Cerrar">
                    <X size={17} />
                  </button>
                </div>
              )}
            </div>
          </header>

          {state?.active && !isLoading && state.paused && (
            <button className={`player-center-btn ${chromeHidden ? "is-hidden" : ""}`} onClick={togglePause} aria-label="Reanudar" title="Reanudar (Espacio)">
            <Play size={34} fill="currentColor" />
          </button>
          )}

          <footer className={`player-bottom ${chromeHidden ? "is-hidden" : ""}`}>
            {popover && (
              <div className={`player-popover player-popover-${popover}`} role="dialog" aria-label={popover === "audio" ? "Pista de audio" : popover === "subs" ? "Subtítulos" : "Mejora gráfica"}>
                <div className="player-popover-head">
                  <div className="player-popover-title">
                    {popover === "audio" ? (
                      <>
                        <AudioLines size={16} /> Pista de audio
                      </>
                    ) : popover === "subs" ? (
                      <>
                        <Captions size={16} /> Subtítulos
                      </>
                    ) : (
                      <>
                        <Wand2 size={16} /> Mejora gráfica
                        {enhancementBusy && <span className="player-popover-busy">Aplicando shaders…</span>}
                      </>
                    )}
                  </div>
                  <button className="player-icon-btn player-icon-sm" onClick={() => setPopover(null)} aria-label="Cerrar panel">
                    <X size={15} />
                  </button>
                </div>
                <div className="player-popover-body">
                  {popover === "audio" && (
                    <TrackList tracks={state?.audioTracks || []} empty="Sin pistas de audio detectadas" onSelect={(id) => selectTrack("audio", id)} />
                  )}
                  {popover === "subs" && (
                    <div className="track-list">
                      <button className={`track-row ${!subSelected ? "selected" : ""}`} onClick={() => selectTrack("subtitle", null)}>
                        <span className="track-name">Desactivados</span>
                        {!subSelected && <Check size={15} />}
                      </button>
                      <TrackList tracks={state?.subtitleTracks || []} empty="No hay subtítulos disponibles" onSelect={(id) => selectTrack("subtitle", id)} />
                    </div>
                  )}
                  {popover === "enhance" && (
                    <div className="enhance-pop">
                      <div className="enhance-list">
                        {catalog.map((e) => {
                          const selected = requestedEnhancement === e.id;
                          return (
                            <button
                              key={e.id}
                              className={`enhance-option ${selected ? "selected" : ""}`}
                              onClick={() => void setEnhancement(e.id)}
                              disabled={enhancementBusy}
                            >
                              <span className="enhance-radio">{selected && <span className="enhance-radio-dot" />}</span>
                              <span className="enhance-copy">
                                <span className="enhance-option-head">
                                  <strong>{e.name}</strong>
                                  {e.recommended && <span className="enhance-badge">Recomendado</span>}
                                  <span className="enhance-gpu">{e.gpu}</span>
                                </span>
                                <span className="enhance-desc">{e.description}</span>
                              </span>
                            </button>
                          );
                        })}
                      </div>
                      <div className="enhance-current">
                        <span className="enhance-current-label">Estado actual</span>
                        <strong>
                          <Sparkles size={14} /> {activeEnhancement ? enhancementName(catalog, activeEnhancement) : "—"}
                        </strong>
                        {requestedEnhancement !== activeEnhancement && activeEnhancement && (
                          <p>Según el preset «{enhancementName(catalog, requestedEnhancement)}».</p>
                        )}
                        <p>
                          Pulsa <kbd>E</kbd> para activar o desactivar la mejora al instante y comparar la imagen.
                        </p>
                      </div>
                    </div>
                  )}
                </div>
              </div>
            )}

            <div className="player-bottom-inner">
              <div className="seek-row">
                <Scrubber
                  position={state?.position ?? 0}
                  duration={state?.duration ?? 0}
                  disabled={!state?.active}
                  onCommit={(s) => scrubCommitRef.current(s)}
                  onDraggingChange={setScrubbing}
                />
                <div className="seek-times">
                  <span className="time-now">{formatTime(state?.position ?? request.resumeFrom)}</span>
                  <span className="time-sep">/</span>
                  <span className="time-total">{state?.duration ? formatTime(state.duration) : "--:--"}</span>
                  {state?.duration ? <span className="time-remaining">· {formatRemaining(state.position, state.duration)}</span> : null}
                </div>
              </div>

              <div className="player-btn-row">
                <div className="player-group">
                  <button className="ctrl-btn" onClick={() => seekBy(-10)} title="Retroceder 10 s (←)" aria-label="Retroceder 10 segundos">
                    <SkipBack size={21} />
                    <small>10</small>
                  </button>
                  <button
                    className="ctrl-btn ctrl-play"
                    onClick={togglePause}
                    title={state?.paused ? "Reanudar (Espacio)" : "Pausar (Espacio)"}
                    aria-label={state?.paused ? "Reanudar" : "Pausar"}
                  >
                    {state?.paused ? <Play size={22} fill="currentColor" /> : <Pause size={22} fill="currentColor" />}
                  </button>
                  <button className="ctrl-btn" onClick={() => seekBy(10)} title="Avanzar 10 s (→)" aria-label="Avanzar 10 segundos">
                    <SkipForward size={21} />
                    <small>10</small>
                  </button>
                  {isSeries && (
                    <>
                      <button className="ctrl-btn" onClick={playPrevDirect} disabled={!canPrev} title="Episodio anterior (Re Pág)" aria-label="Episodio anterior">
                        <ChevronLeft size={22} />
                      </button>
                      <button className="ctrl-btn" onClick={playNextDirect} disabled={!canNext} title="Siguiente episodio (Av Pág)" aria-label="Siguiente episodio">
                        <ChevronRight size={22} />
                      </button>
                    </>
                  )}
                  <div className="volume-group">
                    <button className="ctrl-btn" onClick={toggleMute} title={state?.muted ? "Activar sonido (M)" : "Silenciar (M)"} aria-label="Silenciar o activar sonido">
                      {state?.muted || (state?.volume ?? 0) <= 0 ? (
                        <VolumeX size={20} />
                      ) : (state?.volume ?? 0) < 45 ? (
                        <Volume1 size={20} />
                      ) : (
                        <Volume2 size={20} />
                      )}
                    </button>
                    <input
                      className="volume-slider"
                      type="range"
                      min={0}
                      max={100}
                      step={VOLUME_STEP}
                      value={volumeValue}
                      onChange={(e) => changeVolume(Number(e.target.value))}
                      style={{ ["--range-progress" as string]: `${volumeValue}%` }}
                      aria-label="Volumen"
                      aria-valuetext={`${volumeValue} %`}
                      title={`Volumen ${volumeValue}% (saltos de ${VOLUME_STEP}%)`}
                    />
                    <span
                      className={`volume-readout ${state?.muted || volumeValue === 0 ? "is-muted" : ""}`}
                      title={state?.muted ? "Silenciado" : `Volumen ${volumeValue}%`}
                      aria-hidden="true"
                    >
                      {volumeValue}%
                    </span>
                  </div>
                </div>

                <div className="player-group player-group-right">
                  <button className={`player-pill ${popover === "audio" ? "active" : ""}`} onClick={() => togglePopover("audio")} title="Pista de audio">
                    <AudioLines size={17} />
                    <span>{audioSelected ? audioSelected.label.split(" · ")[0] : "Audio"}</span>
                  </button>
                  <button className={`player-pill ${popover === "subs" ? "active" : ""}`} onClick={() => togglePopover("subs")} title="Subtítulos">
                    <Captions size={17} />
                    <span>{subSelected ? "Subtítulos" : "Sin subtítulos"}</span>
                  </button>
                  <button
                    className={`player-pill player-pill-enhance ${popover === "enhance" ? "active" : ""} ${activeEnhancement && activeEnhancement !== "off" ? "is-on" : ""}`}
                    onClick={() => togglePopover("enhance")}
                    title="Mejora gráfica (E)"
                  >
                    <Sparkles size={17} />
                    <span>{activeEnhancement && activeEnhancement !== "off" ? enhancementName(catalog, activeEnhancement) : "Mejora gráfica"}</span>
                  </button>
                  <button className="player-icon-btn" onClick={() => void openDiagnostics()} title="Diagnóstico del motor de video" aria-label="Diagnóstico del motor">
                    <Activity size={19} />
                  </button>
                  <button
                    className="player-icon-btn"
                    onClick={() => void toggleFullscreen()}
                    title={isFullscreen ? "Salir de pantalla completa (F)" : "Pantalla completa (F)"}
                    aria-label="Pantalla completa"
                  >
                    {isFullscreen ? <Minimize size={19} /> : <Maximize size={19} />}
                  </button>
                </div>
              </div>
            </div>
          </footer>
        </>
      )}

      {activeSegment && !showEndedOverlay && (
        <button
          type="button"
          className="player-skip-btn"
          onClick={() => skipSegment(activeSegment)}
          title={skipLabel(activeSegment.kind, item.kind === "movie")}
        >
          <span>{skipLabel(activeSegment.kind, item.kind === "movie")}</span>
          <SkipForward size={19} />
        </button>
      )}

      {showEndedOverlay && (
        <div className="player-ended" role="dialog" aria-modal="true">
          <div className="player-ended-bg">
            <SmartImage
              src={endedBackdrop}
              version={item.metadataUpdatedAt ?? item.addedAt}
              alt=""
              className="player-ended-img"
              fallback={<PosterFallback title={item.title} kind={item.kind} subtle />}
            />
            <div className="player-ended-scrim" />
          </div>
          <div className="player-ended-card">
            {error ? (
              <>
                <span className="ended-icon error">
                  <AlertTriangle size={30} />
                </span>
                <span className="ended-kicker">Reproducción interrumpida</span>
                <h2>No se pudo reproducir</h2>
                <p className="ended-desc">{error}</p>
                <div className="ended-actions">
                  <button className="player-action player-action-primary" onClick={() => void openRequest(requestRef.current)}>
                    <RotateCcw size={17} /> Reintentar
                  </button>
                  <button className="player-action" onClick={() => void handleBack()}>
                    <ArrowLeft size={17} /> Volver
                  </button>
                </div>
              </>
            ) : (
              <>
                <span className="ended-icon">
                  <Check size={28} />
                </span>
                <span className="ended-kicker">Fin de la reproducción</span>
                <h2>{endedInfo?.title || item.title}</h2>
                {isSeries && endedInfo?.subtitle && <p className="ended-episode">{endedInfo.subtitle}</p>}
                {needsRatingPrompt && endedMeta && (
                  <div className="ended-rating">
                    <span className="ended-rating-kicker">Tu calificación</span>
                    <p className="ended-rating-title">
                      {endedIsSeries ? `¿Qué te pareció la Temporada ${ratingSeason}?` : "¿Qué te pareció la película?"}
                    </p>
                    <StarRating value={currentRating} onChange={submitRating} size={26} allowZero label="Calificar de 0 a 10 estrellas" />
                    <span className="ended-rating-value">
                      {ratingBusy
                        ? "Guardando…"
                        : currentRating !== null && currentRating !== undefined
                          ? `${currentRating} / 10 estrellas`
                          : "Elige de 0 a 10 estrellas"}
                    </span>
                  </div>
                )}
                {nextEpisode && (
                  <div className="ended-next">
                    <span className="ended-next-label">Siguiente</span>
                    <strong>
                      {episodeCode(nextEpisode)} · {nextEpisode.title}
                    </strong>
                    {countdown !== null && <span className="ended-countdown">Comienza en {countdown} s</span>}
                  </div>
                )}
                <div className="ended-actions">
                  {nextEpisode?.filePath ? (
                    <button className="player-action player-action-primary" onClick={startNext}>
                      <SkipForward size={18} /> Siguiente episodio
                    </button>
                  ) : (
                    <button className="player-action player-action-primary" onClick={replay}>
                      <RotateCcw size={17} /> Ver de nuevo
                    </button>
                  )}
                  {nextEpisode?.filePath && (
                    <button className="player-action" onClick={replay}>
                      <RotateCcw size={17} /> Repetir
                    </button>
                  )}
                  <button className="player-action" onClick={() => void handleBack()}>
                    <ArrowLeft size={17} /> Volver a detalles
                  </button>
                </div>
                {countdown !== null && (
                  <button className="ended-cancel" onClick={() => setCountdown(null)}>
                    Cancelar reproducción automática
                  </button>
                )}
              </>
            )}
          </div>
        </div>
      )}

      <Modal open={diagOpen} onClose={() => setDiagOpen(false)} title="Diagnóstico del motor de video" subtitle="Datos en vivo de libmpv y de la mejora gráfica" size="normal">
        {diagError && <div className="inline-error">{diagError}</div>}
        {!diag?.active ? (
          <p className="muted-line">No hay una reproducción activa en este momento.</p>
        ) : (
          <div className="diag-grid">
            <div>
              <span>Salida de video (vo)</span>
              <strong>{diag.vo || "—"}</strong>
            </div>
            <div>
              <span>API gráfica</span>
              <strong>{diag.gpuApi ? (diag.gpuApi === "vulkan" ? "Vulkan" : "Direct3D 11") : "—"}</strong>
            </div>
            <div>
              <span>Decodificación</span>
              <strong>{diag.hwdec || "software"}</strong>
            </div>
            <div>
              <span>Resolución del video</span>
              <strong>
                {diag.videoWidth}×{diag.videoHeight}
              </strong>
            </div>
            <div>
              <span>Códecs</span>
              <strong>
                {(diag.videoCodec || "—").split(" / ")[0]} / {(diag.audioCodec || "—").split(" ")[0]}
              </strong>
            </div>
            <div>
              <span>Formato de píxel</span>
              <strong>{diag.pixelFormat || "—"}</strong>
            </div>
            <div>
              <span>Cuadros por segundo</span>
              <strong>{diag.fps ? diag.fps.toFixed(2) : "—"} fps</strong>
            </div>
            <div>
              <span>Cuadros descartados</span>
              <strong>
                {diag.droppedFrames} render · {diag.decoderDroppedFrames} decodificador
              </strong>
            </div>
            <div className="diag-wide">
              <span>Preset solicitado / resuelto</span>
              <strong>
                {enhancementName(catalog, diag.requestedEnhancement)} → {enhancementName(catalog, diag.resolvedEnhancement)}
              </strong>
            </div>
            <div className="diag-wide">
              <span>Shaders GLSL activos ({diag.appliedShaders.length})</span>
              <div className="shader-chips">
                {diag.appliedShaders.length === 0 ? (
                  <span className="muted-line">Ninguno (imagen original)</span>
                ) : (
                  diag.appliedShaders.map((s) => (
                    <code key={s} className="shader-chip">
                      {s.replace(".glsl", "")}
                    </code>
                  ))
                )}
              </div>
            </div>
            <p className="diag-note">
              <Gauge size={14} /> Si los cuadros descartados suben de forma sostenida con un preset, elige una cadena más ligera (por ejemplo, Anime4K Equilibrado u Original) o desactiva la decodificación por hardware en Configuración → Reproducción.
            </p>
          </div>
        )}
      </Modal>
    </div>
  );
}

function TrackList({ tracks, empty, onSelect }: { tracks: TrackInfo[]; empty: string; onSelect: (id: number | null) => void }) {
  if (!tracks.length) return <p className="popover-empty">{empty}</p>;
  return (
    <>
      {tracks.map((t) => (
        <button
          key={t.id}
          className={`track-row ${t.selected ? "selected" : ""}`}
          onClick={() => onSelect(t.id)}
          title={`${t.label}${t.codec ? ` · ${t.codec}` : ""}`}
        >
          <span className="track-name">
            {t.label}
            {t.codec ? <small>{t.codec}</small> : null}
          </span>
          {t.selected && <Check size={15} />}
        </button>
      ))}
    </>
  );
}

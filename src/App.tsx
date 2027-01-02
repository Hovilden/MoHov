import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { TriangleAlert as AlertTriangle, LoaderCircle, RefreshCw } from "@keyline-icons/react";
import { AppContext, type AppContextValue, type PlayOpts } from "./AppContext";
import { api, onLibraryUpdated, onScanProgress, onWindowShown } from "./lib/api";
import { applyAppearance, watchSystemTheme } from "./lib/theme";
import { findResumeEpisode, isAnimeGenres, snapVolume } from "./lib/format";
import {
  forgetScroll,
  forgetSeason,
  recallScroll,
  rememberScroll,
  restoreContentScroll,
  routeScrollKey,
} from "./lib/navigationMemory";
import type {
  AppSettings,
  AppearanceSettings,
  Bootstrap,
  LibraryPayload,
  MediaItem,
  PlaybackRequest,
  ProgressEntry,
  Route,
  ScanProgress,
  SettingsTab,
  ToastMessage,
} from "./lib/types";
import { TitleBar, ResizeHandles } from "./components/TitleBar";
import { Sidebar } from "./components/Sidebar";
import { TopBar } from "./components/TopBar";
import { Toasts } from "./components/Toasts";
import { HomeView } from "./views/HomeView";
import { AdCat } from "./components/cat/AdCat";
import { preloadLibraryPosters } from "./lib/imageCache";
import { LibraryView } from "./views/LibraryView";
import { SearchView } from "./views/SearchView";
import { HistoryView } from "./views/HistoryView";
import { DetailView } from "./views/DetailView";
import { CollectionView } from "./views/CollectionView";
import { SettingsView } from "./views/SettingsView";
import { AboutView } from "./views/AboutView";
import { PlayerView } from "./views/PlayerView";

export default function App() {
  const [boot, setBoot] = useState<Bootstrap | null>(null);
  const [library, setLibrary] = useState<LibraryPayload | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [fatal, setFatal] = useState<string | null>(null);
  const [route, setRoute] = useState<Route>({ name: "home" });
  const [playback, setPlayback] = useState<{ item: MediaItem; request: PlaybackRequest } | null>(null);
  const [playerFullscreen, setPlayerFullscreen] = useState(false);
  // Solo con el video nativo realmente visible detrás se vuelve transparente la
  // ventana; así nunca se ve el escritorio al entrar, salir o cargar el reproductor.
  const [playerLive, setPlayerLive] = useState(false);
  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const [scanProgress, setScanProgress] = useState<ScanProgress | null>(null);

  const routeRef = useRef<Route>(route);
  const historyRef = useRef<Route[]>([]);
  const futureRef = useRef<Route[]>([]);
  const settingsRef = useRef<AppSettings | null>(null);
  const libraryRef = useRef<LibraryPayload | null>(null);
  const appearanceTimerRef = useRef<number | null>(null);
  const toastSeqRef = useRef(1);
  const contentRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    routeRef.current = route;
  }, [route]);
  useEffect(() => {
    settingsRef.current = settings;
  }, [settings]);
  useEffect(() => {
    libraryRef.current = library;
  }, [library]);

  // Precarga las portadas en cuanto llega la biblioteca para que las cuadrículas
  // (Biblioteca, Inicio, Buscar) las muestren de inmediato al entrar.
  useEffect(() => {
    if (library?.items?.length) preloadLibraryPosters(library.items);
  }, [library?.items]);

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const notify = useCallback(
    (text: string, kind: ToastMessage["kind"] = "info") => {
      const id = toastSeqRef.current++;
      setToasts((prev) => [...prev.slice(-3), { id, kind, text }]);
      window.setTimeout(() => dismissToast(id), 4600);
    },
    [dismissToast],
  );

  // ── Arranque ──
  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        const b = await api.bootstrap();
        if (!alive) return;
        setBoot(b);
        setLibrary(b.library);
        setSettings(b.settings);
        settingsRef.current = b.settings;
        libraryRef.current = b.library;
        applyAppearance(b.settings.appearance);
        await api.frontendReady();
      } catch (err) {
        if (alive) setFatal(String(err));
        api.logFrontendError(`bootstrap: ${String(err)}`).catch(() => undefined);
      }
    })();
    const onError = (e: ErrorEvent) => {
      api.logFrontendError(`window.error: ${e.message} @ ${e.filename}:${e.lineno}`).catch(() => undefined);
    };
    const onRejection = (e: PromiseRejectionEvent) => {
      api.logFrontendError(`unhandledrejection: ${String(e.reason)}`).catch(() => undefined);
    };
    window.addEventListener("error", onError);
    window.addEventListener("unhandledrejection", onRejection);
    return () => {
      alive = false;
      window.removeEventListener("error", onError);
      window.removeEventListener("unhandledrejection", onRejection);
    };
  }, []);

  // ── Eventos del backend ──
  useEffect(() => {
    let alive = true;
    const unlisteners: Array<() => void> = [];
    const add = (p: Promise<() => void>) => {
      p.then((fn) => {
        if (alive) unlisteners.push(fn);
        else fn();
      }).catch(() => undefined);
    };
    add(
      onLibraryUpdated((payload) => {
        if (!alive) return;
        setLibrary(payload);
        libraryRef.current = payload;
      }),
    );
    add(
      onScanProgress((progress) => {
        if (!alive) return;
        if (progress.done) {
          if (progress.stage === "error" && progress.error) {
            notify(progress.error, "error");
          }
          setScanProgress(null);
        } else {
          setScanProgress(progress);
        }
      }),
    );
    add(
      onWindowShown(() => {
        // La ventana se mostró desde la bandeja: refrescar datos visuales si hace falta.
      }),
    );
    return () => {
      alive = false;
      unlisteners.forEach((fn) => fn());
    };
  }, [notify]);

  // ── Tema automático del sistema ──
  useEffect(() => {
    if (!boot) return;
    return watchSystemTheme(() => settingsRef.current?.appearance ?? boot.settings.appearance);
  }, [boot]);

  // ── Aplicar apariencia cuando cambia ──
  useEffect(() => {
    if (settings?.appearance) applyAppearance(settings.appearance);
  }, [settings?.appearance]);

  // ── Navegación ──
  const navigate = useCallback((next: Route) => {
    historyRef.current.push(routeRef.current);
    futureRef.current = [];
    routeRef.current = next;
    setRoute(next);
  }, []);
  const replaceRoute = useCallback((next: Route) => {
    routeRef.current = next;
    setRoute(next);
  }, []);
  const goBack = useCallback(() => {
    const prev: Route | undefined = historyRef.current.pop();
    if (!prev) return;
    futureRef.current.push(routeRef.current);
    routeRef.current = prev;
    setRoute(prev);
  }, []);
  const goForward = useCallback(() => {
    const next: Route | undefined = futureRef.current.pop();
    if (!next) return;
    historyRef.current.push(routeRef.current);
    routeRef.current = next;
    setRoute(next);
  }, []);

  // ── Botones laterales del ratón: atrás / adelante; sin menú contextual ──
  useEffect(() => {
    const onContextMenu = (e: MouseEvent) => e.preventDefault();
    const onMouseDown = (e: MouseEvent) => {
      if (e.button === 3 || e.button === 4) e.preventDefault();
    };
    const onMouseUp = (e: MouseEvent) => {
      if (e.button === 3) {
        e.preventDefault();
        goBack();
      } else if (e.button === 4) {
        e.preventDefault();
        goForward();
      }
    };
    const onAuxClick = (e: MouseEvent) => {
      if (e.button === 3 || e.button === 4) e.preventDefault();
    };
    window.addEventListener("contextmenu", onContextMenu, true);
    window.addEventListener("mousedown", onMouseDown, true);
    window.addEventListener("mouseup", onMouseUp, true);
    window.addEventListener("auxclick", onAuxClick, true);
    return () => {
      window.removeEventListener("contextmenu", onContextMenu, true);
      window.removeEventListener("mousedown", onMouseDown, true);
      window.removeEventListener("mouseup", onMouseUp, true);
      window.removeEventListener("auxclick", onAuxClick, true);
    };
  }, [goBack, goForward]);

  useEffect(
    () => () => {
      if (appearanceTimerRef.current) window.clearTimeout(appearanceTimerRef.current);
    },
    [],
  );
  const openDetail = useCallback(
    (id: string) => {
      // Una visita nueva (desde una tarjeta, búsqueda, historial…) arranca arriba y en la
      // temporada de «Continuar»; la temporada y el desplazamiento recordados solo se
      // conservan al volver del reproductor o con atrás/adelante.
      forgetSeason(id);
      forgetScroll(`detail:${id}`);
      navigate({ name: "detail", id });
    },
    [navigate],
  );
  const openCollection = useCallback(
    (id: string) => {
      forgetScroll(`collection:${id}`);
      navigate({ name: "collection", id });
    },
    [navigate],
  );
  const openSettings = useCallback((tab?: SettingsTab) => navigate({ name: "settings", tab }), [navigate]);

  useEffect(() => {
    if (route.name !== "player") {
      setPlayerFullscreen(false);
      setPlayerLive(false);
    }
  }, [route.name]);

  // ── Memoria de desplazamiento por ruta ──
  // Al entrar a un episodio el contenido se desmonta; al volver, la ficha se monta de
  // nuevo y tarda un instante en cargar. Guardamos la posición mientras se desplaza y la
  // restauramos en cuanto la vista tiene altura suficiente.
  const scrollKey = routeScrollKey(route);
  useLayoutEffect(() => {
    if (route.name === "player" || !scrollKey) return;
    const el = contentRef.current;
    if (!el) return;
    let restoring = recallScroll(scrollKey) > 0;
    const onScroll = () => {
      if (!restoring) rememberScroll(scrollKey, el.scrollTop);
    };
    el.addEventListener("scroll", onScroll, { passive: true });
    const cancel = restoreContentScroll(el, recallScroll(scrollKey), () => {
      restoring = false;
    });
    return () => {
      el.removeEventListener("scroll", onScroll);
      cancel();
    };
  }, [route.name, scrollKey]);

  // ── Ajustes ──
  const updateSettings = useCallback(
    async (patch: Partial<AppSettings>) => {
      const current = settingsRef.current;
      if (!current) return;
      const prev = current;
      const next: AppSettings = { ...current, ...patch };
      settingsRef.current = next;
      setSettings(next);
      if (patch.appearance) applyAppearance(next.appearance);
      try {
        await api.saveSettings(next);
      } catch (err) {
        if (settingsRef.current === next) {
          settingsRef.current = prev;
          setSettings(prev);
          if (patch.appearance) applyAppearance(prev.appearance);
        }
        notify(String(err), "error");
        throw err;
      }
    },
    [notify],
  );

  const updateAppearance = useCallback(
    (patch: Partial<AppearanceSettings>) => {
      const current = settingsRef.current;
      if (!current) return;
      const nextAppearance = { ...current.appearance, ...patch };
      const next: AppSettings = { ...current, appearance: nextAppearance };
      settingsRef.current = next;
      setSettings(next);
      applyAppearance(nextAppearance);
      if (appearanceTimerRef.current) window.clearTimeout(appearanceTimerRef.current);
      appearanceTimerRef.current = window.setTimeout(() => {
        api
          .saveSettings(next)
          .catch((err) => {
            notify(`No se pudo guardar la apariencia: ${String(err)}`, "error");
          });
      }, 220);
    },
    [notify],
  );

  const syncVolume = useCallback((volume: number) => {
    const current = settingsRef.current;
    if (!current) return;
    const v = Math.max(0, Math.min(100, volume));
    if (Math.abs(current.volume - v) < 0.01) return;
    const next: AppSettings = { ...current, volume: v };
    settingsRef.current = next;
    setSettings(next);
  }, []);

  const setDefaultVolume = useCallback(
    async (volume: number) => {
      const current = settingsRef.current;
      if (!current) return;
      const v = snapVolume(volume);
      const next: AppSettings = { ...current, volume: v };
      settingsRef.current = next;
      setSettings(next);
      try {
        await api.setVolumePreference(v);
      } catch (err) {
        notify(`No se pudo guardar el volumen: ${String(err)}`, "error");
      }
    },
    [notify],
  );

  // ── Biblioteca ──
  const rescan = useCallback(async () => {
    const res = await api.rescanLibrary();
    setLibrary(res.payload);
    libraryRef.current = res.payload;
    if (res.warnings.length) {
      console.warn("[MoHov] Avisos de escaneo:", res.warnings);
    }
    return res;
  }, []);

  const completeMetadata = useCallback(async () => {
    const res = await api.completeMetadata();
    setLibrary(res.payload);
    libraryRef.current = res.payload;
    return res;
  }, []);

  const mergeProgress = useCallback((entry: ProgressEntry | null) => {
    if (!entry) return;
    setLibrary((prev) => {
      if (!prev) return prev;
      const key = entry.episodeId ?? entry.mediaId;
      const next = { ...prev, progress: { ...prev.progress, [key]: entry } };
      libraryRef.current = next;
      return next;
    });
  }, []);

  const dismissContinue = useCallback(
    async (mediaId: string) => {
      try {
        const payload = await api.dismissContinue(mediaId);
        setLibrary(payload);
        libraryRef.current = payload;
      } catch (err) {
        notify(String(err), "error");
        throw err;
      }
    },
    [notify],
  );

  // ── Reproducción ──
  const playItem = useCallback(
    async (id: string, opts?: PlayOpts) => {
      const currentSettings = settingsRef.current;
      const lib = libraryRef.current;
      if (!currentSettings || !lib) return;
      try {
        const detail = await api.getItemDetail(id);
        const isAnime = isAnimeGenres(detail.genres);
        // Original por defecto. En series se recuerda la última mejora elegida para esa serie;
        // las películas usan siempre el ajuste general salvo cambio temporal en el reproductor.
        const preferredEnhancement =
          detail.kind === "series"
            ? currentSettings.seriesEnhancements?.[detail.id] || currentSettings.defaultEnhancement || "off"
            : currentSettings.defaultEnhancement || "off";
        let request: PlaybackRequest;
        if (detail.kind === "movie") {
          if (!detail.filePath) throw new Error("La película no tiene un archivo asociado.");
          const entry = lib.progress[detail.id];
          const resume = !opts?.fromStart && currentSettings.rememberPosition && entry && !entry.finished && entry.position > 5 ? entry.position : 0;
          request = {
            mediaId: detail.id,
            episodeId: null,
            filePath: detail.filePath,
            title: detail.title,
            seriesTitle: null,
            season: null,
            episode: null,
            resumeFrom: resume,
            enhancement: preferredEnhancement,
            isAnime,
          };
        } else {
          const eps = detail.episodes || [];
          if (!eps.length) {
            notify("Esta serie todavía no tiene episodios locales para reproducir.", "error");
            return;
          }
          let ep = opts?.episodeId ? eps.find((e) => e.id === opts.episodeId) : findResumeEpisode(eps, lib.progress)?.episode;
          if (!ep) ep = eps[0];
          if (!ep?.filePath) throw new Error("El episodio seleccionado no tiene un archivo reproducible.");
          const entry = lib.progress[ep.id];
          const resume = !opts?.fromStart && currentSettings.rememberPosition && entry && !entry.finished && entry.position > 5 ? entry.position : 0;
          request = {
            mediaId: detail.id,
            episodeId: ep.id,
            filePath: ep.filePath,
            title: ep.title,
            seriesTitle: detail.title,
            season: ep.season,
            episode: ep.episode,
            resumeFrom: resume,
            enhancement: preferredEnhancement,
            isAnime,
          };
        }
        setPlayback({ item: detail, request });
        navigate({ name: "player" });
      } catch (err) {
        notify(String(err), "error");
      }
    },
    [navigate, notify],
  );

  const scanning = !!library && (library.scanning || (!!scanProgress && !scanProgress.done));

  const ctxValue: AppContextValue | null = useMemo(() => {
    if (!boot || !library || !settings) return null;
    return {
      bootstrap: boot,
      library,
      settings,
      scanning,
      scanProgress,
      currentRoute: route,
      toasts,
      notify,
      dismissToast,
      updateSettings,
      updateAppearance,
      syncVolume,
      setDefaultVolume,
      navigate,
      replaceRoute,
      goBack,
      goForward,
      openDetail,
      openCollection,
      playItem,
      rescan,
      completeMetadata,
      openSettings,
      mergeProgress,
      dismissContinue,
    };
  }, [
    boot,
    library,
    settings,
    scanning,
    scanProgress,
    route,
    toasts,
    notify,
    dismissToast,
    updateSettings,
    updateAppearance,
    syncVolume,
    setDefaultVolume,
    navigate,
    replaceRoute,
    goBack,
    goForward,
    openDetail,
    openCollection,
    playItem,
    rescan,
    completeMetadata,
    openSettings,
    mergeProgress,
    dismissContinue,
  ]);

  if (fatal) {
    return (
      <div className="boot-screen">
        <div className="boot-card error">
          <AlertTriangle size={30} />
          <h1>No se pudo iniciar MoHov</h1>
          <p>{fatal}</p>
          <button className="btn btn-primary" onClick={() => window.location.reload()}>
            <RefreshCw size={15} /> Reintentar
          </button>
        </div>
      </div>
    );
  }

  if (!ctxValue) {
    return (
      <div className="boot-screen">
        <div className="boot-card">
          <LoaderCircle size={28} className="spin" />
          <h1>MoHov</h1>
          <p>Preparando la interfaz…</p>
        </div>
      </div>
    );
  }

  const isPlayer = route.name === "player" && !!playback;

  return (
    <AppContext.Provider value={ctxValue}>
      <div
        className={`app-frame ${isPlayer ? "is-player" : ""} ${isPlayer && playerLive ? "is-player-live" : ""} ${
          isPlayer && playerFullscreen ? "player-fullscreen" : ""
        }`}
      >
        {isPlayer ? (
          <PlayerView
            playback={playback!}
            onBack={() => {
              setPlayerLive(false);
              setPlayerFullscreen(false);
              goBack();
            }}
            onFullscreenChange={setPlayerFullscreen}
            onVideoLiveChange={setPlayerLive}
          />
        ) : (
          <>
            <TitleBar />
            <div className="app-body">
              <Sidebar />
              <main className="main-area">
                <TopBar />
                <div className="content" ref={contentRef}>
                  {route.name === "home" && <HomeView />}
                  {route.name === "library" && <LibraryView key={`lib-${route.kind ?? "all"}`} initialKind={route.kind ?? "all"} />}
                  {route.name === "search" && <SearchView />}
                  {route.name === "history" && <HistoryView />}
                  {route.name === "detail" && <DetailView key={route.id} />}
                  {route.name === "collection" && <CollectionView key={route.id} />}
                  {route.name === "settings" && <SettingsView />}
                  {route.name === "about" && <AboutView />}
                </div>
                <AdCat
                  hidden={settings?.hideDonationCat ?? false}
                  onDisable={() => void updateSettings({ hideDonationCat: true })}
                />
              </main>
            </div>
          </>
        )}
        <Toasts />
        <ResizeHandles />
      </div>
    </AppContext.Provider>
  );
}

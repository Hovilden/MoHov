import { useMemo, useRef, useState } from "react";
import { ChevronLeft, ChevronRight, Clapperboard, Film, FolderPlus, Info, LibraryBig, Play, RefreshCw, Sparkles, Star, Tv } from "@keyline-icons/react";
import { useApp } from "../AppContext";
import { SmartImage } from "../components/Artwork";
import { CollectionCard, LandscapeCard, PosterCard } from "../components/PosterCard";
import { AddFolderModal } from "./SettingsView";
import {
  continueWatching,
  formatLongRuntime,
  formatRating,
  formatResolution,
  formatRuntime,
  latestUnfinishedForMedia,
  mediaCountLabel,
} from "../lib/format";
import {
  buildCollectionIndex,
  buildEntries,
  collectionProgress,
  sortEntries,
  type LibraryEntry,
} from "../lib/collections";
import { pickFeatured } from "../lib/search";
import type { MediaSummary, ProgressEntry } from "../lib/types";

function Rail({
  title,
  subtitle,
  items,
  entries,
  progress,
  onOpen,
  onOpenCollection,
  onDismiss,
  landscape,
  eagerFirst = false,
}: {
  title: string;
  subtitle?: string;
  items?: MediaSummary[];
  entries?: LibraryEntry[];
  progress: Record<string, ProgressEntry>;
  onOpen: (id: string) => void;
  onOpenCollection?: (id: string) => void;
  onDismiss?: (item: MediaSummary) => void;
  landscape?: boolean;
  eagerFirst?: boolean;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  const [hover, setHover] = useState(false);
  const { settings } = useApp();
  const smooth = settings.appearance.reduceMotion ? "auto" : "smooth";
  if (!entries?.length && !items?.length) return null;

  const scroll = (dir: number) => {
    const el = scroller.current;
    if (!el) return;
    el.scrollBy({ left: dir * Math.max(280, el.clientWidth * 0.75), behavior: smooth });
  };

  return (
    <section className="rail-section" onMouseEnter={() => setHover(true)} onMouseLeave={() => setHover(false)}>
      <div className="rail-head">
        <div>
          <h2>{title}</h2>
          {subtitle && <p>{subtitle}</p>}
        </div>
        <div className={`rail-nav ${hover ? "visible" : ""}`}>
          <button className="icon-btn" onClick={() => scroll(-1)} aria-label={`Desplazar ${title} a la izquierda`}>
            <ChevronLeft size={18} />
          </button>
          <button className="icon-btn" onClick={() => scroll(1)} aria-label={`Desplazar ${title} a la derecha`}>
            <ChevronRight size={18} />
          </button>
        </div>
      </div>
      <div className={`rail ${landscape ? "rail-landscape" : "rail-posters"}`} ref={scroller}>
        {entries
          ? entries.map((entry, idx) => {
              if (entry.type === "collection") {
                return (
                  <CollectionCard
                    key={entry.collection.id}
                    collection={entry.collection}
                    progress={collectionProgress(entry.collection, progress)}
                    showRating={settings.appearance.showRatings}
                    onOpen={(id) => onOpenCollection?.(id)}
                    eager={eagerFirst && idx < 4}
                  />
                );
              }
              const item = entry.item;
              return (
                <PosterCard
                  key={item.id}
                  item={item}
                  progress={latestUnfinishedForMedia(progress, item.id)}
                  showRating={settings.appearance.showRatings}
                  onOpen={onOpen}
                  eager={eagerFirst && idx < 4}
                />
              );
            })
          : (items ?? []).map((item, idx) => {
              const entry = latestUnfinishedForMedia(progress, item.id);
              if (landscape && entry) {
                return (
                  <LandscapeCard
                    key={`${item.id}-${entry.episodeId || "m"}`}
                    item={item}
                    entry={entry}
                    onOpen={onOpen}
                    onDismiss={onDismiss ? () => onDismiss(item) : undefined}
                  />
                );
              }
              return (
                <PosterCard
                  key={item.id}
                  item={item}
                  progress={entry}
                  showRating={settings.appearance.showRatings}
                  onOpen={onOpen}
                  eager={eagerFirst && idx < 4}
                />
              );
            })}
      </div>
    </section>
  );
}

function HomeSkeleton({ scanning, message }: { scanning: boolean; message?: string }) {
  const { library, scanProgress, rescan, notify } = useApp();
  const [addOpen, setAddOpen] = useState(false);
  const progress = scanProgress;
  const pct = progress && progress.total > 0 ? Math.round((progress.current / progress.total) * 100) : null;
  return (
    <>
      <div className="home-empty">
        <div className="empty-panel">
          <div className="empty-art">
            {scanning ? <RefreshCw size={34} className="spin" /> : <LibraryBig size={34} />}
          </div>
          <h2>{scanning ? "Preparando tu biblioteca" : "Tu biblioteca está lista para empezar"}</h2>
          <p>
            {scanning
              ? progress?.message || "Explorando tus carpetas, identificando títulos y descargando metadatos…"
              : library.jellyfin.detected
                ? library.jellyfin.message
                : "Añade tus carpetas de películas o series: MoHov identificará cada título y descargará sus portadas, sinopsis y reparto automáticamente. No necesitas Jellyfin ni ninguna otra aplicación."}
          </p>
          {scanning && (
            <div className="boot-progress">
              <div className={`boot-bar ${pct === null ? "indeterminate" : ""}`}>
                <i style={pct !== null ? { width: `${pct}%` } : undefined} />
              </div>
              <span>{pct !== null ? `${pct}%` : "Trabajando…"}</span>
            </div>
          )}
          {!scanning && (
            <div className="empty-actions">
              <button className="btn btn-primary" onClick={() => setAddOpen(true)}>
                <FolderPlus size={16} /> Añadir carpeta
              </button>
              <button
                className="btn btn-ghost"
                onClick={async () => {
                  try {
                    await rescan();
                  } catch (err) {
                    notify(String(err), "error");
                  }
                }}
              >
                <RefreshCw size={15} /> Volver a escanear
              </button>
            </div>
          )}
        </div>
      </div>
      <AddFolderModal open={addOpen} onClose={() => setAddOpen(false)} />
    </>
  );
}

export function HomeView() {
  const { library, settings, openDetail, openCollection, playItem, navigate, scanning, dismissContinue, notify } = useApp();
  const { items, progress } = library;

  const featured = useMemo(() => pickFeatured(items), [items]);
  const continueList = useMemo(() => continueWatching(items, progress), [items, progress]);
  const collectionIndex = useMemo(() => buildCollectionIndex(items), [items]);
  const movies = useMemo(
    () =>
      items
        .filter((i) => i.kind === "movie")
        .sort((a, b) => b.addedAt - a.addedAt || (b.rating ?? 0) - (a.rating ?? 0)),
    [items],
  );
  // Rail de películas: las sagas se muestran como una colección (carpeta con pósters).
  const movieEntries = useMemo(
    () =>
      sortEntries(
        buildEntries(items, collectionIndex, true).filter((e) => e.type === "collection" || e.item.kind === "movie"),
        "added",
      ),
    [items, collectionIndex],
  );
  const series = useMemo(
    () =>
      items
        .filter((i) => i.kind === "series")
        .sort((a, b) => (b.rating ?? 0) - (a.rating ?? 0) || a.title.localeCompare(b.title, "es")),
    [items],
  );
  const topRated = useMemo(
    () =>
      items
        .filter((i) => (i.rating ?? 0) > 0)
        .sort((a, b) => (b.rating ?? 0) - (a.rating ?? 0))
        .slice(0, 12),
    [items],
  );

  if (!items.length) return <HomeSkeleton scanning={scanning} />;

  const hero = featured!;
  const resumeEntry = latestUnfinishedForMedia(progress, hero.id);
  const heroDisabled = hero.kind === "series" && hero.episodeCount === 0;
  const isAnime = hero.genres.some((g) => /animaci|anime|animation/i.test(g.normalize("NFD").replace(/[\u0300-\u036f]/g, "")));
  const heroMeta: string[] = [];
  if (hero.year) heroMeta.push(String(hero.year));
  if (hero.kind === "series") {
    if (hero.seasonCount) heroMeta.push(`${hero.seasonCount} ${hero.seasonCount === 1 ? "temporada" : "temporadas"}`);
    if (hero.episodeCount) heroMeta.push(`${hero.episodeCount} episodios`);
  } else {
    if (hero.runtimeMin) heroMeta.push(formatRuntime(hero.runtimeMin));
    const res = formatResolution(hero.width, hero.height);
    if (res) heroMeta.push(res);
  }
  if (hero.contentRating) heroMeta.push(hero.contentRating);

  return (
    <div className="page home-page">
      <section className={`hero ${settings.appearance.showBackdrops ? "" : "hero-no-art"}`}>
        <div className="hero-backdrop">
          {settings.appearance.showBackdrops && (
            <SmartImage
              src={hero.backdrop || hero.poster}
              version={hero.artVersion}
              alt={`Fondo de ${hero.title}`}
              className="hero-img"
              eager
              fallback={<div className="hero-backdrop-fallback" />}
            />
          )}
          <div className="hero-gradient" />
        </div>
        <div className="hero-content">
          <div className="hero-eyebrow">
            <span className="pill pill-accent">{hero.kind === "series" ? <Tv size={12} /> : <Film size={12} />} {hero.kind === "series" ? "Serie" : "Película"}</span>
            {heroMeta.length > 0 && <span className="hero-meta-text">{heroMeta.join(" · ")}</span>}
            {hero.rating ? (
              <span className="hero-rating" title={`${formatRating(hero.rating)} / 10`}>
                <Star size={13} fill="currentColor" /> {formatRating(hero.rating)}
              </span>
            ) : null}
          </div>
          <h2 className="hero-title">{hero.title}</h2>
          {hero.genres.length > 0 && (
            <div className="hero-genres">
              {hero.genres.slice(0, 4).map((g) => (
                <span key={g} className="genre-chip">
                  {g}
                </span>
              ))}
              {isAnime && (
                <span className="genre-chip chip-ai" title="Compatible con mejora Anime4K en el reproductor">
                  <Sparkles size={11} /> Mejora Anime4K
                </span>
              )}
            </div>
          )}
          <p className="hero-overview">{hero.overview}</p>
          <div className="hero-actions">
            <button
              className="btn btn-primary btn-lg"
              disabled={heroDisabled}
              onClick={() => playItem(hero.id)}
              title={heroDisabled ? "Esta serie todavía no tiene episodios locales" : "Reproducir"}
            >
              <Play size={17} fill="currentColor" />
              {heroDisabled ? "Sin episodios" : resumeEntry ? "Continuar" : "Reproducir"}
            </button>
            <button className="btn btn-glass btn-lg" onClick={() => openDetail(hero.id)}>
              <Info size={16} /> Ver detalles
            </button>
          </div>
          {resumeEntry && (
            <div className="hero-continue">
              <div className="hero-continue-bar">
                <i style={{ width: `${Math.min(100, (resumeEntry.position / Math.max(1, resumeEntry.duration)) * 100)}%` }} />
              </div>
              <span>{resumeEntry.label}</span>
            </div>
          )}
        </div>
        <div className="hero-corner-note">
          <Clapperboard size={13} />
          <span>
            {items.length} títulos · {formatLongRuntime(library.stats.totalRuntimeMin)} de contenido
          </span>
        </div>
      </section>

      {continueList.length > 0 && (
        <Rail
          title="Continuar viendo"
          subtitle="Retoma justo donde lo dejaste"
          items={continueList.map((c) => c.item)}
          progress={progress}
          onOpen={(id) => {
            const entry = continueList.find((c) => c.item.id === id);
            void playItem(id, { episodeId: entry?.entry.episodeId ?? null });
          }}
          onDismiss={(item) => {
            void dismissContinue(item.id)
              .then(() => notify(`«${item.title}» se quitó de Continuar viendo. Puedes retomarlo desde su ficha.`, "success"))
              .catch(() => undefined);
          }}
          landscape
        />
      )}

      <Rail
        title="Películas"
        subtitle={
          collectionIndex.collections.length
            ? `${movies.length} películas · ${collectionIndex.collections.length} ${collectionIndex.collections.length === 1 ? "colección" : "colecciones"}`
            : `${movies.length} títulos en tu colección`
        }
        entries={movieEntries.slice(0, 18)}
        progress={progress}
        onOpen={openDetail}
        onOpenCollection={openCollection}
        eagerFirst
      />

      {movieEntries.length > 18 && (
        <div className="rail-more">
          <button className="btn btn-ghost" onClick={() => navigate({ name: "library", kind: "movie" })}>
            Ver todas las películas <ChevronRight size={15} />
          </button>
        </div>
      )}

      <Rail
        title="Series"
        subtitle={`${series.length} series · ${library.stats.episodes} episodios`}
        items={series}
        progress={progress}
        onOpen={openDetail}
      />

      <Rail
        title="Mejor valoradas"
        subtitle="Lo más aclamado de tu biblioteca"
        items={topRated}
        progress={progress}
        onOpen={openDetail}
      />

      <div className="home-footer-note">
        <Sparkles size={14} />
        <span>
          ¿Contenido antiguo o de baja resolución? Activa <strong>Anime4K</strong> o <strong>Cine · Nitidez</strong> desde el reproductor o en Configuración → Reproducción.
        </span>
      </div>
    </div>
  );
}

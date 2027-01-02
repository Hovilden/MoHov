import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Bin, Clapperboard, FolderOpen, HardDrive, Layers, Play, Star, Tv, X } from "@keyline-icons/react";
import { SmartImage } from "./Artwork";
import { getEpisodeStill } from "../lib/stills";
import { ActionMenu } from "./ActionMenu";
import { DeleteMediaDialog } from "./DeleteMediaDialog";
import { episodeCode, fallbackGradient, formatBytes, formatRemaining, formatTime, mediaCountLabel, progressPercent } from "../lib/format";
import { collectionYearRange, type MediaCollection } from "../lib/collections";
import type { Episode, MediaSummary, ProgressEntry } from "../lib/types";

export function PosterFallback({ title, kind, subtle }: { title: string; kind?: "movie" | "series"; subtle?: boolean }) {
  const grad = fallbackGradient(title);
  return (
    <div
      className={`poster-fallback ${subtle ? "subtle" : ""}`}
      style={{ background: `linear-gradient(155deg, ${grad.from} 0%, ${grad.to} 78%)` }}
    >
      {kind === "series" ? <Tv size={subtle ? 22 : 30} /> : <Clapperboard size={subtle ? 22 : 30} />}
      {!subtle && <span>{title}</span>}
    </div>
  );
}

interface PosterCardProps {
  item: MediaSummary;
  progress?: ProgressEntry | null;
  showRating?: boolean;
  onOpen: (id: string) => void;
  eager?: boolean;
}

/** Tooltip propio (sin el título nativo del navegador) que sigue al cursor. */
function useMediaTip(estimatedHeight = 92) {
  const [pos, setPos] = useState<{ x: number; y: number } | null>(null);
  const posRef = useRef({ x: 0, y: 0 });
  const activeRef = useRef(false);
  const timerRef = useRef<number | undefined>(undefined);
  const clear = () => {
    if (timerRef.current) {
      window.clearTimeout(timerRef.current);
      timerRef.current = undefined;
    }
  };
  useEffect(() => () => clear(), []);
  return {
    pos,
    handlers: {
      onPointerEnter: (e: ReactPointerEvent) => {
        if (e.pointerType !== "mouse") return;
        posRef.current = { x: e.clientX, y: e.clientY };
        clear();
        timerRef.current = window.setTimeout(() => {
          activeRef.current = true;
          setPos(posRef.current);
        }, 110);
      },
      onPointerMove: (e: ReactPointerEvent) => {
        if (e.pointerType !== "mouse") return;
        posRef.current = { x: e.clientX, y: e.clientY };
        if (activeRef.current) setPos(posRef.current);
      },
      onPointerLeave: () => {
        activeRef.current = false;
        clear();
        setPos(null);
      },
      onPointerCancel: () => {
        activeRef.current = false;
        clear();
        setPos(null);
      },
    },
  };
}

function MediaHoverTip({ item, x, y }: { item: MediaSummary; x: number; y: number }) {
  const width = 270;
  const height = 92;
  const left = Math.min(Math.max(8, x + 16), Math.max(8, window.innerWidth - width - 8));
  const top = y + 18 + height > window.innerHeight - 8 ? Math.max(8, y - height - 12) : y + 18;
  return createPortal(
    <div className="media-tip" style={{ left, top }} role="tooltip">
      <div className="media-tip-head">
        {item.kind === "series" ? <Tv size={13} /> : <Clapperboard size={13} />}
        <strong>{item.title}</strong>
      </div>
      <div className="media-tip-meta">
        {[item.year, item.kind === "series" ? "Serie" : "Película", item.kind === "series" && item.episodeCount ? `${item.episodeCount} episodios` : null]
          .filter(Boolean)
          .join(" · ")}
      </div>
      {item.fileSize ? (
        <div className="media-tip-size">
          <HardDrive size={13} />
          <strong>{formatBytes(item.fileSize)}</strong>
          <span>en disco</span>
        </div>
      ) : null}
    </div>,
    document.body,
  );
}

export function PosterCard({ item, progress, showRating = true, onOpen, eager }: PosterCardProps) {
  const [deleteOpen, setDeleteOpen] = useState(false);
  const tip = useMediaTip();
  const grad = fallbackGradient(item.title);
  const pct = progressPercent(progress);
  const metaParts: string[] = [];
  if (item.year) metaParts.push(String(item.year));
  if (item.kind === "series") {
    if (item.seasonCount > 0) metaParts.push(`${item.seasonCount} temp.`);
    if (item.episodeCount > 0) metaParts.push(`${item.episodeCount} ep.`);
  } else if (item.runtimeMin) {
    metaParts.push(item.runtimeMin >= 60 ? `${Math.floor(item.runtimeMin / 60)} h ${item.runtimeMin % 60} min` : `${item.runtimeMin} min`);
  }
  return (
    <div className="poster-card">
      <button
        className="poster-open"
        onClick={() => onOpen(item.id)}
        aria-label={`Ver detalles de ${item.title}`}
        {...tip.handlers}
      >
        <div className="poster-art" style={{ background: `linear-gradient(155deg, ${grad.from}, ${grad.to})` }}>
          <SmartImage
            src={item.poster}
            version={item.artVersion}
            alt={`Póster de ${item.title}`}
            className="poster-img"
            eager={eager}
            fallback={<PosterFallback title={item.title} kind={item.kind} />}
          />
          <div className="poster-shade" />
          {showRating && item.rating ? (
            <span className="rating-chip" title={`Calificación ${item.rating.toFixed(1)} / 10`}>
              <Star size={11} fill="currentColor" /> {item.rating.toFixed(1)}
            </span>
          ) : null}
          <span className="poster-kind-chip">{item.kind === "series" ? "Serie" : "Película"}</span>
          <span className="poster-hover-play" aria-hidden="true">
            <Play size={20} fill="currentColor" />
          </span>
          {progress && !progress.finished && pct > 0 ? (
            <div className="card-progress" aria-hidden="true">
              <i style={{ width: `${pct}%` }} />
            </div>
          ) : null}
        </div>
        <div className="poster-info">
          <span className="poster-title">{item.title}</span>
          <span className="poster-meta">
            {metaParts.join(" · ") || mediaCountLabel(item) || (item.kind === "series" ? "Serie" : "Película")}
          </span>
        </div>
      </button>
      <ActionMenu
        className="card-menu-btn"
        buttonClassName="card-menu-trigger"
        label={`Opciones de ${item.title}`}
        actions={[
          {
            label: "Borrar del disco…",
            icon: <Bin size={16} />,
            danger: true,
            onClick: () => setDeleteOpen(true),
          },
        ]}
      />
      {tip.pos && <MediaHoverTip item={item} x={tip.pos.x} y={tip.pos.y} />}
      <DeleteMediaDialog
        target={deleteOpen ? { id: item.id, title: item.title, kind: item.kind, folderPath: item.folderPath, episodeCount: item.episodeCount, sizeBytes: item.fileSize } : null}
        onClose={() => setDeleteOpen(false)}
      />
    </div>
  );
}

/** Pila de pósters (efecto carpeta) reutilizada en la tarjeta y en la cabecera de la colección. */
export function CollectionStack({
  collection,
  className = "",
  children,
}: {
  collection: MediaCollection;
  className?: string;
  children?: ReactNode;
}) {
  const later = collection.items.slice(1, 3);
  const sheet1 = later[0];
  const sheet2 = later[1] ?? later[0];
  const grad = fallbackGradient(collection.title);
  return (
    <div className={`collection-stack ${className}`}>
      {sheet2 && (
        <span className="collection-sheet sheet-2" aria-hidden="true">
          <SmartImage
            src={sheet2.poster}
            version={sheet2.artVersion}
            alt=""
            className="poster-img"
            fallback={<PosterFallback title={sheet2.title} kind="movie" subtle />}
          />
        </span>
      )}
      {sheet1 && (
        <span className="collection-sheet sheet-1" aria-hidden="true">
          <SmartImage
            src={sheet1.poster}
            version={sheet1.artVersion}
            alt=""
            className="poster-img"
            fallback={<PosterFallback title={sheet1.title} kind="movie" subtle />}
          />
        </span>
      )}
      <div className="poster-art collection-cover" style={{ background: `linear-gradient(155deg, ${grad.from}, ${grad.to})` }}>
        <SmartImage
          src={collection.poster}
          version={collection.artVersion}
          alt={`Portada de la colección ${collection.title}`}
          className="poster-img"
          fallback={<PosterFallback title={collection.title} kind="movie" />}
        />
        <div className="poster-shade" />
        {children}
      </div>
    </div>
  );
}

function CollectionHoverTip({ collection, x, y }: { collection: MediaCollection; x: number; y: number }) {
  const width = 300;
  const shown = collection.items.slice(0, 4);
  const height = 118 + shown.length * 19;
  const left = Math.min(Math.max(8, x + 16), Math.max(8, window.innerWidth - width - 8));
  const top = y + 18 + height > window.innerHeight - 8 ? Math.max(8, y - height - 12) : y + 18;
  const range = collectionYearRange(collection);
  return createPortal(
    <div className="media-tip collection-tip" style={{ left, top }} role="tooltip">
      <div className="media-tip-head">
        <Layers size={13} />
        <strong>{collection.title}</strong>
      </div>
      <div className="media-tip-meta">
        {[`Colección`, `${collection.items.length} películas`, range].filter(Boolean).join(" · ")}
      </div>
      <ul className="collection-tip-list">
        {shown.map((m) => (
          <li key={m.id}>
            <span>{m.year ?? "—"}</span>
            {m.title}
          </li>
        ))}
        {collection.items.length > shown.length && <li className="more">y {collection.items.length - shown.length} más…</li>}
      </ul>
      {collection.totalSize > 0 ? (
        <div className="media-tip-size">
          <HardDrive size={13} />
          <strong>{formatBytes(collection.totalSize)}</strong>
          <span>en disco</span>
        </div>
      ) : null}
    </div>,
    document.body,
  );
}

interface CollectionCardProps {
  collection: MediaCollection;
  progress?: ProgressEntry | null;
  showRating?: boolean;
  onOpen: (id: string) => void;
  eager?: boolean;
}

/** Tarjeta de una saga/colección: se ve como una carpeta con varios pósters apilados. */
export function CollectionCard({ collection, progress, showRating = true, onOpen, eager }: CollectionCardProps) {
  const tip = useMediaTip(136);
  const pct = progressPercent(progress);
  const range = collectionYearRange(collection);
  const count = collection.items.length;
  const meta = [`${count} películas`, range].filter(Boolean).join(" · ");
  return (
    <div className="poster-card collection-card">
      <button
        className="poster-open"
        onClick={() => onOpen(collection.id)}
        aria-label={`Abrir la colección ${collection.title} (${count} películas)`}
        {...tip.handlers}
      >
        <CollectionStack collection={collection}>
          {showRating && collection.rating ? (
            <span className="rating-chip" title={`Calificación media ${collection.rating.toFixed(1)} / 10`}>
              <Star size={11} fill="currentColor" /> {collection.rating.toFixed(1)}
            </span>
          ) : null}
          <span className="collection-count-chip">{count} películas</span>
          <span className="poster-kind-chip collection-chip">
            <Layers size={11} /> Colección
          </span>
          <span className="poster-hover-play" aria-hidden="true">
            <FolderOpen size={21} />
          </span>
          {progress && !progress.finished && pct > 0 ? (
            <div className="card-progress" aria-hidden="true">
              <i style={{ width: `${pct}%` }} />
            </div>
          ) : null}
        </CollectionStack>
        <div className="poster-info">
          <span className="poster-title">{collection.title}</span>
          <span className="poster-meta">{meta}</span>
        </div>
      </button>
      {tip.pos && <CollectionHoverTip collection={collection} x={tip.pos.x} y={tip.pos.y} />}
    </div>
  );
}

interface LandscapeCardProps {
  item: MediaSummary;
  entry: ProgressEntry;
  onOpen: (id: string) => void;
  /** Si se indica, la tarjeta ofrece quitarla de «Continuar viendo» (sin borrar el progreso). */
  onDismiss?: () => void;
}

export function LandscapeCard({ item, entry, onOpen, onDismiss }: LandscapeCardProps) {
  const [deleteOpen, setDeleteOpen] = useState(false);
  const tip = useMediaTip();
  const grad = fallbackGradient(item.title);
  const pct = progressPercent(entry);
  return (
    <div className="landscape-card">
      {onDismiss && (
        <button
          type="button"
          className="landscape-dismiss"
          onClick={(e) => {
            e.stopPropagation();
            onDismiss();
          }}
          title="Quitar de Continuar viendo"
          aria-label={`Quitar ${item.title} de Continuar viendo`}
        >
          <X size={15} />
        </button>
      )}
      <button className="landscape-open" onClick={() => onOpen(item.id)} aria-label={`Continuar ${item.title}`} {...tip.handlers}>
        <div className="landscape-art" style={{ background: `linear-gradient(135deg, ${grad.from}, ${grad.to})` }}>
          <SmartImage
            src={item.backdrop || item.poster}
            version={item.artVersion}
            alt={`Fondo de ${item.title}`}
            className="landscape-img"
            fallback={<div className="landscape-fallback" />}
          />
          <div className="landscape-scrim" />
          <span className="landscape-play" aria-hidden="true">
            <Play size={18} fill="currentColor" />
          </span>
          <div className="landscape-caption">
            <strong>{item.title}</strong>
            <span>{entry.episodeId ? entry.label : "Película"}</span>
          </div>
          <div className="landscape-progress" aria-hidden="true">
            <i style={{ width: `${pct}%` }} />
          </div>
        </div>
        <div className="landscape-foot">
          <span>
            {formatTime(entry.position)} / {formatTime(entry.duration)}
          </span>
          <span>{formatRemaining(entry.position, entry.duration)}</span>
        </div>
      </button>
      <ActionMenu
        className="card-menu-btn"
        buttonClassName="card-menu-trigger"
        label={`Opciones de ${item.title}`}
        actions={[
          ...(onDismiss
            ? [
                {
                  label: "Quitar de Continuar viendo",
                  icon: <X size={16} />,
                  onClick: onDismiss,
                },
              ]
            : []),
          {
            label: "Borrar del disco…",
            icon: <Bin size={16} />,
            danger: true,
            onClick: () => setDeleteOpen(true),
          },
        ]}
      />
      {tip.pos && <MediaHoverTip item={item} x={tip.pos.x} y={tip.pos.y} />}
      <DeleteMediaDialog
        target={deleteOpen ? { id: item.id, title: item.title, kind: item.kind, folderPath: item.folderPath, episodeCount: item.episodeCount, sizeBytes: item.fileSize } : null}
        onClose={() => setDeleteOpen(false)}
      />
    </div>
  );
}

export function EpisodeThumb({
  episode,
  seriesTitle,
  mediaId,
  className,
}: {
  episode: Episode;
  seriesTitle: string;
  mediaId?: string;
  className?: string;
}) {
  const [still, setStill] = useState<string | null>(episode.still ?? null);
  useEffect(() => {
    setStill(episode.still ?? null);
  }, [episode.still]);
  useEffect(() => {
    if (still || !mediaId || !episode.filePath) return;
    let alive = true;
    getEpisodeStill(mediaId, episode.id).then((path) => {
      if (alive && path) setStill(path);
    });
    return () => {
      alive = false;
    };
  }, [still, mediaId, episode.id, episode.filePath]);
  const grad = fallbackGradient(`${seriesTitle}-${episode.id}`);
  return (
    <div className={`episode-thumb ${className || ""}`} style={{ background: `linear-gradient(135deg, ${grad.from}, ${grad.to})` }}>
      <SmartImage
        src={still}
        alt={`Miniatura de ${episode.title}`}
        className="episode-thumb-img"
        eager
        fallback={
          <div className="episode-thumb-fallback">
            <span>{episodeCode(episode)}</span>
          </div>
        }
      />
    </div>
  );
}

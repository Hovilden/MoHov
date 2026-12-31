import { useEffect, useState } from "react";
import { Bin, Clapperboard, Play, Star, Tv } from "@keyline-icons/react";
import { SmartImage } from "./Artwork";
import { getEpisodeStill } from "../lib/stills";
import { ActionMenu } from "./ActionMenu";
import { DeleteMediaDialog } from "./DeleteMediaDialog";
import { episodeCode, fallbackGradient, formatRemaining, formatTime, mediaCountLabel, progressPercent } from "../lib/format";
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

export function PosterCard({ item, progress, showRating = true, onOpen, eager }: PosterCardProps) {
  const [deleteOpen, setDeleteOpen] = useState(false);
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
        title={`${item.title}${item.year ? ` (${item.year})` : ""}`}
        aria-label={`Ver detalles de ${item.title}`}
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
      <DeleteMediaDialog
        target={deleteOpen ? { id: item.id, title: item.title, kind: item.kind, folderPath: item.folderPath, episodeCount: item.episodeCount } : null}
        onClose={() => setDeleteOpen(false)}
      />
    </div>
  );
}

interface LandscapeCardProps {
  item: MediaSummary;
  entry: ProgressEntry;
  onOpen: (id: string) => void;
}

export function LandscapeCard({ item, entry, onOpen }: LandscapeCardProps) {
  const [deleteOpen, setDeleteOpen] = useState(false);
  const grad = fallbackGradient(item.title);
  const pct = progressPercent(entry);
  return (
    <div className="landscape-card">
      <button className="landscape-open" onClick={() => onOpen(item.id)} title={`Continuar ${item.title}`}>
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
          {
            label: "Borrar del disco…",
            icon: <Bin size={16} />,
            danger: true,
            onClick: () => setDeleteOpen(true),
          },
        ]}
      />
      <DeleteMediaDialog
        target={deleteOpen ? { id: item.id, title: item.title, kind: item.kind, folderPath: item.folderPath, episodeCount: item.episodeCount } : null}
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

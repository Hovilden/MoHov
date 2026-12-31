import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ArrowLeft, Bin, Check, CircleCheck as CheckCircle2, Circle, Clapperboard, Clock, Film, FolderOpen, Globe as Globe2, ListVideo, SquarePen as PencilLine, Play, Search, Star, Tv, X } from "@keyline-icons/react";
import { useApp } from "../AppContext";
import { api, assetUrl } from "../lib/api";
import { SmartImage } from "../components/Artwork";
import { Modal } from "../components/Modal";
import { ActionMenu } from "../components/ActionMenu";
import { DeleteMediaDialog } from "../components/DeleteMediaDialog";
import { EpisodeThumb, PosterFallback } from "../components/PosterCard";
import { recallSeason, rememberSeason } from "../lib/navigationMemory";
import {
  episodeCode,
  episodeProgressKey,
  findResumeEpisode,
  formatBytes,
  formatRating,
  formatResolution,
  formatRuntime,
  progressPercent,
  seasonCountOf,
} from "../lib/format";
import type { Episode, MediaItem, OnlineSearchResult, ProgressEntry } from "../lib/types";

function initials(name: string): string {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0]?.toUpperCase() || "")
    .join("");
}

function CastAvatar({ name, photo }: { name: string; photo?: string | null }) {
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [photo]);
  if (photo && !failed) {
    return (
      <span className="cast-avatar has-photo">
        <img src={photo.startsWith("http") ? photo : assetUrl(photo)} alt="" loading="lazy" onError={() => setFailed(true)} />
      </span>
    );
  }
  return <span className="cast-avatar">{initials(name)}</span>;
}

function sourceLabel(source: string): string {
  switch (source) {
    case "jellyfin":
      return "Jellyfin (importado)";
    case "tmdb":
      return "TMDB";
    case "cinemeta":
      return "Cinemeta";
    case "tvmaze":
      return "TVmaze";
    case "local":
    case "none":
    case "":
      return "Archivo local (sin identificar)";
    default:
      return source;
  }
}

function DetailSkeleton() {
  return (
    <div className="page detail-page">
      <div className="detail-skeleton">
        <div className="skeleton skeleton-hero" />
        <div className="skeleton-lines">
          <div className="skeleton skeleton-line w40" />
          <div className="skeleton skeleton-line w70" />
          <div className="skeleton skeleton-line w55" />
        </div>
      </div>
    </div>
  );
}

function SeasonTabs({
  seasons,
  activeSeason,
  onSelect,
  className = "",
}: {
  seasons: Array<{ season: number; episodes: Episode[] }>;
  activeSeason: number;
  onSelect: (season: number) => void;
  className?: string;
}) {
  return (
    <div className={`season-tabs ${className}`} role="tablist" aria-label="Temporadas">
      {seasons.map((s) => (
        <button
          key={s.season}
          role="tab"
          aria-selected={activeSeason === s.season}
          className={activeSeason === s.season ? "active" : ""}
          onClick={() => onSelect(s.season)}
        >
          {s.season === 0 ? "Especiales" : `Temporada ${s.season}`}
          <span>{s.episodes.length}</span>
        </button>
      ))}
    </div>
  );
}

export function DetailView() {
  const { currentRoute, library, settings, goBack, playItem, notify, openDetail, replaceRoute } = useApp();
  const id = currentRoute.name === "detail" ? currentRoute.id : "";
  const summary = library.items.find((i) => i.id === id);
  const [detail, setDetail] = useState<MediaItem | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState("");
  const [selectedSeason, setSelectedSeason] = useState<number | null>(null);
  const [matchOpen, setMatchOpen] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const seasonInitialized = useRef<string>("");
  const episodesSectionRef = useRef<HTMLElement>(null);

  const loadDetail = useCallback(async () => {
    if (!id) return;
    try {
      const item = await api.getItemDetail(id);
      setDetail(item);
      setLoadError("");
    } catch (err) {
      setLoadError(String(err));
    } finally {
      setLoading(false);
    }
  }, [id]);

  useEffect(() => {
    setLoading(true);
    setDetail(null);
    setSelectedSeason(null);
    seasonInitialized.current = "";
    void loadDetail();
  }, [id, loadDetail]);

  // Recargar cuando cambian los metadatos/arte (p. ej. tras corregir la coincidencia).
  useEffect(() => {
    if (summary && detail && summary.artVersion !== (detail.metadataUpdatedAt ?? detail.addedAt)) {
      void loadDetail();
    }
  }, [summary?.artVersion]);

  const seasons = useMemo(() => {
    if (!detail) return [] as Array<{ season: number; episodes: Episode[] }>;
    const map = new Map<number, Episode[]>();
    for (const ep of detail.episodes) {
      const arr = map.get(ep.season) || [];
      arr.push(ep);
      map.set(ep.season, arr);
    }
    const list = Array.from(map.entries()).map(([season, episodes]) => ({
      season,
      episodes: [...episodes].sort((a, b) => a.episode - b.episode),
    }));
    list.sort((a, b) => {
      const sa = a.season === 0 ? 9999 : a.season;
      const sb = b.season === 0 ? 9999 : b.season;
      return sa - sb;
    });
    return list;
  }, [detail]);

  useEffect(() => {
    if (!detail || detail.kind !== "series" || !seasons.length) return;
    if (seasonInitialized.current === detail.id) return;
    const remembered = recallSeason(detail.id);
    const resume = findResumeEpisode(detail.episodes, library.progress);
    const fallback = resume?.episode.season ?? seasons[0].season;
    const target = remembered !== undefined && seasons.some((s) => s.season === remembered) ? remembered : fallback;
    setSelectedSeason(target);
    rememberSeason(detail.id, target);
    seasonInitialized.current = detail.id;
  }, [detail, seasons, library.progress]);

  if (loading) return <DetailSkeleton />;
  if (loadError || !detail) {
    return (
      <div className="page">
        <button className="btn btn-ghost detail-back" onClick={goBack}>
          <ArrowLeft size={16} /> Volver
        </button>
        <div className="empty-panel compact">
          <h2>No se pudo cargar el título</h2>
          <p>{loadError || "El título ya no está en la biblioteca."}</p>
        </div>
      </div>
    );
  }

  const isSeries = detail.kind === "series";
  const progress = library.progress;
  const movieEntry = !isSeries ? progress[detail.id] : null;
  const resume = isSeries ? findResumeEpisode(detail.episodes, progress) : null;
  const canPlay = !isSeries || detail.episodes.length > 0;
  const primaryLabel = isSeries
    ? resume
      ? `${resume.entry && !resume.entry.finished ? "Continuar" : "Reproducir"} ${episodeCode(resume.episode)}`
      : "Sin episodios"
    : movieEntry && !movieEntry.finished && movieEntry.position > 5
      ? "Continuar"
      : "Reproducir";
  const activeSeason = selectedSeason !== null && seasons.some((s) => s.season === selectedSeason) ? selectedSeason : seasons[0]?.season ?? 1;
  const episodes = seasons.find((s) => s.season === activeSeason)?.episodes ?? [];
  const backdropSrc = detail.backdrop || detail.poster;
  const resolution = formatResolution(detail.width, detail.height);
  const movieFileName = detail.filePath?.split(/[\\/]/).pop() || "";

  const handleOpenFolder = async () => {
    try {
      await api.openInExplorer(detail.filePath || detail.folderPath);
    } catch (err) {
      notify(String(err), "error");
    }
  };

  const toggleWatched = async (ep: Episode, watched: boolean) => {
    try {
      await api.setWatched(detail.id, ep.id, `${detail.title} · ${episodeCode(ep)} · ${ep.title}`, watched);
    } catch (err) {
      notify(String(err), "error");
    }
  };

  const toggleMovieWatched = async () => {
    const wasFinished = !!movieEntry?.finished;
    try {
      await api.setWatched(detail.id, null, detail.title, !wasFinished);
      notify(!wasFinished ? "Marcada como vista" : "Marcada como no vista", "success");
    } catch (err) {
      notify(String(err), "error");
    }
  };

  const selectSeason = (season: number, scrollToEpisodes = false) => {
    setSelectedSeason(season);
    rememberSeason(detail.id, season);
    if (scrollToEpisodes) {
      // Desde el selector inferior: llevar la lista de episodios al inicio para ver
      // la nueva temporada desde su primer episodio.
      window.requestAnimationFrame(() => {
        episodesSectionRef.current?.scrollIntoView({
          behavior: settings.appearance.reduceMotion ? "auto" : "smooth",
          block: "start",
        });
      });
    }
  };

  return (
    <div className="page detail-page">
      <button className="btn btn-ghost detail-back" onClick={goBack}>
        <ArrowLeft size={16} /> Volver
      </button>

      <section className="detail-hero">
        <div className="detail-backdrop">
          {settings.appearance.showBackdrops && (
            <SmartImage
              src={backdropSrc}
              version={detail.metadataUpdatedAt ?? detail.addedAt}
              alt=""
              className="detail-backdrop-img"
              eager
              fallback={<PosterFallback title={detail.title} kind={detail.kind} subtle />}
            />
          )}
          <div className="detail-backdrop-gradient" />
        </div>
        <div className="detail-hero-content">
          <div className="detail-poster">
            <SmartImage
              src={detail.poster}
              version={detail.metadataUpdatedAt ?? detail.addedAt}
              alt={`Póster de ${detail.title}`}
              className="poster-img"
              eager
              fallback={<PosterFallback title={detail.title} kind={detail.kind} />}
            />
          </div>
          <div className="detail-main">
            <div className="hero-eyebrow">
              <span className="pill pill-accent">
                {isSeries ? <Tv size={12} /> : <Film size={12} />} {isSeries ? "Serie" : "Película"}
              </span>
              {detail.year ? <span className="hero-meta-text">{detail.year}</span> : null}
              {!isSeries && detail.runtimeMin ? (
                <span className="hero-meta-text">
                  <Clock size={12} /> {formatRuntime(detail.runtimeMin)}
                </span>
              ) : null}
              {isSeries && detail.episodes.length > 0 ? (
                <span className="hero-meta-text">
                  {seasonCountOf(detail)} {seasonCountOf(detail) === 1 ? "temporada" : "temporadas"} · {detail.episodes.length} episodios
                </span>
              ) : null}
              {detail.contentRating ? <span className="age-chip">{detail.contentRating}</span> : null}
              {resolution ? <span className="resolution-chip">{resolution}</span> : null}
              {detail.rating ? (
                <span className="hero-rating" title="Calificación de la comunidad">
                  <Star size={13} fill="currentColor" /> {formatRating(detail.rating)}
                </span>
              ) : null}
            </div>
            <h1 className="detail-title">{detail.title}</h1>
            {detail.originalTitle && detail.originalTitle.toLowerCase() !== detail.title.toLowerCase() && (
              <p className="detail-original">{detail.originalTitle}</p>
            )}
            {detail.tagline && <p className="detail-tagline">«{detail.tagline}»</p>}
            {detail.genres.length > 0 && (
              <div className="hero-genres">
                {detail.genres.map((g) => (
                  <span key={g} className="genre-chip">
                    {g}
                  </span>
                ))}
              </div>
            )}
            {detail.overview && <p className="detail-overview">{detail.overview}</p>}
            <div className="detail-actions">
              <button
                className="btn btn-primary btn-lg"
                disabled={!canPlay}
                onClick={() => playItem(detail.id, resume ? { episodeId: resume.episode.id } : undefined)}
              >
                <Play size={17} fill="currentColor" /> {primaryLabel}
              </button>
              {resume?.entry && !resume.entry.finished && resume.entry.position > 5 && (
                <button
                  className="btn btn-glass"
                  onClick={() => playItem(detail.id, { episodeId: resume.episode.id, fromStart: true })}
                  title="Comenzar este episodio desde el inicio"
                >
                  Desde el inicio
                </button>
              )}
              {!isSeries && movieEntry && !movieEntry.finished && movieEntry.position > 5 && (
                <button className="btn btn-glass" onClick={() => playItem(detail.id, { fromStart: true })} title="Ver la película desde el principio">
                  Desde el inicio
                </button>
              )}
              {!isSeries && (
                <button
                  className={`btn btn-glass btn-lg detail-watched-btn ${movieEntry?.finished ? "is-watched" : ""}`}
                  onClick={toggleMovieWatched}
                  title="Alternar vista"
                  aria-pressed={!!movieEntry?.finished}
                >
                  {movieEntry?.finished ? <CheckCircle2 size={19} /> : <Circle size={19} />}
                  {movieEntry?.finished ? "Vista" : "Marcar vista"}
                </button>
              )}
              <button className="btn btn-glass" onClick={() => setMatchOpen(true)} title="Buscar y corregir metadatos en internet">
                <PencilLine size={15} /> Corregir metadatos
              </button>
              <button className="btn btn-icon-glass" onClick={handleOpenFolder} title="Abrir ubicación en el Explorador" aria-label="Abrir carpeta">
                <FolderOpen size={17} />
              </button>
              <ActionMenu
                buttonClassName="btn btn-icon-glass"
                className="detail-more-btn"
                label="Más opciones del título"
                actions={[
                  {
                    label: "Borrar del disco…",
                    icon: <Bin size={16} />,
                    danger: true,
                    onClick: () => setDeleteOpen(true),
                  },
                ]}
              />
            </div>
          </div>
        </div>
      </section>

      <div className="detail-columns">
        <div className="detail-left">
          {isSeries && (
            <section className="detail-section" ref={episodesSectionRef}>
              <div className="detail-section-head">
                <h2>
                  <ListVideo size={18} /> Episodios
                </h2>
                {seasons.length > 0 && (
                  <SeasonTabs seasons={seasons} activeSeason={activeSeason} onSelect={(season) => selectSeason(season)} />
                )}
              </div>
              {episodes.length === 0 ? (
                <div className="inline-empty">
                  <ListVideo size={22} />
                  <div>
                    <strong>Sin episodios locales</strong>
                    <p>MoHov tiene la ficha de esta serie, pero no encontró archivos de video en su carpeta. Cuando agregues episodios y vuelvas a escanear aparecerán aquí.</p>
                  </div>
                </div>
              ) : (
                <div className="episode-list">
                  {episodes.map((ep) => {
                    const entry: ProgressEntry | undefined = progress[episodeProgressKey(ep)];
                    const watched = !!entry?.finished;
                    const pct = progressPercent(entry);
                    return (
                      <div key={ep.id} className={`episode-row ${watched ? "watched" : ""}`}>
                        <button className="episode-main-btn" onClick={() => playItem(detail.id, { episodeId: ep.id })} title={`Reproducir ${episodeCode(ep)}`}>
                          <div className="episode-thumb-wrap">
                            <EpisodeThumb episode={ep} seriesTitle={detail.title} mediaId={detail.id} />
                            <span className="episode-thumb-play">
                              <Play size={16} fill="currentColor" />
                            </span>
                            {entry && !watched && pct > 0 && (
                              <div className="card-progress">
                                <i style={{ width: `${pct}%` }} />
                              </div>
                            )}
                          </div>
                          <div className="episode-info">
                            <div className="episode-title-row">
                              <span className="episode-code">{episodeCode(ep)}</span>
                              <h4>{ep.title}</h4>
                              {watched && (
                                <span className="watched-chip">
                                  <Check size={11} /> Vista
                                </span>
                              )}
                            </div>
                            <p className="episode-overview">{ep.overview || "Sin sinopsis disponible para este episodio."}</p>
                            <div className="episode-meta">
                              {ep.runtimeMin ? <span>{formatRuntime(ep.runtimeMin)}</span> : null}
                              {ep.rating ? (
                                <span>
                                  <Star size={11} fill="currentColor" /> {formatRating(ep.rating)}
                                </span>
                              ) : null}
                              {entry && !watched && entry.position > 5 ? <span className="episode-resume">Minuto {Math.floor(entry.position / 60)}</span> : null}
                            </div>
                          </div>
                        </button>
                        <button
                          className={`icon-btn episode-check ${watched ? "is-watched" : ""}`}
                          onClick={() => toggleWatched(ep, !watched)}
                          title={watched ? "Marcar como no vista" : "Marcar como vista"}
                          aria-label={watched ? `Marcar ${ep.title} como no vista` : `Marcar ${ep.title} como vista`}
                          aria-pressed={watched}
                        >
                          {watched ? <CheckCircle2 size={26} /> : <Circle size={26} />}
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}
              {seasons.length > 0 && (
                <div className="season-tabs-bottom-wrap">
                  <span className="season-tabs-bottom-label">Temporadas</span>
                  <SeasonTabs
                    seasons={seasons}
                    activeSeason={activeSeason}
                    onSelect={(season) => selectSeason(season, true)}
                    className="season-tabs-bottom"
                  />
                </div>
              )}
            </section>
          )}

          {detail.cast.length > 0 && (
            <section className="detail-section">
              <div className="detail-section-head">
                <h2>Reparto</h2>
              </div>
              <div className="cast-grid">
                {detail.cast.slice(0, 12).map((member, idx) => (
                  <div className="cast-card" key={`${member.name}-${idx}`}>
                    <CastAvatar name={member.name} photo={member.photo} />
                    <div>
                      <strong>{member.name}</strong>
                      {member.role && <span>{member.role}</span>}
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}

          {!isSeries && (
            <section className="detail-section">
              <div className="detail-section-head">
                <h2>Sinopsis</h2>
              </div>
              <p className="detail-synopsis">{detail.overview || "Todavía no hay una sinopsis para este título. Puedes usar «Corregir metadatos» para buscar su ficha en línea."}</p>
            </section>
          )}
        </div>

        <aside className="detail-right">
          <div className="facts-card">
            <h3>Ficha técnica</h3>
            <dl>
              <div>
                <dt>Tipo</dt>
                <dd>{isSeries ? "Serie" : "Película"}</dd>
              </div>
              {detail.year ? (
                <div>
                  <dt>Año</dt>
                  <dd>{detail.year}</dd>
                </div>
              ) : null}
              {isSeries ? (
                <>
                  <div>
                    <dt>Temporadas</dt>
                    <dd>{seasonCountOf(detail)}</dd>
                  </div>
                  <div>
                    <dt>Episodios</dt>
                    <dd>{detail.episodes.length}</dd>
                  </div>
                </>
              ) : (
                <>
                  {detail.runtimeMin ? (
                    <div>
                      <dt>Duración</dt>
                      <dd>{formatRuntime(detail.runtimeMin)}</dd>
                    </div>
                  ) : null}
                  {resolution ? (
                    <div>
                      <dt>Resolución</dt>
                      <dd>
                        {resolution}
                        {detail.width && detail.height ? <small>{detail.width}×{detail.height}</small> : null}
                      </dd>
                    </div>
                  ) : null}
                  {detail.videoCodec ? (
                    <div>
                      <dt>Video</dt>
                      <dd>{detail.videoCodec.toUpperCase()}</dd>
                    </div>
                  ) : null}
                  {detail.audioCodec ? (
                    <div>
                      <dt>Audio</dt>
                      <dd>{detail.audioCodec.toUpperCase()}</dd>
                    </div>
                  ) : null}
                  {detail.fileSize ? (
                    <div>
                      <dt>Archivo</dt>
                      <dd>{formatBytes(detail.fileSize)}</dd>
                    </div>
                  ) : null}
                </>
              )}
              {detail.directors.length > 0 && (
                <div>
                  <dt>{isSeries ? "Creadores" : "Dirección"}</dt>
                  <dd>{detail.directors.join(", ")}</dd>
                </div>
              )}
              {detail.studios.length > 0 && (
                <div>
                  <dt>Estudios</dt>
                  <dd>{detail.studios.slice(0, 3).join(", ")}</dd>
                </div>
              )}
              {detail.contentRating ? (
                <div>
                  <dt>Clasificación</dt>
                  <dd>{detail.contentRating}</dd>
                </div>
              ) : null}
              <div>
                <dt>Metadatos</dt>
                <dd>{sourceLabel(detail.metadataSource)}</dd>
              </div>
              {detail.providerIds.imdb ? (
                <div>
                  <dt>IMDb</dt>
                  <dd className="mono">{detail.providerIds.imdb}</dd>
                </div>
              ) : null}
              {detail.providerIds.tmdb ? (
                <div>
                  <dt>TMDB</dt>
                  <dd className="mono">{detail.providerIds.tmdb}</dd>
                </div>
              ) : null}
            </dl>
            {!isSeries && movieFileName && (
              <div className="file-path-box" title={detail.filePath || ""}>
                <span>Archivo</span>
                <code>{movieFileName}</code>
              </div>
            )}
            {detail.folderPath && (
              <div className="file-path-box" title={detail.folderPath}>
                <span>Carpeta</span>
                <code>{detail.folderPath}</code>
              </div>
            )}
          </div>
        </aside>
      </div>

      <MatchModal
        open={matchOpen}
        detail={detail}
        onClose={() => setMatchOpen(false)}
        onApplied={async () => {
          setMatchOpen(false);
          await loadDetail();
        }}
        notify={notify}
      />

      <DeleteMediaDialog
        target={
          deleteOpen
            ? {
                id: detail.id,
                title: detail.title,
                kind: detail.kind,
                folderPath: detail.folderPath,
                filePath: detail.filePath,
                episodeCount: detail.episodes.length,
                sizeBytes: detail.fileSize,
              }
            : null
        }
        onClose={() => setDeleteOpen(false)}
        onDeleted={() => replaceRoute({ name: "home" })}
      />
    </div>
  );
}

function MatchModal({
  open,
  detail: target,
  onClose,
  onApplied,
  notify: notifyFn,
}: {
  open: boolean;
  detail: MediaItem;
  onClose: () => void;
  onApplied: () => Promise<void>;
  notify: (text: string, kind?: "info" | "success" | "error") => void;
}) {
  const [q, setQ] = useState(target.title);
  const [results, setResults] = useState<OnlineSearchResult[]>([]);
  const [searching, setSearching] = useState(false);
  const [error, setError] = useState("");
  const [applyingId, setApplyingId] = useState<string | null>(null);
  const kindFilter = target.kind === "movie" ? "movie" : "series";

  const runSearch = useCallback(
    async (query: string) => {
      const text = query.trim();
      if (!text) return;
      setSearching(true);
      setError("");
      try {
        const res = await api.searchOnline(text, kindFilter);
        setResults(res);
      } catch (err) {
        setError(String(err));
        setResults([]);
      } finally {
        setSearching(false);
      }
    },
    [kindFilter],
  );

  useEffect(() => {
    if (!open) return;
    setQ(target.title);
    setResults([]);
    setError("");
    void runSearch(target.title);
  }, [open, target.id, target.title, runSearch]);

  const apply = async (res: OnlineSearchResult) => {
    setApplyingId(`${res.kind}-${res.id}`);
    try {
      await api.applyOnlineMatch(target.id, res.id, res.kind);
      notifyFn(`Metadatos e imágenes de «${res.title}» aplicados`, "success");
      await onApplied();
    } catch (err) {
      notifyFn(String(err), "error");
    } finally {
      setApplyingId(null);
    }
  };

  return (
    <Modal
      open={open}
      onClose={onClose}
      size="wide"
      title="Corregir metadatos"
      subtitle={`Busca la ficha correcta para «${target.title}» (${target.kind === "series" ? "serie" : "película"})`}
    >
      <div className="match-search-row">
        <div className="field-search grow">
          <Search size={15} />
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void runSearch(q);
            }}
            placeholder="Título original o en español…"
            autoFocus
          />
        </div>
        <button className="btn btn-primary" onClick={() => void runSearch(q)} disabled={searching || !q.trim()}>
          {searching ? "Buscando…" : "Buscar"}
        </button>
      </div>
      <p className="match-hint">
        Se descargarán la sinopsis, reparto, géneros e imágenes del resultado elegido. Si añades una clave de TMDB en Configuración, MoHov intentará obtener primero la ficha en español.
      </p>
      {error && <div className="inline-error">{error}</div>}
      {!searching && !error && results.length === 0 && <p className="muted-line">Sin resultados. Prueba con el título original.</p>}
      <div className="match-results">
        {results.map((res) => {
          const busy = applyingId === `${res.kind}-${res.id}`;
          return (
            <button key={`${res.kind}-${res.id}`} className="match-result" onClick={() => void apply(res)} disabled={!!applyingId}>
              <div className="match-poster">
                <SmartImage
                  src={res.poster}
                  alt={`Póster de ${res.title}`}
                  className="poster-img"
                  fallback={<PosterFallback title={res.title} kind={res.kind === "series" ? "series" : "movie"} subtle />}
                />
              </div>
              <div className="match-copy">
                <strong>{res.title}</strong>
                <span>
                  {[res.year, res.kind === "series" ? "Serie" : "Película"].filter(Boolean).join(" · ")}
                </span>
              </div>
              <span className="match-apply">{busy ? "Aplicando…" : "Usar"}</span>
            </button>
          );
        })}
      </div>
    </Modal>
  );
}

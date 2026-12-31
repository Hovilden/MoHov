import { useEffect, useMemo, useRef, useState } from "react";
import { Clapperboard, Globe as Globe2, Play, Search, Star, Tv, X } from "@keyline-icons/react";
import { useApp } from "../AppContext";
import { api } from "../lib/api";
import { SmartImage } from "../components/Artwork";
import { Modal } from "../components/Modal";
import { PosterCard, PosterFallback } from "../components/PosterCard";
import { formatRating, formatRuntime, latestUnfinishedForMedia, mediaCountLabel } from "../lib/format";
import { allGenres, searchLocal } from "../lib/search";
import type { OnlineDetail, OnlineSearchResult } from "../lib/types";

export function SearchView() {
  const { library, settings, currentRoute, openDetail, navigate } = useApp();
  const routeQuery = currentRoute.name === "search" ? currentRoute.query ?? "" : "";
  const [query, setQuery] = useState(routeQuery);
  const [kind, setKind] = useState<"all" | "movie" | "series">("all");
  const [onlineEnabled, setOnlineEnabled] = useState(true);
  const [online, setOnline] = useState<OnlineSearchResult[]>([]);
  const [onlineLoading, setOnlineLoading] = useState(false);
  const [onlineError, setOnlineError] = useState("");
  const [selectedOnline, setSelectedOnline] = useState<OnlineSearchResult | null>(null);
  const [onlineDetail, setOnlineDetail] = useState<OnlineDetail | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const requestSeq = useRef(0);

  useEffect(() => {
    setQuery(routeQuery);
    if (routeQuery) inputRef.current?.focus();
  }, [routeQuery]);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const localResults = useMemo(
    () => (query.trim() ? searchLocal(library.items, query, { kind }) : []),
    [library.items, query, kind],
  );

  const genres = useMemo(() => allGenres(library.items).slice(0, 10), [library.items]);
  const topRated = useMemo(
    () =>
      library.items
        .filter((i) => (i.rating ?? 0) > 0)
        .sort((a, b) => (b.rating ?? 0) - (a.rating ?? 0))
        .slice(0, 6),
    [library.items],
  );

  useEffect(() => {
    const q = query.trim();
    const seq = ++requestSeq.current;
    if (!onlineEnabled || q.length < 2) {
      setOnline([]);
      setOnlineLoading(false);
      setOnlineError("");
      return;
    }
    setOnlineLoading(true);
    setOnlineError("");
    const timer = window.setTimeout(() => {
      api
        .searchOnline(q, kind === "all" ? null : kind)
        .then((res) => {
          if (requestSeq.current !== seq) return;
          setOnline(res);
          setOnlineLoading(false);
        })
        .catch((err) => {
          if (requestSeq.current !== seq) return;
          setOnline([]);
          setOnlineError(String(err));
          setOnlineLoading(false);
        });
    }, 550);
    return () => window.clearTimeout(timer);
  }, [query, kind, onlineEnabled]);

  const openOnlineDetail = (res: OnlineSearchResult) => {
    setSelectedOnline(res);
    setOnlineDetail(null);
    setDetailLoading(true);
    api
      .getOnlineDetail(res.id, res.kind)
      .then((d) => setOnlineDetail(d))
      .catch(() => setOnlineDetail(null))
      .finally(() => setDetailLoading(false));
  };

  const hasQuery = query.trim().length > 0;
  const total = localResults.length + (onlineEnabled ? online.length : 0);

  return (
    <div className="page search-page">
      <div className="search-hero">
        <div className="search-box">
          <Search size={20} />
          <input
            ref={inputRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Busca una película, serie, género o año…"
            aria-label="Buscar"
            spellCheck={false}
          />
          {query && (
            <button className="icon-btn" onClick={() => setQuery("")} aria-label="Limpiar búsqueda">
              <X size={16} />
            </button>
          )}
        </div>
        <div className="search-filters">
          <div className="segmented">
            <button className={kind === "all" ? "active" : ""} onClick={() => setKind("all")}>
              Todo
            </button>
            <button className={kind === "movie" ? "active" : ""} onClick={() => setKind("movie")}>
              Películas
            </button>
            <button className={kind === "series" ? "active" : ""} onClick={() => setKind("series")}>
              Series
            </button>
          </div>
          <button
            className={`online-toggle ${onlineEnabled ? "on" : ""}`}
            onClick={() => setOnlineEnabled((v) => !v)}
            aria-pressed={onlineEnabled}
            title="Consultar catálogos públicos en línea (Cinemeta) además de tu biblioteca"
          >
            <Globe2 size={14} />
            <span>Buscar también en línea</span>
            <i className="mini-switch">
              <b />
            </i>
          </button>
        </div>
      </div>

      {!hasQuery && (
        <div className="search-suggestions">
          {genres.length > 0 && (
            <section className="suggestion-block">
              <h3>Explora por género</h3>
              <div className="chip-wrap">
                {genres.map((g) => (
                  <button key={g} className="genre-chip clickable" onClick={() => setQuery(g)}>
                    {g}
                  </button>
                ))}
              </div>
            </section>
          )}
          {topRated.length > 0 && (
            <section className="rail-section">
              <div className="rail-head">
                <div>
                  <h2>Mejor valoradas de tu biblioteca</h2>
                  <p>Escribe arriba para buscar por título, género, año o sinopsis</p>
                </div>
              </div>
              <div className="poster-grid compact-grid">
                {topRated.map((item) => (
                  <PosterCard
                    key={item.id}
                    item={item}
                    progress={latestUnfinishedForMedia(library.progress, item.id)}
                    showRating={settings.appearance.showRatings}
                    onOpen={openDetail}
                  />
                ))}
              </div>
            </section>
          )}
          {!library.items.length && (
            <div className="empty-panel compact">
              <div className="empty-art">
                <Search size={28} />
              </div>
              <h2>Tu biblioteca aún está vacía</h2>
              <p>Añade carpetas en Configuración → Biblioteca para buscar en tus propios archivos.</p>
              <div className="empty-actions">
                <button className="btn btn-primary" onClick={() => navigate({ name: "settings", tab: "library" })}>
                  Añadir carpetas
                </button>
              </div>
            </div>
          )}
        </div>
      )}

      {hasQuery && (
        <>
          <div className="search-status">
            {total === 0 && !onlineLoading ? (
              <span>Sin resultados para «{query.trim()}»</span>
            ) : (
              <span>
                {localResults.length} en tu biblioteca
                {onlineEnabled ? ` · ${onlineLoading ? "buscando en línea…" : `${online.length} en línea`}` : ""}
              </span>
            )}
          </div>

          {localResults.length > 0 && (
            <section className="search-section">
              <div className="section-heading">
                <h2>En tu biblioteca</h2>
                <span className="count-pill">{localResults.length}</span>
              </div>
              <div className="poster-grid">
                {localResults.map((item, idx) => (
                  <PosterCard
                    key={item.id}
                    item={item}
                    progress={latestUnfinishedForMedia(library.progress, item.id)}
                    showRating={settings.appearance.showRatings}
                    onOpen={openDetail}
                    eager={idx < 8}
                  />
                ))}
              </div>
            </section>
          )}

          {onlineEnabled && (
            <section className="search-section">
              <div className="section-heading">
                <h2>
                  <Globe2 size={17} /> En catálogos en línea
                </h2>
                {onlineLoading ? <span className="count-pill">Buscando…</span> : <span className="count-pill">{online.length}</span>}
                <span className="section-note">Cinemeta · metadatos generales</span>
              </div>
              {onlineError && <div className="inline-error">{onlineError}</div>}
              {!onlineLoading && !onlineError && online.length === 0 && (
                <p className="muted-line">No se encontraron títulos en línea para «{query.trim()}».</p>
              )}
              {onlineLoading && online.length === 0 && (
                <div className="online-skeletons">
                  {Array.from({ length: 6 }).map((_, i) => (
                    <div key={i} className="skeleton-poster" />
                  ))}
                </div>
              )}
              {online.length > 0 && (
                <div className="poster-grid online-grid">
                  {online.map((res) => (
                    <button key={`${res.kind}-${res.id}`} className="poster-card online-card" onClick={() => openOnlineDetail(res)} title={`${res.title} (${res.year || "—"})`}>
                      <div className="poster-art">
                        <SmartImage
                          src={res.poster}
                          alt={`Póster de ${res.title}`}
                          className="poster-img"
                          fallback={<PosterFallback title={res.title} kind={res.kind === "series" ? "series" : "movie"} />}
                        />
                        <div className="poster-shade" />
                        <span className="poster-kind-chip">{res.kind === "series" ? "Serie" : "Película"}</span>
                        <span className="online-badge">
                          <Globe2 size={11} /> En línea
                        </span>
                        <span className="poster-hover-play" aria-hidden="true">
                          <Search size={18} />
                        </span>
                      </div>
                      <div className="poster-info">
                        <span className="poster-title">{res.title}</span>
                        <span className="poster-meta">{[res.year, res.kind === "series" ? "Serie" : "Película"].filter(Boolean).join(" · ")}</span>
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </section>
          )}
        </>
      )}

      <Modal
        open={!!selectedOnline}
        onClose={() => setSelectedOnline(null)}
        size="wide"
        title={onlineDetail?.title || selectedOnline?.title || "Detalle en línea"}
        subtitle={
          onlineDetail
            ? [onlineDetail.year, onlineDetail.kind === "series" ? "Serie" : "Película", formatRuntime(onlineDetail.runtimeMin)].filter(Boolean).join(" · ")
            : selectedOnline
              ? [selectedOnline.year, selectedOnline.kind === "series" ? "Serie" : "Película"].filter(Boolean).join(" · ")
              : undefined
        }
      >
        {detailLoading ? (
          <div className="online-detail-loading">
            <div className="spinner" />
            <span>Cargando ficha…</span>
          </div>
        ) : onlineDetail ? (
          <div className="online-detail">
            <div className="online-detail-backdrop">
              <SmartImage
                src={onlineDetail.backdrop}
                alt=""
                className="online-detail-bg"
                fallback={<PosterFallback title={onlineDetail.title} kind={onlineDetail.kind === "series" ? "series" : "movie"} subtle />}
              />
              <div className="online-detail-scrim" />
            </div>
            <div className="online-detail-body">
              <div className="online-detail-poster">
                <SmartImage
                  src={onlineDetail.poster}
                  alt={`Póster de ${onlineDetail.title}`}
                  className="poster-img"
                  fallback={<PosterFallback title={onlineDetail.title} kind={onlineDetail.kind === "series" ? "series" : "movie"} />}
                />
              </div>
              <div className="online-detail-info">
                <div className="online-detail-chips">
                  <span className="pill pill-accent">
                    {onlineDetail.kind === "series" ? <Tv size={12} /> : <Clapperboard size={12} />} {onlineDetail.kind === "series" ? "Serie" : "Película"}
                  </span>
                  {onlineDetail.rating ? (
                    <span className="rating-inline">
                      <Star size={13} fill="currentColor" /> {formatRating(onlineDetail.rating)}
                    </span>
                  ) : null}
                  {onlineDetail.genres.map((g) => (
                    <span key={g} className="genre-chip">
                      {g}
                    </span>
                  ))}
                </div>
                <p className="online-detail-overview">{onlineDetail.overview || "Sin sinopsis disponible."}</p>
                {onlineDetail.cast.length > 0 && (
                  <div className="detail-fact">
                    <span>Reparto</span>
                    <p>{onlineDetail.cast.slice(0, 8).join(", ")}</p>
                  </div>
                )}
                <p className="online-disclaimer">
                  Información pública de Cinemeta. Para descargar metadatos en español e imágenes en tu biblioteca, usa «Corregir metadatos» dentro de un título local o añade una clave de TMDB en Configuración.
                </p>
              </div>
            </div>
          </div>
        ) : (
          <div className="inline-error">No se pudo cargar la ficha en línea.</div>
        )}
      </Modal>
    </div>
  );
}


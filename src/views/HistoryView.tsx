import { useMemo, useRef, useState } from "react";
import { Bin, CircleCheck, Clock, History, Play, Plus, Search, Star } from "@keyline-icons/react";
import { useApp } from "../AppContext";
import { api } from "../lib/api";
import { Modal } from "../components/Modal";
import { SmartImage } from "../components/Artwork";
import { PosterFallback } from "../components/PosterCard";
import { StarRating } from "../components/StarRating";
import { formatBytes, formatStars } from "../lib/format";
import type { HistoryEntry, OnlineSearchResult } from "../lib/types";

type Filter = "all" | "watched" | "unwatched" | "deleted";

export function HistoryView() {
  const { library, openDetail, notify } = useApp();
  const [filter, setFilter] = useState<Filter>("all");
  const [removeTarget, setRemoveTarget] = useState<HistoryEntry | null>(null);
  const [removing, setRemoving] = useState(false);

  // ── Añadir película al historial mediante búsqueda web ──
  const [addOpen, setAddOpen] = useState(false);
  const [addQuery, setAddQuery] = useState("");
  const [addResults, setAddResults] = useState<OnlineSearchResult[]>([]);
  const [addSearching, setAddSearching] = useState(false);
  const [addSearched, setAddSearched] = useState(false);
  const [addSearchError, setAddSearchError] = useState("");
  const [addSelected, setAddSelected] = useState<OnlineSearchResult | null>(null);
  const [addAddingId, setAddAddingId] = useState<string | null>(null);
  const [addEntry, setAddEntry] = useState<HistoryEntry | null>(null);
  const [addRating, setAddRating] = useState<number | null>(null);
  const [addError, setAddError] = useState("");
  const searchSeq = useRef(0);

  const history = library.history;
  const counts = useMemo(
    () => ({
      all: history.length,
      watched: history.filter((h) => h.watched).length,
      unwatched: history.filter((h) => !h.watched).length,
      deleted: history.filter((h) => h.deleted).length,
    }),
    [history],
  );
  const entries = useMemo(() => {
    switch (filter) {
      case "watched":
        return history.filter((h) => h.watched);
      case "unwatched":
        return history.filter((h) => !h.watched);
      case "deleted":
        return history.filter((h) => h.deleted);
      default:
        return history;
    }
  }, [history, filter]);

  const rate = (id: string, season: number | null, rating: number) => {
    api.rateMedia(id, season, rating).catch((err) => notify(String(err), "error"));
  };

  const confirmRemove = async () => {
    if (!removeTarget || removing) return;
    setRemoving(true);
    try {
      await api.removeHistoryEntry(removeTarget.id);
      notify(`«${removeTarget.title}» se quitó del historial`, "success");
      setRemoveTarget(null);
    } catch (err) {
      notify(String(err), "error");
    } finally {
      setRemoving(false);
    }
  };

  const openAdd = () => {
    searchSeq.current++;
    setAddQuery("");
    setAddResults([]);
    setAddSearching(false);
    setAddSearched(false);
    setAddSearchError("");
    setAddSelected(null);
    setAddAddingId(null);
    setAddEntry(null);
    setAddRating(null);
    setAddError("");
    setAddOpen(true);
  };

  const resetAddPick = () => {
    setAddSelected(null);
    setAddAddingId(null);
    setAddEntry(null);
    setAddRating(null);
    setAddError("");
  };

  const runOnlineSearch = async () => {
    const q = addQuery.trim();
    if (q.length < 2) {
      setAddSearchError("Escribe al menos 2 letras para buscar una película.");
      setAddResults([]);
      setAddSearched(false);
      return;
    }
    const seq = ++searchSeq.current;
    setAddSearching(true);
    setAddSearchError("");
    setAddSelected(null);
    setAddEntry(null);
    setAddRating(null);
    setAddError("");
    try {
      const res = await api.searchOnline(q, "movie");
      if (searchSeq.current !== seq) return;
      setAddResults(res.filter((r) => r.kind === "movie"));
      setAddSearched(true);
    } catch (err) {
      if (searchSeq.current !== seq) return;
      setAddResults([]);
      setAddSearched(true);
      setAddSearchError(String(err));
    } finally {
      if (searchSeq.current === seq) setAddSearching(false);
    }
  };

  const pickOnlineResult = async (res: OnlineSearchResult) => {
    if (addAddingId) return;
    setAddSelected(res);
    setAddEntry(null);
    setAddRating(null);
    setAddError("");
    setAddAddingId(res.id);
    try {
      // El backend consulta la ficha en Cinemeta, descarga el póster a la caché
      // del historial y crea la ficha (sin duplicarla si ya existía).
      const payload = await api.addOnlineHistory(res.id, res.kind, null);
      const resYear = res.year ? Number(res.year) : null;
      const entry =
        payload.history.find((h) => h.title === res.title && (resYear === null || h.year === resYear)) ||
        payload.history.find((h) => h.title === res.title) ||
        null;
      if (!entry) throw new Error("No se encontró la ficha añadida en el historial.");
      setAddEntry(entry);
      setAddRating(entry.rating ?? null);
      notify(entry.poster ? `«${entry.title}» se añadió con su póster` : `«${entry.title}» se añadió al historial`, "success");
    } catch (err) {
      setAddError(String(err));
    } finally {
      setAddAddingId(null);
    }
  };

  const rateAdded = (value: number) => {
    if (!addEntry) return;
    const previous = addRating;
    setAddRating(value);
    api
      .rateMedia(addEntry.id, null, value)
      .then((payload) => {
        const updated = payload.history.find((h) => h.id === addEntry.id);
        if (updated) setAddEntry(updated);
      })
      .catch((err) => {
        setAddRating(previous);
        notify(String(err), "error");
      });
  };

  return (
    <div className="page history-page">
      <section className="history-overview">
        <div className="history-overview-copy">
          <span className="history-kicker">Tu registro personal</span>
          <h2>Historial de vistos</h2>
          <p>
            Una ficha por título, con una sola imagen y su calificación de 0 a 10 estrellas. Las series se resumen por temporadas, nunca por episodios. Si borras un
            título del disco, su recuerdo se queda aquí como <strong>Visto</strong> o <strong>No visto</strong>, y también puedes añadir películas buscándolas en el
            catálogo en línea.
          </p>
        </div>
        <div className="history-stats">
          <div>
            <History size={18} />
            <strong>{counts.all}</strong>
            <span>En el historial</span>
          </div>
          <div>
            <Star size={18} />
            <strong>{counts.watched}</strong>
            <span>Vistos</span>
          </div>
          <div>
            <Clock size={18} />
            <strong>{counts.unwatched}</strong>
            <span>No vistos</span>
          </div>
          <div>
            <Bin size={18} />
            <strong>{counts.deleted}</strong>
            <span>Eliminados</span>
          </div>
        </div>
      </section>

      <div className="history-toolbar">
        <div className="segmented history-tabs" role="tablist" aria-label="Filtrar historial">
          {(
            [
              ["all", "Todos"],
              ["watched", "Vistos"],
              ["unwatched", "No vistos"],
              ["deleted", "Eliminados"],
            ] as Array<[Filter, string]>
          ).map(([key, label]) => (
            <button key={key} className={filter === key ? "active" : ""} onClick={() => setFilter(key)} role="tab" aria-selected={filter === key}>
              {label} <span className="tab-count">{counts[key]}</span>
            </button>
          ))}
        </div>
        <div className="history-toolbar-right">
          <span className="history-count">
            {entries.length} {entries.length === 1 ? "título" : "títulos"}
          </span>
          <button className="btn btn-primary btn-sm history-add-btn" onClick={openAdd} title="Buscar una película en el catálogo en línea y añadirla al historial">
            <Plus size={15} /> Añadir película
          </button>
        </div>
      </div>

      {entries.length === 0 ? (
        <div className="empty-panel compact history-empty">
          <div className="empty-art">
            <History size={30} />
          </div>
          <h2>{history.length === 0 ? "Tu historial está esperando la primera película" : "No hay títulos con este filtro"}</h2>
          <p>
            {history.length === 0
              ? "Cuando termines una película podrás calificarla de 0 a 10 estrellas y quedará aquí. Si borras un título de tu biblioteca, su ficha y su imagen permanecen en este historial."
              : "Prueba con otro filtro para ver el resto de tu historial."}
          </p>
          {history.length === 0 && (
            <div className="empty-actions">
              <button className="btn btn-primary" onClick={openAdd}>
                <Plus size={16} /> Añadir película al historial
              </button>
            </div>
          )}
        </div>
      ) : (
        <div className="history-grid">
          {entries.map((entry) => {
            const isSeries = entry.kind === "series";
            const watchedSeasons = entry.seasons.filter((s) => s.watched).length;
            const isManual = !!entry.manual;
            return (
              <article key={entry.id} className={`history-card ${entry.deleted ? "is-deleted" : ""} ${isManual ? "is-manual" : ""}`}>
                <div className="history-poster">
                  <SmartImage
                    src={entry.poster}
                    version={entry.updatedAt}
                    alt={`Póster de ${entry.title}`}
                    className="poster-img"
                    fallback={<PosterFallback title={entry.title} kind={entry.kind} />}
                  />
                  {entry.deleted && <span className="history-deleted-tag">{isManual ? "Añadida" : "Eliminado"}</span>}
                </div>
                <div className="history-info">
                  <div className="history-title-row">
                    <h3>{entry.title}</h3>
                    <span className={`history-status ${entry.watched ? "is-watched" : "is-unwatched"}`}>
                      {entry.watched ? <CircleCheck size={13} /> : <Clock size={13} />}
                      {entry.watched ? "Visto" : "No visto"}
                    </span>
                  </div>
                  <p className="history-meta">
                    {[entry.year, isSeries ? "Serie" : "Película"].filter(Boolean).join(" · ")}
                    {isSeries && entry.seasons.length > 0 ? ` · ${watchedSeasons}/${entry.seasons.length} temporadas` : ""}
                    {isManual ? " · Añadida manualmente" : entry.deleted ? " · Eliminado de la biblioteca" : " · En tu biblioteca"}
                    {entry.sizeBytes && entry.sizeBytes > 0
                      ? ` · ${entry.deleted ? "Ocupaba" : "Pesa"} ${formatBytes(entry.sizeBytes)}`
                      : ""}
                  </p>

                  {!isSeries && (
                    <div className="history-rating">
                      <StarRating
                        value={entry.rating}
                        onChange={(v) => rate(entry.id, null, v)}
                        size={17}
                        label={`Calificar ${entry.title}`}
                      />
                      <span>{formatStars(entry.rating)}</span>
                    </div>
                  )}

                  {isSeries && (
                    <div className="history-seasons">
                      {entry.seasons.length === 0 && <p className="history-no-seasons">Sin temporadas registradas.</p>}
                      {entry.seasons.map((s) => (
                        <div key={s.season} className="history-season-row">
                          <div className="history-season-copy">
                            <strong>Temporada {s.season}</strong>
                            <span className={s.watched ? "is-watched" : "is-unwatched"}>
                              {s.watched ? <CircleCheck size={12} /> : <Clock size={12} />}
                              {s.watched ? "Vista" : "No vista"}
                              {s.episodesTotal > 0 ? ` · ${s.episodesWatched}/${s.episodesTotal} ep.` : ""}
                            </span>
                          </div>
                          <StarRating
                            value={s.rating}
                            onChange={(v) => rate(entry.id, s.season, v)}
                            size={14}
                            label={`Calificar Temporada ${s.season}`}
                          />
                        </div>
                      ))}
                    </div>
                  )}

                  <div className="history-actions">
                    {!entry.deleted && (
                      <button className="btn btn-sm btn-ghost" onClick={() => openDetail(entry.id)}>
                        <Play size={14} /> Ver ficha
                      </button>
                    )}
                    <button className="btn btn-sm btn-ghost history-remove" onClick={() => setRemoveTarget(entry)}>
                      <Bin size={14} /> Quitar del historial
                    </button>
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      )}

      <Modal
        open={addOpen}
        onClose={() => {
          if (!addAddingId) setAddOpen(false);
        }}
        size="normal"
        title="Añadir película al historial"
        subtitle="Busca en el catálogo en línea, elige la película y califícala."
      >
        <div className="add-history-form">
          <form
            className="add-history-search"
            onSubmit={(e) => {
              e.preventDefault();
              void runOnlineSearch();
            }}
          >
            <div className="search-box add-history-search-box">
              <Search size={18} />
              <input
                id="history-online-query"
                value={addQuery}
                onChange={(e) => setAddQuery(e.target.value)}
                placeholder="Escribe un título, p. ej. Encanto"
                aria-label="Buscar película en el catálogo en línea"
                autoFocus
                spellCheck={false}
              />
            </div>
            <button type="submit" className="btn btn-primary" disabled={addSearching || !!addAddingId || !addQuery.trim()}>
              <Search size={15} /> {addSearching ? "Buscando…" : "Buscar"}
            </button>
          </form>

          {addSearchError && <div className="inline-error">{addSearchError}</div>}

          {addSearching && (
            <div className="add-history-loading">
              <span className="spinner" />
              <span>Buscando películas en el catálogo en línea…</span>
            </div>
          )}

          {!addSearching && !addSelected && addSearched && addResults.length === 0 && !addSearchError && (
            <div className="add-history-empty">
              No se encontraron películas para «{addQuery.trim()}». Prueba con otro título.
            </div>
          )}

          {!addSearching && !addSelected && !addSearched && !addSearchError && (
            <p className="add-history-hint">
              Escribe el nombre de una película y pulsa <strong>Buscar</strong>. Los resultados provienen de Cinemeta; al elegir una se descarga su póster
              automáticamente y podrás calificarla de 0 a 10 estrellas.
            </p>
          )}

          {!addSearching && !addSelected && addResults.length > 0 && (
            <>
              <div className="add-history-results-head">
                <span>{addResults.length} resultados</span>
                <span>Elige una película</span>
              </div>
              <div className="add-history-results">
                {addResults.map((res) => (
                  <button
                    key={`${res.kind}-${res.id}`}
                    type="button"
                    className="add-history-result"
                    onClick={() => void pickOnlineResult(res)}
                    disabled={!!addAddingId}
                  >
                    <span className="add-history-result-art">
                      <SmartImage
                        src={res.poster}
                        alt={`Póster de ${res.title}`}
                        className="poster-img"
                        fallback={<PosterFallback title={res.title} kind="movie" />}
                      />
                    </span>
                    <span className="add-history-result-copy">
                      <strong>{res.title}</strong>
                      <span>{[res.year, "Película"].filter(Boolean).join(" · ")}</span>
                    </span>
                  </button>
                ))}
              </div>
            </>
          )}

          {addSelected && addAddingId && (
            <div className="add-history-loading">
              <span className="spinner" />
              <span>Descargando el póster de «{addSelected.title}» y añadiendo al historial…</span>
            </div>
          )}

          {addSelected && !addAddingId && addEntry && (
            <>
              <div className="add-history-preview">
                <div className="add-history-preview-art">
                  <SmartImage
                    src={addEntry.poster || addSelected.poster}
                    alt={`Póster de ${addEntry.title}`}
                    className="poster-img"
                    eager
                    fallback={<PosterFallback title={addEntry.title} kind="movie" />}
                  />
                </div>
                <div className="add-history-preview-copy">
                  <span className="history-kicker">Añadida al historial</span>
                  <h3>{addEntry.title}</h3>
                  <p className="add-history-preview-meta">
                    {[addEntry.year, "Película"].filter(Boolean).join(" · ")}
                    {addEntry.poster ? " · Póster descargado" : " · Sin póster disponible"}
                  </p>
                  <div className="add-rating-row">
                    <StarRating
                      value={addRating}
                      onChange={rateAdded}
                      size={24}
                      allowZero
                      label={`Calificar ${addEntry.title} de 0 a 10 estrellas`}
                    />
                    <span>{formatStars(addRating)}</span>
                  </div>
                  <p className="add-history-hint">Elige de 0 a 10 estrellas; la calificación se guarda al instante.</p>
                </div>
              </div>
              <div className="delete-actions">
                <button type="button" className="btn btn-ghost" onClick={resetAddPick}>
                  Elegir otra
                </button>
                <button type="button" className="btn btn-primary" onClick={() => setAddOpen(false)}>
                  Listo
                </button>
              </div>
            </>
          )}

          {addSelected && !addAddingId && !addEntry && addError && (
            <div className="add-history-failed">
              <div className="inline-error">{addError}</div>
              <div className="delete-actions">
                <button type="button" className="btn btn-ghost" onClick={resetAddPick}>
                  Elegir otra
                </button>
                <button type="button" className="btn btn-primary" onClick={() => void pickOnlineResult(addSelected)}>
                  Reintentar
                </button>
              </div>
            </div>
          )}
        </div>
      </Modal>

      <Modal
        open={!!removeTarget}
        onClose={() => {
          if (!removing) setRemoveTarget(null);
        }}
        size="small"
        title="Quitar del historial"
        subtitle={removeTarget ? `«${removeTarget.title}» dejará de aparecer en tu historial.` : undefined}
      >
        <p className="muted-line">Esta acción solo borra el registro del historial; no afecta a los archivos ni a otros títulos.</p>
        <div className="delete-actions">
          <button className="btn btn-ghost" onClick={() => setRemoveTarget(null)} disabled={removing}>
            Cancelar
          </button>
          <button className="btn btn-danger" onClick={() => void confirmRemove()} disabled={removing}>
            <Bin size={16} /> {removing ? "Quitando…" : "Quitar del historial"}
          </button>
        </div>
      </Modal>
    </div>
  );
}

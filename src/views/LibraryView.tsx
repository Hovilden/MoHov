import { useEffect, useMemo, useState } from "react";
import { ListFilterX as FilterX, FolderPlus, Search, SlidersHorizontal, X } from "@keyline-icons/react";
import { useApp } from "../AppContext";
import { CollectionCard, PosterCard } from "../components/PosterCard";
import { latestUnfinishedForMedia } from "../lib/format";
import {
  buildCollectionIndex,
  buildEntries,
  collectionProgress,
  entryHasGenre,
  scoreEntry,
  sortEntries,
} from "../lib/collections";
import { allGenres, type SortKey } from "../lib/search";
import type { MediaKind } from "../lib/types";

interface LibraryViewProps {
  initialKind?: "movie" | "series" | "all";
}

export function LibraryView({ initialKind = "all" }: LibraryViewProps) {
  const { library, settings, openDetail, openCollection, navigate, openSettings } = useApp();
  const [kind, setKind] = useState<"all" | MediaKind>(initialKind === "all" ? "all" : initialKind);
  const [query, setQuery] = useState("");
  const [genre, setGenre] = useState("");
  const [sort, setSort] = useState<SortKey>("title");

  useEffect(() => {
    setKind(initialKind);
  }, [initialKind]);

  const items = library.items;
  const collectionIndex = useMemo(() => buildCollectionIndex(items), [items]);
  const counts = useMemo(
    () => ({
      all: items.length,
      movie: items.filter((i) => i.kind === "movie").length,
      series: items.filter((i) => i.kind === "series").length,
    }),
    [items],
  );
  const genres = useMemo(() => allGenres(items.filter((i) => kind === "all" || i.kind === kind)), [items, kind]);

  // Las sagas (películas que comparten carpeta) se muestran como una colección;
  // las series o la pestaña «Series» nunca agrupan.
  const baseEntries = useMemo(() => {
    const includeCollections = kind !== "series";
    let entries = buildEntries(items, collectionIndex, includeCollections);
    if (kind !== "all") {
      entries = entries.filter((e) => (e.type === "collection" ? kind === "movie" : e.item.kind === kind));
    }
    return entries;
  }, [items, collectionIndex, kind]);

  useEffect(() => {
    if (genre && !genres.includes(genre)) setGenre("");
  }, [genres, genre]);

  const filtered = useMemo(() => {
    let arr = baseEntries;
    if (genre) arr = arr.filter((e) => entryHasGenre(e, genre));
    if (query.trim()) {
      const q = query.trim();
      arr = arr.filter((e) => scoreEntry(e, q) > 0);
    }
    return sortEntries(arr, sort);
  }, [baseEntries, genre, query, sort]);
  const shownTitles = filtered.reduce((n, e) => n + (e.type === "collection" ? e.collection.items.length : 1), 0);
  const shownCollections = filtered.filter((e) => e.type === "collection").length;

  if (!items.length) {
    return (
      <div className="page">
        <div className="empty-panel">
          <div className="empty-art">
            <FolderPlus size={32} />
          </div>
          <h2>Sin títulos en la biblioteca</h2>
          <p>Añade tus carpetas de películas o series desde Configuración → Biblioteca.</p>
          <div className="empty-actions">
            <button className="btn btn-primary" onClick={() => openSettings("library")}>
              <FolderPlus size={16} /> Ir a Biblioteca
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="page library-page">
      <div className="library-toolbar">
        <div className="segmented library-tabs" role="tablist" aria-label="Tipo de contenido">
          <button className={kind === "all" ? "active" : ""} onClick={() => setKind("all")}>
            Todo <span className="tab-count">{counts.all}</span>
          </button>
          <button className={kind === "movie" ? "active" : ""} onClick={() => setKind("movie")}>
            Películas <span className="tab-count">{counts.movie}</span>
          </button>
          <button className={kind === "series" ? "active" : ""} onClick={() => setKind("series")}>
            Series <span className="tab-count">{counts.series}</span>
          </button>
        </div>

        <div className="library-filters">
          <div className="field-search">
            <Search size={15} />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Filtrar por título, género, año…"
              aria-label="Filtrar biblioteca"
            />
            {query && (
              <button className="icon-plain" onClick={() => setQuery("")} aria-label="Limpiar filtro">
                <X size={14} />
              </button>
            )}
          </div>
          <label className="select-wrap" title="Filtrar por género">
            <SlidersHorizontal size={14} />
            <select value={genre} onChange={(e) => setGenre(e.target.value)} aria-label="Género">
              <option value="">Todos los géneros</option>
              {genres.map((g) => (
                <option key={g} value={g}>
                  {g}
                </option>
              ))}
            </select>
          </label>
          <label className="select-wrap" title="Ordenar">
            <select value={sort} onChange={(e) => setSort(e.target.value as SortKey)} aria-label="Ordenar por">
              <option value="title">Título (A–Z)</option>
              <option value="rating">Mejor valoradas</option>
              <option value="year">Año (más recientes)</option>
              <option value="added">Agregadas recientemente</option>
              <option value="runtime">Duración</option>
            </select>
          </label>
        </div>
      </div>

      <div className="library-summary">
        <span>
          {shownTitles} {shownTitles === 1 ? "título" : "títulos"}
          {shownCollections > 0 ? ` · ${shownCollections} ${shownCollections === 1 ? "colección" : "colecciones"}` : ""}
          {query || genre ? ` de ${kind === "all" ? counts.all : kind === "movie" ? counts.movie : counts.series}` : ""}
        </span>
        {(query || genre) && (
          <button
            className="link-btn"
            onClick={() => {
              setQuery("");
              setGenre("");
            }}
          >
            <FilterX size={13} /> Limpiar filtros
          </button>
        )}
      </div>

      {filtered.length === 0 ? (
        <div className="empty-panel compact">
          <div className="empty-art">
            <Search size={28} />
          </div>
          <h2>Sin resultados</h2>
          <p>Ningún título coincide con «{query}»{genre ? ` en el género ${genre}` : ""}. Prueba con otras palabras o vuelve a Buscar para consultar catálogos en línea.</p>
          <div className="empty-actions">
            <button
              className="btn btn-ghost"
              onClick={() => {
                setQuery("");
                setGenre("");
              }}
            >
              <FilterX size={15} /> Quitar filtros
            </button>
            <button className="btn btn-primary" onClick={() => navigate({ name: "search", query })}>
              <Search size={15} /> Buscar en línea
            </button>
          </div>
        </div>
      ) : (
        <div className="poster-grid">
          {filtered.map((entry) =>
            entry.type === "collection" ? (
              <CollectionCard
                key={entry.collection.id}
                collection={entry.collection}
                progress={collectionProgress(entry.collection, library.progress)}
                showRating={settings.appearance.showRatings}
                onOpen={openCollection}
                eager
              />
            ) : (
              <PosterCard
                key={entry.item.id}
                item={entry.item}
                progress={latestUnfinishedForMedia(library.progress, entry.item.id)}
                showRating={settings.appearance.showRatings}
                onOpen={openDetail}
                eager
              />
            ),
          )}
        </div>
      )}
    </div>
  );
}

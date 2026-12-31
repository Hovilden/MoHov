import { useEffect, useMemo, useRef, useState } from "react";
import { RefreshCw, Search, X } from "@keyline-icons/react";
import { useApp } from "../AppContext";
import { buildCollectionIndex } from "../lib/collections";

export function TopBar() {
  const { currentRoute, navigate, library, scanning, rescan, notify, scanProgress } = useApp();
  const [query, setQuery] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        inputRef.current?.focus();
        inputRef.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const submitSearch = () => {
    const q = query.trim();
    navigate({ name: "search", query: q });
    setQuery("");
  };

  const handleRescan = async () => {
    if (scanning) return;
    try {
      await rescan();
    } catch (err) {
      notify(String(err), "error");
    }
  };

  const titles: Record<string, { title: string; subtitle: string }> = {
    home: { title: "Inicio", subtitle: "Tu biblioteca, lista para disfrutar" },
    library: {
      title:
        currentRoute.name === "library" && currentRoute.kind === "movie"
          ? "Películas"
          : currentRoute.name === "library" && currentRoute.kind === "series"
            ? "Series"
            : "Biblioteca",
      subtitle: `${library.stats.movies} películas · ${library.stats.series} series · ${library.stats.episodes} episodios`,
    },
    search: { title: "Buscar", subtitle: "Encuentra títulos en tu biblioteca o en catálogos en línea" },
    detail: { title: "Detalles", subtitle: "Información completa del título" },
    collection: { title: "Colección", subtitle: "Películas de una saga reunidas como carpeta" },
    history: { title: "Historial", subtitle: "Lo que has visto y calificado, incluso si ya no está en tu biblioteca" },
    settings: { title: "Configuración", subtitle: "Personaliza MoHov a tu medida" },
    about: { title: "Sobre MoHov", subtitle: "Información, tecnologías y créditos" },
    player: { title: "Reproducción", subtitle: "" },
  };
  const collectionTitle = useMemo(() => {
    if (currentRoute.name !== "collection") return null;
    return buildCollectionIndex(library.items).byId.get(currentRoute.id)?.title ?? null;
  }, [currentRoute, library.items]);
  const header = (() => {
    const base = titles[currentRoute.name] ?? titles.home;
    if (currentRoute.name === "collection") {
      return { ...base, title: collectionTitle || "Colección", subtitle: `${library.stats.movies} películas en la biblioteca · sagas agrupadas por carpeta` };
    }
    return base;
  })();
  const showSearch = currentRoute.name !== "search" && currentRoute.name !== "detail";

  return (
    <header className="topbar">
      <div className="topbar-title">
        <h1>{header.title}</h1>
        <p>{header.subtitle}</p>
      </div>
      <div className="topbar-actions">
        {scanning && (
          <div className="topbar-scan-pill" title={scanProgress?.message || "Actualizando biblioteca"}>
            <RefreshCw size={13} className="spin" />
            <span>{scanProgress?.stage === "metadata" ? "Metadatos…" : "Escaneando…"}</span>
          </div>
        )}
        {showSearch && (
          <div className="topbar-search">
            <Search size={15} />
            <input
              ref={inputRef}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") submitSearch();
                if (e.key === "Escape") setQuery("");
              }}
              placeholder="Buscar en MoHov…"
              aria-label="Buscar en MoHov"
            />
            {query ? (
              <button className="icon-plain" onClick={() => setQuery("")} aria-label="Limpiar búsqueda">
                <X size={14} />
              </button>
            ) : (
              <kbd>Ctrl K</kbd>
            )}
          </div>
        )}
        <button
          className="btn btn-ghost topbar-scan-btn"
          onClick={handleRescan}
          disabled={scanning}
          title="Volver a escanear carpetas y metadatos"
        >
          <RefreshCw size={15} className={scanning ? "spin" : ""} />
          <span>Escanear</span>
        </button>
      </div>
    </header>
  );
}

import type { ReactNode } from "react";
import { Clapperboard, History, House, Info, RefreshCw, Search, Settings as Settings2, Sparkles, Tv } from "@keyline-icons/react";
import { useApp } from "../AppContext";
import type { Route } from "../lib/types";

function isActive(current: Route, target: Route): boolean {
  // Dentro de una colección (saga de películas) se mantiene resaltada «Películas».
  if (current.name === "collection" && target.name === "library" && target.kind === "movie") return true;
  if (current.name !== target.name) return false;
  if (current.name === "library" && target.name === "library") {
    return (current.kind ?? "all") === (target.kind ?? "all");
  }
  return true;
}

function SidebarLink({
  route,
  label,
  icon,
  badge,
}: {
  route: Route;
  label: string;
  icon: ReactNode;
  badge?: string | number;
}) {
  const { currentRoute, navigate } = useApp();
  const active = isActive(currentRoute, route);
  return (
    <button
      className={`sidebar-item ${active ? "active" : ""}`}
      onClick={() => navigate(route)}
      title={label}
      aria-current={active ? "page" : undefined}
    >
      <span className="sidebar-icon">{icon}</span>
      <span className="sidebar-label">{label}</span>
      {badge !== undefined && badge !== 0 && <span className="sidebar-badge">{badge}</span>}
    </button>
  );
}

export function Sidebar() {
  const { library, scanning, bootstrap } = useApp();
  const stats = library.stats;

  return (
    <aside className="sidebar">
      <nav className="sidebar-nav" aria-label="Navegación principal">
        <div className="sidebar-section-title">Explorar</div>
        <SidebarLink route={{ name: "home" }} label="Inicio" icon={<House size={17} />} />
        <SidebarLink
          route={{ name: "library", kind: "movie" }}
          label="Películas"
          icon={<Clapperboard size={17} />}
          badge={stats.movies}
        />
        <SidebarLink
          route={{ name: "library", kind: "series" }}
          label="Series"
          icon={<Tv size={17} />}
          badge={stats.series}
        />
        <SidebarLink route={{ name: "search" }} label="Buscar" icon={<Search size={17} />} />
        <SidebarLink route={{ name: "history" }} label="Historial" icon={<History size={17} />} />
        <div className="sidebar-section-title sidebar-section-gap">Sistema</div>
        <SidebarLink route={{ name: "settings" }} label="Configuración" icon={<Settings2 size={17} />} />
        <SidebarLink route={{ name: "about" }} label="Sobre MoHov" icon={<Info size={17} />} />
      </nav>

      <div className="sidebar-footer">
        {scanning ? (
          <div className="sidebar-status scanning">
            <RefreshCw size={14} className="spin" />
            <div>
              <strong>Actualizando biblioteca</strong>
              <span>Buscando archivos y metadatos…</span>
            </div>
          </div>
        ) : (
          <div className="sidebar-status">
            <Sparkles size={14} />
            <div>
              <strong>MoHov {bootstrap.appVersion}</strong>
              <span>
                {stats.movies} películas · {stats.series} series
              </span>
            </div>
          </div>
        )}
      </div>
    </aside>
  );
}

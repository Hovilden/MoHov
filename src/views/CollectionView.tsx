import { useMemo } from "react";
import { ArrowLeft, Film, FolderOpen, HardDrive, Layers, Play, Star } from "@keyline-icons/react";
import { useApp } from "../AppContext";
import { CollectionStack, PosterCard } from "../components/PosterCard";
import { buildCollectionIndex, collectionProgress, collectionYearRange } from "../lib/collections";
import { formatBytes, latestUnfinishedForMedia } from "../lib/format";

/**
 * Vista de una colección/saga: muestra las películas que comparten carpeta como un
 * conjunto ordenado cronológicamente, manteniendo cada película con su ficha habitual.
 */
export function CollectionView() {
  const { currentRoute, library, settings, goBack, openDetail, playItem } = useApp();
  const id = currentRoute.name === "collection" ? currentRoute.id : "";
  const index = useMemo(() => buildCollectionIndex(library.items), [library.items]);
  const collection = index.byId.get(id) ?? null;

  if (!collection) {
    return (
      <div className="page">
        <button className="btn btn-ghost detail-back" onClick={goBack}>
          <ArrowLeft size={16} /> Volver
        </button>
        <div className="empty-panel compact">
          <h2>Esta colección ya no está disponible</h2>
          <p>Algunas de sus películas pudieron borrarse o moverse. Vuelve a la biblioteca para ver el resto de títulos.</p>
        </div>
      </div>
    );
  }

  const range = collectionYearRange(collection);
  const resume = collectionProgress(collection, library.progress);
  const resumeMovie = resume ? collection.items.find((m) => m.id === resume.mediaId) : null;
  const resumePct = resume ? Math.min(100, Math.max(1, Math.round((resume.position / Math.max(1, resume.duration)) * 100))) : 0;
  const folderPath = collection.items[0]?.folderPath || "";

  return (
    <div className="page collection-page">
      <button className="btn btn-ghost detail-back" onClick={goBack}>
        <ArrowLeft size={16} /> Volver
      </button>

      <section className="collection-hero">
        <div className="collection-hero-art">
          <CollectionStack collection={collection}>
            <span className="poster-kind-chip collection-chip">
              <Layers size={11} /> Colección
            </span>
          </CollectionStack>
        </div>
        <div className="collection-hero-copy">
          <div className="hero-eyebrow">
            <span className="pill pill-accent">
              <Layers size={12} /> Colección
            </span>
            <span className="hero-meta-text">
              {collection.items.length} {collection.items.length === 1 ? "película" : "películas"}
            </span>
            {range && <span className="hero-meta-text">{range}</span>}
            {collection.rating ? (
              <span className="hero-rating" title="Calificación media de la colección">
                <Star size={13} fill="currentColor" /> {collection.rating.toFixed(1)}
              </span>
            ) : null}
            {collection.totalSize > 0 && (
              <span className="hero-meta-text">
                <HardDrive size={12} /> {formatBytes(collection.totalSize)}
              </span>
            )}
          </div>
          <h1 className="collection-title">{collection.title}</h1>
          <p className="collection-lead">
            {collection.items.length} películas que comparten carpeta, reunidas como una saga. Cada una conserva su ficha, su
            progreso y su propio borrado.
          </p>
          {folderPath && (
            <div className="collection-folder" title={folderPath}>
              <FolderOpen size={14} />
              <code>{folderPath}</code>
            </div>
          )}
          {resumeMovie && resume && resumePct > 0 && (
            <div className="collection-actions">
              <button className="btn btn-primary btn-lg" onClick={() => void playItem(resumeMovie.id)}>
                <Play size={17} fill="currentColor" /> Continuar «{resumeMovie.title}»
              </button>
              <span className="collection-continue-note">{resumePct} % visto</span>
            </div>
          )}
        </div>
      </section>

      <section className="detail-section collection-movies">
        <div className="detail-section-head">
          <h2>
            <Film size={18} /> Películas de la colección
          </h2>
          <span className="collection-order-note">En orden cronológico</span>
        </div>
        <div className="poster-grid">
          {collection.items.map((item) => (
            <PosterCard
              key={item.id}
              item={item}
              progress={latestUnfinishedForMedia(library.progress, item.id)}
              showRating={settings.appearance.showRatings}
              onOpen={openDetail}
              eager
            />
          ))}
        </div>
      </section>
    </div>
  );
}

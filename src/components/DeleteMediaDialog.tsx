import { useEffect, useState } from "react";
import { Bin, HardDrive } from "@keyline-icons/react";
import { Modal } from "./Modal";
import { api } from "../lib/api";
import { useApp } from "../AppContext";
import { formatBytes } from "../lib/format";

export interface DeleteTarget {
  id: string;
  title: string;
  kind: "movie" | "series";
  folderPath?: string;
  filePath?: string | null;
  episodeCount?: number;
  sizeBytes?: number | null;
}

interface DeleteMediaDialogProps {
  target: DeleteTarget | null;
  onClose: () => void;
  onDeleted?: () => void;
}

/** Confirmación explícita antes de borrar archivos del disco. */
export function DeleteMediaDialog({ target, onClose, onDeleted }: DeleteMediaDialogProps) {
  const { notify } = useApp();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [exactBytes, setExactBytes] = useState<number | null>(null);

  useEffect(() => {
    if (!target) return;
    setBusy(false);
    setError("");
    setExactBytes(target.sizeBytes ?? null);
  }, [target?.id]);

  useEffect(() => {
    if (!target) return;
    let alive = true;
    api
      .estimateDeleteSize(target.id)
      .then((bytes) => {
        if (alive && Number.isFinite(bytes) && bytes > 0) setExactBytes(bytes);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [target?.id]);

  if (!target) return null;
  const isSeries = target.kind === "series";
  const where = isSeries ? target.folderPath : target.filePath || target.folderPath;
  const bytes = exactBytes ?? target.sizeBytes ?? null;
  const sizeLabel = bytes && bytes > 0 ? formatBytes(bytes) : null;

  const confirm = async () => {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await api.deleteMedia(target.id, true);
      notify(
        sizeLabel
          ? `«${target.title}» se borró del disco y se liberaron ${sizeLabel}`
          : `«${target.title}» se borró del disco y se guardó en el Historial`,
        "success",
      );
      onClose();
      onDeleted?.();
    } catch (err) {
      setError(String(err));
      setBusy(false);
    }
  };

  return (
    <Modal
      open
      onClose={() => {
        if (!busy) onClose();
      }}
      title={`Borrar «${target.title}»`}
      subtitle="El título quedará en el Historial con una única imagen, su estado y el espacio que ocupaba."
      size="small"
    >
      <div className="delete-dialog">
        <div className="delete-warning">
          <span className="delete-warning-icon">
            <Bin size={20} />
          </span>
          <div>
            <strong>Se borrarán archivos de tu disco</strong>
            <p>
              {isSeries
                ? `Se eliminará la carpeta completa de la serie${target.episodeCount ? ` con ${target.episodeCount} episodios` : ""}.`
                : "Se eliminará el archivo de video junto con sus subtítulos o imágenes asociados."}{" "}
              Esta acción no se puede deshacer.
            </p>
          </div>
        </div>
        {sizeLabel && (
          <div className="delete-size-box">
            <span className="delete-size-icon">
              <HardDrive size={18} />
            </span>
            <div>
              <span>Espacio que se liberará en el disco</span>
              <strong>{sizeLabel}</strong>
            </div>
          </div>
        )}
        {where && (
          <p className="delete-path" title={where}>
            {where}
          </p>
        )}
        {error && <div className="inline-error">{error}</div>}
        <div className="delete-actions">
          <button className="btn btn-ghost" onClick={onClose} disabled={busy}>
            Cancelar
          </button>
          <button className="btn btn-danger" onClick={() => void confirm()} disabled={busy}>
            <Bin size={16} /> {busy ? "Borrando…" : sizeLabel ? `Borrar y liberar ${sizeLabel}` : "Borrar del disco"}
          </button>
        </div>
      </div>
    </Modal>
  );
}

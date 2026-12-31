import { useEffect, useState } from "react";
import { Bin } from "@keyline-icons/react";
import { Modal } from "./Modal";
import { api } from "../lib/api";
import { useApp } from "../AppContext";

export interface DeleteTarget {
  id: string;
  title: string;
  kind: "movie" | "series";
  folderPath?: string;
  filePath?: string | null;
  episodeCount?: number;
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

  useEffect(() => {
    if (target) {
      setBusy(false);
      setError("");
    }
  }, [target?.id]);

  if (!target) return null;
  const isSeries = target.kind === "series";
  const where = isSeries ? target.folderPath : target.filePath || target.folderPath;

  const confirm = async () => {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await api.deleteMedia(target.id, true);
      notify(`«${target.title}» se borró del disco y se guardó en el Historial`, "success");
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
      subtitle="El título quedará en el Historial con una única imagen y su estado."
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
            <Bin size={16} /> {busy ? "Borrando…" : "Borrar del disco"}
          </button>
        </div>
      </div>
    </Modal>
  );
}

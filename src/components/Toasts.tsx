import { CircleAlert as AlertCircle, CircleCheck as CheckCircle2, Info, X } from "@keyline-icons/react";
import { useApp } from "../AppContext";

export function Toasts() {
  const { toasts, dismissToast } = useApp();
  return (
    <div className="toasts" aria-live="polite" aria-atomic="false">
      {toasts.map((t) => (
        <div key={t.id} className={`toast toast-${t.kind}`} role="status">
          <span className="toast-icon">
            {t.kind === "success" ? <CheckCircle2 size={17} /> : t.kind === "error" ? <AlertCircle size={17} /> : <Info size={17} />}
          </span>
          <span className="toast-text">{t.text}</span>
          <button className="icon-plain toast-close" onClick={() => dismissToast(t.id)} aria-label="Cerrar aviso">
            <X size={14} />
          </button>
        </div>
      ))}
    </div>
  );
}

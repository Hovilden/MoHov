import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Minus, Square, X } from "@keyline-icons/react";

export function BrandMark({ size = 20 }: { size?: number }) {
  return (
    <span className="brand-mark" style={{ width: size, height: size }} aria-hidden="true">
      <svg viewBox="0 0 24 24" width={size * 0.72} height={size * 0.72} fill="none">
        <rect x="3.2" y="4.6" width="17.6" height="14.8" rx="4.2" stroke="currentColor" strokeWidth="2.1" />
        <path d="M10 8.9v6.2c0 .5.55.82.98.55l4.7-3.1a.65.65 0 0 0 0-1.1l-4.7-3.1a.65.65 0 0 0-.98.55Z" fill="currentColor" />
      </svg>
    </span>
  );
}

export function TitleBar() {
  const [maximized, setMaximized] = useState(false);
  const win = getCurrentWindow();

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    win
      .isMaximized()
      .then((v) => {
        if (alive) setMaximized(v);
      })
      .catch(() => undefined);
    win
      .onResized(() => {
        win
          .isMaximized()
          .then((v) => {
            if (alive) setMaximized(v);
          })
          .catch(() => undefined);
      })
      .then((fn) => {
        if (alive) unlisten = fn;
        else fn();
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  const onTitleDoubleClick = (e: React.MouseEvent) => {
    if ((e.target as HTMLElement).closest("button")) return;
    win.toggleMaximize().catch(() => undefined);
  };

  return (
    <header className="titlebar" data-tauri-drag-region onDoubleClick={onTitleDoubleClick}>
      <div className="titlebar-brand" data-tauri-drag-region>
        <BrandMark size={20} />
        <span className="brand-name" data-tauri-drag-region>
          MoHov
        </span>
        <span className="brand-tag" data-tauri-drag-region>
          Biblioteca local
        </span>
      </div>
      <div className="titlebar-spacer" data-tauri-drag-region />
      <div className="titlebar-controls">
        <button className="titlebar-btn" aria-label="Minimizar" title="Minimizar" onClick={() => win.minimize()}>
          <Minus size={15} strokeWidth={1.8} />
        </button>
        <button
          className="titlebar-btn"
          aria-label={maximized ? "Restaurar" : "Maximizar"}
          title={maximized ? "Restaurar" : "Maximizar"}
          onClick={() => win.toggleMaximize()}
        >
          {maximized ? <Copy size={13} strokeWidth={1.8} /> : <Square size={12} strokeWidth={1.8} />}
        </button>
        <button className="titlebar-btn titlebar-close" aria-label="Cerrar" title="Cerrar" onClick={() => win.close()}>
          <X size={16} strokeWidth={1.8} />
        </button>
      </div>
    </header>
  );
}

const HANDLES: Array<{ dir: Parameters<ReturnType<typeof getCurrentWindow>["startResizeDragging"]>[0]; cls: string }> = [
  { dir: "North", cls: "n" },
  { dir: "South", cls: "s" },
  { dir: "East", cls: "e" },
  { dir: "West", cls: "w" },
  { dir: "NorthEast", cls: "ne" },
  { dir: "NorthWest", cls: "nw" },
  { dir: "SouthEast", cls: "se" },
  { dir: "SouthWest", cls: "sw" },
];

export function ResizeHandles() {
  const win = getCurrentWindow();
  return (
    <>
      {HANDLES.map((h) => (
        <div
          key={h.cls}
          className={`resize-handle resize-${h.cls}`}
          onMouseDown={(e) => {
            if (e.button !== 0) return;
            e.preventDefault();
            win.startResizeDragging(h.dir).catch(() => undefined);
          }}
        />
      ))}
    </>
  );
}

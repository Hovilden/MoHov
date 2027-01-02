import { useCallback, useEffect, useRef, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { Check, ChevronRight, CircleAlert, CircleCheck, Copy, Database, Eye, EyeOff, Film, FolderOpen, FolderPlus, Folders, Globe as Globe2, HardDrive, Image as ImageIcon, Info, Monitor, Moon, Palette, CirclePlay as PlayCircle, Plus, Power, RefreshCw, RotateCcw, Save, Server, Settings as Settings2, ShieldCheck, Smartphone, Sparkles, Sun, Bin as Trash2, Tv, WandSparkles as Wand2, Wifi, X } from "@keyline-icons/react";
import { useApp } from "../AppContext";
import { api } from "../lib/api";
import { Modal, Segmented, Toggle } from "../components/Modal";
import { formatRuntime, snapVolume, VOLUME_STEP } from "../lib/format";
import { ACCENT_PRESETS, PROFILE_TONES, THEME_PROFILES } from "../lib/theme";
import type { AppearanceSettings, FolderKind, LibraryFolder, ServerStatus, SettingsTab } from "../lib/types";

const TABS: Array<{ id: SettingsTab; label: string; icon: React.ReactNode; hint: string }> = [
  { id: "appearance", label: "Personalización", icon: <Palette size={16} />, hint: "Tema, color y tarjetas" },
  { id: "library", label: "Biblioteca", icon: <Folders size={16} />, hint: "Carpetas, metadatos y Jellyfin opcional" },
  { id: "playback", label: "Reproducción", icon: <PlayCircle size={16} />, hint: "Mejora gráfica y reproductor" },
  { id: "system", label: "Sistema", icon: <Settings2 size={16} />, hint: "Inicio, bandeja y datos" },
];

const DEFAULT_APPEARANCE: AppearanceSettings = {
  theme: "dark",
  profile: "original",
  accent: "#8f1418",
  brightness: 100,
  cardSize: "normal",
  showRatings: true,
  reduceMotion: false,
  showBackdrops: true,
};

export function SettingsView() {
  const app = useApp();
  const { currentRoute, replaceRoute, settings } = app;
  const routeTab = currentRoute.name === "settings" ? currentRoute.tab : undefined;
  const [tab, setTab] = useState<SettingsTab>(routeTab ?? "appearance");

  useEffect(() => {
    if (routeTab && routeTab !== tab) setTab(routeTab);
  }, [routeTab]);

  const selectTab = (next: SettingsTab) => {
    setTab(next);
    replaceRoute({ name: "settings", tab: next });
  };

  return (
    <div className="page settings-page">
      <div className="settings-tabs" role="tablist" aria-label="Secciones de configuración">
        {TABS.map((t) => (
          <button key={t.id} role="tab" aria-selected={tab === t.id} className={`settings-tab ${tab === t.id ? "active" : ""}`} onClick={() => selectTab(t.id)}>
            <span className="settings-tab-icon">{t.icon}</span>
            <span>
              <strong>{t.label}</strong>
              <small>{t.hint}</small>
            </span>
          </button>
        ))}
      </div>

      {tab === "appearance" && <AppearanceTab />}
      {tab === "library" && <LibraryTab />}
      {tab === "playback" && <PlaybackTab />}
      {tab === "system" && <SystemTab />}
    </div>
  );
}

// ───────────────────────── Personalización ─────────────────────────

function AppearanceTab() {
  const { settings, updateAppearance, updateSettings, notify } = useApp();
  const ap = settings.appearance;
  const [hexInput, setHexInput] = useState(ap.accent);
  useEffect(() => setHexInput(ap.accent), [ap.accent]);

  const applyHex = (value: string) => {
    const clean = value.trim().replace(/^#?/, "#");
    if (/^#[0-9a-fA-F]{6}$/.test(clean)) {
      updateAppearance({ accent: clean.toLowerCase() });
    } else if (/^#[0-9a-fA-F]{3}$/.test(clean)) {
      const full = `#${clean[1]}${clean[1]}${clean[2]}${clean[2]}${clean[3]}${clean[3]}`.toLowerCase();
      updateAppearance({ accent: full });
    } else {
      setHexInput(ap.accent);
    }
  };

  return (
    <div className="appearance-grid">
      <div className="settings-stack">
        <section className="settings-card">
          <div className="settings-card-head">
            <h2>
              <Sun size={17} /> Tema
            </h2>
            <p>Elige cómo se ilumina MoHov. El modo automático sigue la preferencia de Windows.</p>
          </div>
          <Segmented
            ariaLabel="Tema"
            value={ap.theme}
            onChange={(v) => updateAppearance({ theme: v as AppearanceSettings["theme"] })}
            options={[
              { value: "dark", label: "Oscuro", icon: <Moon size={14} /> },
              { value: "light", label: "Claro", icon: <Sun size={14} /> },
              { value: "auto", label: "Automático", icon: <Monitor size={14} /> },
            ]}
          />
        </section>

        <section className="settings-card">
          <div className="settings-card-head">
            <h2>
              <Palette size={17} /> Perfil de color
            </h2>
            <p>Tiñe la escala de grises de toda la interfaz sin cambiar el color de acento.</p>
          </div>
          <div className="profile-grid">
            {THEME_PROFILES.map((p) => {
              const tones = PROFILE_TONES[p.value];
              const palette = tones ? (ap.theme === "light" ? tones.light : tones.dark) : ["#888", "#666", "#444"];
              return (
                <button
                  key={p.value}
                  className={`profile-swatch ${ap.profile === p.value ? "active" : ""}`}
                  onClick={() => updateAppearance({ profile: p.value })}
                  title={p.hint}
                >
                  <span className="profile-dots">
                    {palette.map((c, i) => (
                      <i key={i} style={{ background: c }} />
                    ))}
                  </span>
                  <strong>{p.label}</strong>
                  {ap.profile === p.value && <Check size={13} className="profile-check" />}
                </button>
              );
            })}
          </div>
          <p className="settings-footnote">{THEME_PROFILES.find((p) => p.value === ap.profile)?.hint}</p>
        </section>

        <section className="settings-card">
          <div className="settings-card-head">
            <h2>
              <Sparkles size={17} /> Color de acento
            </h2>
            <p>Botones, indicadores activos, barras de progreso y realces. Prueba cualquier color.</p>
          </div>
          <div className="accent-grid">
            {ACCENT_PRESETS.map((preset) => {
              const active = ap.accent.toLowerCase() === preset.value.toLowerCase();
              return (
                <button
                  key={preset.label}
                  className={`accent-swatch ${active ? "active" : ""}`}
                  style={{ background: preset.value }}
                  onClick={() => updateAppearance({ accent: preset.value })}
                  title={preset.label}
                  aria-label={`Color ${preset.label}`}
                >
                  {active && <Check size={15} />}
                </button>
              );
            })}
          </div>
          <div className="custom-accent">
            <label className="color-picker-wrap" title="Elegir color personalizado">
              <input type="color" value={/^#[0-9a-fA-F]{6}$/.test(ap.accent) ? ap.accent : "#8f1418"} onChange={(e) => updateAppearance({ accent: e.target.value })} />
              <span style={{ background: ap.accent }} />
              <small>Personalizado</small>
            </label>
            <div className="hex-input">
              <span>#</span>
              <input
                value={hexInput.replace(/^#/, "")}
                onChange={(e) => setHexInput(e.target.value)}
                onBlur={() => applyHex(hexInput)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") applyHex(hexInput);
                }}
                maxLength={7}
                spellCheck={false}
                aria-label="Código hexadecimal del color de acento"
              />
            </div>
            <button className="btn btn-ghost btn-sm" onClick={() => updateAppearance({ accent: DEFAULT_APPEARANCE.accent })}>
              <RotateCcw size={14} /> Restablecer
            </button>
          </div>
        </section>

        <section className="settings-card">
          <div className="settings-card-head">
            <h2>
              <Monitor size={17} /> Interfaz
            </h2>
            <p>Ajusta densidad, brillo y animaciones.</p>
          </div>
          <div className="range-row">
            <div className="setting-copy">
              <span className="setting-label">Brillo de la interfaz</span>
              <span className="setting-hint">Aclara u oscurece toda la app sin tocar el tema.</span>
            </div>
            <div className="range-control">
              <input
                type="range"
                min={80}
                max={120}
                step={1}
                value={ap.brightness}
                onChange={(e) => updateAppearance({ brightness: Number(e.target.value) })}
                style={{ ["--range-progress" as string]: `${((ap.brightness - 80) / 40) * 100}%` }}
                aria-label="Brillo de la interfaz"
              />
              <span className="range-value">{ap.brightness}%</span>
            </div>
          </div>
          <div className="setting-row">
            <div className="setting-copy">
              <span className="setting-label">Tamaño de tarjetas</span>
              <span className="setting-hint">Afecta las carátulas de Inicio, Biblioteca y Buscar.</span>
            </div>
            <Segmented
              ariaLabel="Tamaño de tarjetas"
              value={ap.cardSize}
              onChange={(v) => updateAppearance({ cardSize: v as AppearanceSettings["cardSize"] })}
              options={[
                { value: "compact", label: "Compacto" },
                { value: "normal", label: "Normal" },
                { value: "large", label: "Grande" },
              ]}
            />
          </div>
          <Toggle label="Mostrar calificaciones" hint="Muestra la nota sobre las carátulas y en las fichas." checked={ap.showRatings} onChange={(v) => updateAppearance({ showRatings: v })} />
          <Toggle label="Mostrar fondos cinematográficos" hint="Usa las imágenes de fondo en el héroe de Inicio y en los detalles." checked={ap.showBackdrops} onChange={(v) => updateAppearance({ showBackdrops: v })} />
          <Toggle label="Reducir animaciones" hint="Desactiva transiciones y desplazamientos suaves." checked={ap.reduceMotion} onChange={(v) => updateAppearance({ reduceMotion: v })} />
          <Toggle
            label="Mostrar gatito de donaciones"
            hint="Un gatito animado aparece de vez en cuando para invitarte a apoyar MoHov en Ko-fi o PayPal. Desactívalo aquí si prefieres no verlo."
            checked={!settings.hideDonationCat}
            onChange={(v) => void updateSettings({ hideDonationCat: !v })}
          />
          <div className="settings-card-foot">
            <button
              className="btn btn-ghost btn-sm"
              onClick={() => {
                updateAppearance(DEFAULT_APPEARANCE);
                notify("Apariencia restablecida", "success");
              }}
            >
              <RotateCcw size={14} /> Restaurar apariencia
            </button>
          </div>
        </section>
      </div>

      <aside className="preview-panel">
        <div className="preview-panel-head">
          <span className="live-dot" />
          <h3>Vista previa en vivo</h3>
        </div>
        <div className="preview-hero">
          <div className="preview-hero-art" />
          <div className="preview-hero-scrim" />
          <div className="preview-hero-content">
            <span className="pill pill-accent">Película</span>
            <strong>Así se ve tu biblioteca</strong>
            <p>Los cambios de tema, perfil y acento se aplican al instante en toda la aplicación.</p>
            <div className="preview-actions">
              <span className="preview-btn-primary">Reproducir</span>
              <span className="preview-btn-glass">Detalles</span>
            </div>
          </div>
        </div>
        <div className="preview-cards">
          <div className="preview-mini-card">
            <div className="preview-mini-art">
              <span className="rating-chip">
                <Sparkles size={10} /> 8.6
              </span>
            </div>
            <strong>Título de ejemplo</strong>
            <small>2026 · 1 h 48 min</small>
          </div>
          <div className="preview-mini-card">
            <div className="preview-mini-art second" />
            <strong>Otro título</strong>
            <small>Serie · 2 temporadas</small>
          </div>
        </div>
        <div className="preview-player">
          <div className="preview-player-bar">
            <span className="preview-play-dot" />
            <div className="preview-progress">
              <i />
            </div>
            <small>42:10</small>
          </div>
          <div className="preview-enhance-chip">
            <Wand2 size={13} /> Anime4K activo
          </div>
        </div>
        <p className="preview-caption">Los colores, radios y tipografía son los mismos que verás en la app real.</p>
      </aside>
    </div>
  );
}

// ───────────────────────── Biblioteca ─────────────────────────

export function AddFolderModal({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { notify } = useApp();
  const [kind, setKind] = useState<FolderKind>("movies");
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (open) {
      setKind("movies");
      setPath("");
      setError("");
      setBusy(false);
    }
  }, [open]);

  const pick = async () => {
    try {
      const selected = await openDialog({ directory: true, multiple: false, title: "Selecciona una carpeta de medios" });
      if (typeof selected === "string" && selected) setPath(selected);
    } catch (err) {
      setError(String(err));
    }
  };

  const submit = async () => {
    if (!path.trim() || busy) return;
    setBusy(true);
    setError("");
    try {
      const res = await api.addLibraryFolder(path.trim(), kind);
      const added = res.payload.items.length;
      notify(`Carpeta añadida. Biblioteca actualizada (${added} títulos).`, "success");
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={busy ? () => undefined : onClose}
      title="Añadir carpeta a la biblioteca"
      subtitle="MoHov explorará la carpeta, identificará los títulos y descargará sus metadatos e imágenes."
      footer={
        <>
          <button className="btn btn-ghost" onClick={onClose} disabled={busy}>
            Cancelar
          </button>
          <button className="btn btn-primary" onClick={submit} disabled={!path.trim() || busy}>
            {busy ? (
              <>
                <RefreshCw size={15} className="spin" /> Escaneando…
              </>
            ) : (
              <>
                <FolderPlus size={15} /> Añadir y escanear
              </>
            )}
          </button>
        </>
      }
    >
      <div className="kind-picker">
        {(
          [
            { value: "movies", label: "Películas", desc: "Cada video es una película.", icon: <Film size={18} /> },
            { value: "series", label: "Series", desc: "Cada subcarpeta es una serie con temporadas y episodios.", icon: <Tv size={18} /> },
            { value: "mixed", label: "Mixta", desc: "Detecta automáticamente películas y series.", icon: <Folders size={18} /> },
          ] as Array<{ value: FolderKind; label: string; desc: string; icon: React.ReactNode }>
        ).map((opt) => (
          <button key={opt.value} className={`kind-option ${kind === opt.value ? "active" : ""}`} onClick={() => setKind(opt.value)} type="button">
            <span className="kind-icon">{opt.icon}</span>
            <strong>{opt.label}</strong>
            <small>{opt.desc}</small>
          </button>
        ))}
      </div>
      <label className="field-label" htmlFor="folder-path">
        Ruta de la carpeta
      </label>
      <div className="folder-path-row">
        <input id="folder-path" className="text-input" value={path} onChange={(e) => setPath(e.target.value)} placeholder="Ej.: D:\Multimedia\Películas" spellCheck={false} />
        <button className="btn btn-ghost" onClick={pick} type="button">
          <FolderOpen size={15} /> Examinar…
        </button>
      </div>
      {error && <div className="inline-error">{error}</div>}
    </Modal>
  );
}

function LibraryTab() {
  const { library, settings, updateSettings, notify, scanning, scanProgress, rescan, completeMetadata, bootstrap } = useApp();
  const [addOpen, setAddOpen] = useState(false);
  const [removeTarget, setRemoveTarget] = useState<LibraryFolder | null>(null);
  const [removing, setRemoving] = useState(false);
  const [showKey, setShowKey] = useState(false);
  const [keyDraft, setKeyDraft] = useState(settings.tmdbApiKey);
  const [langDraft, setLangDraft] = useState(settings.metadataLanguage);
  const [taskBusy, setTaskBusy] = useState<"scan" | "meta" | null>(null);
  const jf = library.jellyfin;

  useEffect(() => setKeyDraft(settings.tmdbApiKey), [settings.tmdbApiKey]);
  useEffect(() => setLangDraft(settings.metadataLanguage), [settings.metadataLanguage]);

  const onRescan = async () => {
    if (scanning || taskBusy) return;
    setTaskBusy("scan");
    try {
      const res = await rescan();
      notify(res.warnings.length ? `Escaneo completado con ${res.warnings.length} aviso(s).` : "Biblioteca actualizada.", res.warnings.length ? "info" : "success");
    } catch (err) {
      notify(String(err), "error");
    } finally {
      setTaskBusy(null);
    }
  };

  const onComplete = async () => {
    if (scanning || taskBusy) return;
    setTaskBusy("meta");
    try {
      const res = await completeMetadata();
      notify(res.warnings[0] || "Metadatos completados.", res.warnings.length ? "info" : "success");
    } catch (err) {
      notify(String(err), "error");
    } finally {
      setTaskBusy(null);
    }
  };

  const confirmRemove = async () => {
    if (!removeTarget) return;
    setRemoving(true);
    try {
      await api.removeLibraryFolder(removeTarget.id);
      notify(`Carpeta «${removeTarget.path}» quitada de la biblioteca.`, "success");
      setRemoveTarget(null);
    } catch (err) {
      notify(String(err), "error");
    } finally {
      setRemoving(false);
    }
  };

  const openFolder = async (folder: LibraryFolder) => {
    try {
      await api.openInExplorer(folder.path);
    } catch (err) {
      notify(String(err), "error");
    }
  };

  const openFolderDialog = async () => {
    try {
      const selected = await openDialog({ directory: true, multiple: false, title: "Selecciona una carpeta" });
      if (typeof selected === "string" && selected) setAddOpen(true);
    } catch {
      setAddOpen(true);
    }
  };

  const lastScanLabel = library.lastScanAt
    ? new Date(library.lastScanAt * 1000).toLocaleString("es", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" })
    : "Nunca";

  return (
    <div className="settings-stack library-stack">
      <section className="settings-card jellyfin-card">
        <div className="jellyfin-head">
          <div className="jellyfin-icon">
            <Server size={22} />
          </div>
          <div className="grow">
            <div className="jellyfin-title-row">
              <h2>Jellyfin (opcional)</h2>
              <span className={`status-pill ${jf.detected ? "ok" : "muted"}`}>{jf.detected ? "Detectado" : "No detectado"}</span>
              {jf.serverName && <span className="pill pill-soft">Servidor: {jf.serverName}</span>}
            </div>
            <p>{jf.message}</p>
            {jf.dataDir && (
              <code className="path-inline" title={jf.dataDir}>
                {jf.dataDir}
              </code>
            )}
          </div>
        </div>
        {jf.detected && (
          <div className="jellyfin-stats">
            <div>
              <strong>{jf.folderCount}</strong>
              <span>carpetas importadas</span>
            </div>
            <div>
              <strong>{jf.matchedMovies}</strong>
              <span>películas identificadas</span>
            </div>
            <div>
              <strong>{jf.matchedSeries}</strong>
              <span>series identificadas</span>
            </div>
            <div>
              <strong>{jf.matchedEpisodes}</strong>
              <span>episodios con metadatos</span>
            </div>
            <div>
              <strong>{jf.imagesCached}</strong>
              <span>imágenes en caché</span>
            </div>
          </div>
        )}
        <p className="settings-footnote">
          <ShieldCheck size={13} /> Si ya usas Jellyfin en este equipo, MoHov reutiliza sus carpetas, metadatos e imágenes en modo de solo lectura. Si no lo usas, no necesitas nada de Jellyfin: añade tus carpetas arriba y MoHov identificará los títulos y descargará sus portadas por su cuenta.
        </p>
      </section>

      <section className="settings-card">
        <div className="settings-card-head row-head">
          <div>
            <h2>
              <Folders size={17} /> Carpetas de la biblioteca
            </h2>
            <p>{library.folders.length} carpeta(s) configurada(s). Último escaneo: {lastScanLabel}.</p>
          </div>
          <div className="head-actions">
            <button className="btn btn-ghost btn-sm" onClick={onComplete} disabled={scanning || !!taskBusy || !library.items.length} title="Buscar metadatos e imágenes que falten">
              {taskBusy === "meta" ? <RefreshCw size={14} className="spin" /> : <Database size={14} />}
              Completar metadatos
            </button>
            <button className="btn btn-ghost btn-sm" onClick={onRescan} disabled={scanning || !!taskBusy}>
              <RefreshCw size={14} className={scanning ? "spin" : ""} /> Volver a escanear
            </button>
            <button className="btn btn-primary btn-sm" onClick={() => setAddOpen(true)}>
              <Plus size={15} /> Añadir carpeta
            </button>
          </div>
        </div>

        {scanning && (
          <div className="scan-banner">
            <RefreshCw size={15} className="spin" />
            <div className="grow">
              <strong>{taskBusy === "scan" || scanProgress ? scanProgress?.message || "Explorando carpetas…" : "Actualizando biblioteca…"}</strong>
              <div className="scan-bar">
                <i style={{ width: scanProgress && scanProgress.total > 0 ? `${Math.min(100, (scanProgress.current / scanProgress.total) * 100)}%` : "35%" }} className={scanProgress && scanProgress.total > 0 ? "" : "indeterminate"} />
              </div>
            </div>
          </div>
        )}

        <div className="folder-list">
          {library.folders.length === 0 && (
            <div className="folder-empty">
              <FolderPlus size={26} />
              <div>
                <strong>Sin carpetas todavía</strong>
                <p>Añade una carpeta de películas o series: MoHov explorará su contenido, identificará cada título y descargará sus portadas y metadatos automáticamente.</p>
              </div>
            </div>
          )}
          {library.folders.map((folder) => (
            <div key={folder.id} className={`folder-row ${!folder.available ? "unavailable" : ""}`}>
              <span className="folder-kind-icon">
                {folder.kind === "movies" ? <Film size={18} /> : folder.kind === "series" ? <Tv size={18} /> : <Folders size={18} />}
              </span>
              <div className="folder-info">
                <div className="folder-title-row">
                  <strong>{folder.path.split(/[\\/]/).filter(Boolean).pop() || folder.path}</strong>
                  <span className="pill pill-soft">{folder.kind === "movies" ? "Películas" : folder.kind === "series" ? "Series" : "Mixta"}</span>
                  <span className={`status-dot ${folder.available ? "ok" : "bad"}`} />
                  <span className="folder-status-text">{folder.available ? "Disponible" : "No disponible"}</span>
                </div>
                <code title={folder.path}>{folder.path}</code>
                <small>{folder.itemCount} título(s) en la biblioteca</small>
              </div>
              <div className="folder-actions">
                <button className="icon-btn" onClick={() => openFolder(folder)} title="Abrir en el Explorador" aria-label="Abrir carpeta">
                  <FolderOpen size={17} />
                </button>
                <button className="icon-btn danger" onClick={() => setRemoveTarget(folder)} title="Quitar de la biblioteca" aria-label="Quitar carpeta">
                  <Trash2 size={17} />
                </button>
              </div>
            </div>
          ))}
        </div>
      </section>

      <section className="settings-card">
        <div className="settings-card-head">
          <h2>
            <Globe2 size={17} /> Metadatos e imágenes automáticos
          </h2>
          <p>MoHov identifica cada título y descarga pósters, fondos, logos, sinopsis, reparto y géneros.</p>
        </div>
        <Toggle
          label="Descargar metadatos e imágenes automáticamente"
          hint="Al añadir títulos nuevos o pulsar «Completar metadatos»."
          checked={settings.autoDownloadMetadata}
          onChange={(v) => void updateSettings({ autoDownloadMetadata: v })}
        />
        <div className="field-block">
          <label className="field-label" htmlFor="tmdb-key">
            Clave de API de TMDB <span className="optional">(opcional, recomendada para español)</span>
          </label>
          <div className="input-with-action">
            <input
              id="tmdb-key"
              className="text-input"
              type={showKey ? "text" : "password"}
              value={keyDraft}
              onChange={(e) => setKeyDraft(e.target.value)}
              onBlur={() => {
                if (keyDraft.trim() !== settings.tmdbApiKey) void updateSettings({ tmdbApiKey: keyDraft.trim() });
              }}
              placeholder="Clave API v3 o token de lectura v4 de TMDB"
              spellCheck={false}
              autoComplete="off"
            />
            <button className="icon-btn" type="button" onClick={() => setShowKey((v) => !v)} title={showKey ? "Ocultar clave" : "Mostrar clave"} aria-label="Mostrar u ocultar clave">
              {showKey ? <EyeOff size={16} /> : <Eye size={16} />}
            </button>
            <button
              className="btn btn-ghost btn-sm"
              type="button"
              onClick={async () => {
                try {
                  await updateSettings({ tmdbApiKey: keyDraft.trim() });
                  notify("Clave de TMDB guardada", "success");
                } catch (err) {
                  notify(String(err), "error");
                }
              }}
            >
              <Save size={14} /> Guardar
            </button>
          </div>
          <p className="field-hint">
            Sin clave, MoHov usa <strong>Cinemeta</strong> y <strong>TVmaze</strong> (metadatos generalmente en inglés). Con una clave gratuita de TMDB obtendrás sinopsis, títulos y arte en español. La clave se guarda solo en tu equipo.
          </p>
        </div>
        <div className="field-block">
          <label className="field-label" htmlFor="meta-lang">
            Idioma de metadatos de TMDB
          </label>
          <div className="inline-fields">
            <select
              id="meta-lang"
              className="select-input"
              value={langDraft}
              onChange={(e) => {
                setLangDraft(e.target.value);
                void updateSettings({ metadataLanguage: e.target.value });
              }}
            >
              <option value="es-MX">Español (México)</option>
              <option value="es-419">Español (Latinoamérica)</option>
              <option value="es-AR">Español (Argentina)</option>
              <option value="es-ES">Español (España)</option>
              <option value="en-US">Inglés (Estados Unidos)</option>
            </select>
            <span className="field-hint inline-hint">Se usa al consultar TMDB y al corregir metadatos.</span>
          </div>
        </div>
        <div className="provider-chips">
          <span className="provider-chip">
            <Globe2 size={12} /> Cinemeta
          </span>
          <span className="provider-chip">
            <Database size={12} /> Jellyfin (opcional)
          </span>
          <span className="provider-chip">
            <Tv size={12} /> TVmaze
          </span>
          <span className="provider-chip">
            <ImageIcon size={12} /> TMDB {settings.tmdbApiKey ? "activo" : "opcional"}
          </span>
        </div>
      </section>

      <AddFolderModal open={addOpen} onClose={() => setAddOpen(false)} />
      <Modal
        open={!!removeTarget}
        onClose={() => (removing ? undefined : setRemoveTarget(null))}
        title="Quitar carpeta de la biblioteca"
        subtitle="Los archivos originales no se borran; solo dejan de mostrarse en MoHov."
        size="small"
        footer={
          <>
            <button className="btn btn-ghost" onClick={() => setRemoveTarget(null)} disabled={removing}>
              Cancelar
            </button>
            <button className="btn btn-danger" onClick={confirmRemove} disabled={removing}>
              {removing ? "Quitando…" : "Quitar carpeta"}
            </button>
          </>
        }
      >
        <p className="confirm-text">
          ¿Quitar <strong>{removeTarget?.path}</strong> de la biblioteca? Se eliminarán {removeTarget?.itemCount ?? 0} título(s) de MoHov junto con su progreso de reproducción.
        </p>
      </Modal>
    </div>
  );
}

// ───────────────────────── Reproducción ─────────────────────────

function PlaybackTab() {
  const { settings, updateSettings, setDefaultVolume, bootstrap, notify } = useApp();
  const [audioDraft, setAudioDraft] = useState(settings.audioLanguage);
  const [subDraft, setSubDraft] = useState(settings.subtitleLanguage);
  useEffect(() => setAudioDraft(settings.audioLanguage), [settings.audioLanguage]);
  useEffect(() => setSubDraft(settings.subtitleLanguage), [settings.subtitleLanguage]);

  const commit = async (patch: Partial<typeof settings>) => {
    try {
      await updateSettings(patch);
    } catch (err) {
      notify(String(err), "error");
    }
  };

  const presetIcons: Record<string, React.ReactNode> = {
    auto: <Wand2 size={17} />,
    anime_fast: <Sparkles size={17} />,
    anime_hq: <Sparkles size={17} />,
    anime_clean: <Sparkles size={17} />,
    cine_sharp: <Film size={17} />,
    off: <CircleAlert size={17} />,
  };

  return (
    <div className="settings-stack">
      <section className="settings-card">
        <div className="settings-card-head">
          <h2>
            <Wand2 size={17} /> Mejora gráfica de video
          </h2>
          <p>
            Escalado y restauración en tiempo real mediante shaders GLSL sobre <strong>libmpv gpu-next</strong>. De fábrica todo se reproduce en <strong>Original</strong>; aquí eliges el preset general para películas y series sin preferencia guardada. En una serie, la mejora que elijas en el reproductor se recuerda para sus siguientes episodios; en películas el cambio del reproductor es solo para esa reproducción. También puedes usar la tecla <kbd>E</kbd>.
          </p>
        </div>
        <div className="enhancement-grid">
          {bootstrap.enhancements.map((e) => {
            const active = settings.defaultEnhancement === e.id;
            return (
              <button key={e.id} type="button" className={`enhancement-card ${active ? "active" : ""}`} onClick={() => void commit({ defaultEnhancement: e.id })} aria-pressed={active}>
                <div className="enhancement-top">
                  <span className="enhancement-icon">{presetIcons[e.id] || <Sparkles size={17} />}</span>
                  <div className="grow">
                    <div className="enhancement-name-row">
                      <strong>{e.name}</strong>
                      {e.recommended && <span className="pill pill-accent">Recomendado</span>}
                      {e.anime && <span className="pill pill-soft">Anime</span>}
                    </div>
                    <span className="enhancement-tagline">{e.tagline}</span>
                  </div>
                  <span className={`radio-dot ${active ? "on" : ""}`}>{active && <Check size={12} />}</span>
                </div>
                <p>{e.description}</p>
                <div className="enhancement-foot">
                  <span>
                    <Monitor size={12} /> {e.gpu}
                  </span>
                  {e.shaders.length > 0 && <span>{e.shaders.length} shaders</span>}
                </div>
              </button>
            );
          })}
        </div>
        <p className="settings-footnote">
          <Info size={13} /> Los shaders se aplican en la GPU. Si notas caídas de cuadros, elige «Anime4K Equilibrado» o «Original». En el reproductor puedes consultar el estado con el botón de diagnóstico del motor.
        </p>
      </section>

      <section className="settings-card">
        <div className="settings-card-head">
          <h2>
            <PlayCircle size={17} /> Reproductor
          </h2>
          <p>Motor libmpv integrado en la ventana (sin navegador ni páginas web intermedias).</p>
        </div>
        <Toggle
          label="Decodificación por hardware"
          hint="Usa la GPU (D3D11VA / NVDEC / VAAPI) para decodificar H.264, HEVC y más."
          checked={settings.hardwareDecoding}
          onChange={(v) => void commit({ hardwareDecoding: v })}
        />
        <Toggle label="Reproducir siguiente episodio automáticamente" hint="Al terminar un episodio de una serie, continúa con el siguiente." checked={settings.autoplayNext} onChange={(v) => void commit({ autoplayNext: v })} />
        <Toggle label="Recordar posición de reproducción" hint="Guarda y retoma películas y episodios donde los dejaste." checked={settings.rememberPosition} onChange={(v) => void commit({ rememberPosition: v })} />
        <Toggle label="Mostrar subtítulos automáticamente" hint="Selecciona la pista de subtítulos según tus idiomas preferidos; puedes cambiarla en el reproductor." checked={settings.subtitlesEnabled} onChange={(v) => void commit({ subtitlesEnabled: v })} />
        <p className="settings-footnote">
          <Info size={13} /> En series y películas, cuando IntroDB (introdb.app) conoce los tiempos aparecen botones flotantes para saltar el resumen, la introducción o los créditos. El salto siempre lo haces tú: nunca se adelanta solo.
        </p>
        <div className="range-row">
          <div className="setting-copy">
            <span className="setting-label">Volumen predeterminado</span>
            <span className="setting-hint">También se recuerda el último volumen usado en el reproductor.</span>
          </div>
          <div className="range-control">
            <input
              type="range"
              min={0}
              max={100}
              step={VOLUME_STEP}
              value={snapVolume(settings.volume)}
              onChange={(e) => {
                const v = snapVolume(Number(e.target.value));
                void setDefaultVolume(v);
              }}
              style={{ ["--range-progress" as string]: `${snapVolume(settings.volume)}%` }}
              aria-label="Volumen predeterminado"
              aria-valuetext={`${snapVolume(settings.volume)} %`}
            />
            <span className="range-value">{snapVolume(settings.volume)}%</span>
          </div>
        </div>
      </section>

      <section className="settings-card">
        <div className="settings-card-head">
          <h2>
            <Globe2 size={17} /> Idiomas de audio y subtítulos
          </h2>
          <p>Códigos ISO 639-2 separados por coma en orden de preferencia. Se usan para elegir las pistas automáticamente.</p>
        </div>
        <div className="two-fields">
          <div className="field-block">
            <label className="field-label" htmlFor="audio-lang">
              Idiomas de audio preferidos
            </label>
            <input
              id="audio-lang"
              className="text-input"
              value={audioDraft}
              onChange={(e) => setAudioDraft(e.target.value)}
              onBlur={() => {
                if (audioDraft.trim() !== settings.audioLanguage) void commit({ audioLanguage: audioDraft.trim() });
              }}
              placeholder="spa,es,lat,eng"
              spellCheck={false}
            />
            <p className="field-hint">spa = español, lat = latino, eng = inglés, jpn = japonés.</p>
          </div>
          <div className="field-block">
            <label className="field-label" htmlFor="sub-lang">
              Idiomas de subtítulos preferidos
            </label>
            <input
              id="sub-lang"
              className="text-input"
              value={subDraft}
              onChange={(e) => setSubDraft(e.target.value)}
              onBlur={() => {
                if (subDraft.trim() !== settings.subtitleLanguage) void commit({ subtitleLanguage: subDraft.trim() });
              }}
              placeholder="spa,es,lat,eng"
              spellCheck={false}
            />
            <p className="field-hint">Se cargan automáticamente los subtítulos externos .srt/.ass junto al video.</p>
          </div>
        </div>
      </section>
    </div>
  );
}

// ───────────────────────── Sistema ─────────────────────────

function SystemTab() {
  const { settings, updateSettings, bootstrap, notify, library } = useApp();
  const [busy, setBusy] = useState<string | null>(null);

  const commit = async (patch: Partial<typeof settings>) => {
    setBusy(Object.keys(patch)[0] || null);
    try {
      await updateSettings(patch);
      if ("autostart" in patch) notify(patch.autostart ? "Inicio automático activado" : "Inicio automático desactivado", "success");
      if ("closeToTray" in patch) notify(patch.closeToTray ? "Al cerrar, MoHov se ocultará en la bandeja" : "Al cerrar, MoHov se cerrará por completo", "info");
    } catch (err) {
      notify(String(err), "error");
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="settings-stack">
      <section className="settings-card">
        <div className="settings-card-head">
          <h2>
            <Power size={17} /> Inicio y bandeja del sistema
          </h2>
          <p>MoHov está pensado para abrirse y usarse al instante: sin cuentas, sin servidores y sin iniciar sesión.</p>
        </div>
        <Toggle
          label="Iniciar automáticamente con Windows"
          hint={
            bootstrap.autostartSupported
              ? "Registra MoHov en el inicio de sesión de tu usuario. Al arrancar con Windows se minimiza en la bandeja."
              : "Solo disponible en Windows."
          }
          checked={settings.autostart && bootstrap.autostartSupported}
          disabled={!bootstrap.autostartSupported || busy === "autostart"}
          onChange={(v) => void commit({ autostart: v })}
        />
        <Toggle label="Iniciar minimizado en la bandeja" hint="Al abrir MoHov manualmente, comienza oculto en la bandeja del sistema." checked={settings.startMinimized} disabled={busy === "startMinimized"} onChange={(v) => void commit({ startMinimized: v })} />
        <Toggle label="Al cerrar la ventana, minimizar a la bandeja" hint="El botón X oculta MoHov en la bandeja sin cerrar la reproducción ni el proceso. Usa «Salir de MoHov» para terminar." checked={settings.closeToTray} disabled={busy === "closeToTray"} onChange={(v) => void commit({ closeToTray: v })} />
        <Toggle label="Escanear la biblioteca al iniciar" hint="Comprueba si hay archivos nuevos o eliminados cada vez que se abre la app." checked={settings.scanOnStartup} disabled={busy === "scanOnStartup"} onChange={(v) => void commit({ scanOnStartup: v })} />
        <div className="system-tray-demo">
          <div className="tray-demo-icon">
            <Sparkles size={15} />
          </div>
          <div>
            <strong>Bandeja del sistema</strong>
            <p>
              Clic izquierdo en el icono de MoHov: mostrar u ocultar la ventana. Clic derecho: «Abrir MoHov» o «Salir de MoHov». Estado actual:{" "}
              {bootstrap.autostartEnabled ? "inicio automático registrado en Windows" : "inicio automático no registrado"}.
            </p>
          </div>
        </div>
      </section>

      <LocalServerCard />

      <section className="settings-card">
        <div className="settings-card-head">
          <h2>
            <HardDrive size={17} /> Datos y almacenamiento
          </h2>
          <p>Todo lo que MoHov guarda vive en tu equipo. No hay cuentas, nube propia ni telemetría.</p>
        </div>
        <div className="data-paths">
          <div>
            <span>Carpeta de datos</span>
            <code>{bootstrap.paths.dataDir}</code>
          </div>
          <div>
            <span>Biblioteca y progreso</span>
            <code>{bootstrap.paths.libraryFile}</code>
          </div>
          <div>
            <span>Caché de imágenes y shaders</span>
            <code>{bootstrap.paths.cacheDir}</code>
          </div>
          <div>
            <span>Configuración</span>
            <code>{bootstrap.paths.configFile}</code>
          </div>
        </div>
        <div className="data-summary">
          <span>
            <strong>{library.stats.movies}</strong> películas
          </span>
          <span>
            <strong>{library.stats.series}</strong> series
          </span>
          <span>
            <strong>{library.stats.episodes}</strong> episodios
          </span>
          <span>
            <strong>{formatRuntime(library.stats.totalRuntimeMin)}</strong> de contenido
          </span>
        </div>
        <div className="settings-card-foot">
          <button className="btn btn-ghost" onClick={() => api.openDataDir().catch((e) => notify(String(e), "error"))}>
            <FolderOpen size={15} /> Abrir carpeta de datos
          </button>
        </div>
      </section>

      <section className="settings-card danger-zone">
        <div className="settings-card-head">
          <h2>
            <Power size={17} /> Salir de MoHov
          </h2>
          <p>Si «Al cerrar, minimizar a la bandeja» está activo, este es el botón para cerrar el proceso por completo y guardar el progreso.</p>
        </div>
        <button className="btn btn-danger" onClick={() => api.appQuit()}>
          <Power size={15} /> Salir de MoHov
        </button>
      </section>
    </div>
  );
}

function LocalServerCard() {
  const { settings, updateSettings, notify } = useApp();
  const [status, setStatus] = useState<ServerStatus | null>(null);
  const [portDraft, setPortDraft] = useState(String(settings.localServerPort || 17876));
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(() => {
    api
      .localServerStatus()
      .then(setStatus)
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    refresh();
  }, [refresh]);
  useEffect(() => {
    setPortDraft(String(settings.localServerPort || 17876));
  }, [settings.localServerPort]);

  const running = !!status?.running;
  const portNum = Number(portDraft);
  const portValid = Number.isInteger(portNum) && portNum >= 1024 && portNum <= 65535;

  const start = async () => {
    if (!portValid) {
      notify("Usa un puerto entre 1024 y 65535.", "error");
      return;
    }
    setBusy(true);
    try {
      const st = await api.localServerStart(portNum);
      setStatus(st);
      await updateSettings({ localServerEnabled: true, localServerPort: portNum }).catch(() => undefined);
      notify(`Servidor local activo en el puerto ${portNum}`, "success");
    } catch (err) {
      notify(String(err), "error");
      refresh();
    } finally {
      setBusy(false);
    }
  };

  const stop = async () => {
    setBusy(true);
    try {
      const st = await api.localServerStop();
      setStatus(st);
      await updateSettings({ localServerEnabled: false }).catch(() => undefined);
      notify("Servidor local detenido", "info");
    } catch (err) {
      notify(String(err), "error");
    } finally {
      setBusy(false);
    }
  };

  const copyText = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      notify("Dirección copiada al portapapeles", "success");
    } catch {
      try {
        const ta = document.createElement("textarea");
        ta.value = text;
        ta.style.position = "fixed";
        ta.style.opacity = "0";
        document.body.appendChild(ta);
        ta.select();
        document.execCommand("copy");
        ta.remove();
        notify("Dirección copiada al portapapeles", "success");
      } catch {
        notify("No se pudo copiar la dirección", "error");
      }
    }
  };

  const urls = status?.urls || [];
  return (
    <section className={`settings-card local-server-card ${running ? "is-running" : ""}`}>
      <div className="settings-card-head">
        <h2>
          <Wifi size={17} /> Servidor local y app Android
        </h2>
        <p>
          Comparte tu biblioteca por Wi-Fi con la app <strong>MoHov para Android</strong> o con el navegador de cualquier dispositivo conectado a tu red. Todo se
          transmite directamente desde este equipo; no sale nada a internet.
        </p>
      </div>
      <Toggle
        label="Servidor local activo"
        hint={
          running
            ? `Activo en el puerto ${status?.port}. Mientras esté encendido, cualquier dispositivo de tu Wi-Fi puede abrir la biblioteca.`
            : "Actívalo para ver películas y series desde tu teléfono o tablet usando solo el Wi-Fi de casa."
        }
        checked={running}
        disabled={busy || (!running && !portValid)}
        onChange={(v) => {
          if (v) void start();
          else void stop();
        }}
      />
      <div className="server-config-row">
        <label className="field-label" htmlFor="local-server-port">
          Puerto
        </label>
        <div className="server-port-input">
          <input
            id="local-server-port"
            className="text-input"
            value={portDraft}
            disabled={running || busy}
            inputMode="numeric"
            onChange={(e) => setPortDraft(e.target.value.replace(/[^0-9]/g, "").slice(0, 5))}
            placeholder="17876"
            aria-label="Puerto del servidor local"
          />
        </div>
        {running ? (
          <span className="server-state is-on">
            <CircleCheck size={15} /> Servidor en marcha
          </span>
        ) : (
          <span className="server-state">
            <CircleAlert size={15} /> Servidor detenido
          </span>
        )}
      </div>
      {running && (
        <div className="server-urls">
          <span className="server-urls-label">Abre esta dirección en tu Android (misma red Wi-Fi):</span>
          {urls.length === 0 && <p className="field-hint">No se encontró una dirección de red local. Comprueba que el Wi-Fi esté conectado.</p>}
          {urls.map((url) => (
            <div key={url} className="server-url-row">
              <code>{url}</code>
              <button className="btn btn-sm btn-ghost" onClick={() => void copyText(url)} title="Copiar dirección">
                <Copy size={14} /> Copiar
              </button>
              <button className="btn btn-sm btn-ghost" onClick={() => void copyText(`${url}/app.apk`)} title="Copiar el enlace de descarga de la app Android">
                <Smartphone size={14} /> Copiar enlace APK
              </button>
            </div>
          ))}
          <div className="server-hint-box">
            <Smartphone size={17} />
            <div>
              <strong>¿Cómo conecto mi Android?</strong>
              <p>
                Instala la app <code>MoHov-android.apk</code> (incluida en el instalador y descargable desde <code>/app.apk</code>), ábrela y escribe la dirección de
                arriba. También puedes abrir esa misma dirección en Chrome. La app recuerda el servidor y sincroniza el progreso con «Continuar viendo».
              </p>
            </div>
          </div>
          <p className="field-hint">
            Nota: si un archivo está en un formato que el navegador de Android no reproduce (algunos MKV), la app lo indicará; el resto se reproduce directamente sin
            recodificar.
          </p>
        </div>
      )}
    </section>
  );
}

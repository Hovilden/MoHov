import { createContext, useContext } from "react";
import type {
  AppSettings,
  AppearanceSettings,
  Bootstrap,
  LibraryPayload,
  Route,
  ScanProgress,
  ScanResult,
  SettingsTab,
  ProgressEntry,
  ToastMessage,
} from "./lib/types";

export interface PlayOpts {
  episodeId?: string | null;
  fromStart?: boolean;
}

export interface AppContextValue {
  bootstrap: Bootstrap;
  library: LibraryPayload;
  settings: AppSettings;
  scanning: boolean;
  scanProgress: ScanProgress | null;
  currentRoute: Route;
  toasts: ToastMessage[];
  notify: (text: string, kind?: ToastMessage["kind"]) => void;
  dismissToast: (id: number) => void;
  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  updateAppearance: (patch: Partial<AppearanceSettings>) => void;
  /** Actualiza el volumen recordado en la interfaz sin reescribir config.json (lo hace el reproductor). */
  syncVolume: (volume: number) => void;
  /** Guarda el volumen predeterminado desde Configuración (sin tocar el reproductor). */
  setDefaultVolume: (volume: number) => Promise<void>;
  navigate: (route: Route) => void;
  replaceRoute: (route: Route) => void;
  goBack: () => void;
  goForward: () => void;
  openDetail: (id: string) => void;
  openCollection: (id: string) => void;
  playItem: (id: string, opts?: PlayOpts) => Promise<void>;
  rescan: () => Promise<ScanResult>;
  completeMetadata: () => Promise<ScanResult>;
  openSettings: (tab?: SettingsTab) => void;
  mergeProgress: (entry: ProgressEntry | null) => void;
  /** Quita un título de «Continuar viendo» sin borrar su progreso. */
  dismissContinue: (mediaId: string) => Promise<void>;
}

export const AppContext = createContext<AppContextValue | null>(null);

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp debe usarse dentro de AppContext.Provider");
  return ctx;
}

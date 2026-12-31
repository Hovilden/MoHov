import type { AppearanceSettings } from "./types";

export const THEME_PROFILES = [
  { value: "original", label: "Original", hint: "Grises neutros de siempre." },
  { value: "midnight", label: "Midnight", hint: "Fondos casi negros, más contraste." },
  { value: "amethyst", label: "Amethyst", hint: "Grises con matiz morado." },
  { value: "rosewood", label: "Rosewood", hint: "Grises con matiz rosado." },
  { value: "ember", label: "Ember", hint: "Grises con matiz naranja." },
  { value: "forest", label: "Forest", hint: "Grises con matiz verde bosque." },
  { value: "abyss", label: "Abyss", hint: "Grises con matiz azul profundo." },
  { value: "amber", label: "Amber", hint: "Grises con matiz ámbar." },
] as const;

export const ACCENT_PRESETS = [
  { label: "Crimson", value: "#8f1418" },
  { label: "Rojo", value: "#c0392b" },
  { label: "Naranja", value: "#e67e22" },
  { label: "Amarillo", value: "#f5b301" },
  { label: "Verde", value: "#43b581" },
  { label: "Cian", value: "#17a2b8" },
  { label: "Azul", value: "#3b82f6" },
  { label: "Morado", value: "#9146ff" },
  { label: "Rosa", value: "#ff4f9d" },
  { label: "Cereza", value: "#840000" },
] as const;

export const PROFILE_TONES: Record<string, { dark: [string, string, string]; light: [string, string, string] }> = {
  original: { dark: ["#9a9aa1", "#6b6b72", "#3a3a40"], light: ["#5b5b64", "#71717a", "#d3d3da"] },
  midnight: { dark: ["#86868f", "#535359", "#242428"], light: ["#5a5e65", "#6e737d", "#d4d6d9"] },
  amethyst: { dark: ["#9f86b5", "#705489", "#3e2e4c"], light: ["#61506f", "#776388", "#d7d0dd"] },
  rosewood: { dark: ["#b58699", "#895469", "#4c2e3a"], light: ["#704f5c", "#896272", "#ddd0d5"] },
  ember: { dark: ["#b99682", "#8d6650", "#4e382c"], light: ["#735a4c", "#8d6f5e", "#dfd4ce"] },
  forest: { dark: ["#8ab19a", "#58856b", "#31493b"], light: ["#516e5d", "#648773", "#d0ddd5"] },
  abyss: { dark: ["#849cb7", "#526d8b", "#2d3c4d"], light: ["#4e5e71", "#60748b", "#cfd6de"] },
  amber: { dark: ["#b9aa82", "#8d7d50", "#4e452c"], light: ["#73684c", "#8d805e", "#dfdace"] },
};

function hexToRgb(hex: string): [number, number, number] {
  let clean = hex.replace("#", "").trim();
  if (clean.length === 3) {
    clean = clean
      .split("")
      .map((c) => c + c)
      .join("");
  }
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return [143, 20, 24];
  const n = parseInt(clean, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function rgbToHex(r: number, g: number, b: number): string {
  const to = (v: number) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, "0");
  return `#${to(r)}${to(g)}${to(b)}`;
}

export function mixHex(a: string, b: string, amount: number): string {
  const [r1, g1, b1] = hexToRgb(a);
  const [r2, g2, b2] = hexToRgb(b);
  return rgbToHex(r1 + (r2 - r1) * amount, g1 + (g2 - g1) * amount, b1 + (b2 - b1) * amount);
}

function relativeLuminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex).map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function resolveTheme(theme: string): "dark" | "light" {
  if (theme === "light") return "light";
  if (theme === "auto") {
    try {
      return window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
    } catch {
      return "dark";
    }
  }
  return "dark";
}

export function applyAppearance(appearance: AppearanceSettings): void {
  const root = document.documentElement;
  const resolved = resolveTheme(appearance.theme);
  root.dataset.theme = resolved;
  root.dataset.profile = appearance.profile || "original";
  root.dataset.reduceMotion = appearance.reduceMotion ? "true" : "false";
  root.dataset.cardSize = appearance.cardSize || "normal";

  const accent = /^#[0-9a-fA-F]{6}$/.test(appearance.accent) ? appearance.accent : "#8f1418";
  const [r, g, b] = hexToRgb(accent);
  const strong = resolved === "dark" ? mixHex(accent, "#ffffff", 0.28) : mixHex(accent, "#000000", 0.08);
  const luminance = relativeLuminance(accent);
  const onAccent = luminance > 0.42 ? "#141418" : "#ffffff";
  const style = root.style;
  style.setProperty("--accent", accent);
  style.setProperty("--accent-strong", strong);
  style.setProperty("--accent-soft", `rgba(${r}, ${g}, ${b}, ${resolved === "dark" ? 0.16 : 0.12})`);
  style.setProperty("--accent-rgb", `${r}, ${g}, ${b}`);
  style.setProperty("--on-accent", onAccent);
  style.setProperty("--ui-brightness", String(Math.max(75, Math.min(125, appearance.brightness || 100)) / 100));
  const meta = document.querySelector('meta[name="color-scheme"]');
  if (meta) meta.setAttribute("content", resolved === "dark" ? "dark" : "light");
}

/** Observa cambios del sistema cuando el tema es automático. */
export function watchSystemTheme(getAppearance: () => AppearanceSettings): () => void {
  try {
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    const handler = () => {
      const ap = getAppearance();
      if (ap.theme === "auto") applyAppearance(ap);
    };
    mq.addEventListener("change", handler);
    return () => mq.removeEventListener("change", handler);
  } catch {
    return () => undefined;
  }
}

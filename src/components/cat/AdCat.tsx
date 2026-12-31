import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Gift, X } from "@keyline-icons/react";
import { api } from "../../lib/api";
import { DONATION_LINKS } from "../../lib/donationLinks";
import { CAT_SVG } from "./catSvg";
import {
  CAT_DURATION,
  CAT_GREETINGS_ES,
  CAT_KEYS,
  CAT_LAYERS,
  CAT_PIVOTS,
  type CatKey,
  type CatLayerDef,
} from "./catAnim";

type Side = "left" | "right";
type CatValues = { x: number; y: number; r: number; sx: number; sy: number; o: number };

const EASE: Record<string, (u: number) => number> = {
  suave: (u) => (u < 0.5 ? 4 * u * u * u : 1 - Math.pow(-2 * u + 2, 3) / 2),
  entrada: (u) => u * u * u,
  salida: (u) => 1 - Math.pow(1 - u, 3),
  rebote: (u) => 1 + 2.70158 * Math.pow(u - 1, 3) + 1.70158 * Math.pow(u - 1, 2),
  escalon: () => 0,
};

const PROPS: [keyof CatValues, number][] = [
  ["x", 0],
  ["y", 0],
  ["r", 0],
  ["sx", 1],
  ["sy", 1],
  ["o", 1],
];

/** Capas cuyo movimiento se intercambia con su par al espejar (la pata que
 * saluda, la oreja, los bigotes): las piezas siguen dibujadas igual, solo se
 * invierte el movimiento para el lado izquierdo. */
const MIRROR_PAIR: Record<string, string> = {
  pawL: "pawR",
  pawR: "pawL",
  earL: "earR",
  earR: "earL",
  whL: "whR",
  whR: "whL",
};

function mirrorKeys(): Record<string, CatKey[]> {
  const out: Record<string, CatKey[]> = {};
  for (const id of Object.keys(CAT_KEYS)) {
    const source = CAT_KEYS[MIRROR_PAIR[id] ?? id] ?? CAT_KEYS[id] ?? [];
    out[id] = source.map((key) => {
      const v = { ...key.v };
      if ("x" in v) v.x = -v.x;
      if ("r" in v) v.r = -v.r;
      return { ...key, v };
    });
  }
  return out;
}

const MIRRORED_KEYS = mirrorKeys();

function valueAt(keys: CatKey[], prop: keyof CatValues, t: number, fallback: number): number {
  let a: CatKey | null = null;
  let b: CatKey | null = null;
  for (const key of keys) {
    if (!(prop in key.v)) continue;
    if (key.t <= t) a = key;
    else {
      b = key;
      break;
    }
  }
  if (!a) return b ? (b.v[prop] ?? fallback) : fallback;
  if (!b) return a.v[prop] ?? fallback;
  const aa = a.v[prop] ?? fallback;
  const bb = b.v[prop] ?? fallback;
  const ease = EASE[a.e ?? "suave"] ?? EASE.suave;
  const span = b.t - a.t;
  const u = span > 0 ? (t - a.t) / span : 1;
  return aa + (bb - aa) * ease(Math.min(1, Math.max(0, u)));
}

function valuesOf(layer: CatLayerDef, keys: Record<string, CatKey[]>, t: number): CatValues {
  const list = keys[layer.id] ?? [];
  const out = {} as CatValues;
  for (const [prop, def] of PROPS) {
    const fallback = layer.def && layer.def[prop] != null ? layer.def[prop] : def;
    out[prop] = valueAt(list, prop, t, fallback);
  }
  return out;
}

// El globito tiene que entrar en el recorte de la capa (335 unidades de
// ancho): del lado izquierdo arranca en x=194 y del derecho termina en x=326.
// Los saludos son cortos, pero si alguno es más largo se achica la tipografía
// lo justo para que el texto no se corte.
const BUBBLE_FONT = 15;
const BUBBLE_MIN_FONT = 10.5;
const BUBBLE_PAD_X = 13;
const BUBBLE_MAX_W = 134;

/** Dibuja el SVG y corre la animación de una visita (9.2 s) para el lado
 * indicado. El SVG se inyecta tal cual el HTML original y se animan sus capas
 * con requestAnimationFrame, igual que el script original. */
function CatVisual({ side, greeting }: { side: Side; greeting: string }) {
  const hostRef = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const host = hostRef.current;
    const svg = host?.querySelector("svg") as SVGSVGElement | null;
    if (!host || !svg) return;

    // Recorte alrededor de la zona activa (gato + globito): mantiene el texto
    // legible sin ocupar media pantalla. A la izquierda se recorta el lado
    // espejo, sin transformar (voltear) las piezas del gato.
    svg.setAttribute("viewBox", side === "right" ? "185 140 335 180" : "0 140 335 180");
    svg.setAttribute("preserveAspectRatio", "xMidYMid meet");
    const catRoot = svg.querySelector("#cat-root") as SVGGElement | null;
    if (catRoot) {
      catRoot.setAttribute("transform", side === "left" ? "translate(-150 35)" : "translate(240 35)");
    }

    const bt = svg.querySelector("#btext") as SVGTextElement | null;
    const br = svg.querySelector("#brect") as SVGRectElement | null;
    const tip = svg.querySelector("#bubble > path") as SVGPathElement | null;
    if (bt) bt.textContent = greeting;
    if (bt && br) {
      bt.setAttribute("font-size", String(BUBBLE_FONT));
      let textWidth = 0;
      try {
        textWidth = bt.getComputedTextLength();
      } catch {
        textWidth = 0;
      }
      if (!textWidth) textWidth = Math.max(0, greeting.length * 7.2);
      let fontSize = BUBBLE_FONT;
      const available = BUBBLE_MAX_W - BUBBLE_PAD_X * 2;
      if (textWidth > available) {
        fontSize = Math.max(BUBBLE_MIN_FONT, (BUBBLE_FONT * available) / textWidth);
        bt.setAttribute("font-size", fontSize.toFixed(2));
        try {
          textWidth = bt.getComputedTextLength();
        } catch {
          textWidth = (textWidth * fontSize) / BUBBLE_FONT;
        }
      }
      const w = Math.min(BUBBLE_MAX_W, Math.max(60, textWidth + BUBBLE_PAD_X * 2));
      if (side === "right") {
        br.setAttribute("x", String(326 - w));
        br.setAttribute("width", String(w));
        bt.setAttribute("x", String(326 - w + BUBBLE_PAD_X));
        tip?.setAttribute("d", "M325 231 L339 240 L325 249 Z");
      } else {
        br.setAttribute("x", "194");
        br.setAttribute("width", String(w));
        bt.setAttribute("x", String(194 + BUBBLE_PAD_X));
        tip?.setAttribute("d", "M195 231 L181 240 L195 249 Z");
      }
    }

    const keys = side === "left" ? MIRRORED_KEYS : CAT_KEYS;
    const bound = CAT_LAYERS.map((layer) => ({
      layer,
      nodes: Array.from(svg.querySelectorAll(layer.sel)) as SVGElement[],
      lastTransform: "",
      lastOpacity: -1,
    }));

    const apply = (t: number) => {
      for (const item of bound) {
        const { layer } = item;
        const v = valuesOf(layer, keys, t);
        const pivot: [number, number] =
          layer.id === "bubble" && side === "left"
            ? [181, 240]
            : CAT_PIVOTS[layer.id] ?? layer.p;
        const transform = `translate(${pivot[0] + v.x} ${pivot[1] + v.y}) rotate(${v.r}) scale(${v.sx} ${v.sy}) translate(${-pivot[0]} ${-pivot[1]})`;
        const opacity = Math.min(1, Math.max(0, v.o));
        if (item.lastTransform !== transform) {
          for (const node of item.nodes) node.setAttribute("transform", transform);
          item.lastTransform = transform;
        }
        if (item.lastOpacity !== opacity) {
          for (const node of item.nodes) node.setAttribute("opacity", String(opacity));
          item.lastOpacity = opacity;
        }
      }
    };

    apply(0);
    let raf = 0;
    let last = 0;
    let t = 0;
    const tick = (now: number) => {
      if (!last) last = now;
      t += Math.min((now - last) / 1000, 0.1);
      last = now;
      if (t >= CAT_DURATION) {
        apply(CAT_DURATION);
        raf = 0;
        return;
      }
      apply(t);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => {
      if (raf) cancelAnimationFrame(raf);
    };
  }, [side, greeting]);

  return (
    <div
      ref={hostRef}
      className="ad-cat-visual"
      dangerouslySetInnerHTML={{ __html: CAT_SVG }}
    />
  );
}

const DURATION_MS = Math.round(CAT_DURATION * 1000) + 150;
// Al terminar la animación, el gato y la cajita se despiden con una
// animación de salida (~0.42 s) antes de desmontarse.
const LEAVE_MS = 520;
// Cierre animado del mini menú de donación.
const MENU_LEAVE_MS = 170;
// No muy seguido: la primera visita tarda entre 30 y 50 s, y luego pasa cada
// 4 a 8 minutos (una sola pasada de ~9 s + salida por visita).
const FIRST_MIN_MS = 12_000;
const FIRST_MAX_MS = 20_000;
const NEXT_MIN_MS = 4 * 60_000;
const NEXT_MAX_MS = 8 * 60_000;

function randomBetween(min: number, max: number): number {
  return min + Math.random() * (max - min);
}

/**
 * "Publicidad" de MoHov: un gatito animado que aparece de vez en cuando en
 * una esquina del recuadro redondeado de contenido (izquierda o derecha al
 * azar), con un globito de saludo que invita a donar y una cajita en la
 * esquina para abrir el mini menú de donación. La capa del gato no bloquea
 * clics; al pasar el mouse por encima se vuelve translúcido de forma gradual
 * para dejar ver la interfaz. El switch General > "Mostrar gatito de donaciones" lo
 * desactiva por completo.
 */
export function AdCat({ hidden, onDisable }: { hidden: boolean; onDisable?: () => void }) {
  const [visit, setVisit] = useState<{ key: number; side: Side; textIndex: number } | null>(null);
  const [catFinished, setCatFinished] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [menuClosing, setMenuClosing] = useState(false);
  const [hovered, setHovered] = useState(false);
  const sequence = useRef(0);
  const lastGreeting = useRef(-1);
  const layerRef = useRef<HTMLDivElement>(null);
  const boxRef = useRef<HTMLButtonElement>(null);
  const popRef = useRef<HTMLDivElement>(null);
  const startTimer = useRef<number | undefined>(undefined);
  const endTimer = useRef<number | undefined>(undefined);
  const menuLeaveTimer = useRef<number | undefined>(undefined);
  const scheduleNextRef = useRef<() => void>(() => {});

  const greetings = CAT_GREETINGS_ES;
  const greetingsRef = useRef(greetings);
  greetingsRef.current = greetings;
  const greeting = greetings[visit?.textIndex ?? 0] ?? greetings[0];

  useEffect(() => {
    if (hidden) {
      if (startTimer.current) window.clearTimeout(startTimer.current);
      if (endTimer.current) window.clearTimeout(endTimer.current);
      if (menuLeaveTimer.current) window.clearTimeout(menuLeaveTimer.current);
      startTimer.current = undefined;
      endTimer.current = undefined;
      menuLeaveTimer.current = undefined;
      scheduleNextRef.current = () => {};
      setVisit(null);
      setCatFinished(false);
      setLeaving(false);
      setMenuOpen(false);
      setMenuClosing(false);
      setHovered(false);
      return;
    }
    let cancelled = false;
    const schedule = (delay: number) => {
      if (startTimer.current) window.clearTimeout(startTimer.current);
      startTimer.current = window.setTimeout(() => {
        if (cancelled) return;
        const key = ++sequence.current;
        const side: Side = Math.random() < 0.5 ? "left" : "right";
        // Saludo al azar entre los textos de donación, sin repetir el anterior.
        const list = greetingsRef.current;
        let textIndex = Math.floor(Math.random() * list.length);
        if (list.length > 1 && textIndex === lastGreeting.current) {
          textIndex = (textIndex + 1) % list.length;
        }
        lastGreeting.current = textIndex;
        setHovered(false);
        setMenuOpen(false);
        setMenuClosing(false);
        setLeaving(false);
        setCatFinished(false);
        setVisit({ key, side, textIndex });
        endTimer.current = window.setTimeout(() => {
          if (!cancelled) setCatFinished(true);
        }, DURATION_MS);
      }, delay);
    };
    scheduleNextRef.current = () => schedule(randomBetween(NEXT_MIN_MS, NEXT_MAX_MS));
    schedule(randomBetween(FIRST_MIN_MS, FIRST_MAX_MS));
    return () => {
      cancelled = true;
      if (startTimer.current) window.clearTimeout(startTimer.current);
      if (endTimer.current) window.clearTimeout(endTimer.current);
      startTimer.current = undefined;
      endTimer.current = undefined;
      scheduleNextRef.current = () => {};
    };
  }, [hidden]);

  // Cuando termina la animación (y el menú de donación está cerrado), la
  // visita pasa a la fase de salida: el gato se desvanece y la cajita se
  // despide con su animación; recién después se desmonta y se agenda la
  // siguiente.
  // v0.97.1: si la ventana se minimiza o se oculta a la bandeja con una
  // visita en curso, se corta en el acto (sin animación de salida ni capas
  // montadas) y se agenda la próxima con el intervalo normal.
  useEffect(() => {
    if (!visit || !catFinished || menuOpen || hidden) return;
    setLeaving(true);
    const timer = window.setTimeout(() => {
      setVisit(null);
      setCatFinished(false);
      setLeaving(false);
      scheduleNextRef.current();
    }, LEAVE_MS);
    return () => window.clearTimeout(timer);
  }, [visit, catFinished, menuOpen, hidden]);

  // Hover por coordenadas: la capa del gato tiene pointer-events: none para
  // no bloquear clics; así se detecta igual y se vuelve translúcida.
  useEffect(() => {
    if (!visit) {
      setHovered(false);
      return;
    }
    const onMove = (event: PointerEvent) => {
      const el = layerRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      const inside =
        event.clientX >= rect.left &&
        event.clientX <= rect.right &&
        event.clientY >= rect.top &&
        event.clientY <= rect.bottom;
      setHovered((prev) => (prev === inside ? prev : inside));
    };
    window.addEventListener("pointermove", onMove, { passive: true });
    return () => window.removeEventListener("pointermove", onMove);
  }, [visit]);

  // Cierre animado del mini menú: primero se reproduce la salida y recién
  // después se desmonta.
  const requestCloseMenu = useCallback(() => {
    if (!menuOpen || menuClosing) return;
    setMenuClosing(true);
    if (menuLeaveTimer.current) window.clearTimeout(menuLeaveTimer.current);
    menuLeaveTimer.current = window.setTimeout(() => {
      menuLeaveTimer.current = undefined;
      setMenuOpen(false);
      setMenuClosing(false);
    }, MENU_LEAVE_MS);
  }, [menuOpen, menuClosing]);

  const toggleMenu = useCallback(() => {
    if (menuOpen) {
      requestCloseMenu();
      return;
    }
    if (menuLeaveTimer.current) {
      window.clearTimeout(menuLeaveTimer.current);
      menuLeaveTimer.current = undefined;
    }
    setMenuClosing(false);
    setMenuOpen(true);
  }, [menuOpen, requestCloseMenu]);

  // Cerrar el mini menú al hacer clic afuera o Escape.
  useEffect(() => {
    if (!menuOpen) return;
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (popRef.current?.contains(target)) return;
      if (boxRef.current?.contains(target)) return;
      requestCloseMenu();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") requestCloseMenu();
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [menuOpen, requestCloseMenu]);

  // Limpiar el timer de cierre del menú si el componente se desmonta.
  useEffect(() => {
    return () => {
      if (menuLeaveTimer.current) window.clearTimeout(menuLeaveTimer.current);
    };
  }, []);

  if (!visit) return null;

  const supportLabel = "Apoyar a MoHov";
  const menuIntro = "Si te gusta la app, puedes apoyar el proyecto aquí:";

  return (
    <>
      <div
        ref={layerRef}
        className={`ad-cat-layer ad-cat-${visit.side}${hovered ? " is-ghost" : ""}${leaving ? " is-leaving" : ""}`}
      >
        <CatVisual key={visit.key} side={visit.side} greeting={greeting} />
        <button
          ref={boxRef}
          type="button"
          className="ad-cat-box"
          aria-label={supportLabel}
          aria-haspopup="dialog"
          aria-expanded={menuOpen && !menuClosing}
          onClick={toggleMenu}
        >
          <Gift size={14} />
        </button>
      </div>
      {menuOpen && (
        <div
          ref={popRef}
          className={`ad-donate-popover ad-donate-${visit.side}${menuClosing ? " is-closing" : ""}`}
          role="dialog"
          aria-label={supportLabel}
        >
          <div className="ad-donate-head">
            <strong>{supportLabel}</strong>
            <button type="button" className="ad-donate-close" onClick={requestCloseMenu} title="Cerrar" aria-label="Cerrar">
              <X size={12} />
            </button>
          </div>
          <p className="ad-donate-intro">{menuIntro}</p>
          <div className="ad-donate-links">
            {DONATION_LINKS.map((link) => (
              <a
                key={link.id}
                className="ad-donate-link"
                href={link.url}
                title={link.title}
                onClick={(event) => {
                  event.preventDefault();
                  api.openExternal(link.url).catch(() => undefined);
                  requestCloseMenu();
                }}
              >
                <span className="ad-donate-link-label">{link.label}</span>
                <span className="ad-donate-link-sub">{link.subtitle}</span>
              </a>
            ))}
          </div>
          <button
            type="button"
            className="ad-donate-disable"
            onClick={() => {
              requestCloseMenu();
              onDisable?.();
            }}
          >
            No volver a mostrar el gatito
          </button>
        </div>
      )}
    </>
  );
}

export default AdCat;

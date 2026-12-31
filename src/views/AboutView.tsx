import { useState } from "react";
import { BookOpen, ChevronRight, Clapperboard, CodeXml as Code2, Database, Film, FolderOpen, Gift, Globe as Globe2, Heart, History, Layers, Link, CirclePlay as PlayCircle, Server, ShieldCheck, Sparkles, Tv, WandSparkles as Wand2 } from "@keyline-icons/react";
import { useApp } from "../AppContext";
import { api } from "../lib/api";
import { CREATOR, DONATION_LINKS } from "../lib/donationLinks";
import { Modal } from "../components/Modal";
import { BrandMark } from "../components/TitleBar";
import { formatLongRuntime } from "../lib/format";
import licensesText from "../assets/THIRD_PARTY_LICENSES.txt?raw";
import hovildenAvatar from "../assets/hovilden.webp";

const CREDITS: Array<{ name: string; role: string; license: string }> = [
  { name: "Tauri 2", role: "Contenedor nativo, ventana, bandeja y puente IPC", license: "Apache-2.0 / MIT" },
  { name: "Rust", role: "Backend: biblioteca, metadatos, reproductor y sistema", license: "MIT / Apache-2.0" },
  { name: "libmpv / mpv", role: "Motor de reproducción y renderizado GPU (gpu-next)", license: "LGPL-2.1+ / GPL" },
  { name: "FFmpeg", role: "Decodificación de audio y video (dentro de libmpv)", license: "LGPL / GPL" },
  { name: "OpenPlayer (AreChen)", role: "Referencia de arquitectura del reproductor Rust + libmpv", license: "GPL-3.0" },
  { name: "Anime4K v4 (bloc97)", role: "Mejora y escalado neuronal en tiempo real para anime", license: "MIT" },
  { name: "ArtCNN (Artoriuz)", role: "Restauración y nitidez de luminancia para imagen real", license: "MIT" },
  { name: "KrigBilateral (Shiandow)", role: "Escalado de crominancia de alta calidad", license: "LGPL-3.0" },
  { name: "Jellyfin", role: "Integración opcional para reutilizar metadatos locales (solo lectura)", license: "GPL-2.0" },
  { name: "Cinemeta / Stremio", role: "Catálogo público de búsqueda y arte en línea", license: "Servicio público" },
  { name: "TVmaze", role: "Respaldo de metadatos y fotos de reparto para series", license: "CC BY-SA" },
  { name: "IntroDB", role: "Tiempos de introducción, resumen y créditos de series y películas", license: "Servicio público" },
  { name: "TMDB", role: "Metadatos e imágenes en español (clave opcional del usuario)", license: "API pública" },
  { name: "React + Vite + TypeScript", role: "Interfaz de usuario", license: "MIT" },
  { name: "Keyline Icons", role: "Iconografía de línea (keylineicons.com)", license: "MIT" },
  { name: "Manrope", role: "Tipografía de la interfaz", license: "SIL OFL 1.1" },
];

export function AboutView() {
  const { bootstrap, library, navigate, openSettings, notify, settings, updateSettings } = useApp();
  const stats = library.stats;
  const [licensesOpen, setLicensesOpen] = useState(false);
  const hours = stats.totalRuntimeMin / 60;
  const openLink = (url: string) => {
    api.openExternal(url).catch((err) => notify(String(err), "error"));
  };

  return (
    <div className="page about-page">
      <section className="about-hero">
        <div className="about-glow" />
        <div className="about-identity">
          <BrandMark size={64} />
          <div>
            <div className="about-title-row">
              <h1>MoHov</h1>
              <span className="pill pill-accent">Versión {bootstrap.appVersion}</span>
            </div>
            <p className="about-tagline">Tu biblioteca. Tu reproductor. Sin cuentas.</p>
            <p className="about-lead">
              MoHov convierte tus carpetas de películas y series en una biblioteca cinematográfica lista para usar: elige tus carpetas, la app identifica cada título,
              descarga sus portadas y metadatos, y reproduce. Sin usuarios, sin contraseñas, sin servidores intermedios y sin páginas web disfrazadas de reproductor.
            </p>
          </div>
        </div>
        <div className="about-stats">
          <div>
            <Film size={17} />
            <strong>{stats.movies}</strong>
            <span>Películas</span>
          </div>
          <div>
            <Tv size={17} />
            <strong>{stats.series}</strong>
            <span>Series</span>
          </div>
          <div>
            <Layers size={17} />
            <strong>{stats.episodes}</strong>
            <span>Episodios</span>
          </div>
          <div>
            <Clapperboard size={17} />
            <strong>{formatLongRuntime(stats.totalRuntimeMin)}</strong>
            <span>{Math.round(hours)} horas de contenido</span>
          </div>
          <div>
            <Sparkles size={17} />
            <strong>{stats.genres}</strong>
            <span>Géneros</span>
          </div>
        </div>
      </section>

      <section className="about-card about-creator">
        <img className="about-creator-avatar" src={hovildenAvatar} alt="Hovilden" />
        <div className="about-creator-text">
          <span className="about-kicker">Creador</span>
          <h2>Hovilden</h2>
          <p>
            MoHov es un proyecto personal creado y mantenido por <strong>Hovilden</strong>. Nació para convertir tus carpetas de películas y series en una biblioteca
            bonita y cómoda sin depender de cuentas ni servidores. Si te resulta útil, puedes seguir sus redes o apoyar el proyecto con una donación.
          </p>
          <div className="about-social-links">
            <a
              className="about-social-link"
              href={CREATOR.socialUrl}
              title="Redes de Hovilden"
              rel="noreferrer"
              onClick={(event) => {
                event.preventDefault();
                openLink(CREATOR.socialUrl);
              }}
            >
              <Link size={14} />
              <span>{CREATOR.socialLabel}</span>
            </a>
            {DONATION_LINKS.map((link) => (
              <a
                key={link.id}
                className="about-social-link about-donate-link"
                href={link.url}
                title={link.title}
                aria-label={link.title}
                rel="noreferrer"
                onClick={(event) => {
                  event.preventDefault();
                  openLink(link.url);
                }}
              >
                <Gift size={14} />
                <span>{link.label}</span>
              </a>
            ))}
          </div>
          <div className="about-creator-actions">
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={() => void updateSettings({ hideDonationCat: !settings.hideDonationCat })}
            >
              <Heart size={14} />
              {settings.hideDonationCat ? "Mostrar gatito de donaciones" : "Ocultar gatito de donaciones"}
            </button>
            <span className="about-creator-note">
              {settings.hideDonationCat
                ? "El gatito está desactivado. Puedes volver a mostrarlo cuando quieras."
                : "El gatito aparece de vez en cuando en una esquina; puedes desactivarlo aquí o desde su menú."}
            </span>
          </div>
        </div>
      </section>

      <div className="about-grid">
        <section className="about-card">
          <div className="about-card-icon">
            <PlayCircle size={19} />
          </div>
          <h2>Reproductor cinematográfico flotante</h2>
          <p>
            El video se dibuja a pantalla completa en una superficie nativa sincronizada con la ventana mediante <strong>libmpv</strong> y su salida{" "}
            <strong>gpu-next</strong>, siguiendo la arquitectura en Rust de <strong>OpenPlayer</strong>. La interfaz (título, barra de progreso, pistas de audio y
            subtítulos, mejora gráfica y autoplay) flota en capas translúcidas sobre el video, se oculta con la inactividad y nunca reduce el área de reproducción.
          </p>
          <ul className="about-list">
            <li>Superficie de video propia tras una ventana transparente: los controles se dibujan encima sin recortar la imagen.</li>
            <li>Clic simple para pausar o reanudar, doble clic para pantalla completa; audio, subtítulos y mejora gráfica en paneles flotantes.</li>
            <li>Episodio anterior y siguiente (Re Pág / Av Pág); la mejora gráfica elegida se recuerda entre episodios y sesiones.</li>
            <li>Detección automática de introducciones, resúmenes y endings con <strong>IntroDB</strong> y botón flotante para saltarlos.</li>
            <li>Decodificación por hardware D3D11VA / NVDEC / VAAPI, reanudación, «Continuar viendo» y autoplay del siguiente episodio.</li>
            <li>Atajos: Espacio, flechas, M (silenciar), F (pantalla completa), E (mejora gráfica).</li>
          </ul>
        </section>

        <section className="about-card about-card-accent">
          <div className="about-card-icon">
            <Wand2 size={19} />
          </div>
          <h2>Mejora gráfica en tiempo real</h2>
          <p>
            Para contenido antiguo o de baja resolución como <strong>Yu-Gi-Oh!</strong> (archivos de 640×360), MoHov aplica shaders neuronales sobre la GPU mientras
            reproduce, sin recodificar ni ocupar espacio extra:
          </p>
          <ul className="about-list">
            <li>
              <strong>Anime4K v4</strong> (bloc97): Modo A rápido y HQ para reconstruir líneas y compresión, y Modo C para limpiar ruido. Escala en dos pasos x2 con
              auto-reducción al tamaño de pantalla.
            </li>
            <li>
              <strong>ArtCNN C4F16_DS + KrigBilateral</strong>: presets «Cine · Nitidez» para imagen real, con denoising, nitidez de luminancia y crominancia de alta calidad.
            </li>
            <li>
              Por defecto se reproduce en <strong>Original</strong>; se activa desde el selector del reproductor o con la tecla <kbd>E</kbd>. En las series la mejora elegida se recuerda para el resto de episodios.
            </li>
          </ul>
          <p className="about-note">
            Se evaluaron también Real-ESRGAN y Video2X: ofrecen resultados excelentes para reescalado offline, pero no son aptos para reproducción en tiempo real ni para
            activar/desactivar al vuelo. Por eso MoHov usa shaders GLSL ejecutados por la GPU en cada cuadro.
          </p>
        </section>

        <section className="about-card">
          <div className="about-card-icon">
            <Database size={19} />
          </div>
          <h2>Biblioteca local y metadatos</h2>
          <p>
            MoHov funciona por sí solo: añade tus carpetas de películas y series y la aplicación identifica cada título, descarga sus portadas, fondos, sinopsis y
            reparto, y queda lista para reproducir. Si además tienes Jellyfin instalado, puede reutilizar su configuración e imágenes en modo de solo lectura, pero
            <strong> no es obligatorio ni necesario</strong>.
          </p>
          <ul className="about-list">
            <li>Escaneo de películas, series, temporadas y episodios con detección de nombres T01E02, S01E02, 1x02, Episodio 7, etiquetas de fansub y numeración simple.</li>
            <li>Identificación y descarga automática de pósters, fondos, logos, sinopsis, reparto y géneros desde Cinemeta, TVmaze y TMDB (opcional).</li>
            <li>Historial con alta de películas por búsqueda web, calificaciones de 0 a 10 estrellas y buscador local difuso más catálogos en línea.</li>
            <li>Integración opcional con Jellyfin: si está instalado en el equipo, reutiliza sus carpetas y metadatos locales sin iniciar sesión ni modificar nada.</li>
          </ul>
        </section>

        <section className="about-card">
          <div className="about-card-icon">
            <ShieldCheck size={19} />
          </div>
          <h2>Privacidad y uso local</h2>
          <p>
            MoHov no tiene inicio de sesión ni perfiles: cualquier persona que abra el programa en tu PC accede a la biblioteca. Los datos de la app viven en{" "}
            <code>{bootstrap.paths.dataDir}</code>. Las únicas conexiones a internet son las consultas a las APIs públicas de metadatos e imágenes cuando faltan datos.
          </p>
          <div className="about-path-actions">
            <button className="btn btn-ghost btn-sm" onClick={() => api.openDataDir().catch((e) => notify(String(e), "error"))}>
              <FolderOpen size={14} /> Abrir carpeta de datos
            </button>
            <button className="btn btn-ghost btn-sm" onClick={() => openSettings("library")}>
              <Server size={14} /> Gestionar biblioteca
            </button>
          </div>
        </section>

        <section className="about-card">
          <div className="about-card-icon">
            <History size={19} />
          </div>
          <h2>Historial, calificaciones y Wi-Fi</h2>
          <p>
            Cada título terminado o eliminado deja una ficha en el <strong>Historial</strong> con una única imagen. Al llegar a los créditos (o al final de una
            temporada) puedes calificarlo de 0 a 10 estrellas; las series se resumen por temporadas, nunca por episodios.
          </p>
          <ul className="about-list">
            <li>Tres puntos en tarjetas y fichas para borrar del disco con confirmación; si no lo viste, queda como «No visto».</li>
            <li>Servidor local Wi-Fi opcional (por defecto en el puerto 17876) con app <strong>MoHov para Android</strong> incluida en el instalador y descargable en <code>/app.apk</code>.</li>
            <li>La app Android recuerda el servidor y sincroniza el progreso con «Continuar viendo»; también funciona abriendo la dirección en Chrome.</li>
          </ul>
        </section>

        <section className="about-card about-tech">
          <div className="about-card-icon">
            <Code2 size={19} />
          </div>
          <h2>Tecnología</h2>
          <div className="tech-grid">
            <div>
              <span>Interfaz</span>
              <strong>Tauri 2 + React 18 + TypeScript + Vite 6</strong>
            </div>
            <div>
              <span>Backend</span>
              <strong>Rust 2021 · biblioteca JSON atómica · SQLite opcional (solo lectura de Jellyfin)</strong>
            </div>
            <div>
              <span>Reproductor</span>
              <strong>libmpv ({bootstrap.mpvVersion}) · gpu-next · superficie nativa con interfaz flotante</strong>
            </div>
            <div>
              <span>Mejora gráfica</span>
              <strong>Anime4K v4.0.1 · ArtCNN C4F16 DS · KrigBilateral · caché de shaders GPU</strong>
            </div>
            <div>
              <span>Sistema</span>
              <strong>Inicio automático con Windows (HKCU Run) · bandeja · instancia única · servidor local Wi-Fi + app Android (Java/WebView)</strong>
            </div>
            <div>
              <span>Tipografía e iconos</span>
              <strong>Manrope (variable) · Keyline Icons</strong>
            </div>
          </div>
        </section>

        <section className="about-card about-card-wide">
          <div className="about-card-icon">
            <BookOpen size={19} />
          </div>
          <h2>Créditos y licencias</h2>
          <p>
            MoHov es software libre bajo GNU GPL v3.0. Se apoya en proyectos extraordinarios de la comunidad; este es su reconocimiento:
          </p>
          <div className="credits-table-wrap">
            <table className="credits-table">
              <thead>
                <tr>
                  <th>Proyecto</th>
                  <th>Aporte</th>
                  <th>Licencia</th>
                </tr>
              </thead>
              <tbody>
                {CREDITS.map((c) => (
                  <tr key={c.name}>
                    <td>{c.name}</td>
                    <td>{c.role}</td>
                    <td>
                      <span className="pill pill-soft">{c.license}</span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div className="about-path-actions">
            <button className="btn btn-ghost btn-sm" onClick={() => setLicensesOpen(true)}>
              <BookOpen size={14} /> Ver avisos de terceros
            </button>
            <span className="about-disclaimer">
              <Globe2 size={13} /> Este producto usa la API de TMDB pero no está avalado ni certificado por TMDB.
            </span>
          </div>
        </section>
      </div>

      <footer className="about-footer">
        <span>
          <Heart size={13} /> MoHov {bootstrap.appVersion} · Estética inspirada en Crimson.Hov · Hecho para Windows
        </span>
        <button className="link-btn" onClick={() => navigate({ name: "home" })}>
          Volver al inicio <ChevronRight size={14} />
        </button>
      </footer>

      <Modal open={licensesOpen} onClose={() => setLicensesOpen(false)} title="Avisos de terceros" subtitle="Licencias de los componentes utilizados por MoHov" size="wide">
        <pre className="licenses-pre">{licensesText}</pre>
      </Modal>
    </div>
  );
}

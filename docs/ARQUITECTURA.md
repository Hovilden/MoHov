# Arquitectura de MoHov

## Visión general

```
┌──────────────────────────── Ventana Tauri (WebView2) ────────────────────────────┐
│  React 18 + TypeScript (interfaz, estado, reproducción)                          │
│  TitleBar · Sidebar · Home · Library · Search · History · Detail · Player ·      │
│  Settings · About                                                                 │
└───────────────────────────────▲───────────────────────────────────────────────────┘
                                │ IPC (invoke / eventos)
┌───────────────────────────────┴───────────────────────────────────────────────────┐
│  Backend Rust (src-tauri/src)                                                     │
│  commands.rs   → comandos IPC tipados                                             │
│  library.rs    → estado, escaneo, progreso, ajustes, borrado seguro, eventos      │
│  history.rs    → historial (una ficha por título), calificaciones, temporadas     │
│  scanner.rs    → películas / series / temporadas / episodios                      │
│  jellyfin.rs   → detección y snapshot de solo lectura                             │
│  metadata.rs   → Cinemeta, TMDB, TVmaze, fotos de reparto, remapeo de episodios   │
│  introdb.rs    → segmentos de resumen/intro/ending (IntroDB + caché)              │
│  player.rs     → libmpv (gpu-next), superficie de video nativa, shaders, pistas   │
│  server.rs     → servidor HTTP local (Wi-Fi) + streaming Range + web móvil        │
│  tray.rs       → bandeja, autostart (HKCU Run), mostrar/ocultar                   │
└───────────────┬───────────────────────────────┬───────────────────────────────────┘
                │                               │
      %APPDATA%\MoHov                     HWND «MoHovVideoSurface» (WS_POPUP,
      config.json / library.json (+history)   detrás de la ventana principal)
      cache/images/<id>/{poster,backdrop,logo}   libmpv renderiza aquí (vo=gpu-next)
      cache/people/, cache/history/<id>/poster.*
      cache/series-episodes.json, cache/segments-cache.json
      shaders/ (Anime4K, ArtCNN, Krig)     HTTP :17876 → app Android / navegador
```

La app Android (`android/`, Java + WebView) se comunica solo con el servidor local
del PC por Wi-Fi: descarga el catálogo, las carátulas y el video (con `Range`) y
reporta el progreso para que «Continuar viendo» siga sincronizado.

## Decisiones clave

| Decisión | Motivo |
| --- | --- |
| **Tauri 2 en vez de Electron** | Binario nativo, bajo consumo, integración con bandeja/registro de Windows y WebView2 ya presente en Windows 10/11. |
| **Ventana sin bordes y transparente** | Permite el lenguaje visual propio (controles de ventana integrados) y que el reproductor sea una superficie de video a pantalla completa con una interfaz HTML flotante encima, como OpenPlayer. Las vistas normales pintan un fondo opaco. |
| **JSON atómico en vez de base de datos** | La biblioteca (48 títulos, 316 episodios) ocupa menos de 1 MB y se lee/escribe de forma atómica; sin migraciones ni servidores. |
| **Superficie de video Win32 + libmpv** | El video se dibuja en una ventana propia (`WS_POPUP`, `WS_EX_TOOLWINDOW`, `WS_EX_NOACTIVATE`) colocada justo detrás de la ventana principal con `SetWindowPos`; el WebView2 transparente queda delante, recibe todos los clics y dibuja los controles flotantes. No hay `<video>` HTML ni iframe. |
| **Shaders incrustados** | `include_str!` + materialización en `%APPDATA%\MoHov\shaders`: funcionan igual en desarrollo, portable e instalador. |
| **Proveedores sin clave por defecto** | Cinemeta y TVmaze permiten identificar y descargar arte sin registro; TMDB es opcional para metadatos en español. |
| **Mejora gráfica por serie** | `default_enhancement` es `off` (Original) de fábrica; `series_enhancements: BTreeMap<id, preset>` recuerda solo la última mejora elegida en cada serie. Las películas usan siempre el ajuste general y un cambio en el reproductor solo afecta a esa reproducción. |
| **Saltos siempre manuales** | IntroDB solo alimenta el botón flotante; no existe auto-salto ni campos `autoSkip*` en la configuración. |
| **Historial por búsqueda web** | `HistoryEntry.manual` distingue los títulos añadidos desde el catálogo en línea (películas ya no disponibles) de los procedentes de la biblioteca; se crean con `watched=true`, `deleted=true` y el póster descargado a `cache/history/<id>/`. El alta manual con título/año/imagen local se sustituyó en 1.1.3 por búsqueda en Cinemeta. |
| **Bandeja sin WebView** | La ventana principal no se crea al arrancar minimizado; al ocultar a la bandeja se destruye la ventana/WebView2 y se recrea al volver. Así el proceso en la bandeja consume ~2–3 MB de working set. |

## Flujo de datos

1. **Arranque**: `main.rs` crea `AppState` (carga `config.json`, `library.json`, materializa shaders) y registra plugins (instancia única, diálogo, window-state). La ventana nace oculta (`visible:false`).
2. **Frontend**: llama `bootstrap` y luego `frontend_ready`; el backend muestra la ventana salvo que se haya lanzado con `--startup`/`--minimized` o `start_minimized=true`.
3. **Inicialización en segundo plano** (`library::init_background`):
   - Si no hay carpetas configuradas, comprueba si existe Jellyfin en el equipo y, solo en ese caso, añade sus rutas como punto de partida. Si no hay Jellyfin, la biblioteca queda vacía y el usuario añade sus carpetas desde Inicio o Configuración → Biblioteca. **Jellyfin nunca es necesario.**
   - Registra el inicio automático si está activo.
   - Ejecuta `run_scan` (guardado con `AtomicBool`).
4. **Escaneo** (`scanner::scan_library`):
   - `FolderKind::Movies`: cada video es una película; se omiten samples/extras.
   - `FolderKind::Series`: cada subcarpeta de primer nivel es una serie; temporada desde la carpeta (`Season 01`, `Temporada 2`, `T1`, `Specials`), episodio desde el nombre.
   - `FolderKind::Mixed`: heurística por subcarpetas de temporada o ≥3 videos.
   - **Detección de episodios** (`util::parse_episode_code` / `clean_episode_title`): reconoce `S01E02`, `T01-E02`, `T1E1`, `1x02`, `Temporada 2 Capítulo 3`, `Season 1 Episode 4`, `Episodio 7`, `Cap 7`, `Ep. 7`, `E07`, `#11`, números entre corchetes (`[05]`, `[12v2]`) y numeración simple al principio o al final (`Serie - 07`, `Serie 07`, `07. Serie`). Antes de analizar quita etiquetas de grupo/calidad entre corchetes (`[Daemon Anime]`, `[Akira]`, `[1080p]`, `(1080p)`) y recorta marcas técnicas (`WEB-DL`, `x264`, `5.1`…). El título del episodio se limpia de etiquetas, nombre de serie, códigos y números sueltos. Caso real: `[Daemon Anime] Shaman King - 01 [Akira].mp4` → Temporada 1, episodio 1.
   - **Series remapeadas** (`episodes_remapped`): cuando una serie usa numeración absoluta y se recoloca con `apply_episode_cache_to_item` (p. ej. Yu-Gi-Oh! 001–224 → T1 49 / T2 48 / T3 47 / T4 40 / T5 40), el escáner descarta los `-thumb.jpg` locales de Jellyfin (podían pertenecer a otro episodio), prioriza miniaturas propias en `cache/episode-stills/` y deja `still = null` si no hay; `fill_missing_metadata` no intenta descargar imágenes de proveedor para estas series y la ficha las genera bajo demanda con `ensure_episode_still` (fotograma del punto medio). En Yu-Gi-Oh! las 224 miniaturas son fotogramas únicos de 640×360 extraídos de cada archivo.
   - Fusión: metadatos existentes enriquecidos > Jellyfin (si el título era local) > archivo local; nunca se degrada un título ya identificado.
5. **Metadatos**: `fill_missing_metadata` procesa títulos sin identificar o sin arte. TMDB (si hay clave) → Cinemeta → TVmaze (series). Descarga póster, fondo y logo a `cache/images/<id>/` y las fotos de actores a `cache/people/` (Jellyfin `metadata/People` si existe, TMDB o TVmaze). Las series con numeración absoluta se recolocan con la lista de episodios del proveedor; las series con episodios locales sin título propio («Episodio N») consultan también la lista del proveedor y completan títulos y sinopsis por temporada/episodio con `apply_provider_metadata_by_code` sin cambiar la numeración local. `ProviderEpisode.image` guarda la URL de la imagen del episodio (Cinemeta `videos[].thumbnail` → `episodes.metahub.space`, o TVmaze `image.medium`); `fill_missing_metadata` descarga las imágenes que falten a `cache/episode-stills/<episodeId>/still.jpg` y las asigna a `Episode.still` (si la caché `series-episodes.json` no tiene URLs de imagen, se refresca). La lista se guarda en `cache/series-episodes.json`.
   - **Respaldo de miniaturas** (`stills.rs`): si un episodio sigue sin imagen, `ensure_episode_still(mediaId, episodeId)` extrae un fotograma con libmpv sin ventana ni audio (`vo=image`, `frames=1`, `vo-image-format=jpg`, `vo-image-jpeg-quality=84`, `hwdec=no`, `audio=no`, `sid=no`). El punto de inicio es pseudoaleatorio estable entre el 42 % y el 58 % de la duración (`runtime_min` o 23 min por defecto), con reintentos al 25 % y a los 2 s. El archivo `00000001.jpg` se mueve a `cache/episode-stills/<episodeId>/still.jpg` y se guarda en la biblioteca. `EXTRACT_LOCK` serializa las extracciones y el frontend las encola con una sola petición activa (`src/lib/stills.ts`).
6. **Progreso**: `player_save_progress` cada 5 s mientras reproduce, al pausar, al cerrar a bandeja y al salir. Un episodio se marca visto al 92 % (o ≤15 s del final tras el minuto 1). El estado se actualiza en el frontend mediante `mohov://library-updated` y `mergeProgress`. `build_payload` recalcula las etiquetas de progreso con la temporada/episodio actuales.

## Modelo de datos

- `MediaItem` (almacenado completo): metadatos, arte, archivo técnico y `episodes: Vec<Episode>` para series.
- `MediaSummary` (enviado en `LibraryPayload`): versión ligera para rejillas y carruseles.
- `ProgressEntry` indexado por `episodeId` (episodios) o `mediaId` (películas).
- `JellyfinSnapshot` cacheado en `cache/jellyfin-snapshot.json` con `schema`, mtime y tamaño de la base; se reimporta solo si la base cambia.
- `AppSettings`: carpetas, sistema, reproducción (`defaultEnhancement`, `seriesEnhancements`), apariencia y TMDB; `save_user_settings` conserva siempre las carpetas del backend.

## Reproductor (`player.rs`)

1. `player_open` detiene la sesión previa (guardando progreso), obtiene el `HWND` de la ventana Tauri y crea/reutiliza una ventana de nivel superior `MoHovVideoSurface` (`WS_POPUP`, `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`), propiedad de la principal.
2. Crea `Mpv` con `wid=<hwnd>`, `vo=gpu-next`, `hwdec=auto-safe`, `config=no`, `load-scripts=no`, `sid/alang/slang`, caché de shaders GPU y caché de demuxer acotada (`demuxer-max-bytes=64MiB`, `demuxer-max-back-bytes=16MiB`).
3. Aplica la cadena GLSL del preset resuelto (`off`, `auto`, `anime_fast`, `anime_hq`, `anime_clean`, `cine_sharp`) con `change-list glsl-shaders`. Al cerrar la sesión se llama `mpv_terminate_destroy` de forma síncrona para que el hilo de reproducción termine y libere su memoria antes de abrir otro episodio.
4. Carga el archivo (`loadfile ... start=<segundos>`), espera a que libmpv enumere pistas y aplica idiomas preferidos (prioriza pista incrustada del idioma elegido frente a subtítulos externos sin idioma).
5. `sync_video_surface` mantiene la superficie **justo detrás** de la ventana principal (`SetWindowPos(host, main, ...)`) cubriendo su área cliente; se llama al abrir, al mover/redimensionar/cambiar de foco o restaurar (eventos de ventana en `main.rs`) y al mostrar desde la bandeja. Si la ventana principal está minimizada u oculta, la superficie se oculta.
6. La interfaz del reproductor (`PlayerView.tsx`) es HTML normal sobre el WebView2 transparente: no hay que recortar el video para abrir paneles. La ventana principal sigue siendo la única que recibe clic y teclado.
7. El reproductor ocupa toda la ventana sin barra de título de la app: barra superior flotante (volver, título, mejora activa y minimizar/maximizar/cerrar), degradados superior e inferior, botón central de pausa y controles que se auto-ocultan a los 3 s de inactividad mientras reproduce. El cursor también se oculta.
8. Clic simple sobre el video pausa/reanuda (con un pequeño retardo para distinguirlo del doble clic) y el doble clic alterna pantalla completa. Los popovers de audio, subtítulos y mejora gráfica flotan sobre el video sin cambiar su tamaño. El modal de diagnóstico oculta la superficie temporalmente (`player_set_surface_visible`) y pinta un fondo opaco. **Original es el preset por defecto**: al elegir otro en el popover, si es una serie se guarda en `settings.seriesEnhancements[mediaId]` y se aplica a sus siguientes episodios; si es una película solo afecta a esa reproducción y no se persiste en la configuración. El atajo `E` alterna entre Original y la última mejora usada con las mismas reglas.
9. Episodios anterior/siguiente (`getPreviousEpisode`/`getNextEpisode`, botones Chevron y `Re Pág`/`Av Pág`) usan `switchEpisode`: guardan el progreso actual vía `player_open`, retoman el episodio destino si quedó a medias y conservan la mejora solicitada (la de la serie o el ajuste general en películas).
10. Al terminar (`eof-reached`): se guarda progreso como visto, se detiene libmpv, se oculta la superficie y se muestra la pantalla de fin flotante. Si es una película o el último episodio de una temporada se pide calificación (**0–10 estrellas**, pasos de 0,5) y no hay cuenta atrás automática; en episodios intermedios se mantiene el autoplay de 6 s. En películas, pulsar «Saltar créditos» dispara este mismo fin (`handleEnded`); si no se pulsa, los créditos siguen hasta el final natural y entonces aparece la calificación.
11. Segmentos: al abrir un episodio/película se llama `get_media_segments`; `activeSegment` solo controla la visibilidad del botón flotante «Saltar resumen/introducción/créditos» (ver sección de IntroDB). No hay ningún salto automático.
12. Barra de progreso: al hacer clic, arrastrar o usar atajos se aplica una actualización optimista de `position` y se guarda `pendingSeekRef { target, at }`; `reconcilePosition` ignora durante ~1,8 s las respuestas atrasadas del sondeo cuya posición aún no ha alcanzado el destino (±1,5 s), evitando que el pulgar rebote hacia atrás.
13. Sondeo de estado: cada 250 ms mientras reproduce y cada 900 ms en pausa. Al pausar/no reproducir se reduce el IPC y la creación de objetos.
14. Atajos: `Espacio`/`K`, `←`/`→` (±10 s, `Shift` ±30 s), `↑`/`↓` (volumen), `Re Pág`/`Av Pág` (episodio anterior/siguiente), `M`, `E`, `F` y `Esc`.

## Historial, calificaciones y borrado

- `LibraryData.history: Vec<HistoryEntry>` (persistido en `library.json`, por tanto compatible con bibliotecas antiguas gracias a `#[serde(default)]`).
- **Una ficha por título**: `HistoryEntry { id, kind, title, year, poster, deleted, manual, watched, rating, seasons, sizeBytes, updatedAt, deletedAt }`. Para series, `seasons: Vec<HistorySeason { season, episodesTotal, episodesWatched, watched, rating }>`; nunca se guardan episodios individuales. `manual` vale `true` en los títulos añadidos a mano y se serializa con valor por defecto `false` para historiales anteriores. `sizeBytes` guarda el peso en disco (para títulos vivos se actualiza al escanear; al borrar se guarda el espacio realmente liberado).
- **Una sola imagen**: al crear o actualizar la ficha se copia el póster a `cache/history/<id>/poster.<ext>` con `cache_local_image`. Al borrar el título del disco esa copia permanece; al quitarlo del historial se elimina su carpeta.
- **Alta desde búsqueda web**: `add_online_history(onlineId, onlineKind, rating?)` (comando asíncrono con `spawn_blocking`) acepta solo películas (`onlineKind=movie`, id `tt…`), consulta la ficha en Cinemeta con `get_online_detail`, descarga el póster con `metadata::download_image` a `cache/history/<id>/poster.<ext>` (reintenta en tamaño pequeño si falla el mediano) y crea la ficha con `id = stable_id("hs", "online|movie|<tt>")`, `kind=Movie`, `deleted=true`, `manual=true`, `watched=true` y la nota opcional redondeada a 0,5. Si la ficha ya existe por ese id, actualiza título/año/póster y conserva la calificación anterior en lugar de duplicarla. La UI abre un modal desde el botón «Añadir película»: campo de búsqueda + botón Buscar (consulta `search_online(query, "movie")`), lista de resultados con póster/título/año, y al elegir uno se añade la ficha, se muestra el póster descargado y un selector de 0–10 estrellas que llama a `rate_media` en cada clic. Las fichas manuales muestran la etiqueta «Añadida» y no ofrecen «Ver ficha».
- **Visto / No visto**: una película es `watched` si su `ProgressEntry` está `finished`; una temporada lo es si todos sus episodios están vistos (se muestra `episodesWatched/episodesTotal` en caso parcial); la serie es `watched` si al menos una temporada lo está.
- **Actualización automática**: `save_progress_for` y `set_watched` llaman a `history::sync_after_progress`, que crea/actualiza la ficha cuando una película termina o cambia el estado de una serie. Las calificaciones previas se conservan.
- **Calificación**: `rate_media(mediaId, season?, 0..10)` redondea a pasos de 0,5, limita el valor a 0–10, crea la ficha si hace falta y funciona también sobre títulos eliminados. El reproductor pide la calificación (selector de 10 estrellas) al terminar una película —fin natural o al pulsar «Saltar créditos»— o al terminar el último episodio de una temporada; en los finales de temporada se desactiva la cuenta atrás automática para poder calificar. El Historial permite cambiarla en cualquier momento, en la ficha del título y en cada fila de temporada.
- **Borrado seguro** (`delete_media(mediaId, deleteFiles=true)`):
  1. Si el título se está reproduciendo, detiene el reproductor.
  2. Valida que la ruta esté estrictamente dentro de una carpeta configurada (`is_strict_child`, normalizando separadores y mayúsculas).
  3. Película: borra el archivo de video, sus archivos con el mismo nombre base (subtítulos, miniaturas) y, si la carpeta dedicada solo contiene arte/NFO conocidos, los limpia y elimina la carpeta. Serie: borra la carpeta completa de la serie.
  4. Toma la instantánea del historial antes de quitar nada (`snapshot_for_deletion`), elimina el título y sus entradas de progreso, guarda `library.json`, emite `mohov://library-updated` y devuelve el payload.
- La UI lo expone con un menú de tres puntos (`ActionMenu`) en cada tarjeta (`PosterCard`, `LandscapeCard`) y en la ficha (`DetailView`), siempre seguido de un modal de confirmación (`DeleteMediaDialog`) que indica qué se borrará.

## Segmentos automáticos (IntroDB)

- `introdb.rs` consulta `GET https://api.introdb.app/segments?imdb_id=…&season=…&episode=…` (o `&is_movie=true`) sin clave, con `Cache-Control` local en `cache/segments-cache.json` (TTL 7 días si hay datos, 12 h si no; si falla la red se reutiliza la entrada caducada).
- El comando `get_media_segments(imdbId, season, episode, isMovie)` devuelve `MediaSegments { available, source, intro, recap, outro, postCredits, noIntro, noRecap, noOutro }` con rangos validados (`end > start + 1 s`).
- En `PlayerView`, al abrir cada episodio/película se consultan los segmentos en segundo plano. `findActiveSegment` valida contra la duración real (descarta rangos que empiezan después del final y recorta los que se salen) y decide si la posición actual está en `recap`, `intro` u `outro`.
- **Solo salto manual**: no existe auto-salto ni se guardan opciones `autoSkip*` en `AppSettings`. Mientras la posición está dentro de un segmento se muestra el botón flotante («Saltar resumen / introducción / créditos finales» / «Saltar créditos»); al pulsarlo, intro y resumen saltan a `end + ~0.2 s` y el ending al final del segmento (o del archivo). En películas, «Saltar créditos» marca la película como vista y abre la pantalla de calificación; si no se pulsa, los créditos se reproducen hasta el final natural.
- Si un episodio no tiene IMDb, no está en IntroDB o los tiempos no encajan con la duración del archivo, no se muestra ningún salto.

## Servidor local y app Android

- `server.rs` usa un `TcpListener` en `0.0.0.0:<puerto>` (por defecto **17876**, configurable) con hilo aceptador no bloqueante y un hilo por conexión, con un máximo de **48 conexiones concurrentes** (las extra reciben 503) para acotar hilos y memoria. No usa dependencias HTTP externas.
- Las respuestas de archivo grandes (`/app.apk` e imágenes) se sirven en streaming con `io::copy` en lugar de cargar el archivo completo en memoria.
- `ServerControl` vive en `AppState`; `init_background` lo arranca solo si `settings.local_server_enabled`; `RunEvent::Exit` lo detiene. `local_server_start/stop/status` persisten el ajuste y devuelven `ServerStatus { running, port, urls, message }`.
- Rutas: `GET /` (web móvil incrustada desde `src-tauri/web/mobile.html`), `/api/ping`, `/api/library` (catálogo JSON con películas, series→temporadas→episodios, URLs de imagen/video y progreso), `POST /api/progress`, `/img/m|b|e/<id>`, `/stream/m|e/<id>` (HTTP Range `bytes=…`, 206/416, `Accept-Ranges`, `Content-Range`), `/app.apk` (APK incluido en recursos) y 404 para el resto.
- Los archivos se resuelven siempre por ID contra la biblioteca en memoria; el servidor nunca acepta rutas del cliente.
- **App Android** (`android/`, Java + WebView, `minSdk 26`, `targetSdk 34`, `usesCleartextTraffic`): pantalla de configuración que pide la dirección `IP:puerto`, comprueba `/api/ping`, guarda el servidor en `SharedPreferences`, barra nativa con «Cambiar servidor», WebView con `MoHovAndroid/1.0` en el User-Agent (la web móvil oculta su cabecera duplicada) y pausa el video al pasar a segundo plano. El APK se compila con Gradle (`scripts/build-android.ps1`), se copia a `src-tauri/resources/MoHov-android.apk` y se empaqueta con el instalador.
- La web móvil (`mobile.html`, HTML+CSS+JS sin recursos externos) muestra Continuar viendo, búsqueda, filtros, rejilla, ficha con temporadas/episodios, reproductor `<video>` a pantalla completa con controles nativos, reanudación, informe de progreso cada 5 s / al pausar / al terminar y navegación con `history.pushState` compatible con el botón Atrás de Android.

## Interfaz y experiencia

- **Sin selección de texto**: `body { user-select: none }` global; solo `input`, `textarea` y `[contenteditable]` permiten seleccionar.
- **Entrada de la ficha sin artefactos en el banner**: `.detail-hero` y `.detail-backdrop-img` se pintan estáticos (sin `animation` ni `transform` residual); el `::after` está desactivado. Animar con opacidad/transform el marco redondeado con `overflow: hidden` y la imagen escalada producía en WebView2 un borde brillante de 1 px durante los primeros ~100 ms. La entrada se limita al contenido: `.detail-hero-content` y `.detail-columns` usan `detailRise` (0,34 s, `opacity` + `translateY(10px)`), `.detail-back` 0,26 s y `.detail-columns` con retardo de 0,08 s; las animaciones `detailHeroIn`, `detailBackdropIn`, `detailPosterIn` y `detailColumnsIn` se eliminaron. Se anulan con `prefers-reduced-motion` / `data-reduce-motion`.
- **Elenco**: avatares en marcos verticales de 56×70 px con radio 16 px (`object-fit: cover; object-position: 50% 16%`) para las fotos de perfil 2:3, mostrando mejor la cara.
- **Navegación y ratón**: `App.tsx` mantiene una pila `historyRef` y otra `futureRef` (`navigate` limpia el futuro; `goBack`/`goForward` las recorren) expuestas en `AppContext`; listeners globales atienden los botones laterales 3 (atrás) y 4 (adelante) y bloquean `contextmenu`, `mousedown`, `mouseup` y `auxclick` de esos botones. El menú contextual (clic derecho) está deshabilitado también en la web móvil.
- **Menús y modales**: `ActionMenu` usa un portal a `document.body` con posición fija calculada desde el botón para no quedar recortado por carruseles; `StarRating` (Keyline `Star` y variante rellena) admite 0–10 estrellas con botón `0` en el historial, la pantalla de fin y el modal de alta por búsqueda web. Ese modal incluye búsqueda con Enter/Buscar, resultados en cuadrícula, estados de carga/error/«sin resultados», póster descargado y selector de estrellas con guardado inmediato.
- **Historial en mosaico**: la cuadrícula de `.history-card` usa columnas CSS (`columns: 2` por defecto, 3 a partir de 1500 px de ancho, 1 por debajo de 860 px) con `break-inside: avoid` y separación de 16 px. Las tarjetas fluyen verticalmente dentro de cada columna para que una tarjeta alta (una serie con varias temporadas) no deje un hueco de fila bajo las películas.
- **Portadas instantáneas**: al llegar `library` a `App.tsx`, `preloadLibraryPosters` (`src/lib/imageCache.ts`) crea objetos `Image` para todas las portadas con la misma URL `assetUrl(poster, artVersion)` que usará la interfaz, dejándolas en la caché del WebView. `SmartImage` usa `loading="eager"` + `decoding="sync"` cuando recibe `eager`, y `LibraryView` marca todas las tarjetas como prioritarias.
- **Tooltip de portadas**: `PosterCard` y `LandscapeCard` usan el hook `useMediaTip` y el portal `MediaHoverTip` con `.media-tip` (posición fija junto al cursor, `backdrop-filter`, borde de acento). Sustituye al `title` nativo y muestra título, año/tipo/episodios y `formatBytes(item.fileSize)`. `MediaSummary.file_size` procede de `MediaItem.file_size` (tamaño del video o suma de videos de la serie).
- **Borrado con espacio**: `estimate_delete_size(mediaId)` calcula en el backend los bytes que se liberarán (película: video + sidecars con el mismo stem + arte/NFO de carpeta dedicada; serie: `dir_size_bytes` recursivo). `DeleteMediaDialog` lo muestra en `.delete-size-box` y en el botón de confirmación; `delete_media` guarda el valor exacto en `HistoryEntry.size_bytes`. El Historial muestra «Ocupaba X» en fichas eliminadas y «Pesa X» en las presentes.
- **Creador y gatito de donaciones**: `AboutView` muestra la tarjeta del creador con `src/assets/hovilden.webp`, enlaces de `src/lib/donationLinks.ts` (Linktree, Ko-fi, PayPal) y botón para ocultar/mostrar el gatito. `AdCat` (`src/components/cat/`) inyecta el SVG `catSvg.ts` y anima sus capas con `requestAnimationFrame` según `catAnim.ts`; aparece en `.main-area` (posición relativa) entre 12–20 s tras el arranque y luego cada 4–8 min. El menú usa `api.openExternal(url)` → comando `open_external` (solo `http`/`https`, abre con el navegador del sistema). La preferencia `hideDonationCat` (`hide_donation_cat` en Rust) se guarda en `AppSettings` y se puede cambiar desde el propio menú del gatito, desde Sobre MoHov o desde Configuración → Personalización.
- **Reproductor**: episodio anterior/siguiente (`ChevronLeft/Right`, botones y `Re Pág`/`Av Pág`), con reanudación del episodio destino; la mejora elegida en el popover se guarda por serie en `settings.seriesEnhancements` mediante `save_user_settings` (en películas es temporal); el atajo `E` alterna entre Original y la última mejora usada.
- **Configuración**: `Settings → Reproducción` ya no muestra interruptores de auto-salto (solo una nota indicando que los saltos se activan manualmente) y explica que Original es el preset por defecto y que la mejora se recuerda por serie; `Settings → Sistema` mantiene la tarjeta del servidor local con puerto, URLs, copiar y enlace a la app Android.

## Bandeja, cierre e inicio automático

- **Ventana bajo demanda**: `tauri.conf.json` define la ventana `main` con `"create": false`. En `setup`, si `launch_minimized` está activo (`--startup`/`--minimized` o `startMinimized=true`) no se crea ninguna ventana ni WebView2; si no, se crea oculta con `tray::create_main_window` (`WebviewWindowBuilder::from_config`) y `frontend_ready` la muestra. En arranque minimizado se recorta el working set a los 1,5 s.
- **Hilo trabajador de ventana** (`tray::init_window_worker`): todas las órdenes `Show`, `Hide` y `Toggle` se envían por un canal `mpsc` a un único hilo (`mohov-window-ops`) que las ejecuta en serie. Así nunca se crean ni destruyen dos ventanas a la vez. El icono de bandeja usa `toggle_main_window` con antirrebote de 350 ms; la instancia única y los comandos solo encolan. Esto corrige las ventanas duplicadas/huérfanas que aparecían al pulsar muchas veces el icono de la bandeja. Si la app está oculta y llegan varias órdenes `Show` seguidas, la primera crea la ventana y las demás solo la enfocan.
- **Ocultar a bandeja** (`hide_to_tray` → `hide_to_tray_now`): guarda el progreso mediante `library::stop_player` (que cierra libmpv con `mpv_terminate_destroy`), oculta la superficie de vídeo, marca `AppState.tray_hidden`, y destruye la ventana con `win.destroy()`. La WebView2 y sus procesos auxiliares terminan; `RunEvent::ExitRequested` llama a `api.prevent_exit()` mientras `tray_hidden && !shutting_down`. A los 0,9 s se ejecuta `EmptyWorkingSet` sobre el proceso actual.
- **Mostrar desde bandeja** (`show_main` → `show_main_now`): si `get_webview_window("main")` es `None`, recrea la ventana con la configuración original; `tauri-plugin-window-state` restaura tamaño/posición/maximizado y la interfaz se carga de nuevo desde el backend con `bootstrap`.
- `CloseRequested` con `close_to_tray=false` deja cerrar la última ventana (no se previene la salida).
- `quit_app` (menú de bandeja o Ajustes → Sistema) marca `shutting_down`, detiene el reproductor, oculta ventanas y llama `app.exit(0)`; `ExitRequested` no lo impide porque `shutting_down=true` y el trabajador deja de procesar órdenes.
- `RunEvent::Exit` garantiza guardado/cierre de libmpv y del servidor local si se cierra de otra forma.
- Autostart: valor `MoHov` en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` con `"<ruta exe>" --startup`. Al arrancar con `--startup`, no se crea la ventana.
- Instancia única con `tauri-plugin-single-instance`: un segundo lanzamiento encola `tray::show_main`, que recrea/muestra la ventana existente; el segundo proceso sale.

## Seguridad

- CSP restrictiva; sin `eval` en producción. `img-src` permite `asset:`/`http://asset.localhost` (protocolo de assets de Tauri con scope a `$APPDATA/MoHov/**` y carpetas de biblioteca autorizadas) y HTTPS para portadas de búsqueda online.
- `open_in_explorer` solo permite rutas dentro de carpetas configuradas o de los datos de MoHov.
- `open_external` solo acepta URLs que empiecen por `http://` o `https://` y las abre con el manejador del sistema; se usa para las redes del creador y los enlaces de donación.
- Jellyfin se copia a un directorio temporal y se abre en solo lectura; nunca se escribe en `C:\ProgramData\Jellyfin`.
- Las claves de TMDB se guardan solo en `config.json` local y se enmascaran en la interfaz.

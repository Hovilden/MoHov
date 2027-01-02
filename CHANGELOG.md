# Historial de cambios de MoHov

Todas las modificaciones relevantes de MoHov hasta la versión **1.2.0**.
Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/).

## [1.2.0] — 2 de enero de 2027 (versión actual)

### Android, servidor local y streaming

- **Causa real de la lentitud y de las miniaturas rotas por Wi-Fi**: el listener del servidor es no bloqueante y en Windows el socket aceptado heredaba ese modo. `write_all` devolvía `WouldBlock` en cuanto se llenaba el búfer de envío y la conexión se cerraba a mitad de respuesta: las imágenes de más de ~512 KiB llegaban truncadas (el `<img>` fallaba y Android mostraba el póster de respaldo) y el reproductor tenía que reconectar y pedir otro rango una y otra vez. Ahora `handle_connection` devuelve el socket a modo bloqueante, el aceptador activa `TCP_NODELAY` y los archivos se envían en bloques de 256 KiB (`copy_stream`) en lugar de 8 KiB. Medido en el PC: 12/12 descargas completas de un póster de 854 914 bytes incluso con un cliente lento (antes se cortaban en 524 288/786 432 bytes) y ~460–1080 MB/s en loopback/LAN frente a ~200 MB/s.
- **Miniaturas de episodios al vuelo (`/img/e/<id>?gen=1`)**: si el episodio ya tiene miniatura se sirve al instante; si falta, el servidor extrae un fotograma del punto medio del video con libmpv (`vo=image`, caché en `cache/episode-stills`) y, si no puede (archivo ausente o no decodificable), descarga la imagen del proveedor (Cinemeta/Metahub o TVmaze) como caché temporal. La ruta extraída se guarda en la biblioteca para que el escritorio también la reutilice. La web móvil pide todas las miniaturas con `gen=1`.
- **Reproductor Android táctil**: nuevo puente JavaScript `MoHovNative` en `MainActivity` (orientación, pantalla completa inmersiva, brillo de ventana, volumen multimedia del sistema, mantener pantalla encendida). Al reproducir, la app pasa automáticamente a **horizontal** a pantalla completa (sin barra superior ni barras del sistema) y al salir vuelve a vertical y restaura el brillo. La web móvil estrena controles propios (reproducir/pausar, ±10 s, barra de búsqueda, tiempos, silencio) que se ocultan solos, y **gestos**: deslizar en el lado izquierdo ajusta el **brillo**, en el derecho el **volumen**, y en horizontal busca; un toque muestra u oculta los controles. Un HUD central muestra el porcentaje o el tiempo mientras se ajusta. En un navegador normal sin la app (sin puente nativo) los mismos gestos funcionan con `video.volume` y filtro CSS de brillo.
- **Atrás y segundo plano**: el botón Atrás físico sigue cerrando reproductor/ficha y el puente restaura brillo, orientación y volumen; al pasar a segundo plano se pausa el video. User-Agent `MoHovAndroid/1.2`; el manifiesto fija la biblioteca en vertical (`portrait`).
- **«Continuar viendo» en Android**: respeta los títulos quitados desde el escritorio (`hiddenFromContinue`) y muestra las miniaturas de episodios con `gen=1`.

### Escritorio

- **Volumen sin rebote y en saltos de 5 %**: los sondeos en vuelo ya no pisan el valor optimista del deslizador (`volumeEpochRef`, `pendingVolumeRef` y `sentVolumeRef`); hacer clic o arrastrar durante la reproducción mantiene un único valor estable y `config.json` guarda el volumen final tras el antirrebote de 110 ms. El deslizador usa `step=5` y `snapVolume` (también en Configuración → Reproducción), el volumen heredado se normaliza al abrir el reproductor (p. ej. 57 → 55) y junto al deslizador se muestra siempre la lectura numérica (`55 %`, `0 %` si está silenciado).
- **Sin transparencia al entrar, salir o terminar un medio**: `PlayerView` avisa a `App` cuando el video nativo está realmente detrás (`is-player-live`). `.app-frame.is-player` es opaco (`#07070b`) durante la carga, el diagnóstico, la pantalla de fin y la salida; solo se vuelve transparente con la sesión activa, con duración y sin pantalla de fin. Al salir se pinta primero el fondo opaco con el velo «Volviendo…» (doble `requestAnimationFrame`), después se detiene la superficie y se vuelve a la vista anterior; al terminar el medio se pinta la pantalla de fin opaca antes de ocultar el video. Se elimina el hueco transparente con el escritorio visible.
- **Quitar de «Continuar viendo»**: botón `×` en la esquina de cada tarjeta del carril y opción «Quitar de Continuar viendo» en su menú de tres puntos. El nuevo comando `dismiss_continue_watching(mediaId)` marca `hiddenFromContinue` en todas las entradas de progreso del título, conserva su posición, su estado visto y su ficha de historial, y notifica la biblioteca; el carril y la web móvil dejan de mostrar el título. Si se vuelve a reproducir, el siguiente guardado de progreso limpia la marca y reaparece. El campo nuevo de `ProgressEntry` es compatible con bibliotecas antiguas (`serde(default)`).
- **Pruebas nuevas**: `serves_large_file_completely` y `detects_still_generation_flag` en `server.rs`, `dismissing_continue_keeps_progress_and_reappears_when_played_again` en `library.rs`, y para `snapVolume` y las entradas ocultas de «Continuar viendo» en el frontend.

### Versión y documentación

- Versión **1.2.0** en `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json` y Android (`versionName 1.2.0`, `versionCode 10`).
- README, `docs/ARQUITECTURA.md`, `docs/PRUEBAS.md`, `docs/MEJORA_GRAFICA.md` y capturas actualizados; instalador `MoHov_1.2.0_x64-setup.exe` y APK regenerados. La versión instalada en el equipo permanece en 1.1.8.

## [1.1.8] — 1 de enero de 2027

### Estabilidad del reproductor al cambiar la mejora gráfica (congelamiento con Cine · Nitidez)
- **Causa reproducida y medida**: al elegir Cine · Nitidez con la caché de shaders fría, `vo=gpu-next` sobre D3D11 compila las 7 pasadas de `ArtCNN_C4F16_DS.glsl` a DXBC y tarda ~25–28 s (4–6 s por pasada). El cambio se hacía con tres órdenes síncronas (`change-list clr` + dos `append`) y el sondeo de estado (4 veces/s) ejecutaba comandos Tauri síncronos en el hilo principal: al quedar libmpv ocupado compilando, el hilo principal se bloqueaba esperando el lock del reproductor y la ventana aparecía como «No responde» durante ~18–20 s (71/173 muestras con `IsHungAppWindow`, ventana colgada), obligando a cerrar la app.
- **Hilo trabajador dedicado del reproductor** (`mohov-player` en `player.rs`): todas las operaciones de libmpv (abrir, pausar, buscar, volumen, pistas, mejora, detener, instantánea) se ejecutan en un hilo propio con una cola ordenada por cliente + secuencia. Los comandos Tauri del reproductor son asíncronos y esperan la respuesta sin bloquear el hilo principal ni el bucle de mensajes de la ventana.
- **Estado cacheado**: `player_get_state` y `player_diagnostics` leen una instantánea en memoria actualizada por el hilo trabajador (4 veces/s reproduciendo, ~1/s en pausa). El sondeo de la interfaz nunca toca libmpv ni espera al reproductor.
- **Superficie de video sin locks** (`SurfaceState`): la ventana nativa del video se controla con atómicos; mover, redimensionar, enfocar o minimizar la ventana ya no espera al reproductor. La ventana `MoHovVideoSurface` se crea y destruye siempre en el **hilo principal** (el trabajador lo solicita con `AppHandle::run_on_main_thread` y espera la respuesta): las llamadas Win32 de la UI (`ShowWindow`, `SetWindowPos` al abrir/cerrar el diagnóstico o al mover la ventana) son del mismo hilo y las del trabajador las despacha el bucle de mensajes de la UI. Crear la ventana en el hilo trabajador (que no bombea mensajes) bloqueaba el hilo principal al cerrar el modal de diagnóstico o mover la ventana.
- **Cambio de shaders atómico**: la cadena GLSL se valida antes y se aplica en una sola escritura de la propiedad `glsl-shaders` (antes `clr` + `append` por shader, recompilando la cadena varias veces). Si el preset resuelto no cambia, no se toca la cadena. Si falta un shader se devuelve un error claro y se conserva la cadena anterior.
- **Vulkan automático en equipos NVIDIA**: se solicita `gpu-api=vulkan` al detectar una GPU NVIDIA y `vulkan-1.dll`; si Vulkan falla al iniciar se reintenta con D3D11. En la GTX 1650 SUPER, Cine · Nitidez en frío pasa de ~25–28 s de bloqueo a ~0,4–0,6 s de compilación SPIR-V, sin cuadros perdidos y con reproducción continua; la decodificación sigue siendo por hardware (`nvdec`). En equipos sin NVIDIA/Vulkan se mantiene D3D11 con la interfaz siempre respondiendo. `MOHOV_GPU_API=vulkan|d3d11` permite forzar la API en pruebas.
- **Respaldo D3D11**: con la caché fría, Cine puede tardar ~25 s en compilar en D3D11; la ventana ya no se cuelga (0 muestras colgadas, interfaz y sondeo < 16 ms), el aviso indica que está compilando shaders la primera vez y «Atrás» responde en ≤ 0,6 s aunque la parada real termine después. El diagnóstico muestra ahora la API gráfica en uso.
- **Frontend del reproductor**: sondeo secuencial (sin solapamientos), volumen con antirrebote de 110 ms (una orden y una escritura de `config.json` al arrastrar el deslizador) y refresco adaptativo de pistas/diagnósticos.

### Otros bugs corregidos y optimizaciones
- **El volumen se pisaba al guardar otros ajustes**: el volumen vivo lo guarda el reproductor, pero el frontend enviaba una copia antigua en `save_user_settings` y lo sobrescribía (p. ej. al cambiar la mejora de una serie o la apariencia). Ahora el backend conserva su volumen en `save_user_settings`, el reproductor sincroniza el volumen en la interfaz (`syncVolume`) y Configuración → Reproducción usa el nuevo comando `set_volume_preference` para el volumen predeterminado. `first_run_done` también se guarda ya en el valor devuelto.
- **Salir antes de 3 s de una película vista** borraba su progreso «visto»; ahora se conserva el estado terminado (y si no había entrada no se reescribe `library.json`). Prueba Rust nueva `leaving_early_keeps_finished_state`.
- **Red bajo el lock de la biblioteca**: «Corregir metadatos» (`apply_match`) hacía las peticiones a TMDB/Cinemeta y descargaba imágenes con el mutex de la biblioteca tomado; ahora trabaja sobre una copia y solo bloquea para sustituir el título, evitando bloqueos de la ficha, el escaneo o el progreso si la red tarda.
- **Escrituras de disco fuera del hilo principal**: `set_watched`, `rate_media`, `remove_history_entry`, `estimate_delete_size`, `save_progress` y el volumen se ejecutan con `spawn_blocking`/comandos asíncronos; ya no escriben `library.json` ni recorren carpetas en el hilo de la interfaz.
- **Respuestas fuera de orden**: al cambiar de episodio muy rápido, la respuesta de la apertura anterior ya no pisa el estado de la nueva (`sessionTokenRef`). Las órdenes del reproductor se ejecutan en orden estricto por cliente + secuencia; una orden urgente de parada (bandeja, borrado, salida) descarta las pendientes para que no puedan reabrir el reproductor, y `player_open` rechaza aperturas si la ventana está oculta en la bandeja o la app se está cerrando.
- **Superficie de video tras el diagnóstico**: una sesión nueva restablece el estado de la superficie (antes podía quedar oculta si se salía a la bandeja con el modal de diagnóstico abierto).
- **Limpieza**: renombrada la prueba `parses_episode_codes` (sin advertencias de compilación).

### Versión y documentación
- Versión **1.1.8** en `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` y Android (`versionName 1.1.8`, `versionCode 9`).
- README, `docs/ARQUITECTURA.md`, `docs/PRUEBAS.md`, `docs/MEJORA_GRAFICA.md` y capturas actualizados; instalador `MoHov_1.1.8_x64-setup.exe` y APK regenerados.

## [1.1.7] — 31 de diciembre de 2026

### Ficha de detalle e Inicio: sin brillo en las esquinas de los recuadros
- Corregido el filo brillante que aparecía en las esquinas redondeadas del banner de la ficha (visible en Yu-Gi-Oh! y en fondos claros) y del héroe de Inicio. La causa era que la imagen de fondo llegaba hasta el mismo borde antialiasado del marco: el degradado oscuro y la imagen se recortaban por separado y dejaban ver parte de la imagen clara justo en la curva.
- `.detail-backdrop-img` (`views.css`) y `.hero-img` (`components.css`) se dibujan ahora 2 px dentro del marco y con radio 24 px, de modo que su borde nunca coincide con el recorte de `.detail-hero` / `.hero`. Verificado píxel a píxel en las cuatro esquinas de Yu-Gi-Oh!, Crepúsculo: Luna nueva, la cabecera de colección y el héroe de Inicio: 0 píxeles de fuga (antes 26 en la esquina superior izquierda de la ficha y valores de hasta 38 en el héroe).

### Volver del episodio en el mismo punto
- Nuevo módulo `src/lib/navigationMemory.ts`: guarda la posición de desplazamiento por ruta, la última temporada seleccionada por serie y restaura el scroll en cuanto la vista vuelve a tener altura suficiente (la ficha carga de forma asíncrona).
- Al entrar a un episodio y volver con el botón Atrás/Esc, la ficha de la serie queda en la **misma temporada** y en el **mismo scroll**; también se conserva al usar los botones laterales del ratón (atrás/adelante) y al volver de una película a su colección. Una apertura nueva desde una tarjeta, búsqueda o historial empieza arriba y en la temporada de «Continuar».
- La lista de episodios se reancla al inicio de la sección al cambiar de temporada desde el selector inferior.

### Botón «Visto» más grande
- El botón de visto de cada episodio pasa de 34×34 px con icono de 18 px a **50×50 px con icono de 26 px**, con fondo propio y estado verde cuando el episodio está visto (`.episode-check` en `polish.css`).
- El botón «Vista / Marcar vista» de las películas usa el tamaño grande del héroe (44 px de alto, icono de 19 px) y se resalta en verde cuando la película está vista.

### Selector de temporadas también abajo
- El selector de temporadas se repite al final de la lista de episodios (con la etiqueta «Temporadas» y el mismo estado activo), sincronizado con el de arriba. Al pulsar una temporada abajo, la lista cambia y la vista se desplaza al inicio de los episodios para mostrar el primer capítulo de la temporada elegida.

### Arrastrar la ventana durante la reproducción
- La barra superior flotante del reproductor usa `data-tauri-drag-region="deep"`: se puede arrastrar la ventana desde cualquier punto libre de la barra (título, degradado, zona entre chips) mientras el video sigue reproduciéndose, sin bloquear los botones (volver, mejora, minimizar, maximizar, cerrar) ni el clic para pausar/reanudar. El doble clic sigue maximizando/restaurando.

### Sagas y colecciones
- Las películas que comparten una misma subcarpeta (distinta de la raíz de la biblioteca) se agrupan como una **colección tipo carpeta**: `Crepúsculo` (5 películas) e `IT` (2 películas) en la biblioteca real. `scanner.rs` calcula `collection_id` (`col_…`) y `collection_title` para cada película; `MediaItem` y `MediaSummary` los guardan (con `#[serde(default)]`, compatibles con bibliotecas anteriores).
- `src/lib/collections.ts` construye las colecciones (películas ordenadas por año, póster del primer título, rango de años, peso total, nota media, géneros y progreso más reciente).
- Biblioteca e Inicio muestran una **tarjeta de colección** con pósters apilados, insignia «Colección», número de películas, nota media y barra de progreso del título que estés viendo; su tooltip propio lista las películas y el peso total. La cuadrícula de Biblioteca resume «42 títulos · 2 colecciones».
- Nueva vista `CollectionView` (ruta `collection`) con cabecera de la saga, la carpeta real, botón «Continuar …» si hay una película a medias y la cuadrícula de sus películas en orden cronológico. Cada película conserva su ficha, búsqueda, progreso, historial y borrado propios: borrar una película de una carpeta compartida no toca las demás (la carpeta solo se elimina si queda vacía); si una colección se queda con una sola película, vuelve a mostrarse como tarjeta individual.
- El buscador y «Continuar viendo» siguen trabajando con las películas individuales.

### Versión y documentación
- Versión **1.1.7** en `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` y Android (`versionName 1.1.7`, `versionCode 8`).
- README, `docs/ARQUITECTURA.md`, `docs/PRUEBAS.md` y capturas actualizados; instalador `MoHov_1.1.7_x64-setup.exe` y APK regenerados.

## [1.1.6] — 31 de diciembre de 2026

### Yu-Gi-Oh! y miniaturas de episodios corregidas
- Auditoría de la serie: los 224 archivos están en una sola carpeta con numeración correlativa y el remapeo a 5 temporadas (49 + 48 + 47 + 40 + 40) y los títulos por temporada/episodio son correctos; el problema visible eran las miniaturas: los `*-thumb.jpg` locales de Jellyfin correspondían a episodios equivocados (por ejemplo, el episodio 2 mostraba un cartel de apertura y el 49 una escena de otra saga).
- `MediaItem.episodes_remapped` marca las series recolocadas desde numeración absoluta. En esas series:
  - el escáner **ignora los `-thumb.jpg` locales** y solo conserva miniaturas de `cache/episode-stills/` (proveedor o fotograma ya extraído);
  - se descartan las miniaturas locales existentes (`still = null`) para que no se muestren escenas que no corresponden;
  - no se intentan descargar imágenes del proveedor (en Yu-Gi-Oh la mayoría de URLs de Metahub devuelven 404); se usa el respaldo de fotograma real.
  - `ScanCtx` recibe `stills_dir` para distinguir las miniaturas propias de MoHov de las de Jellyfin.
- **Yu-Gi-Oh!** cuenta ahora con **224/224 miniaturas propias** (`cache/episode-stills/<episodeId>/still.jpg`), cada una extraída del punto medio de su propio episodio (JPEG 640×360, 224 archivos únicos), por lo que la imagen coincide siempre con el episodio. Se conservaron las 64 miniaturas de Shaman King descargadas del proveedor.
- Se mantiene la cola de extracción (`src/lib/stills.ts`) y el respaldo `ensure_episode_still` para episodios que aún no tengan imagen.

### Tooltip de portadas con peso en disco
- Al pasar el ratón por la portada de una película o serie ya no aparece el `title` nativo del navegador: se muestra un **tooltip propio** con la estética de MoHov (tarjeta translúcida con desenfoque, borde con el color de acento, icono de tipo, título, año/tipo/episodios y peso en disco).
- `MediaSummary` incluye ahora `fileSize` (bytes del video o suma de videos de la serie) y el tooltip lo muestra con `formatBytes` («1.6 GB en disco»). Funciona en las tarjetas de Biblioteca, Inicio y «Continuar viendo» (`PosterCard` y `LandscapeCard`).
- El tooltip sigue al cursor, se coloca dentro de la ventana (se voltea si está cerca del borde inferior) y desaparece al salir de la tarjeta; se añadió `.media-tip` en `polish.css`.

### Borrado con espacio liberado y peso en el Historial
- El diálogo de borrado muestra ahora **«Espacio que se liberará en el disco»** con el tamaño calculado por el backend mediante el nuevo comando `estimate_delete_size(mediaId)` (`library.rs`), que replica el borrado real: película (video + subtítulos/imágenes con el mismo nombre + arte/NFO de carpeta dedicada) o carpeta completa de serie (recursiva).
- El botón de confirmación indica «Borrar y liberar X» y el aviso final confirma cuánto se liberó.
- `HistoryEntry.sizeBytes` guarda el peso real liberado al borrar (`estimate_delete_bytes` antes de borrar); en el Historial las fichas muestran **«Ocupaba X»** para eliminadas y **«Pesa X»** para las que siguen en la biblioteca. Las entradas antiguas sin dato simplemente no muestran peso; al rescanear se actualiza el peso de los títulos vivos.
- Probado con una película QA de 12 345 678 bytes + subtítulo de 42 bytes: el diálogo mostró 12 MB, `library.json` guardó `sizeBytes = 12345720` y el Historial mostró «Ocupaba 12 MB»; después se eliminó la entrada y la carpeta QA.

### Versión y documentación
- Versión **1.1.6** en `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` y Android (`versionName 1.1.6`, `versionCode 7`).
- README, `docs/ARQUITECTURA.md`, `docs/PRUEBAS.md` y capturas actualizados; instalador `MoHov_1.1.6_x64-setup.exe` y APK regenerados.

## [1.1.5] — 31 de diciembre de 2026

### Imágenes de referencia por episodio
- `ProviderEpisode` incorpora `image` (URL de la imagen del episodio): se obtiene de `videos[].thumbnail` de **Cinemeta** (`episodes.metahub.space`) y, como respaldo, de `image.medium/original` de **TVmaze**.
- Durante `fill_missing_metadata`, las series con episodios sin imagen descargan las miniaturas a `cache/episode-stills/<episodeId>/still.jpg` y rellenan `Episode.still`; si la caché de episodios (`cache/series-episodes.json`) es antigua y no tiene URLs de imagen, se refresca automáticamente desde el proveedor.
- **Shaman King**: los 40 episodios tienen ahora su imagen de referencia (40/40 descargadas de Metahub, JPEG de 780 px, 31–72 KB cada una) y se muestran en la ficha.
- **Respaldo sin internet**: nuevo módulo `stills.rs` que extrae un fotograma del **punto medio** del episodio con **libmpv** sin ventana ni audio (`vo=image`, `frames=1`, `vo-image-format=jpg`, `hwdec=no`, `audio=no`). El punto se elige de forma pseudoaleatoria estable entre el 42 % y el 58 % de la duración (con reintentos al 25 % y a los 2 s si la duración estimada no coincide). El fotograma se guarda en `cache/episode-stills/<episodeId>/still.jpg`.
- Nuevo comando `ensure_episode_still(mediaId, episodeId)` y cola en el frontend (`src/lib/stills.ts`, una extracción a la vez): al abrir una serie, los episodios sin imagen la solicitan automáticamente y la muestran al estar lista. Verificado extrayendo el episodio 40 de Shaman King en **185 ms** (JPEG 640×480, 24 KB).

### Portadas de películas instantáneas
- Al recibir la biblioteca, la app **precarga en segundo plano** todas las portadas (`preloadLibraryPosters` en `src/lib/imageCache.ts`) para que estén en la caché de imágenes del WebView antes de entrar en cualquier sección.
- `SmartImage` usa `loading="eager"` y `decoding="sync"` cuando la imagen es prioritaria, y en **Películas** todas las tarjetas se renderizan como prioritarias (antes solo las 12 primeras).
- Medido al entrar en Películas: en el primer fotograma con tarjetas (31 ms) las **42/42** portadas ya estaban cargadas (`complete && naturalWidth > 0`), sin placeholders ni cargas posteriores.

### Sobre MoHov: creador, redes y apoyo
- Nueva tarjeta **Creador** en Sobre MoHov con el avatar de **Hovilden**, su biografía como autor del proyecto y enlaces a **linktr.ee/hovil**, **Ko-fi** y **PayPal** (mismos enlaces y avatar que Crimson.Hov).
- Nuevo comando `open_external(url)` que valida que el enlace sea `http`/`https` y lo abre en el navegador del sistema.
- Botón **«Ocultar gatito de donaciones» / «Mostrar gatito de donaciones»** directamente en la tarjeta del creador.

### Gatito de donaciones animado (estilo Crimson.Hov) con opción de desactivarlo
- Integrado el gatito animado SVG de Crimson.Hov (`src/components/cat/catSvg.ts`, `catAnim.ts` y `AdCat.tsx`, adaptado a MoHov) en la esquina inferior izquierda o derecha del área de contenido. Aparece la primera vez entre los 12 y 20 s y luego cada 4–8 minutos durante ~9 s; al pasar el ratón se vuelve translúcido para no molestar.
- El globito incluye saludos en español («Apoya a MoHov», «Ko-fi te espera», «PayPal también»…) y una caja con menú de donación con enlaces a **Ko-fi** (`ko-fi.com/hovilden`) y **PayPal** (`paypal.com/paypalme/hovilden`).
- **Cómo desactivarlo** (tres formas, todas persistentes):
  1. Botón **«No volver a mostrar el gatito»** dentro del menú del gatito.
  2. Botón **«Ocultar gatito de donaciones»** en Sobre MoHov → Creador.
  3. Interruptor **«Mostrar gatito de donaciones»** en Configuración → Personalización → Interfaz.
- La preferencia se guarda en `AppSettings.hideDonationCat` (`hide_donation_cat` en Rust, por defecto `false`). El gatito no se muestra mientras hay un modal abierto ni en el reproductor.

### Versión y documentación
- Versión **1.1.5** en `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` y Android (`versionName 1.1.5`, `versionCode 6`).
- README, `docs/ARQUITECTURA.md`, `docs/PRUEBAS.md` y capturas actualizados; instalador `MoHov_1.1.5_x64-setup.exe` y APK regenerados.

## [1.1.4] — 31 de diciembre de 2026

### MoHov como aplicación independiente: Jellyfin es opcional
- **README, pantalla «Sobre MoHov», Inicio, Configuración y textos del backend** replanteados para presentar MoHov como una biblioteca y reproductor que funciona por sí solo: eliges tus carpetas de medios, la app identifica los títulos, descarga portadas y metadatos y los reproduce. Jellyfin se describe como una integración opcional, no como requisito.
- Si no hay Jellyfin instalado, la app funciona igual: no se muestra ningún error ni requisito, y el estado vacío de Inicio explica el flujo completo.
- **Inicio vacío**: el botón **Añadir carpeta** abre directamente el modal de selección de carpeta (tipo Películas / Series / Mixta, selector nativo y botón «Añadir y escanear»), sin obligar a pasar antes por Configuración.
- **Configuración → Biblioteca**: las secciones de **Carpetas de la biblioteca** y **Metadatos e imágenes automáticos** aparecen primero; la tarjeta de Jellyfin queda al final como **«Jellyfin (opcional)»** con una explicación de que no es necesaria.
- La tarjeta «Sobre MoHov» se actualizó también con los cambios recientes: Original por defecto, calificaciones 0–10, alta de películas por búsqueda web e integración opcional con Jellyfin.

### Bandeja: corregidas las ventanas duplicadas al pulsar muchas veces
- Causa: cada clic en el icono de la bandeja (y cada instancia secundaria) lanzaba un hilo que podía crear o destruir la ventana a la vez que otro; la carrera podía dejar una segunda ventana huérfana que no respondía a los botones superiores.
- Las operaciones de ventana (`Show`, `Hide`, `Toggle`) se envían ahora a un **único hilo trabajador** (`mohov-window-ops`) que las ejecuta en serie; el icono de bandeja usa `toggle_main_window` con un antirrebote de 350 ms y tanto la bandeja como la instancia única solo encolan la orden.
- Verificado con 6 instancias secundarias lanzadas con 40 ms de separación y con 6 llamadas rápidas de mostrar/ocultar: queda un único proceso y una única ventana principal, sin ventanas huérfanas.

### Detección de episodios: muchos más formatos y Shaman King corregido
- `parse_episode_code` reconoce ahora, además de `S01E02`, `T01E02`, `1x02`, `Episodio 7`, etc.:
  - nombres con etiquetas de fansub delante y detrás (`[Daemon Anime] Shaman King - 01 [Akira]`, `[SubsPlease] Serie - 12 (1080p) [ABCD1234]`);
  - etiquetas de calidad/códec al final (`Serie - 13 [WEB-DL][x264]`, `Serie 07 [1080p]`);
  - números entre corchetes (`[05]`, `[12v2]`), `#11`, `E10`, `Ep. 09`, `12v2`;
  - `Temporada 2 Capítulo 3`, `Season 1 Episode 4`, `T1 EP4`, `T01 E02`, `T1E1`;
  - números al principio (`01 - Serie`, `07. Serie`) y al final (`Serie - 07`, `Serie 07`).
- `clean_episode_title` limpia primero las etiquetas entre corchetes/paréntesis, el nombre de la serie, los códigos y los números sueltos, para que los episodios sin título propio no hereden el nombre del archivo como título.
- **Shaman King**: sus 40 archivos `[Daemon Anime] Shaman King - 01 [Akira].mp4` … `- 40` se detectan ahora como **Temporada 1, episodios 1–40** (antes la serie aparecía con 0 episodios).
- Las series con episodios locales sin título propio («Episodio N») consultan la lista del proveedor (Cinemeta/TVmaze) y completan **títulos y sinopsis por temporada/episodio** sin alterar la numeración local (`apply_provider_metadata_by_code`); los episodios de Shaman King quedaron con sus títulos en español.
- Nuevas pruebas unitarias de formatos de episodio y limpieza de títulos: 2 funciones nuevas, **28 pruebas Rust** en total.

### Historial: cuadrícula en mosaico sin huecos entre filas
- La cuadrícula del Historial pasa de `grid` (donde una tarjeta alta como Yu-Gi-Oh! creaba un hueco enorme bajo las películas de su fila) a **columnas CSS en mosaico** (`columns: 2`; 3 columnas en pantallas de 1500 px o más; 1 columna por debajo de 860 px) con `break-inside: avoid` y separación de 16 px.
- Las tarjetas fluyen verticalmente dentro de cada columna: Encanto y Backrooms quedan una debajo de otra con solo el margen normal, sin el espacio vacío que dejaba la fila de la serie.
- El espaciado y las tarjetas mantienen su diseño; el cambio solo afecta a la colocación.

### Versión y documentación
- Versión **1.1.4** en `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` y Android (`versionName 1.1.4`, `versionCode 5`).
- README, `docs/ARQUITECTURA.md`, `docs/PRUEBAS.md` y capturas actualizados; instalador `MoHov_1.1.4_x64-setup.exe` y APK regenerados.

## [1.1.3] — 31 de diciembre de 2026

### Historial: añadir películas mediante búsqueda web
- El botón **«Añadir película»** del Historial ya no pide título, año ni póster a mano: abre un buscador que consulta **Cinemeta** (películas) al pulsar **Buscar** o `Enter`.
- Los resultados se muestran con póster, título y año; al elegir uno, la app consulta la ficha en línea, **descarga automáticamente el póster** a `cache/history/<id>/poster.<ext>` y crea la ficha con `manual: true`, `watched: true` y `deleted: true`.
- Tras añadirla se muestran el póster descargado y el selector de **0 a 10 estrellas**; cada cambio de calificación se guarda al instante en el historial.
- Nuevo comando `add_online_history(onlineId, onlineKind, rating?)`: valida que sea una película (`tt…`), consulta la ficha, descarga el póster (con reintento en tamaño pequeño si falla el mediano) y evita duplicados usando un `id` estable por `onlineId`; si la película ya estaba, conserva su calificación y su póster.
- La interfaz muestra estados de búsqueda, «sin resultados», carga del póster, error con botón **Reintentar** y **Elegir otra** para volver a los resultados sin repetir la búsqueda.
- Se retiraron el formulario manual anterior, el selector de archivos para póster y el comando `add_manual_history`; el botón «Añadir película» del estado vacío usa el mismo buscador web.

### Ficha: eliminado el borde brillante del banner al abrir
- Causa: animar con `opacity` y `transform` el contenedor `.detail-hero` (con `overflow: hidden`, `border-radius` y una imagen de fondo escalada) producía en WebView2 un borde/franja brillante de 1 px en el marco durante los primeros ~100 ms.
- El banner ahora se pinta **estático** (sin animación en `.detail-hero` ni en `.detail-backdrop-img`, y sin `transform` residual). La entrada se limita al contenido: `.detail-hero-content` y `.detail-columns` aparecen con `detailRise` (0,34 s) solo con opacidad y desplazamiento vertical, más el botón Volver; el resto de la ficha mantiene su carga rápida.
- Se eliminaron las animaciones `detailHeroIn`, `detailBackdropIn`, `detailPosterIn` y `detailColumnsIn` y el `::after` inactivo. Verificado fotograma a fotograma: desaparece la línea de 116 px de brillo en el borde superior; el borde queda limpio desde el primer fotograma.

### Bandeja: consumo de RAM mínimo al minimizar
- **La ventana ya no se crea al arrancar en la bandeja**: `tauri.conf.json` usa `create: false` y `setup` solo crea la ventana principal si la app no arranca minimizada. Con `startMinimized`/`--startup` no se inicia WebView2 en absoluto.
- Al ocultar a la bandeja (`hide_to_tray`, botón Cerrar con «cerrar a bandeja», icono de la bandeja): se guarda el progreso, se detiene libmpv, se oculta la superficie de vídeo y se **destruye la ventana/WebView**; Tauri intenta salir al quedarse sin ventanas, pero `RunEvent::ExitRequested` lo impide mientras `tray_hidden` esté activo y la app no se esté cerrando de verdad.
- Al volver desde la bandeja o desde una segunda instancia, `show_main` recrea la ventana con la configuración original (`WebviewWindowBuilder::from_config`), restaurando posición/tamaño maximizado con `tauri-plugin-window-state` y recargando la interfaz desde el estado del backend.
- Los callbacks de bandeja y de instancia única se ejecutan en un hilo aparte para no bloquear el bucle de mensajes de Tauri/WebView2 al crear la ventana (el callback `WM_COPYDATA` de instancia única bloqueaba la carga de la nueva WebView).
- Tras destruir la WebView se llama `EmptyWorkingSet` sobre el proceso (a los 0,9 s) para recortar el working set; el proceso queda en ~2–3 MB de memoria de trabajo en la bandeja (frente a ~500 MB totales con los procesos de WebView2 vivos).
- La app sigue siendo de instancia única: abrir de nuevo MoHov abre la ventana de la instancia existente. Al salir desde la bandeja se cierra el servidor local, libmpv y el proceso.

### Versión y documentación
- Versión **1.1.3** en `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` y Android (`versionName 1.1.3`, `versionCode 4`).
- README, `docs/ARQUITECTURA.md`, `docs/PRUEBAS.md` y capturas actualizados; instalador `MoHov_1.1.3_x64-setup.exe` y APK regenerados.

## [1.1.2] — 30 de diciembre de 2026

### Calificaciones de 0 a 10 estrellas
- La escala de calificación sube de 0–5 a **0–10 estrellas** en el reproductor, el Historial y el alta manual.
- `rate_media` redondea a pasos de 0,5 y limita el valor al rango 0–10; los textos y etiquetas accesibles se actualizaron (`x / 10 estrellas`).
- El selector de estrellas admite 10 estrellas en una fila, con botón `0` para calificar con cero estrellas y soporte de medias estrellas al mostrar.
- Se aplicaron las calificaciones solicitadas a los datos: **Backrooms 7**, **Ethergalactic 8** y **Yu-Gi-Oh! temporadas 1 y 2 con 8** (las temporadas con actividad del usuario; el resto quedan sin calificar).
- La tarjeta de historial se amplió para mostrar con comodidad 10 estrellas también en el resumen por temporadas.

### Historial: añadir películas que ya no tienes
- Nuevo botón **«Añadir película»** en el Historial (también en el estado vacío).
- Modal de alta manual con título obligatorio, año opcional (1888–2100), póster opcional elegido con el selector de archivos del sistema y calificación inicial opcional de 0 a 10.
- Nuevo comando `add_manual_history(title, year, posterPath?, rating?)`: valida los datos, copia la imagen elegida a `cache/history/<id>/` y crea una ficha con `manual: true`, `watched: true` y `deleted: true`.
- Las fichas manuales muestran la etiqueta **«Añadida»**, el texto «Añadida manualmente» y no ofrecen «Ver ficha»; sus estrellas se pueden cambiar y se pueden quitar del historial como cualquier otra.
- `HistoryEntry` incorpora el campo `manual` (compatible con historiales anteriores mediante valor por defecto `false`).

### Reproductor: barra de progreso sin rebotes
- Al hacer clic o arrastrar en la barra, la posición se actualiza de forma **optimista** al instante (la barra salta directo al destino, sin volver atrás).
- Nuevo `pendingSeekRef` + `reconcilePosition`: durante ~1,8 s las respuestas antiguas del sondeo de mpv que aún traen la posición anterior se ignoran y se mantiene la posición pedida hasta que mpv la alcanza.
- Si el usuario suelta el arrastre, el pulgar ya no parpadea en la posición vieja.
- La lógica se aplica a clic en la barra, arrastre, teclas `←`/`→`, botones de ±10 s y saltos de intro/resumen/créditos.

### Saltos de introducción, resumen y créditos solo por el usuario
- **Eliminado el auto-salto**: ya no se adelanta nada automáticamente al detectar un segmento de IntroDB.
- Cuando la posición entra en un resumen, introducción, ending o créditos aparece el botón flotante («Saltar resumen», «Saltar introducción», «Saltar créditos finales» / «Saltar créditos») y solo actúa si el usuario hace clic.
- En películas, «Saltar créditos» sigue marcando la película como vista y abriendo la pantalla de calificación; si no se pulsa, los créditos se reproducen hasta el final.
- Se eliminaron los interruptores de «salto automático» de Configuración → Reproducción y los campos `auto_skip_*` de la configuración; en su lugar queda una nota explicativa.
- Se eliminó el efecto de auto-salto y la referencia `autoSkippedRef` del reproductor.

### Animación de entrada a la ficha más rápida y sin marco
- Animación acortada: la ficha completa termina en ~0,55–0,65 s (antes ~1,3–1,7 s); los elementos secundarios escalonan cada 25 ms.
- Se eliminaron `filter: brightness/blur`, `mix-blend-mode` y el barrido pseudo-elemental (`::after`) que provocaban el recuadro rectangular alrededor del marco redondeado durante y al final de la animación.
- Nuevas animaciones limpias basadas solo en opacidad y `transform`: `detailHeroIn` (0,48 s), `detailBackdropIn` (0,6 s), `detailPosterIn` (0,5 s), `detailRise` (0,34 s) y `detailColumnsIn` (0,4 s).
- `isolation: isolate` en el héroe para mantener recortadas las esquinas redondeadas; se respeta `reduceMotion`.

### Navegación con botones laterales del ratón y sin menú contextual
- Botón **Atrás** del ratón (botón 3) retrocede en el historial de navegación interno; botón **Adelante** (botón 4) avanza.
- Nueva pila `futureRef` y función `goForward` en `AppContext`; `navigate` limpia el historial hacia delante, `goBack` y `goForward` lo mantienen.
- Se bloquean `mousedown`, `mouseup`, `auxclick` y `contextmenu` para los botones laterales, evitando la navegación nativa del WebView.
- El **menú contextual (clic derecho) queda deshabilitado en toda la interfaz** de escritorio y también en la web móvil.

### Mejora gráfica: Original por defecto y preferencia por serie
- **Original (`off`) es ahora el preset de fábrica**; ya no se aplica Anime4K automáticamente a ciegas ni se hereda en películas.
- Nuevo ajuste `series_enhancements` (mapa `id de serie → preset`): si cambias la mejora en el reproductor mientras ves una serie (por ejemplo Yu-Gi-Oh!), se guarda solo para esa serie y se aplica al resto de sus episodios y en sesiones posteriores.
- En **películas**, el cambio de mejora desde el reproductor es temporal para esa reproducción: no modifica la configuración general ni afecta a otros títulos.
- La tecla `E` alterna entre Original y la última mejora no-original usada, respetando las mismas reglas (persistente en series, temporal en películas).
- El modo **Automático** sigue disponible si se elige expresamente, pero ya no es el valor por defecto.
- Corregido el contagio que hacía que Backrooms apareciera con mejora de anime tras haberla usado en Yu-Gi-Oh!.

### Mejor visualización del elenco
- Los avatares pasan de círculos de 48 px a **marcos verticales de 56 × 70 px con esquinas redondeadas (16 px)**, pensados para las fotos de perfil 2:3 de Jellyfin/TMDB.
- `object-fit: cover` con `object-position: 50% 16%`, mostrando mejor la cara y evitando que el recorte circular corte mentón o frente.
- Tarjetas de reparto un poco más anchas (mínimo 238 px), nombre a 13,5 px y rol a 11,5 px.

### Rendimiento y memoria
- **Caché de libmpv reducida**: `demuxer-max-bytes` de 256 MiB a **64 MiB** y `demuxer-max-back-bytes` de 64 MiB a **16 MiB** (suficiente para archivos locales; reduce el pico de RAM durante la reproducción).
- **Servidor local**: las imágenes y el APK se sirven en streaming con `io::copy` en lugar de cargar el archivo completo en memoria; límite de **48 conexiones simultáneas** (las extra reciben HTTP 503) para evitar acumulación de hilos.
- **Sondeo del reproductor**: 250 ms mientras reproduce y **900 ms en pausa**; se reduce el trabajo de IPC y la creación de objetos cuando el video está detenido.
- **Fugas corregidas**: listeners `onResized` de Tauri que podían quedar activos si la ventana se cerraba antes de resolverse la promesa (PlayerView y TitleBar) ahora se desuscriben también en ese caso; el temporizador de apariencia de `App.tsx` se limpia al desmontar; se eliminaron referencias y efectos sin uso (`segmentsRef`, `autoSkippedRef`).
- **Cierre síncrono de libmpv**: al cambiar de episodio o salir del reproductor se llama `mpv_terminate_destroy` (en lugar de confiar en el `Drop` asíncrono de libmpv2, que usa `mpv_destroy`), esperando a que terminen los hilos de reproducción antes de abrir otra sesión; se evita además reemplazar una sesión sin cerrarla.

### Versión, documentación y Android
- Versión de la app actualizada a **1.1.2** en `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`; el instalador pasa a `MoHov_1.1.2_x64-setup.exe`.
- App Android actualizada a `versionName 1.1.2` / `versionCode 3`.
- Nuevo este `CHANGELOG.md` con todos los cambios acumulados hasta la 1.1.2.
- README, `docs/ARQUITECTURA.md`, `docs/PRUEBAS.md` y capturas actualizados con la escala de 10 estrellas, alta manual, saltos solo manuales, navegación con ratón y optimizaciones.

### Pruebas añadidas
- Backend: calificación limitada a 10 (incluye redondeo a 0,5 y valores fuera de rango), conservación de calificaciones y del estado visto al rever, final de temporada como temporada vista.
- Frontend: `formatStars` con escala /10.

## [1.1.1] — 30 de diciembre de 2026

### Historial, calificaciones y borrado
- Nueva vista **Historial** en la barra lateral con filtros Todos / Vistos / No vistos / Eliminados, estadísticas y tarjetas.
- **Una ficha por título** con una sola imagen copiada a `cache/history/<id>/poster.*`; las series se resumen **por temporadas** (episodios totales, vistos, estado y calificación por temporada), nunca por episodios.
- Calificación al terminar una película (fin natural o créditos) o al terminar el último episodio de una temporada; sin cuenta atrás automática en esos finales para poder calificar.
- Estado **Visto / No visto**; al borrar un título no visto se guarda como «No visto»; una temporada se marca vista al completarla o al terminar su último episodio; el historial es acumulativo al rever.
- Menú de tres puntos (`ActionMenu`) en tarjetas de póster, «Continuar viendo» y ficha; **Borrar del disco** con confirmación explícita, validación de rutas dentro de la biblioteca y borrado de carpeta completa en series.
- El diálogo de borrado indica qué se eliminará y conserva el póster en el historial antes de borrar.

### Reproductor
- Botón y teclas **Re Pág / Av Pág** para episodio anterior/siguiente, retomando la posición guardada del episodio destino.
- La mejora gráfica elegida en el popover se guarda como `defaultEnhancement` y se mantiene entre episodios y sesiones; `E` compara sin sobrescribir el preset guardado.
- Integración con **IntroDB** (API pública sin clave, caché local): detección de resumen, introducción, ending y créditos; botón flotante para saltarlos.
- Pantalla de fin con calificación de 0–10 estrellas y guardado en Historial.

### Interfaz y animaciones
- Texto **no seleccionable** en toda la app (solo campos de escritura).
- Animación de entrada cinematográfica en la ficha (fondo, póster, título y contenido escalonados) — posteriormente simplificada en 1.1.2.
- Iconos **Keyline** (`@keyline-icons/react`) en toda la aplicación; retirada de `lucide-react`.
- Fotos de actores en la ficha desde Jellyfin `metadata/People`, con respaldo de TVmaze/TMDB.

### Servidor local, Wi-Fi y Android
- **Servidor local** opcional (puerto por defecto 17876, configurable) con web móvil integrada, `/api/ping`, `/api/library`, `/api/progress`, imágenes, streaming con `Range` (`206`/`416`) y descarga `/app.apk`.
- Web móvil `src-tauri/web/mobile.html`: Continuar viendo, búsqueda, filtros, detalle por temporadas, reproductor `<video>` a pantalla completa, reanudación y sincronización de progreso.
- App Android (`android/`, Java + WebView, minSdk 26, targetSdk 34): configuración de IP, comprobación `/api/ping`, recuerdo del servidor, botón Atrás (con cierre de overlays), pausa en segundo plano; APK incluido en el instalador.

## [1.1.0] — 29 de diciembre de 2026

### Reproductor cinematográfico flotante
- Ventana principal transparente y superficie de video propia `WS_POPUP` detrás de la ventana principal; el video ocupa toda la ventana y la interfaz HTML flota encima.
- Auto-ocultado de controles y cursor tras ~3 s de inactividad mientras reproduce.
- Clic simple pausa/reanuda; doble clic alterna pantalla completa.
- Popovers flotantes de audio, subtítulos y mejora gráfica (sin redimensionar el video); barra superior con controles de ventana propios; pantalla de fin y diagnóstico como modal.
- Atajos de reproductor y persistencia de volumen; se mantienen los presets Anime4K, Cine·Nitidez, Automático y Original.

### Episodios y metadatos
- Detección de **numeración absoluta** en una única carpeta y remapeo a temporadas/episodios reales con Cinemeta/TVmaze y caché `cache/series-episodes.json`.
- Yu-Gi-Oh!: 224 episodios repartidos en 5 temporadas (49/48/47/40/40), conservando títulos/sinopsis en español disponibles y completando el resto.
- Etiquetas de «Continuar viendo» recalculadas con la temporada/episodio actuales.
- Fotos de reparto copiadas a `cache/people/` y mostradas en la ficha.

### Estética e iconografía
- Rediseño global sin líneas divisorias: superficies elevadas, radios suaves, tipografía más grande, degradados y sombras; hoja `polish.css`.
- Sustitución completa de iconos por **Keyline Icons**.
- Repaso de Configuración, Inicio, Biblioteca, Búsqueda, Detalle, Sobre MoHov y reproductor.

## [1.0.0] — 29 de diciembre de 2026

- Versión inicial de MoHov: biblioteca local (Rust + Tauri 2 + React), lectura en solo lectura de Jellyfin, escaneo de `F:\Movies` y `F:\Series`, metadatos e imágenes automáticos (Cinemeta, TVmaze, TMDB opcional), búsqueda local y online, corrección manual de coincidencias.
- Reproductor libmpv `gpu-next` con decodificación por hardware, pistas de audio/subtítulos, reanudación, progreso, «Continuar viendo», marcar visto y autoplay.
- Mejora gráfica Anime4K v4, ArtCNN y KrigBilateral con caché de shaders GPU.
- Bandeja del sistema, inicio automático con Windows, instancia única, ventana sin bordes, personalización (temas, perfiles, acento) e instalador NSIS.

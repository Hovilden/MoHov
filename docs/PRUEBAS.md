# Pruebas y control de calidad

## Entorno de pruebas

- Windows 11 x64, NVIDIA GeForce GTX 1650 SUPER (4 GB), WebView2.
- Rust 1.98.1 · Tauri 2.13 · Node 24.21 · Vite 6.4.
- libmpv 0.42.0 (API 2.6), salida `gpu-next`, decodificación `d3d11va`.
- Jellyfin 10.11.11 (`C:\ProgramData\Jellyfin\Server`, servidor Hovflix).
- Biblioteca real: `F:\Movies` (42 películas; incluye las sagas en carpeta `Crepúsculo` con 5 películas e `IT` con 2) y `F:\Series` (7 series, 380 episodios).

## Pruebas automatizadas

| Suite | Comando | Resultado |
| --- | --- | --- |
| Backend Rust | `cargo test` (en `src-tauri`) | **34/34** |
| Frontend | `npm test` | **15/15** |
| Tipos + build frontend | `npm run build` | OK (tsc + Vite) |
| Compilación backend | `cargo check` / `cargo build` | OK, sin advertencias |

Cobertura Rust: normalización de títulos, parseo de años (`Blade Runner 2049 (2017)` → 2017), códigos de episodio (`S01E02`, `T01-E03`, `1x02`, `Episodio 7`, `Serie - 001`), directorios de temporada, limpieza de títulos de episodio, IDs estables, arte local en carpetas de uno y varios títulos, escaneo de películas/series, siembra desde snapshot de Jellyfin, preservación de metadatos enriquecidos, detección de numeración absoluta de episodios, remapeo a temporadas/episodios reales conservando títulos locales, **agrupación de películas de una carpeta compartida como colecciones (`groups_shared_movie_folders_as_collections`)**, historial por temporadas, conservación de calificaciones al borrar, películas no vistas al borrar, **salida temprana que conserva el estado visto (`leaving_early_keeps_finished_state`) y guardado de ajustes que respeta el volumen del reproductor (`saving_settings_keeps_player_volume`)**, calificación limitada a 10 (redondeo a 0,5 y valores fuera de rango), parseo de rangos de IntroDB, parseo de `Range` HTTP y decodificación porcentual, **envío completo de un archivo grande por HTTP (`serves_large_file_completely`), detección del flag `gen=1` para miniaturas al vuelo (`detects_still_generation_flag`), quitar de «Continuar viendo» conservando el progreso y reaparición al reproducir (`dismissing_continue_keeps_progress_and_reappears_when_played_again`)**, presets y cadenas de shaders, sanitización de colores y argumentos de arranque.

Cobertura frontend: normalización y búsqueda local (título, género, año, sinopsis, orden por relevancia), ordenamientos, formatos de duración/tiempo/bytes/resolución/estrellas (`/ 10`), episodio siguiente y anterior, último episodio de temporada, reanudación, «Continuar viendo», perfiles y paleta de acentos, **índice de colecciones (agrupación, orden cronológico, datos derivados, entradas de biblioteca, búsqueda/orden/géneros, progreso de la colección)**, **memoria de navegación (claves de ruta, scroll y temporada)**, **volumen en saltos de 5 % (`snapVolume`) y exclusión de las entradas quitadas de «Continuar viendo» (`hiddenFromContinue`)**.

## Pruebas funcionales de extremo a extremo

Realizadas sobre la app real (WebView2 por CDP + capturas de escritorio Win32 para verificar la superficie nativa de video).

| Flujo | Resultado |
| --- | --- |
| Primer arranque: detectar Jellyfin, añadir `F:\Movies` y `F:\Series`, importar snapshot y arte | 48 títulos (42 películas + 6 series), 316 episodios, 144 imágenes en caché, 0 avisos |
| Reescaneo posterior | Conserva títulos, arte y progreso; no duplica elementos |
| Títulos y geometría de la interfaz (Inicio, Biblioteca, Buscar, Detalle, Configuración, Sobre MoHov) | Sin desbordes ni errores de consola; 1320×840 y pantalla completa 1920×1080 |
| Búsqueda local («backrooms», «terror», «1982», «sótano») | Coincidencias correctas y ordenadas |
| Búsqueda en línea («interstellar», «grav…», «backrooms») | Resultados de Cinemeta con portadas remotas; ficha online en modal |
| Añadir carpeta temporal con `Interstellar (2014).mp4` sin metadatos | Identificado como Interstellar (2014), `metadataSource=cinemeta`, póster WebP, fondo JPG y logo PNG descargados; contador de carpeta = 1 |
| Quitar carpeta | 48 títulos, carpeta eliminada, progreso huérfano limpiado, archivo original intacto |
| Aplicar coincidencia online | Actualiza metadatos, arte y versión de arte |
| Reproducir Yu-Gi-Oh! T1 E1 | Video nativo visible dentro de la ventana; 24 fps, 0 caídas sostenidas; `gpu-next`, `d3d11va`, 640×360 |
| Preset Automático en anime | Resuelve `anime_fast`; 6 shaders activos; panel de mejora dentro del pie redimensiona el video sin taparlo |
| Cambiar a Anime4K Máxima | 6 shaders HQ activos, 24 fps; caídas solo durante la compilación inicial |
| Pulsar `E` | Alterna a Original (0 shaders) y muestra aviso; la superficie nativa se mantiene sincronizada |
| Pausa, seek ±10 s, volumen ±5, silencio, pantalla completa y salida con Esc | Estado del reproductor correcto en todos los casos |
| Arrastrar y hacer clic en la barra de progreso | Salto al 50 % exacto y al 74 % tras arrastre |
| Pista de audio y subtítulos | Cambio a Inglés y vuelta a Español; pista externa `_Track05.srt` disponible |
| Subtítulos automáticos en Backrooms | Selecciona «Español · SUBRIP» incrustado en lugar de la pista externa sin idioma |
| Fin de episodio | Marca E1 como vista, muestra pantalla de fin, cuenta atrás de 6 s y auto-reproduce E2 |
| Volver a detalles | E1 marcada como vista; botón principal «Continuar T1 E2»; barra de «Continuar viendo» en Inicio |
| Cerrar ventana durante reproducción | Proceso vivo en bandeja, reproducción pausada y progreso guardado; al remostrar sigue pausado |
| Diagnóstico del motor | Modal visible (superficie oculta temporalmente), datos en vivo; al cerrar, el video vuelve |
| Personalización | Tema claro + perfil Amethyst + acento verde aplicado al instante y persistido; contraste correcto en Inicio, Configuración y Buscar |
| Arranque con `--startup` / minimizado | La ventana permanece oculta en la bandeja; el proceso sigue activo |
| Instalador NSIS y ejecutable release | Instalación silenciosa correcta en `%LOCALAPPDATA%\MoHov` (58,0 MiB); accesos directos, desinstalador y registro de Windows creados; reproduce con Anime4K en release |

## Iteración 8 (versión 1.1.6): Yu-Gi-Oh! y miniaturas correctas, tooltip con peso y borrado con espacio liberado

Pruebas realizadas en la app real (debug y release instalado) sobre el segundo monitor con los datos del usuario respaldados (`library_iter8_user_backup.json` / `config_iter8_user_backup.json`). La biblioteca final conserva **49 títulos, 105 progresos y 4 fichas de historial** (Yu-Gi-Oh! con T1–T3 vistos y parte de T4/T5, Encanto 7, Ethergalactic 8, Backrooms 7).

| Flujo | Resultado |
| --- | --- |
| Auditoría de Yu-Gi-Oh! | Los 224 archivos `Yu-Gi-Oh! Duel Monsters - 001.mp4` … `- 224.mp4` están en una sola carpeta; el remapeo a 5 temporadas (49/48/47/40/40) y la numeración de episodios son correctos y están ordenados (`sorted? True`, 0 duplicados, 0 archivos fuera de temporada). Los títulos por temporada/episodio coinciden con la lista en español (p. ej. T1E49 «La dimensión milagrosa, el Mago Oscuro es Invocado», T3E1 «¡El contendiente desconocido…», T3E3 «Isolated in Cyber Space (Part 2 of 3)»). El fallo real eran las miniaturas. |
| Causa de las miniaturas incorrectas | Los `*-thumb.jpg` locales de Jellyfin estaban asociados a episodios equivocados (el `002-thumb.jpg` era un cartel de apertura en japonés; el `049-thumb.jpg` mostraba un personaje de otra saga; el `098-thumb.jpg` no correspondía a T3E1). Además, las URLs de Metahub para la mayoría de episodios de Yu-Gi-Oh (`tt0247902`) devuelven 404. |
| Corrección en escáner y metadatos | Las series remapeadas (`episodesRemapped: true`) ignoran los `-thumb.jpg` locales, conservan solo miniaturas de `cache/episode-stills/` y dejan `still = null` si no hay; `fill_missing_metadata` no intenta descargar imágenes de proveedor para ellas y la ficha usa `ensure_episode_still`. Se conservaron las 64 miniaturas de Shaman King (`64/64`). |
| Yu-Gi-Oh!: miniaturas finales | Se generaron **224/224 fotogramas** (uno por episodio, del punto medio del propio archivo) en `cache/episode-stills/<episodeId>/still.jpg`: 224 JPEG **640×360** válidos, **224 hashes distintos**. En el release, la ficha de Yu-Gi-Oh! mostró **47/47** miniaturas cargadas al instante en la temporada visible (y las 224 quedan en caché para el resto). |
| Tooltip de portadas | Sin `title` nativo (`nativeTitle: null`). Al pasar el puntero por Entergalactic aparece `.media-tip` con «Entergalactic · 2022 · Película · 1.6 GB en disco», junto al cursor y con la estética de MoHov (vidrio, borde de acento, icono de disco). Captura en [`docs/capturas/tooltip-portada.png`](capturas/tooltip-portada.png). |
| Diálogo de borrado | En la ficha de Entergalactic el diálogo muestra «Espacio que se liberará en el disco: 1.6 GB» y el botón «Borrar y liberar 1.6 GB» (calculado con `estimate_delete_size`, sin borrar nada). Captura en [`docs/capturas/borrar-confirmacion.png`](capturas/borrar-confirmacion.png). |
| Borrado real con copia QA | Carpeta temporal con `Prueba Borrado QA (2026).mp4` (12 345 678 bytes) + `.es.srt` (42 bytes): el diálogo mostró 12 MB; al confirmar se borraron los archivos, el toast indicó «se liberaron 12 MB», `library.json` guardó `sizeBytes = 12345720` y el Historial mostró «Eliminado de la biblioteca · Ocupaba 12 MB». Después se quitó la entrada y la carpeta QA; la biblioteca volvió a 49 títulos y 105 progresos (carpeta temporal eliminada). |
| Pesos en el Historial | Tras el escaneo, las fichas vivas muestran su peso («Yu-Gi-Oh! … Pesa 12 GB», «Ethergalactic … Pesa 1.6 GB») y las eliminadas con dato «Ocupaba X». Captura actualizada en [`docs/capturas/historial.png`](capturas/historial.png). |
| Release 1.1.6 | Instalado y comprobado por CDP: versión **1.1.6**, 49 títulos, 105 progresos, 224 episodios de Yu-Gi-Oh! con `episodesRemapped=true` y 224/224 miniaturas; Shaman King 64 episodios; historial con Yu-Gi-Oh! (13 343 956 420 bytes) y Ethergalactic (1 679 364 795 bytes). `npm run check` 8/8 y `cargo test` 28/28. APK Android 1.1.6 (código 7) compilado; se mantiene la limitación de no probarlo en un Android 8+ físico/emulado. |

### Build release verificado (versión 1.1.6, final)

- `MoHov_1.1.6_x64-setup.exe` — 61 799 210 bytes (58,94 MiB), NSIS x64, modo `currentUser`. SHA-256: `3D193FFB538C9A44E42DDD893A1AD431C274660C3DF75787B585464619616FCB`.
- `MoHov-android.apk` — 707 030 bytes, `com.mohov.android` **1.1.6 (código 7)**, minSdk 26, targetSdk 34, compileSdk 37. SHA-256: `8B9923FE145F15BDD99CA5443A1452770A852ABC27A08AC4279E9BF86AC1ADCB`.
- Instalado en `%LOCALAPPDATA%\MoHov`: `mohov.exe` (18 258 432 bytes, versión 1.1.6, SHA-256 `83C24F5F96774DCD64E8BC0BCBB38C3023D4E986E67E5FA52FF2C61FEAD23298`), `libmpv-2.dll` (125 790 720 bytes), `MoHov-android.apk` (707 030 bytes), `THIRD_PARTY_LICENSES.txt`, `uninstall.exe`.
- La app quedó cerrada, sin procesos `mohov`.

## Iteración 11 (versión 1.2.0): servidor local fiable, miniaturas al vuelo, reproductor Android táctil, volumen sin rebote y «Continuar viendo» limpio

Pruebas realizadas en la app real (debug y release) sobre el segundo monitor con los datos del usuario respaldados (`library_iter11_user_backup.json` / `config_iter11_user_backup.json`: 48 títulos, 191 progresos, 5 fichas de historial, volumen 57). La biblioteca final conserva esos 48 títulos, 191 progresos y 5 fichas; `config.json` queda idéntico al respaldo. Capturas actualizadas: [`docs/capturas/reproductor.png`](capturas/reproductor.png), [`docs/capturas/diagnostico.png`](capturas/diagnostico.png) y [`docs/capturas/android.png`](capturas/android.png).

| Flujo | Resultado |
| --- | --- |
| Causa de la lentitud y de las miniaturas rotas | Con el servidor anterior, `GET /img/m/<id>` de un póster de 854 914 bytes devolvía solo 524 288 o 786 432 bytes (cortes en múltiplos de 256 KiB) y en Edge 12 de 45 imágenes quedaban rotas (`naturalWidth = 0`). El listener no bloqueante hacía que el socket aceptado en Windows heredara ese modo: `write_all` devolvía `WouldBlock` al llenarse el búfer y la conexión se cerraba a mitad de respuesta. Con `set_nonblocking(false)` en `handle_connection`, `TCP_NODELAY` y `copy_stream` de 256 KiB: **12/12 respuestas completas** de 854 914 bytes, también con un cliente lento (4 ms por cada 32 KiB). Streaming Range de 100 MB: **460–1080 MB/s** en loopback/LAN (antes ~200 MB/s). |
| Miniaturas al vuelo (`?gen=1`) | Shaman King T1 E1 sin miniatura: `GET /img/e/ep_31b4ce20db08ff94?gen=1` extrajo un fotograma del video en **257 ms** (51 264 bytes) y lo guardó en caché; T1 E2 con archivo ausente: descargó la imagen del proveedor en **1 103 ms** y la segunda petición se sirvió en **7 ms**. La biblioteca actualizó ambas rutas. En la web móvil, las 64 miniaturas de Shaman King se pidieron con `gen=1` y las 4 primeras cargaron (640×480 / 780×439); **45/45 recursos de imagen con estado 200** y todas las portadas visibles. |
| Reproductor Android (web móvil + puente `MoHovNative` simulado) | Con User-Agent `MoHovAndroid/1.2`, `body.in-app`; abrir T1 E1 → `setPlayerMode(true)`, overlay visible, `readyState 4`, 1385,07 s, reproduciendo. Toque central: muestra controles sin pausar. Deslizar hacia arriba a la derecha: volumen 0,600 → 0,995 (HUD «Volumen 99 %»); hacia abajo → 0,600. Deslizar a la izquierda hacia arriba: brillo 0,500 → 0,829 (HUD «Brillo 83 %»); hacia abajo → 0,500. Deslizar en horizontal: +55,6 s (HUD «Adelantar 5:08 / 23:05»). Silencio: 0,6 → 0 → 0,6. Pausa/reanudar con el botón y botón central de reproducción; los controles se ocultan solos a los 3,8 s y vuelven con un toque. Cerrar con «Volver» y con `__mohovHandleBack`: `setPlayerMode(false)`, brillo −1, `in-player` fuera, ficha abierta; progreso sincronizado en `/api/library` (345,88 s). Sin puente nativo (navegador): `video.volume` 1 → 0,572 y filtro CSS `brightness(0.671)`, restaurados al cerrar. |
| Diseño del reproductor móvil | Revisado en vertical (390×844) y horizontal (844×390, escala 2,5): barra superior con volver/título, barra inferior con tiempos, búsqueda, −10/+10, pausa y silencio; `#playerBottom` ocupa 284–390 px y los controles caben en 16–828 px. Captura horizontal en [`docs/capturas/android.png`](capturas/android.png). |
| Quitar de «Continuar viendo» | Clic en la `×` de «El tiempo contigo»: el carril pasa de 2 a 1 tarjetas y aparece el aviso; `library.json` conserva la entrada con posición 12,242 s y `hiddenFromContinue: true`, y siguen los 48 títulos, 191 progresos y 5 fichas. El menú de tres puntos muestra «Quitar de Continuar viendo» y «Borrar del disco…». Al reproducirlo de nuevo, el progreso nuevo (82,35 s) limpia la marca y vuelve al carril (2 tarjetas). |
| Volumen del escritorio | «El tiempo contigo» desde su ficha: a los 25 ms el volumen heredado 57 se normalizó a 55 % (`config.json` 55.0) con el velo «Cargando video…» sobre fondo opaco `rgb(7, 7, 11)`; a los 1481 ms `is-player-live` (fondo transparente); a los 3062 ms controles ocultos. Clics en el deslizador (`step=5`): 20 % → 20/20 %, 80 % → 80/80 %, 45 % → 45/45 %, 64 % → 65/65 %, estables durante 900 ms de muestreo y con `config.json` en el valor final; arrastre 64→30 con secuencia única `30/30%`; silencio `0/0%` + «Activar sonido» y clic al 50 % → `50/50%` (`config.json` 50.0); flechas ↑/↓: 50 → 55 → 45. |
| Transparencia al entrar y salir | Muestreo cada 15–20 ms: entrar → t=25 ms `app-frame is-player` opaco `rgb(7, 7, 11)` con velo «Cargando video…»; t=1481 ms `app-frame is-player is-player-live` (transparente); salir → t=16 ms vuelve a `is-player` opaco con velo «Volviendo…» y a los 573 ms `app-frame` de la ficha (`rgb(30, 18, 23)`). Capturas de escritorio durante la reproducción y tras salir: sin huecos transparentes. |
| Pruebas automatizadas | `npm run check`: tsc OK y **15/15** frontend. `cargo test`: **34/34** (nuevas `serves_large_file_completely`, `detects_still_generation_flag`, `dismissing_continue_keeps_progress_and_reappears_when_played_again`). |
| Regresión | 48 títulos, 191 progresos, 5 fichas, 2 colecciones; Yu-Gi-Oh! 224/224 y Shaman King 64/64 miniaturas; `config.json` restaurado idéntico al respaldo; 1.1.8 instalada intacta en `%LOCALAPPDATA%\MoHov`. |

### Build release verificado (versión 1.2.0, final)

- `MoHov_1.2.0_x64-setup.exe` — 61 976 287 bytes (59,11 MiB), NSIS x64, modo `currentUser`. SHA-256: `3555BAEE8A1EDCEF25CBD494CA68B6EBC9F7935BC4F55658109C1849C62737B3`.
- `MoHov-android.apk` — 709 602 bytes, `com.mohov.android` **1.2.0 (código 10)**, minSdk 26, targetSdk 34, compileSdk 37. SHA-256: `6D6C811F7D63DE7D88AD745FD51BC5FC4CB00EFCDE12546CA7F1ADD6288930C7`.
- Ejecutable release `src-tauri\target\release\mohov.exe` — 18 942 464 bytes, SHA-256 `8B4D20F8B0B16958B8377B4AFA24586B995703DE65E49101D1BB6DEDF0C007F2`.
- **No se instaló 1.2.0** (el usuario quería probar antes SuitHov): `%LOCALAPPDATA%\MoHov\mohov.exe` sigue siendo la 1.1.8 (18 884 096 bytes, SHA-256 `68F9C819630F5DB32D7C1E4CD71C74970C36C9C8764E3C3067CA1D23290F64D9`).
- Pruebas sobre el release sin instalador (ejecutado desde `target\release` con CDP y los datos reales restaurados):
  - `/api/ping` → `version: 1.2.0`; `/api/library` → 41 películas, 7 series, 191 progresos con `hiddenFromContinue`; Inicio con 2 tarjetas en «Continuar viendo» y botones `×`; `/app.apk` sirve el APK 1.2.0 exacto (709 602 bytes, SHA-256 `6D6C811F…`); pósters de 854 914 y 636 302 bytes completos.
  - Quitar «El tiempo contigo» con `×`: el carril pasa a 1 tarjeta, `library.json` conserva la posición 12,242 s con `hiddenFromContinue: true` y los 48 títulos, 191 progresos y 5 fichas.
  - Reproducir desde la ficha: a los 23 ms `app-frame is-player` opaco `rgb(7, 7, 11)` con «Cargando video…» y volumen normalizado 57 → 55 %; a los 1541 ms `is-player-live` transparente; a los 3041 ms controles ocultos. Clics en el deslizador: 20 → 20, 80 → 80, 45 → 45, 64 → 65 y arrastre 64 → 30 con un solo valor (`30/30%`), silencio `0/0%` y clic al 50 % → `50/50%`, `config.json` 50.0. Diagnóstico: Vulkan, nvdec, 1920×1080, H.264/AAC, 23.98 fps, 0 cuadros descartados, Original → Original; capturas actualizadas `reproductor.png` y `diagnostico.png`.
  - Salir con «Volver»: a los 15 ms vuelve el fondo opaco con «Volviendo…» y a los 528 ms se está en la ficha (`rgb(30, 18, 23)`); el progreso guardado (58,41 s) limpia `hiddenFromContinue` y el título reaparece en el carril.
  - Restauración final: `library.json` y `config.json` idénticos byte a byte a los respaldos (48 títulos, 191 progresos, 5 fichas, 2 colecciones, volumen 57; Yu-Gi-Oh! 224/224 y Shaman King 64/64 miniaturas). App cerrada, sin procesos `mohov`.
- La app Android no se probó en un teléfono Android 8+ físico (el conectado es Android 5.1 y no hay emulador): el APK 1.2.0 se validó con Gradle/aapt (`versionCode 10`, `versionName 1.2.0`) y la web móvil con Edge headless en emulación táctil (390×844 / 844×390) y un puente `MoHovNative` simulado; el puente Java se revisó y compila con `compileSdk 37`.

## Iteración 10 (versión 1.1.8): estabilidad del reproductor al cambiar mejoras (Cine · Nitidez), hilo dedicado y correcciones

Pruebas realizadas en la app real (debug y release instalado) sobre el segundo monitor con los datos del usuario respaldados (`library_iter10_user_backup.json` / `config_iter10_user_backup.json`). La biblioteca final conserva **49 títulos, 179 progresos y 4 fichas de historial**; la configuración del usuario (volumen 38, Yu-Gi-Oh! con `cine_sharp`) queda como estaba. Capturas actualizadas: [`docs/capturas/reproductor.png`](capturas/reproductor.png) y [`docs/capturas/diagnostico.png`](capturas/diagnostico.png).

| Flujo | Resultado |
| --- | --- |
| Reproducción del fallo (1.1.7) | Con la caché de shaders vacía y Yu-Gi-Oh! reproduciendo en Original, pulsar Cine · Nitidez congelaba la ventana: `IsHungAppWindow=true` en **71/173** muestras (~18 s), `is_shutting_down` sin responder (> 1,5 s) y la reproducción avanzaba a saltos (645 cuadros descartados). El log de mpv mostró compilaciones DXBC de 4,2–6,3 s por pasada (~27 s en total para ArtCNN/Krig). |
| Causa | `player_set_enhancement` y el sondeo `player_get_state` (4/s) eran comandos Tauri síncronos en el hilo principal; con `change-list clr` + `append` por shader y libmpv ocupado compilando, el hilo principal quedaba esperando el lock del reproductor. |
| Cambio de shaders atómico (D3D11, release forzado) | Con la propiedad `glsl-shaders` en una sola escritura, el mismo cambio en frío sobre D3D11 tarda ~23–28 s en compilar pero la ventana ya no se cuelga: **0/250 muestras colgadas** (`IsHungAppWindow`/`SendMessageTimeout`), `is_shutting_down` ≤ 7 ms y `player_get_state` ≤ 4 ms durante la compilación; el video se detiene en 659,9 s y se reanuda al terminar (686 s a los 26,4 s). |
| Hilo trabajador + Vulkan automático (release final) | En la GTX 1650 SUPER, sin `MOHOV_GPU_API`, la app elige Vulkan (`gpuApi: "vulkan"`, `hwdec: "nvdec"`, `vo: "gpu-next"`). Con la caché vacía, Original → Cine · Nitidez: **0/173 muestras colgadas**, sondeo ≤ 8 ms (estado ≤ 4 ms), 0/52 sondas malas, compilación SPIR-V + caché ~0,59 s (`Set property glsl-shaders` 11,794 s → último `cache_save` 12,388 s), 24 fps, 12 cuadros descartados en el cambio y la posición avanza sin pausas (591,9 → 615,9 s en 24 s; a 920 ms ya estaba en `cine_sharp`). `player_diagnostics` muestra `ArtCNN_C4F16_DS.glsl` y `KrigBilateral.glsl`. |
| Cambios sucesivos de mejora (debug) | Cine → Original → Anime4K Equilibrado → Original → Cine: cada cambio devuelve el estado en 26–36 ms (Vulkan), `appliedShaders` correcto (0, 6 o 2 shaders según preset) y fps 24 sin caídas sostenidas. Elegir el mismo preset no recompila. |
| Controles durante la reproducción | Pausa/reanudar con clic en el video (y botón central), avanzar 10 s (+10,7 s medidos), volumen 55 % desde el deslizador (estado 55, `config.json` 55.0 tras el antirrebote de 110 ms), siguiente episodio (T4 E40 → T5 E1 al terminar la temporada, con la misma mejora y volumen), atrás al detalle (~650 ms) y progreso guardado. |
| Volumen entre ajustes | Cambiar el volumen a 55 y luego cambiar la mejora de la serie (que guarda `seriesEnhancements`) ya no lo revierte: el siguiente episodio abre con volumen 55 y `config.json` conserva 55.0. El volumen predeterminado de Configuración → Reproducción (44 %) usa `set_volume_preference` y persiste. |
| Orden y salida rápida | Abrir un episodio y pulsar «Atrás» ~50 ms después: el detalle aparece en 677 ms, no queda sesión fantasma (`active=false` a los 3,5 s) ni error. Las órdenes del reproductor se ejecutan por `client` + `seq`; las urgentes descartan pendientes y `player_open` rechaza aperturas con la ventana oculta en bandeja. |
| Bandeja | Durante reproducción, `window_hide_to_tray`: proceso vivo con ~4 MB de WS, ventana destruida, progreso guardado (T5 E1 6,9 s). Un segundo lanzamiento (instancia única) recrea la ventana y la interfaz carga con el reproductor inactivo (sin reproducción fantasma). |
| Diagnóstico | El modal muestra la nueva fila «API gráfica: Vulkan» junto a vo `gpu-next`, `nvdec`, fps, cuadros descartados y shaders activos. Captura en [`docs/capturas/diagnostico.png`](capturas/diagnostico.png). |
| Superficie de video e interacción | La ventana nativa se crea/destruye en el hilo principal. Abrir el modal de diagnóstico y cerrarlo con Esc durante la reproducción responde en ~4 ms; mover la ventana con `SetWindowPos` mientras se reproduce no bloquea (`Responding=true`, video visible, posición avanzando). Esta prueba detectó un bloqueo al cerrar el diagnóstico con la ventana creada en el hilo trabajador (corregido antes del build final: 0/173 muestras colgadas). |
| Correcciones de backend | `apply_match` ya no retiene el lock de la biblioteca durante la red; `set_watched`, `rate_media`, `remove_history_entry`, `estimate_delete_size`, `save_progress` y `set_volume_preference` son asíncronos; `save_progress_for` conserva el estado visto al salir antes de 3 s (prueba Rust); una sesión nueva restablece la superficie de video si quedó oculta para el diagnóstico. |
| Pruebas automatizadas | `npm run check`: tsc OK y **14/14** frontend. `cargo test`: **31/31** (nuevas `leaving_early_keeps_finished_state` y `saving_settings_keeps_player_volume`; renombrada `parses_episode_codes`), sin advertencias. |
| Regresión 1.1.7 | Las funciones de biblioteca, colecciones, ficha y scroll siguen operativas; el arranque con los datos reales conserva 49 títulos, 2 colecciones, 224/224 miniaturas de Yu-Gi-Oh!, 64/64 de Shaman King y las 4 fichas de historial. |

### Build release verificado (versión 1.1.8, final)

- `MoHov_1.1.8_x64-setup.exe` — 61 951 434 bytes (59,08 MiB), NSIS x64, modo `currentUser`. SHA-256: `B1AA9CD71996886F88AC490D40E5716AB3ED2A1796DF7AE75905DA33076EE466`.
- `MoHov-android.apk` — 707 026 bytes, `com.mohov.android` **1.1.8 (código 9)**, minSdk 26, targetSdk 34, compileSdk 37. SHA-256: `5713C789B1241DEFCC82C0346C07BF609F69683FFF9EA6F790DFC5B902B6C20E`.
- Instalado en `%LOCALAPPDATA%\MoHov`: `mohov.exe` (18 884 096 bytes, versión 1.1.8, SHA-256 `68F9C819630F5DB32D7C1E4CD71C74970C36C9C8764E3C3067CA1D23290F64D9`), `libmpv-2.dll` (125 790 720 bytes), `MoHov-android.apk` (707 026 bytes), `THIRD_PARTY_LICENSES.txt`, `uninstall.exe`. El ejecutable release de `target\release` (18 884 096 bytes) tiene SHA-256 `DDFE02E4DF75E6537C0D28CF4834D3AA51DB538A3F9B69BAA5B3FAC2C7785945`.
- Pruebas finales sobre este build: instalación silenciosa, arranque con los datos reales restaurados (49 títulos, 179 progresos, 4 fichas de historial; `config.json` idéntico al respaldo), Cine · Nitidez en frío con Vulkan (0/173 muestras colgadas), Ciclo diagnóstico → cerrar con Esc → Atrás (cierre en 2 ms, detalle en 625 ms, reproductor inactivo), movimiento de ventana durante la reproducción (`Responding=true`) y respaldo D3D11 forzado (0/250 muestras colgadas).
- La app quedó cerrada, sin procesos `mohov`. Datos finales: 49 títulos, 179 progresos, 4 fichas de historial, 2 colecciones, Yu-Gi-Oh! 224/224 miniaturas y Shaman King 64/64; `config.json` idéntico al respaldo.

## Iteración 9 (versión 1.1.7): brillo de esquinas, memoria de scroll y temporada, «Visto» grande, temporadas abajo, arrastre en reproducción y colecciones

Pruebas realizadas en la app real (debug y release instalado) sobre el segundo monitor y con los datos del usuario respaldados (`library_iter9_user_backup.json` / `config_iter9_user_backup.json`). La biblioteca final conserva **49 títulos (42 películas + 7 series), 126 progresos y 4 fichas de historial** (Yu-Gi-Oh! con T1–T3 vistos y parte de T4/T5, Encanto 7, Ethergalactic 8, Backrooms 7), Yu-Gi-Oh! con 224/224 miniaturas y Shaman King con 64/64. Capturas actualizadas en [`docs/capturas/detalle.png`](capturas/detalle.png), [`docs/capturas/inicio.png`](capturas/inicio.png), [`docs/capturas/coleccion.png`](capturas/coleccion.png), [`docs/capturas/temporadas.png`](capturas/temporadas.png) y [`docs/capturas/tooltip-coleccion.png`](capturas/tooltip-coleccion.png).

| Flujo | Resultado |
| --- | --- |
| Brillo de esquinas en la ficha | Antes: 26 píxeles de fuga en la esquina superior izquierda de Yu-Gi-Oh! (brillo hasta 59 sobre fondo 18/24; la imagen clara se filtraba bajo el degradado). Con `.detail-backdrop-img` a `inset:2px` y radio 24 px: **0 píxeles de fuga** en las 4 esquinas de Yu-Gi-Oh! y de Crepúsculo: Luna nueva (medido sobre captura CDP; también 0 en la cabecera de colección). |
| Brillo de esquinas en Inicio | El héroe de Inicio (`.hero-img` + `.hero-gradient`) reproducía el mismo filo (valores 30–38 frente a 17/24). Con `inset:2px` y radio 24 px en `.hero-img`: **0 píxeles de fuga** en las 4 esquinas del héroe. |
| Volver de un episodio: scroll y temporada | Yu-Gi-Oh!: se elige **Temporada 5**, se baja a `scrollTop=1200`, se reproduce T5 E7 y se pulsa Atrás en el reproductor → la ficha vuelve con `scrollTop=1200` y **Temporada 5** activa en el selector superior e inferior. Otra prueba con T4 y `scrollTop=860` → vuelve a 860 y T4. |
| Apertura nueva de la ficha | Tras salir a Biblioteca y abrir de nuevo Yu-Gi-Oh! desde la tarjeta: `scrollTop=0` y temporada de «Continuar» (T3 con los datos reales; T4 durante una prueba previa con progreso modificado). `openDetail`/`openCollection` limpian la memoria de esa ruta; Atrás/Esc del reproductor y los botones laterales la conservan. |
| Volver de una película a su colección | Crepúsculo → Luna nueva → Atrás: la colección vuelve en `scrollTop=150` (su máximo) y con las 5 películas. |
| Botón «Visto» de episodio | `.episode-check` mide **50×50 px** e icono de **26 px** (antes 34×34 y 18 px), con fondo visible y check verde en episodios vistos. Alternar en T4 E1: `aria-pressed=false` → `true` con clase `is-watched`, chip «Vista» y título «Marcar como no vista» → de vuelta a `false` sin chip. |
| Botón «Vista / Marcar vista» de película | `.detail-watched-btn` mide **44 px de alto** (icono 19 px; 151 px «Marcar vista», 136 px «Vista»), a la altura del botón principal. En Crepúsculo: Luna nueva, pulsar alterna «Marcar vista» → «Vista» con `.is-watched` y `aria-pressed=true` → «Marcar vista» con `aria-pressed=false`. |
| Selector de temporadas abajo | Yu-Gi-Oh! muestra 5 pestañas arriba y 5 abajo (`.season-tabs-bottom`, etiqueta «Temporadas»). Desde el fondo de la página (`scrollTop=5846`) se pulsa «Temporada 5» abajo → cambia a T5 E1, la pestaña activa se sincroniza arriba/abajo y la vista se desplaza a la sección de episodios (`scrollTop=482`, sección a 122 px con el contenido a 114 px). |
| Arrastrar la ventana durante la reproducción | Con un episodio reproduciéndose (T4 E4, silenciado) y la barra superior visible: arrastre real de ratón (Win32 `mouse_event`) desde la barra → la ventana pasa de `(2040,−1000)` a `(1920,−920)`, delta **(−120, +80)**, sin pausar ni detener el video. El clic sobre el video sigue pausando/reanudando (verificado con clic CDP: aparece «Reanudar» y se quita al segundo clic). Doble clic en la barra maximiza (1456×2528) y otro doble clic restaura (1320×840). |
| Colecciones en el escaneo real | `library.json`: 49 títulos, 126 progresos, 4 fichas de historial. `Crepúsculo` (`col_5faf61b2bd6aaf89`) agrupa 5 películas: Crepúsculo, Luna nueva, Eclipse, Amanecer Parte 1 y Parte 2. `IT` (`col_7fe662ef0a431070`) agrupa 2: It (Eso) e It: Capítulo 2. Ninguna otra carpeta (ni la raíz) forma colección. |
| Biblioteca e Inicio con colecciones | Biblioteca (Películas): **37 tarjetas** (35 películas sueltas + 2 colecciones), resumen «42 títulos · 2 colecciones»; Crepúsculo e IT aparecen como tarjeta con pósters apilados, insignia «Colección», contador de películas y nota media. En Inicio, el carril «Películas» usa las mismas entradas agrupadas (Crepúsculo visible entre las primeras). |
| Vista de colección | Al pulsar Crepúsculo se abre la ruta `collection` con título «Crepúsculo» en la barra superior, 5 películas, 2008–2012, nota 6.2, 9.3 GB, carpeta `F:\Movies\Crepúsculo` y las 5 películas en orden cronológico. «Películas» sigue resaltada en la barra lateral. |
| Tooltip de colección | Al pasar el puntero por la tarjeta aparece `.collection-tip` (300 px) con «Crepúsculo · Colección · 5 películas · 2008–2012», la lista 2008 Crepúsculo / 2009 Luna nueva / 2010 Eclipse / 2011 Amanecer Parte 1 / «y 1 más…» y «9.3 GB en disco». |
| Búsqueda y progreso individuales | El buscador local sigue encontrando las películas por separado: «crepusculo» devuelve **5 resultados locales** (las 5 películas de la saga); cada una conserva su ficha y «Continuar viendo»/el historial usan los títulos individuales. La tarjeta de colección muestra la barra de progreso de la película empezada más reciente. |
| Borrado en carpeta compartida (real, sin confirmar) | En Crepúsculo: Luna nueva, el diálogo «Borrar del disco» muestra **«Espacio que se liberará en el disco: 2.0 GB»** y «Borrar y liberar 2.0 GB» para `F:\Movies\Crepúsculo\Crepúsculo-NuevaLuna-2009.mp4` (solo su archivo, no los 9.3 GB de la saga). Se cerró con Cancelar sin borrar nada. |
| Borrado real en carpeta compartida (QA) | Carpeta temporal `qa_saga\Saga QA` con `Saga QA Alfa (2024).mp4` (1 234 567 bytes) y `Saga QA Beta (2025).mp4` (2 345 678 bytes), añadida como carpeta de biblioteca desde Configuración → Biblioteca: 44 títulos · 3 colecciones; «Saga QA» apareció como colección con 2 películas. El diálogo de Alfa mostró **1.2 MB**; al confirmar, el toast indicó «se liberaron 1.2 MB», Alfa desapareció, **Beta siguió en disco (2 345 678 bytes)**, la colección «Saga QA» desapareció y Beta pasó a mostrarse como película suelta (43 títulos · 2 colecciones). Después se quitó la carpeta QA de la biblioteca (42 películas · 7 series) y se eliminó la carpeta temporal. |
| Pruebas automatizadas | `npm run check`: tsc OK y **14/14** pruebas de frontend (6 nuevas de colecciones y memoria de navegación). `cargo test`: **29/29** pruebas de Rust (nueva `groups_shared_movie_folders_as_collections`). |
| Regresión 1.1.6 | Yu-Gi-Oh! conserva 224/224 fotogramas y la auditoría de temporadas; Shaman King 64/64; tooltip de portada individual (`MediaHoverTip`) sin cambios; Historial con pesos y borrado con espacio liberado sin cambios. |
| Release 1.1.7 | Instalado en `%LOCALAPPDATA%\MoHov` y comprobado por CDP: versión **1.1.7**, 49 títulos, 126 progresos, 4 fichas de historial, 2 colecciones (`Crepúsculo` 5, `IT` 2), Yu-Gi-Oh! 224/224 miniaturas `episodesRemapped=true`, Shaman King 64 episodios. |

### Build release verificado (versión 1.1.7, final)

- `MoHov_1.1.7_x64-setup.exe` — 61 791 183 bytes (58,93 MiB), NSIS x64, modo `currentUser`. SHA-256: `E493B400E15874209C008501062CEEF3E50B6B128E309C85255E21D1D6330218`.
- `MoHov-android.apk` — 707 026 bytes, `com.mohov.android` **1.1.7 (código 8)**, minSdk 26, targetSdk 34, compileSdk 37. SHA-256: `28179BBEAFE03A8125911A8635398379D476E45DBA4FD38E327C87800C13717E`.
- Instalado en `%LOCALAPPDATA%\MoHov`: `mohov.exe` (18 291 200 bytes, versión 1.1.7, SHA-256 `DB6608BE199B7BC4C04D8D3AC5739F30D95FE5313E90291A919EC0D7D7F048C0`), `libmpv-2.dll` (125 790 720 bytes), `MoHov-android.apk` (707 026 bytes), `THIRD_PARTY_LICENSES.txt`, `uninstall.exe`. El ejecutable release de `target\release` (18 291 200 bytes) tiene SHA-256 `442D529D5F0342E6ADEA8EC710C1387880B709E804DD9D12404EA81BA86452DE`.
- La app quedó cerrada, sin procesos `mohov`. Datos finales: 49 títulos, 126 progresos, 4 fichas de historial, 2 colecciones; `config.json` idéntico al respaldo y sin rastros de la prueba QA.

## Iteración 7 (versión 1.1.5): miniaturas de episodios, portadas instantáneas, creador y gatito de donaciones

Pruebas realizadas en la app real (debug y release instalado) sobre el segundo monitor y con los datos del usuario respaldados (`library_iter7_user_backup.json` / `config_iter7_user_backup.json`). La biblioteca final conserva **49 títulos, 66 progresos y 4 fichas de historial**, con los 40 episodios de Shaman King y sus 40 imágenes de referencia.

| Flujo | Resultado |
| --- | --- |
| Shaman King: imágenes desde internet | El escaneo renovó `cache/series-episodes.json` con `image` de Cinemeta/Metahub (`https://episodes.metahub.space/tt0367409/1/N/w780.jpg`) y descargó **40/40** miniaturas a `cache/episode-stills/<episodeId>/still.jpg` (JPEG de 780×439 o 780×585 px, entre 31 257 y 71 828 bytes, 40 archivos con hash distinto). `Episode.still` quedó relleno en los 40 episodios. |
| Shaman King: ficha | En la UI de la ficha, Temporada 1 con 40 filas y **40/40 `.episode-thumb-img` cargadas** (`complete && naturalWidth > 0`). Antes de 1.1.5 todos los episodios mostraban el marcador de código. |
| Respaldo sin internet (fotograma) | Se borró deliberadamente el `still.jpg` del episodio 40 y se llamó `ensure_episode_still`: en **185 ms** libmpv (`vo=image`, `frames=1`, sin audio ni ventana) generó un JPEG **640×480** (24 327 bytes) en `cache/episode-stills/ep_bd22a628f74d33e0/still.jpg`; la UI lo muestra y la ruta queda guardada en `library.json`. También se verificó el reintento y la cola de una sola extracción en `src/lib/stills.ts`. |
| Portadas de Películas al instante | Con `preloadLibraryPosters` + `SmartImage` eager/sync + todas las tarjetas de `LibraryView` prioritarias: en debug, a los 31 ms de entrar en Películas ya había **42/42** portadas cargadas; en el release, a los **29 ms** del clic las **42/42** estaban completas (`naturalWidth > 0`), sin placeholders. |
| Sobre MoHov: creador | La tarjeta muestra el avatar de Hovilden (`src/assets/hovilden.webp`, 6 048 bytes), texto de creador y botones **linktr.ee/hovil** (`https://linktr.ee/hovil`), **Ko-fi** (`https://ko-fi.com/hovilden`) y **PayPal** (`https://www.paypal.com/paypalme/hovilden`). `open_external` abre en el navegador solo URLs http/https; se comprobó que `file:///…` se rechaza con «Solo se pueden abrir enlaces http o https.». Captura actualizada en [`docs/capturas/sobre.png`](capturas/sobre.png). |
| Gatito de donaciones | Apareció en debug a los ~14 s del arranque (primera visita 12–20 s) en la esquina inferior derecha con su globo y caja de regalo; al pulsar la caja se abrió el menú con «Apoyar a MoHov», enlaces Ko-fi/PayPal y el botón **«No volver a mostrar el gatito»**. El SVG animado y las capas son los de Crimson.Hov adaptados a MoHov. |
| Desactivar el gatito | El botón **«Ocultar gatito de donaciones»** de Sobre MoHov cambió `hideDonationCat` a `true` en `config.json`, desapareció el gatito y el botón pasó a «Mostrar gatito de donaciones»; al pulsarlo de nuevo volvió a `false`. El mismo ajuste está como interruptor «Mostrar gatito de donaciones» en Configuración → Personalización → Interfaz y como botón dentro del menú del gatito. |
| Release 1.1.5 | Instalado y comprobado por CDP: versión **1.1.5**, 49 títulos, 66 progresos, 356 episodios, Shaman King con 40/40 miniaturas, historial intacto (Encanto 6, Yu-Gi-Oh! T1 9/T2 8, Ethergalactic 8, Backrooms 7), `hideDonationCat=false`. Pruebas automatizadas: 8/8 frontend y 28/28 Rust. APK Android 1.1.5 (código 6) compilado; se mantiene la limitación conocida de no probarlo en un Android 8+ físico/emulado en esta máquina. |

### Build release verificado (iteración 7, versión 1.1.5)

- `MoHov_1.1.5_x64-setup.exe` — 61 787 512 bytes (58,93 MiB), NSIS x64, modo `currentUser`. SHA-256: `8ABB5088AAEB88AFC23031D0AE2F2500FA41B084341201B2FEFDAB447D9C9C84`.
- `MoHov-android.apk` — 707 026 bytes, `com.mohov.android` **1.1.5 (código 6)**, minSdk 26, targetSdk 34, compileSdk 37. SHA-256: `E83501C9CCF9DE311F16140D7FC60D0B65FA501A1E4CC777542A0E6E0EA0FC51`.
- Instalado en `%LOCALAPPDATA%\MoHov`: `mohov.exe` (18 233 856 bytes, versión 1.1.5, SHA-256 `9DFBC3BE231255BAA5C6BFA73B458ECB69C32DE871CCD75A86490C3653A8920B`), `libmpv-2.dll` (125 790 720 bytes), `MoHov-android.apk` (707 026 bytes), `THIRD_PARTY_LICENSES.txt`, `uninstall.exe`.
- La app quedó cerrada, sin procesos `mohov`.

## Iteración 6 (versión 1.1.4): app independiente de Jellyfin, ventana de bandeja sin duplicados, episodios multipatrón e historial en mosaico

Pruebas realizadas en la app real (debug y release instalado) sobre el segundo monitor. Los datos del usuario se respaldaron antes de empezar (`library_iter6_user_backup.json` / `config_iter6_user_backup.json`); la biblioteca final conserva **49 títulos, 66 progresos y 4 fichas de historial** (Yu-Gi-Oh! T1 9 / T2 8, Backrooms 7, Ethergalactic 8 y Encanto 6), con Shaman King ya corregida.

| Flujo | Resultado |
| --- | --- |
| Shaman King: causa del fallo | Los 40 archivos `[Daemon Anime] Shaman King - 01 [Akira].mp4` … `- 40 [Akira].mp4` no se detectaban porque el número del episodio va tras ` - ` y el nombre termina con la etiqueta `[Akira]`; los patrones anteriores exigían el número al final o un código `S01E02`/`T01E02`. La serie existía (`sr_015d99d7c28195f0`) con `episodes: []`. |
| Shaman King tras el arreglo | Rescaneo real: la biblioteca pasó de 316 a **356 episodios** (+40). Shaman King muestra **Temporada 1 con 40 episodios** (`T1 E1`–`T1 E40`) y títulos en español del catálogo, p. ej. E1 «Los fantasmas y el misterioso joven», E2 «El samurái que espera», E3 «El otro Shaman», E4 «Posesión al 100%», E40 «La bitácora mágica». Los 66 progresos y las 4 fichas de historial quedaron intactos. |
| Formatos de episodio | Nuevas pruebas unitarias `parses_many_episode_naming_styles` y `cleans_fansub_episode_titles`: `[Daemon Anime] Shaman King - 01 [Akira]`, `[SubsPlease] Show - 12 (1080p) [ABCD1234]`, `Show 07 [1080p]`, `Show [05]`, `Show [12v2]`, `T1E1`, `T01 E02`, `T02-E03`, `T1 EP4`, `Temporada 2 Capítulo 3`, `Season 1 Episode 4`, `03x07`, `Ep. 09`, `E10`, `#11`, `12v2`, `01 - Show`, `07. Show`; y no confunde `Show (2019)`, `Show 1080p` ni `Blade Runner 2049` con episodios. `cargo test`: **28/28**. |
| Bandeja: clics repetidos | Se sustituyeron los hilos por evento por un trabajador único (`mohov-window-ops`) con canal `mpsc` y antirrebote de 350 ms. Prueba 1: 6 instancias secundarias lanzadas con 40 ms de separación tras ocultar la app → 1 proceso `mohov`, 6/6 instancias secundarias salieron, 1 ventana principal y `bootstrap` OK. Prueba 2 (debug, comando temporal de prueba): 6 toggles seguidos → ocultó la ventana, 0 procesos WebView2 hijos y CDP cerrado; al reabrir con otra instancia y repetir 6 toggles → volvió a ocultarse sin ventanas huérfanas. Comando temporal retirado antes de la build final. |
| Bandeja: memoria release 1.1.4 | Visible: 7 procesos, 495,36 MB de working set. Oculto: **1 proceso `mohov.exe`, 2,38 MB de working set**, 25,79 MB privados, 22 hilos, 408 handles, 0 WebView2 hijos. |
| Historial en mosaico (release 1.1.4, 1320×840) | `getComputedStyle`: `display: block`, `column-count: 2`. Encanto en x=260, y=432, alto 202; Yu-Gi-Oh! justo debajo en y=650 (separación de 16 px); Ethergalactic en x=769, y=432; Backrooms debajo en y=650. Sin el hueco de fila que dejaba la tarjeta alta de Yu-Gi-Oh!; captura actualizada en [`docs/capturas/historial.png`](capturas/historial.png). |
| App independiente de Jellyfin | En el release, Configuración → Biblioteca muestra en orden: **Carpetas de la biblioteca** (y=203), **Metadatos e imágenes automáticos** (y=505) y **Jellyfin (opcional)** al final (y=906). Inicio vacío abre directamente el modal de añadir carpeta; «Sobre MoHov» y el README presentan Jellyfin como integración opcional y explican el flujo completo sin él. |
| Pruebas automatizadas y build | `npm run check`: 8/8 frontend y tipos OK; `cargo test`: 28/28 Rust. APK Android 1.1.4 (código 5) compilado con Gradle; se mantiene la limitación conocida de no poder probarlo en un Android 8+ físico/emulado en esta máquina. |

### Build release verificado (iteración 6, versión 1.1.4)

- `MoHov_1.1.4_x64-setup.exe` — 61 757 262 bytes (58,90 MiB), NSIS x64, modo `currentUser`. SHA-256: `7CDF71D0C6AF5AA2B7CC6E604BE983469A9C348A730360AD4C6BD8F3E647381C`.
- `MoHov-android.apk` — 707 026 bytes, `com.mohov.android` **1.1.4 (código 5)**, minSdk 26, targetSdk 34, compileSdk 37. SHA-256: `3ADB2DC05663E460931F05C2616955979446A8FC37913DC82B65CB50E4EF5636`.
- Instalado en `%LOCALAPPDATA%\MoHov`: `mohov.exe` (18 158 080 bytes, versión 1.1.4, SHA-256 `C97A99B7667123D2ED5AC10AE6C11369AB792056690AF165AC923C56C1451AD2`), `libmpv-2.dll` (125 790 720 bytes), `MoHov-android.apk` (707 026 bytes), `THIRD_PARTY_LICENSES.txt`, `uninstall.exe`.
- Release instalado comprobado por CDP: versión **1.1.4**, 49 títulos, 66 progresos, 356 episodios, Shaman King con 40 episodios; historial con Encanto 6, Yu-Gi-Oh! (T1 9, T2 8), Ethergalactic 8 y Backrooms 7; `defaultEnhancement=off`, `seriesEnhancements={Yu-Gi-Oh!: anime_fast}`. La app quedó cerrada, sin procesos `mohov`.

## Iteración 5 (versión 1.1.3): historial por búsqueda web, banner sin borde brillante y bandeja ligera

Pruebas realizadas en la app real (debug y release instalado) en el **segundo monitor** y con el **audio silenciado** cuando hubo reproducción. Los datos del usuario se respaldaron antes de empezar (`library_iter5_user_backup.json` / `config_iter5_user_backup.json`) y se restauraron exactamente al terminar: 47 títulos, 66 progresos y 3 fichas (Yu-Gi-Oh! con T1 9 y T2 8 —estado que ya tenía el usuario al iniciar—, Backrooms 7 y Ethergalactic 8). Las pruebas de alta web usaron «Encanto» como dato QA temporal, eliminado después junto con su póster.

| Flujo | Resultado |
| --- | --- |
| Historial: abrir «Añadir película» | Modal con campo de búsqueda, botón **Buscar** y texto de ayuda; ya no existe el formulario de título/año/póster local ni el selector de archivos. |
| Historial: buscar «Encanto» | `searchOnline("Encanto", "movie")` devolvió 10 películas; la lista muestra póster remoto, título y año; la primera es **Encanto** (2021). Funcionó igual en debug y en el release instalado. |
| Historial: elegir resultado | Al pulsar **Encanto (2021)** se consultó Cinemeta, se creó la ficha `hs_bbdfcde0cbc51859` (`manual=true`, `watched=true`, `deleted=true`, `kind=movie`, año 2021) y se descargó el póster a `cache/history/hs_bbdfcde0cbc51859/poster.webp` (98 230 bytes). El modal mostró «AÑADIDA AL HISTORIAL», «Póster descargado», el póster local y 10 estrellas. |
| Historial: calificar tras añadir | En debug se pulsó la estrella 9 → `rating=9.0` guardado; en release la estrella 8 → `rating=8.0` guardado. El estado se reflejó en `library.json` y en el Historial. |
| Historial: elegir de nuevo la misma película | Volver con **Elegir otra** y seleccionar otra vez Encanto no duplicó la ficha (4 entradas totales, una sola Encanto), conservó `rating=9.0` y el póster existente. |
| Historial: estados de UI | Búsqueda con menos de 2 letras muestra aviso; resultados vacíos muestran «No se encontraron películas…»; el estado de carga usa spinner; los errores de red muestran `inline-error` con **Reintentar** y **Elegir otra**. |
| Banner: causa y corrección | Antes: durante los fotogramas a 40–90 ms el borde superior del banner medía ~116 px de brillo frente a ~70–72 del interior (línea de 1 px en WebView2 por animar `opacity`/`transform` del `.detail-hero` con `overflow:hidden` + `border-radius`). Después: `.detail-hero` y `.detail-backdrop-img` sin animación (`transform: none`); a 40 ms el borde mide 50–52 (más oscuro que el interior, sin brillo), a 90 ms todo el borde es 72 uniforme. Verificado en frames de debug y release (`anim5`, `anim6`). |
| Banner: contenido | `.detail-hero-content` aparece con `detailRise` (0,34 s) y `.detail-columns` con 0,08 s de retardo; sin `filter`, sin `blur`, sin `::after`; el marco redondeado queda limpio desde el primer fotograma. |
| Memoria: release visible | 7 procesos (mohov + 6 de WebView2), 533,87 MB de working set total (454,66 MB privados), 211 hilos, 3 676 handles. |
| Memoria: release oculto en bandeja | Tras `window_hide_to_tray`: **1 solo proceso `mohov.exe`**, **2,15 MB de working set**, 22,74 MB privados, 29 hilos, 430 handles, 0 procesos hijos `msedgewebview2.exe`; el puerto CDP se cierra. El icono de bandeja mantiene la app viva. |
| Memoria: arranque minimizado en release | Con `startMinimized=true` y sin `MOHOV_FORCE_SHOW`: 1 proceso `mohov.exe`, **1,5 MB de working set**, 18,03 MB privados, 0 procesos WebView2 (no se crea la ventana). |
| Volver desde la bandeja / instancia única | Lanzar una segunda instancia con la app oculta: el segundo proceso sale (`HasExited=True`), queda 1 proceso, se recrea la ventana visible y `bootstrap` responde 1.1.3 con los datos intactos. En debug se comprobó además que el callback de instancia única se difiere a otro hilo (sin él la nueva WebView quedaba en `about:blank`). |
| Datos tras ocultar/volver | `library.json` conserva 47 ítems, 66 progresos y las 3 fichas; `config.json` conserva `defaultEnhancement="off"`, `seriesEnhancements={Yu-Gi-Oh!: anime_fast}`, `startMinimized=true`, `closeToTray=true`, `localServerEnabled=false`, volumen 42 y sin claves `autoSkip*`. |
| Restauración final | Se restauraron los respaldos de inicio de iteración, se eliminó la caché `cache/history/hs_bbdfcde0cbc51859` y la app quedó cerrada, sin procesos `mohov` en ejecución. |

### Build release verificado (iteración 5, versión 1.1.3)

- `MoHov_1.1.3_x64-setup.exe` — 61 738 266 bytes (58,88 MiB), NSIS x64, modo `currentUser`. SHA-256: `AD5ED3945F6796635105D8BCE1D7FA0B7CD10B0022B5448B437540B0D9B31674`.
- `MoHov-android.apk` — 707 026 bytes, firmado con la clave de depuración, `com.mohov.android` **1.1.3 (código 4)**, minSdk 26, targetSdk 34, compileSdk 37. SHA-256: `8582F439FD7257632CF96E38C13DBD67D401F445D1D93F81DC929746AF6D1F03`.
- Instalado en `%LOCALAPPDATA%\MoHov`: `mohov.exe` (18 122 240 bytes, versión de archivo y producto 1.1.3, SHA-256 `74FA259FBC55BD4295F6F9802D4346EE2C448856F9A4C4BF5D4D43532F57B63B`), `libmpv-2.dll` (125 790 720 bytes), `MoHov-android.apk` (707 026 bytes), `THIRD_PARTY_LICENSES.txt`, `uninstall.exe`.
- Release instalado comprobado por CDP (ventana en el segundo monitor): versión **1.1.3**, 47 títulos, 66 progresos, historial con Yu-Gi-Oh! (T1 9, T2 8), Ethergalactic 8 y Backrooms 7; `defaultEnhancement=off`, `seriesEnhancements={Yu-Gi-Oh!: anime_fast}`. Se probó la búsqueda web de «Encanto» con descarga de póster y calificación 8 en el release; después se restauró el respaldo y se capturó el Historial final en [`docs/capturas/historial.png`](capturas/historial.png) y el modal de alta con [`docs/capturas/historial-buscar.png`](capturas/historial-buscar.png).
- Pruebas automatizadas: `npm run check` → 8/8 frontend y tipos OK; `cargo test` → 26/26 Rust. APK Android compilado con Gradle (`BUILD SUCCESSFUL`); se mantiene la limitación ya conocida de no poder ejecutarse en un Android 8+ físico/emulado en esta máquina.

## Iteración 4 (versión 1.1.2): 10 estrellas, historial manual, seek estable, saltos manuales, mejora por serie y memoria

Pruebas realizadas en la app real (debug y release instalado) sobre el **segundo monitor** (ventana en 2040,-1000, 1320×840) y con el **audio silenciado** (`player_set_muted` cada 15–20 ms). Los datos reales del usuario se respaldaron antes de empezar y se restauraron al terminar (47 títulos, 66 progresos, 3 fichas de historial); las pruebas de alta manual usaron títulos QA temporales que después se eliminaron junto con su caché.

| Flujo | Resultado |
| --- | --- |
| Calificaciones 0–10 | En el Historial, Ethergalactic y Backrooms muestran 10 estrellas; al pulsar la estrella 8 y la 7 se guardaron `rating=8` y `rating=7` (antes 5 y 4 en escala 0–5). Yu-Gi-Oh muestra 10 estrellas por cada temporada; T1 y T2 quedaron en `8.0` y T3–T5 sin calificar. |
| Alta manual sin póster | Modal «Añadir película al historial» con título, año y calificación; «Película Perdida QA» (1999, 8 estrellas) se creó con `manual=true`, `watched=true`, `deleted=true`, `kind=movie`, `rating=8` y apareció como «AÑADIDA · Añadida manualmente» sin botón «Ver ficha». |
| Alta manual con póster | Llamada `add_manual_history("Manual con Póster QA", 2001, posterPath, 9.5)` → póster JPEG copiado a `cache/history/hs_b66dce4672448623/poster.jpg`; ficha con `manual=true` y `rating=9.5`. Directorio QA eliminado al restaurar. |
| Saltos solo manuales | Yu-Gi-Oh T3 E4 (intro IntroDB 1,8–78,7 s) se reprodujo sin ningún salto automático: a los ~6 s seguía en `position=6,37` con el botón «Saltar introducción» visible; al pulsarlo pasó a `76,9 s`. No existen campos `autoSkip*` en la configuración ni en `bootstrap`. |
| Barra de progreso sin rebote | Tras el salto, clic en la barra al 70 %: `scrub-fill`/`scrub-thumb` marcaron 70 % desde la primera muestra (0 ms) y avanzaron de forma monótona (70,00 → 70,09 %) durante 1,3 s, sin volver a la posición anterior; `player_get_state` terminó en 896,5 s sobre 1279 s (70,1 %). |
| Animación de la ficha | `detail-hero` ejecuta `detailHeroIn` (0,48 s), `detail-columns` 0,4 s; `::after` con `display:none`/`content:none` (sin barrido ni filtros). Capturas a 220 ms y tras 1,1 s muestran la entrada rápida y el marco redondeado limpio al terminar. |
| Fotos del reparto | Ficha de Yu-Gi-Oh: avatares en marcos verticales 56×70 px, radio 16 px, `object-position: 50% 16%`, tarjetas de reparto de mínimo 238 px; las caras quedan completas y ya no en círculo. |
| Botones laterales del ratón | `mouseup` con `button=3` retrocedió (Películas → Series → Detalle) y `button=4` avanzó (Detalle → Series) manteniendo las pilas `historyRef`/`futureRef`; los eventos de botón 3/4 quedaron marcados `defaultPrevented`. |
| Clic derecho deshabilitado | `contextmenu` sintético sobre `document.body` quedó `defaultPrevented=true`; la web móvil incluye el mismo bloqueo. |
| Mejora: Original por defecto | `settings.defaultEnhancement="off"`; Ethergalactic (película) abrió con `requestedEnhancement=off` y `resolvedEnhancement=off` aunque la serie Yu-Gi-Oh tenga preferencia guardada. |
| Mejora por serie | `seriesEnhancements["sr_51d8ef297410010c"]="anime_fast"`; Yu-Gi-Oh T3 E4 abrió con `requested/resolved=anime_fast`. En debug, cambiar Yu-Gi-Oh a Limpieza/Otra actualizó solo esa entrada y el siguiente episodio de la serie heredó el preset; volver a Original guardó `off` para la serie. |
| Mejora en película es temporal | Estando en Ethergalactic se eligió Anime4K Máxima: la reproducción pasó a `anime_hq`, pero al salir `defaultEnhancement` siguió en `off` y `seriesEnhancements` no cambió. |
| Memoria e hilos del reproductor | Caché de demuxer de libmpv en 64 MiB/16 MiB; cierre síncrono con `mpv_terminate_destroy`. Tras 3 ciclos de abrir/cerrar episodios, la memoria privada del proceso volvió a ~42–43 MB a los 5 s (antes quedaba en ~132 MB) y los hilos se estabilizaron; sin sesiones `active` residuales. |
| Servidor local | `/api/ping` 200; `/app.apk` 200 con 707 026 bytes servido en streaming (`io::copy`); 60 descargas concurrentes del APK completaron 200 OK; el aceptador aplica el límite de 48 conexiones activas (las extra reciben 503) para acotar hilos y memoria. |

## Build release verificado (iteración 4, versión 1.1.2)

- `MoHov_1.1.2_x64-setup.exe` — 61 703 804 bytes (58,85 MiB), NSIS x64, modo `currentUser`. SHA-256: `795869DA5021274DEA9D8B4C45333FC7FCE333613FBC7610441BBD11132560D5`.
- `MoHov-android.apk` — 707 026 bytes, firmado con la clave de depuración, `com.mohov.android` **1.1.2 (código 3)**, minSdk 26, targetSdk 34, compileSdk 37. SHA-256: `5565E7BBD14823A600A1C3CB834EB1EEFFAA6D6F96C0C226458C0C4C3C76833B`.
- Instalado en `%LOCALAPPDATA%\MoHov`: `mohov.exe` (18 064 384 bytes, versión de archivo y producto 1.1.2, SHA-256 `87DCDF6AE20F1006D102BD047645B4A0F6B32F3B4425CCCDFD698F9E7663A071`), `libmpv-2.dll` (125 790 720 bytes), `MoHov-android.apk` (707 026 bytes), `THIRD_PARTY_LICENSES.txt`, `uninstall.exe`.
- Release instalado comprobado por CDP (ventana en el segundo monitor, audio silenciado): versión **1.1.2**, 47 títulos, **66 progresos** y 3 fichas de historial restauradas: Ethergalactic `8.0`, Backrooms `7.0`, Yu-Gi-Oh con T1 `8.0` y T2 `8.0` (T3–T5 sin calificar), todas con `manual=false`; `defaultEnhancement=off`, `seriesEnhancements={Yu-Gi-Oh: anime_fast}`, sin claves `autoSkip*`, `localServerEnabled=false`, tema oscuro/Rosewood/#8f1418, `startMinimized=true`, volumen 42.
- En release: Yu-Gi-Oh T3 E4 reprodujo silenciado con `requested/resolved=anime_fast`; Ethergalactic reprodujo con `requested/resolved=off`. Tras las pruebas se detuvo la app y se restauraron de nuevo `library.json` y `config.json` para dejar exactamente los 66 progresos y las calificaciones finales.
- Captura final del Historial en el release instalado: [`docs/capturas/historial.png`](capturas/historial.png) (10 estrellas, calificaciones 8/7/8 y botón «Añadir película»).

## Build release verificado (iteración 3)

- `MoHov_1.0.0_x64-setup.exe` — 61 710 203 bytes (58,85 MiB), NSIS x64, modo `currentUser`. SHA-256: `C0952BD59FC8509475AECA4A629010135C144481EAEA062DC5DE00489EE5322B`.
- `MoHov-android.apk` — 706 914 bytes, firmado con la clave de depuración, `com.mohov.android` 1.0.0 (código 1), minSdk 26, targetSdk 34, compileSdk 37. SHA-256: `B043B8F98A6A3D7479A8600EBC50A3E8A802633CF35398ABE5FE37EEF5A25BA0`.
- Instalado en `%LOCALAPPDATA%\MoHov`: `mohov.exe` (18 019 840 bytes), `libmpv-2.dll` (125,8 MB), `MoHov-android.apk`, `THIRD_PARTY_LICENSES.txt` (Keyline Icons + IntroDB), `uninstall.exe`, accesos directos en Escritorio y Menú Inicio.
- `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\MoHov` = `"%LOCALAPPDATA%\MoHov\mohov.exe" --startup`.
- Release instalado comprobado por CDP (ventana en el segundo monitor y audio silenciado): 48 títulos, 42 películas, 6 series, 316 episodios; Yu-Gi-Oh! con 224 episodios en 5 temporadas; 6 progresos del usuario conservados (5 de Yu-Gi-Oh! + Backrooms), historial vacío, tema oscuro/Rosewood/#8f1418, `defaultEnhancement=auto`, saltos IntroDB activados, servidor local detenido.
- En release: servidor local en 17876 → `/api/ping` 200, `/app.apk` 200 con el APK incluido (706 914 bytes en la build final), `/stream/e` `Range` 206 y 1024 bytes (verificado con `curl`); `userSelect=none`; Yu-Gi-Oh! T2 E14 reproducido silenciado con `anime_fast`, controles flotantes con episodio anterior/siguiente visibles. Última compilación verificada arrancando el release instalado con los datos restaurados (48 títulos, historial vacío, 6 progresos, `defaultEnhancement=auto`, servidor apagado).
- Capturas finales tomadas del ejecutable release instalado en [`docs/capturas`](capturas): `inicio`, `detalle`, `reproductor`, `buscar`, `personalizacion`, `servidor-local`, `historial` y `sobre`. Tras las pruebas se restauraron los datos del usuario (progresos, historial vacío, ajustes).

## Bugs encontrados y corregidos durante el desarrollo

| Bug | Causa | Corrección |
| --- | --- | --- |
| Indicador «Escaneando…» quedaba fijo tras terminar | El timeout comparaba el estado con el objeto del evento `done`, que nunca se guardaba | Limpiar `scanProgress` inmediatamente al recibir `done` |
| Nav/tabs activos con rojo sólido demasiado intenso | `theme.ts` escribía un color opaco en `--accent-soft` | Usar `rgba(accent, 0.16)` como en Crimson.Hov |
| `Blade Runner 2049 (2017)` se detectaba como año 2049 | La primera coincidencia de año capturaba el número del título | Priorizar el año entre paréntesis y, si no, el último año del nombre |
| Pánico al limpiar títulos de episodios | Índice de corte calculado en bytes fuera de rango | Eliminar el bloque defectuoso y comprobar restos numéricos |
| `Serie - 001` dejaba el título «001» | El prefijo consumía el guion y el número quedaba suelto | Devolver vacío si solo quedan 1–4 dígitos |
| `player_open` fallaba con `libmpv Raw(-7)` | `cursor-autohide=never` no es un valor válido en mpv 0.42 | Opciones verificadas una a una; `cursor-autohide` pasa a best-effort |
| Episodios de Yu-Gi-Oh con títulos incorrectos | Jellyfin interpretó `- 101` como S1E01 | Validar temporada/episodio y remapear por carpeta de serie y número real |
| Subtítulo externo sin idioma desplazaba al español incrustado | `sub-auto=fuzzy` seleccionaba `_Track05.srt` | Selección posterior a la carga según idiomas preferidos, prefiriendo pistas incrustadas del idioma pedido |
| Carpeta nueva mostraba 0 títulos y al quitarla dejaba huérfanos | `library_folder_id` quedaba vacío al crear elementos nuevos | Asignar el id de carpeta al crear y podar por id o ruta al eliminar |
| Búsqueda online devolvía HTTP 404 | URL de Cinemeta incorrecta (`/search/...` en vez de `search=...`) | Corregir la URL del catálogo |
| «Continuar viendo» no mostraba progreso de 5–15 s | Umbral de 15 s en el frontend | Unificar en 5 s |
| El panel de mejora habría quedado tapado por el video nativo | Una ventana hija Win32 siempre se dibuja sobre el HTML | Renderizar el panel dentro del pie; el escenario se encoge y el video se redimensiona |
| El modal de diagnóstico quedaba tapado por el video | Misma causa | Ocultar la superficie mientras el modal está abierto y restaurarla al cerrar |
| El video no podía quedar detrás de controles HTML con una ventana hija | Una ventana hija Win32 se dibuja siempre sobre el WebView | Ventana principal transparente (`transparent`, `noRedirectionBitmap`) + superficie `WS_POPUP` de nivel superior colocada justo detrás con `SetWindowPos`; los clics llegan al HTML |
| Episodio avanzado de Yu-Gi-Oh! mal ubicado | Jellyfin asignaba el título del episodio 63 al archivo 163 y dejaba 100–224 sin título | Detectar numeración absoluta en una sola carpeta, consultar la lista real de temporadas/episodios (Cinemeta/TVmaze), cachearla y recolocar cada archivo conservando los títulos locales |
| «Continuar viendo» seguía mostrando «T1 E63 / Episodio 189» | Las etiquetas de progreso se guardaban con el número antiguo | `build_payload` recalcula la etiqueta con la temporada/episodio actuales; el progreso del usuario conserva su ID y posición |
| El popover de mejora gráfica se cortaba por abajo | Altura máxima del cuerpo demasiado pequeña para 6 presets + estado actual | Ampliar el popover (600 px), compactar opciones y permitir desplazamiento solo en ventanas bajas |
| Los botones de vista previa de Configuración se confundían con el fondo | El botón de vidrio había perdido su fondo | Fondo translúcido blanco y separación de 8 px |
| El servidor local no respondía en `127.0.0.1:8765` aunque el puerto estaba «abierto» | El servidor ADB de Android ocupaba `127.0.0.1:8765`; Windows permitió enlazar `0.0.0.0:8765` pero las conexiones locales iban al otro proceso | Puerto por defecto cambiado a **17876** (configurable en Configuración → Sistema) |
| En la web móvil, volver del reproductor cerraba también la ficha | El manejador de `popstate` cerraba la ficha si el reproductor ya estaba oculto | Decidir según `history.state` (`detail` → solo cerrar reproductor; `null` → cerrar ambos); verificado con Chromium |
| El navegador móvil no reproducía solo al pulsar un episodio | Política de autoplay de Chromium sin gesto de usuario | La app Android usa `setMediaPlaybackRequiresUserGesture(false)`; en Chrome el usuario pulsa play en los controles nativos |
| Barra de desplazamiento clara en la pantalla de fin del reproductor | `overflow-y: auto` sobre el WebView transparente dibujaba la barra clásica | `scrollbar-width: none` + `::-webkit-scrollbar` oculto y tarjeta con `margin: auto` |
| El popover de mejora podía superar el borde superior en ventanas bajas | Contenido de 6 presets + estado actual más alto que el espacio disponible | Opciones compactas, ancho 600 px y cuerpo con altura máxima relativa a la ventana |
| La mejora elegida no se conservaba al cambiar de episodio | El siguiente episodio usaba `prev.enhancement` aunque el usuario cambiara el preset | Persistir en `defaultEnhancement` desde el popover, actualizar la petición activa y usar `requestedEnhancement` al encadenar episodios; `E` no sobrescribe el preset |
| El episodio anterior no existía | Solo se implementó `getNextEpisode` | Añadido `getPreviousEpisode`, botón ‹ y `Re Pág`, reanudando el episodio destino |
| Eliminar un título en reproducción podía bloquear archivos | No se detenía libmpv antes de borrar | `delete_media` detiene el reproductor si el título está activo y valida rutas dentro de la biblioteca |

## Iteración 3: historial, calificaciones, borrado, saltos automáticos, Android y pulido

Pruebas realizadas en la app real (debug y release instalado) usando una biblioteca QA temporal con copias de videos y pósters (nunca se borraron medios reales del usuario). El audio de todas las reproducciones de prueba se silenció (API `player_set_muted`, `--mute-audio` y `v.muted`), y las ventanas de prueba se colocaron en el **segundo monitor** para no interferir con la pantalla principal.

| Flujo | Resultado |
| --- | --- |
| Sin selección de texto | `getComputedStyle(document.body).userSelect = "none"`; los `input` mantienen `user-select: text` |
| Animación de entrada de la ficha | `detail-hero` ejecuta `detailHeroIn` (0.9 s) con animaciones escalonadas para fondo, barrido de luz, póster, título, texto y columnas; respeta movimiento reducido |
| Menú de tres puntos | Visible al pasar el ratón (siempre en táctil) en tarjetas de póster, «Continuar viendo» y en la ficha; el menú se abre en portal y no se recorta en carruseles |
| Borrar película no vista | Modal de confirmación → carpeta de la película eliminada del disco, título fuera de la biblioteca, entrada en Historial con `watched=false`, póster copiado a `cache/history/<id>/poster.jpg` y toast de confirmación |
| Calificar película al terminar | «Pelicula QA Vista» reproducida silenciada y llevada al final → pantalla de fin con «¿Qué te pareció la película?» y selector 0–5 estrellas; al pulsar 4 estrellas se guardó `rating=4`, `watched=true` y el Historial se actualizó |
| Borrar película vista | Desde los tres puntos de la ficha → carpeta eliminada; la entrada del Historial conserva `watched=true`, `rating=4` y su póster |
| Serie: borrado y historial por temporadas | «Serie QA» (2 episodios en T1) eliminada con su carpeta; una única ficha con `seasons=[{season:1, episodesTotal:2, episodesWatched:0, watched:false}]`, sin entradas por episodio |
| Calificación de temporada | Yu-Gi-Oh! T2 E48 (final de temporada) → pantalla de fin con «¿Qué te pareció la Temporada 2?», sin cuenta atrás automática y con botón «Siguiente episodio» (T3 E1); 5 estrellas guardadas en la temporada 2 de la ficha única de la serie |
| Historial: filtros y quitar | Filtros Todos/Vistos/No vistos/Eliminados con contadores; estrellas editables; «Quitar del historial» pide confirmación, elimina la entrada y borra su carpeta de imagen |
| Episodio anterior / siguiente | Botones ‹ › y `Re Pág`/`Av Pág`; T2 E1 → T2 E2 → atrás a T2 E1, reanudando la posición guardada del episodio anterior |
| Mejora gráfica persistente | Elegir «Anime4K Limpieza» guarda `defaultEnhancement="anime_clean"`; el siguiente episodio (T2 E2) y el anterior vuelven a cargar con `requestedEnhancement=anime_clean` y `resolvedEnhancement=anime_clean`. La tecla `E` apaga/enciende sin cambiar el preset guardado |
| IntroDB: auto-salto de introducción | Yu-Gi-Oh! T2 E1 (intro 1.8–78.7 s) comenzó en 0 y a los 8 s estaba en 85,1 s; sin datos de outro válidos para la duración del archivo se ignoraron correctamente |
| IntroDB: botón manual | Retroceder a 30 s mostró «Saltar introducción» y no volvió a saltar solo; pulsarlo llevó la posición a 80,1 s |
| Servidor local | Activar en puerto 17876 mostró `http://192.168.x.x:17876`; `/api/ping` 200, `/api/library` 42 películas + 6 series (Yu-Gi-Oh 49/48/47/40/40), `/img/m`, `/img/e` JPEG, `/stream/e` con `Range: bytes=0-1023` → 206 `bytes 0-1023/55272175`, rango abierto de 54,77 MB servido íntegro, `/app.apk` 200 (706 742 bytes), ruta inexistente 404 |
| Web móvil (Chromium headless, 390×844) | 48 tarjetas y 2 «Continuar viendo»; ficha de Yu-Gi-Oh con 5 temporadas y 47 episodios en T3; reproducir T3 E1 → `<video>` listo (readyState 4, duración 1297 s), reproduciendo y avanzando (3,6 s), sin errores; al volver del reproductor sigue la ficha abierta y al volver de la ficha se regresa al inicio; el progreso se sincronizó con el escritorio |
| App Android (APK) | Gradle 9.9.3 + AGP 9.5.3 + JDK 25 de Android Studio: `assembleRelease` OK (706 914 bytes en la build final, `com.mohov.android`, minSdk 26, targetSdk 34, label MoHov, permisos INTERNET y ACCESS_NETWORK_STATE, tráfico HTTP claro permitido); incluida en el instalador y servida en `/app.apk` |
| Restauración de datos | Tras las pruebas se restauraron los 5 progresos originales de Yu-Gi-Oh! + el progreso de Backrooms del usuario, historial vacío, tema oscuro/rosewood/#8f1418 y servidor local desactivado |

### Limitaciones de la prueba Android

- El emulador disponible (`Foco_API37`) no pudo arrancar en esta máquina porque no hay hipervisor de Android instalado, y el teléfono físico conectado por ADB es un Huawei con Android 5.1 (API 22), inferior al `minSdk 26` de la app. Por eso el APK se validó con compilación release, lint y `aapt dump badging`, y toda su capa web/streaming se probó en Chromium con emulación móvil; no se ejecutó en un dispositivo Android 8+ real.

## Iteración 2: reproductor flotante, Keyline, fotos de actores y episodios

Comprobaciones realizadas en la app real (debug + release) con CDP y capturas de escritorio:

| Flujo | Resultado |
| --- | --- |
| Ventana transparente + superficie de video `WS_POPUP` detrás de la principal | El video se ve a través del WebView2 a pantalla completa (Yu-Gi-Oh! 640×360 y Backrooms 1920×1040), sin recortes ni bandas de la app; los clics llegan al HTML |
| Auto-ocultado de la interfaz | A los ~3 s de inactividad desaparecen barra superior, barra inferior y cursor; al mover el ratón vuelven con degradados translúcidos |
| Clic simple / doble clic sobre el video | El clic pausa y muestra el botón central de reanudar; el doble clic entra y sale de pantalla completa manteniendo la superficie alineada |
| Popovers de audio, subtítulos y mejora gráfica | Flotan sobre el video con vidrio esmerilado; el video no cambia de tamaño. «Mejora gráfica» muestra los 6 presets y el estado actual completo sin cortes |
| Controles de ventana en el reproductor | Minimizar y restaurar desde bandeja recoloca la superficie y mantiene la reproducción; maximizar/restaurar y cerrar funcionan |
| Pantalla de fin | Fondo desenfocado, siguiente episodio con cuenta atrás, «Repetir», «Volver a detalles» y «Cancelar reproducción automática»; el autoplay encadena T2 E14 → T2 E15 |
| Diagnóstico del motor | Modal centrado con `gpu-next`, `d3d11va`, 640×360, 0 cuadros descartados y 6 shaders Anime4K; al cerrar vuelve el video |
| Yu-Gi-Oh! remapeado | 224 episodios en 49/48/47/40/40, 0 títulos genéricos, 0 sin sinopsis, 0 duplicados; S2 E14 = «La trampa de la venganza, ¡Arrasar! Parásitos», archivo 163 = T4 E19 «Self Destruction», archivo 189 = T5 E5 «Child’s Play». «Continuar viendo» pasa a «T2 E14» |
| Fotos de actores | Fichas de Yu-Gi-Oh! y Backrooms con avatares circulares (Jellyfin `metadata/People` → `cache/people`); los actores sin foto muestran iniciales |
| Iconos Keyline | Sin restos de `lucide-react`; todos los componentes usan `@keyline-icons/react` |
| Estética sin líneas divisorias | Inicio, Biblioteca, Búsqueda, Detalle, Configuración (4 pestañas), Sobre MoHov y reproductor revisados en tema oscuro (perfil Rosewood) y claro |

## Limitaciones conocidas

- MoHov está orientado a **Windows 10/11 x64** (bandeja, autostart y superficie de video usan API Win32).
- El selector nativo de carpetas (`plugin-dialog`) no se automatizó en las pruebas; la misma ruta se validó mediante `add_library_folder` y el modal permite escribir la ruta manualmente.
- La búsqueda en línea, la descarga de imágenes y los segmentos de IntroDB requieren internet; sin conexión se conservan los metadatos, imágenes y segmentos ya cacheados. Los saltos solo funcionan en títulos con IMDb ID y datos en IntroDB que encajen con la duración del archivo.
- El servidor local no usa autenticación: está pensado para tu red Wi-Fi doméstica. Cualquier dispositivo de la misma red puede ver la biblioteca mientras esté activo; se desactiva por defecto y puede pararse en cualquier momento.
- La app Android requiere Android 8.0 o superior (WebView moderno). Los MP4 H.264/AAC se reproducen directamente; algunos contenedores como MKV pueden no ser compatibles con el `<video>` de Android y la web muestra un aviso. El APK se compiló y validó con Gradle/aapt, pero no se ejecutó en un dispositivo Android 8+ en esta máquina (sin hipervisor para el emulador y el teléfono conectado es Android 5.1). Desde 1.2.0 el reproductor móvil usa el puente nativo `MoHovNative` (orientación horizontal automática, inmersión, brillo y volumen) y gestos táctiles; se validó en Edge con emulación móvil y un puente simulado, y el código Java se compiló con `compileSdk 37`.
- En equipos **sin NVIDIA/Vulkan** se usa D3D11: la primera aplicación de **Cine · Nitidez** compila la cadena ArtCNN/Krig con el compilador de Direct3D y puede tardar ~25–28 s; el video se detiene durante esa compilación, pero la ventana sigue respondiendo (el aviso y el diagnóstico lo indican) y las siguientes veces usan la caché de shaders. Vulkan se activa automáticamente en GPU NVIDIA con `vulkan-1.dll`; `MOHOV_GPU_API=vulkan|d3d11` permite forzarlo.
- Las colecciones (sagas) se detectan por **carpeta compartida**: varias películas dentro de la misma subcarpeta se agrupan como una colección (p. ej. `Crepúsculo` o `IT`). Las sagas con cada película en su propia carpeta (p. ej. `La Era de Hielo 1`…`5`) se siguen mostrando como títulos individuales; no se agrupan por parecido de nombre para no unir títulos por error.
- Borrar desde los tres puntos elimina archivos del disco de forma permanente (con confirmación explícita); no hay papelera de reciclaje.
- Los metadatos en español de títulos nuevos dependen de una clave TMDB opcional; sin ella se usa Cinemeta/TVmaze (inglés). Las fotos de actores se obtienen de Jellyfin, TVmaze o TMDB; si ninguna fuente las tiene se muestran las iniciales.

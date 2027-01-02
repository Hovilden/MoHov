# MoHov

**Tu biblioteca. Tu reproductor. Sin cuentas.**

![Inicio de MoHov](docs/capturas/inicio.png)

MoHov es una aplicación de escritorio para Windows que convierte tus carpetas de películas y series en una biblioteca cinematográfica lista para usar. **Funciona por sí sola, sin Jellyfin, sin cuentas y sin servidores**: eliges tus carpetas, MoHov identifica cada título, descarga portadas y metadatos, y lo reproduce todo con su propio reproductor.

Construida con **Rust + Tauri 2 + React**, con un reproductor nativo basado en **libmpv** (misma arquitectura que [OpenPlayer](https://github.com/AreChen/OpenPlayer)) y mejora gráfica neuronal en tiempo real mediante **Anime4K v4** y **ArtCNN**.

---

## Lo que hace

| Área | Qué incluye |
| --- | --- |
| **Biblioteca local** | Añade tus carpetas de películas, series o mixtas desde Inicio o Configuración → Biblioteca. Escanea películas, series, temporadas y episodios y reconoce múltiples formatos: `T1E1`, `T01-E02`, `S01E02`, `1x02`, `Episodio 7`, `Capítulo 7`, `Ep. 7`, `E07`, `Serie - 01`, `Serie 07`, `[Grupo] Serie - 01 [etiqueta]`, numeración correlativa (`Serie - 001`) y episodios en subcarpetas `Season 1` / `Temporada 1`. Las películas que comparten una misma carpeta (sagas como **Crepúsculo** o **IT**) se muestran agrupadas como una **colección tipo carpeta** con pósters apilados, sin perder la ficha individual de cada película. |
| **Identificación y portadas** | Identifica automáticamente títulos nuevos y descarga pósters, fondos, logos, sinopsis, reparto, géneros y clasificación desde **Cinemeta** y **TVmaze**; con una clave opcional de **TMDB** obtiene los textos en español. No hace falta ninguna otra aplicación instalada. Las series con episodios sin título reciben los nombres y sinopsis del catálogo. Cada episodio muestra una **imagen de referencia**: se descarga la del catálogo (Cinemeta/Metahub o TVmaze) y, si no hay (o si la serie fue remapeada desde numeración absoluta, como Yu-Gi-Oh!), se extrae automáticamente un fotograma del punto medio del propio episodio. Las portadas se precargan para aparecer al instante al entrar en Películas. |
| **Jellyfin (opcional)** | Si ya usas Jellyfin en este equipo, MoHov puede leer su configuración local en modo de solo lectura, reutilizar sus carpetas de Películas y Series y aprovechar los metadatos e imágenes ya descargados. Si no tienes Jellyfin, no necesitas configurar nada de esto. |
| **Búsqueda** | Búsqueda local difusa (sin distinguir mayúsculas, acentos ni signos) por título, género, año o sinopsis, y búsqueda en catálogos públicos en línea. |
| **Reproductor flotante** | El video ocupa toda la ventana en una superficie nativa (**libmpv `gpu-next`**) y la interfaz flota encima en capas translúcidas que se ocultan con la inactividad: clic para pausar, doble clic para pantalla completa, episodio anterior/siguiente, audio/subtítulos/mejora en paneles flotantes, decodificación por hardware (D3D11VA/NVDEC), reanudación y «Continuar viendo». La barra superior flotante permite **arrastrar la ventana** para moverla mientras el video sigue reproduciéndose. El reproductor corre en un **hilo dedicado con estado cacheado**: cambiar de mejora gráfica (incluido Cine · Nitidez) nunca congela la ventana. El **volumen va en saltos de 5 %** con lectura numérica junto al deslizador y sin rebotes al hacer clic o arrastrar durante la reproducción; la ventana solo se vuelve transparente cuando el video nativo ya está detrás (nunca al entrar, salir o terminar). |
| **Saltos inteligentes** | Detección automática de **introducciones, resúmenes y endings/créditos** con IntroDB (API pública, caché local). El salto **nunca es automático**: aparece un botón flotante («Saltar introducción / resumen / créditos») y solo actúa al pulsarlo. Al pulsar «Saltar créditos» en una película —o al terminar de forma natural— se abre la calificación. |
| **Mejora gráfica** | Presets **Anime4K v4** (Equilibrado, Máxima, Limpieza), **Cine · Nitidez** (ArtCNN + KrigBilateral), modo **Automático** (Anime4K en animación) y **Original**, que es el ajuste por defecto. Se cambia al instante con la tecla `E` sin recodificar archivos. En una **serie**, el preset elegido en el reproductor se recuerda para sus siguientes episodios; en **películas** el cambio es solo para esa reproducción y nunca se contagia a otros títulos. En equipos **NVIDIA con Vulkan** se usa Vulkan automáticamente (los shaders compilan en menos de un segundo); en el resto se usa D3D11 con la interfaz siempre respondiendo. |
| **Historial y calificaciones** | Una ficha por título con una única imagen copiada a `cache/history`: películas con estado Visto / No visto y calificación de **0 a 10 estrellas**; series resumidas **por temporadas** (nunca por episodios) con estado y estrellas por temporada. Al terminar una película o una temporada se pide la calificación. Botón **«Añadir película»**: buscas en el catálogo en línea (Cinemeta), eliges el resultado, se **descarga su póster automáticamente** y le pones de 0 a 10 estrellas. La cuadrícula usa columnas en mosaico para aprovechar el espacio. |
| **Borrado seguro** | Menú de tres puntos en tarjetas y fichas para **borrar del disco** con confirmación explícita. El diálogo indica cuánto espacio se liberará y el título pasa al Historial (visto o no visto) con su póster y el peso que ocupaba («Ocupaba X»); las series borran su carpeta completa y dejan una sola ficha. |
| **Servidor local y Android** | Opción «Servidor local» (puerto 17876) para ver la biblioteca por Wi-Fi desde la app **MoHov para Android** (APK incluido en el instalador y descargable en `/app.apk`) o desde Chrome. Streaming directo con Range, socket bloqueante con `TCP_NODELAY` y bloques de 256 KiB; carátulas, miniaturas de episodios **al vuelo** (fotograma del video o imagen del proveedor en caché temporal), detalle por temporadas, reproductor táctil que pasa **automáticamente a horizontal** con gestos de brillo (izquierda) y volumen (derecha), y sincronización de progreso. |
| **Sistema** | Inicio automático con Windows, minimizado en la bandeja al arrancar con Windows, instancia única, cerrar a bandeja, ventana sin bordes con controles propios (también dentro del reproductor). En la bandeja la ventana y WebView2 se destruyen por completo (solo queda el proceso Rust, ~2–3 MB de memoria de trabajo) y se recrean al volver a abrir. Los clics repetidos en la bandeja se serializan para evitar ventanas duplicadas. |
| **Interfaz** | Iconos **Keyline** (`@keyline-icons/react`), estética sin líneas divisorias, superficies elevadas, radios suaves, texto no seleccionable, tooltip propio al pasar el ratón por una portada (o colección) con el título y su **peso en disco**, banner de ficha e inicio estáticos **sin brillo en las esquinas**, botón **«Visto» grande** en episodios y películas, **selector de temporadas arriba y también abajo** de la lista de episodios, y ficha que **conserva el scroll y la temporada** al volver de un episodio. Navegación con los botones laterales del ratón (atrás/adelante), menú contextual (clic derecho) deshabilitado y dos botones de tres puntos por tarjeta. Las tarjetas de **Continuar viendo** incluyen botón `×` y opción en su menú para **quitar el título del carril sin borrar su progreso** (vuelve a aparecer si se reproduce de nuevo). |
| **Personalización** | Tema oscuro / claro / automático, 8 perfiles de color, 10 acentos + color personalizado, brillo de interfaz, tamaño de tarjetas, calificaciones, fondos cinematográficos, movimiento reducido y **gatito de donaciones** (se puede desactivar desde su menú, desde Sobre MoHov o desde Configuración), con vista previa en vivo. |
| **Creador y donaciones** | Creado y mantenido por **Hovilden**. En Sobre MoHov aparecen su avatar, sus redes (`linktr.ee/hovil`) y enlaces para apoyar el proyecto en **Ko-fi** y **PayPal**. Un gatito animado invita de vez en cuando a donar, con botón para desactivarlo. |
| **Sobre MoHov** | Versión, estadísticas de la biblioteca, creador y redes, tecnologías, créditos, licencias de terceros y rutas de datos. |

Capturas de la interfaz en [`docs/capturas`](docs/capturas).

---

## Cómo funciona sin Jellyfin

MoHov está pensado para usarse directamente con tus carpetas. Jellyfin es solo una integración opcional.

### Primeros pasos

1. Abre MoHov. Si la biblioteca está vacía, pulsa **Añadir carpeta** en Inicio (o ve a **Configuración → Biblioteca**).
2. Elige la carpeta y su tipo: **Películas** (cada video es una película), **Series** (cada subcarpeta es una serie con temporadas y episodios) o **Mixta** (detecta automáticamente ambas).
3. MoHov explora la carpeta, reconoce los títulos y episodios, y comienza a reproducir.
4. Si falta información, la identifica y descarga pósters, fondos, logos, sinopsis, reparto y géneros (Cinemeta y TVmaze por defecto; TMDB opcional para textos en español). También puedes lanzar **Volver a escanear** o **Completar metadatos** desde Configuración → Biblioteca.
5. Si un título se identificó mal, usa **Corregir metadatos** en su ficha para buscar y elegir el resultado correcto en línea.

### Detección de episodios

- Reconoce códigos como `T1E1`, `T01-E02`, `S01E02`, `1x02`, `Temporada 2 Capítulo 3`, `Season 1 Episode 4`, `Episodio 7`, `Ep. 7`, `E07`, `#11`.
- Reconoce numeración simple y etiquetas de fansub: `[Grupo] Serie - 01 [etiqueta]`, `Serie - 07`, `Serie 07`, `[05]`, `12v2`, `01 - Serie`, y números entre corchetes.
- Ignora etiquetas de grupo, calidad y códecs (`[1080p]`, `[Akira]`, `WEB-DL`, `x264`, etc.) sin confundirlos con episodios.
- Las temporadas se detectan por subcarpetas (`Season 1`, `Temporada 2`, `T1`, `Especiales`). Si una serie usa numeración correlativa global en una sola carpeta (por ejemplo 224 archivos `Serie - 001…224`), MoHov consulta la lista real de temporadas/episodios en Cinemeta/TVmaze y recoloca cada archivo en su temporada y episodio reales. La lista se guarda en `cache/series-episodes.json`.

### Sagas y colecciones

- Si una subcarpeta de tu biblioteca de películas contiene **dos o más películas** (por ejemplo `F:\Movies\Crepúsculo` con sus 5 películas, o `F:\Movies\IT` con 2), MoHov las muestra como una **colección**: una tarjeta con varios pósters apilados en Inicio y Biblioteca, con el nombre de la carpeta, el número de películas y su nota media.
- Al abrir la colección se ve su propia vista con la carpeta real, un botón **Continuar** si dejaste alguna película a medias y todas las películas en orden cronológico. Cada película conserva su ficha, su progreso, su estado visto, su calificación y su borrado; el buscador y «Continuar viendo» siguen encontrándolas individualmente.
- Los archivos sueltos en la raíz de la biblioteca nunca se agrupan, y las carpetas con una sola película se muestran como siempre. Si borras una película de una carpeta compartida, las demás no se tocan; si solo queda una, la colección desaparece y vuelve a mostrarse como tarjeta individual.

### Integración opcional con Jellyfin

Si Jellyfin está instalado en el equipo (`C:\ProgramData\Jellyfin\Server`), MoHov lee su configuración en modo de solo lectura, añade sus carpetas de Películas y Series si aún no tienes ninguna y reutiliza los metadatos e imágenes locales que ya descargó. No inicia sesión, no crea usuarios y no modifica el servidor. Si no tienes Jellyfin, esta parte simplemente no se activa y todo funciona igual. Más detalle técnico en [`docs/ANALISIS_JELLYFIN.md`](docs/ANALISIS_JELLYFIN.md).

---

## Mejora gráfica: investigación y decisión

Se evaluaron las alternativas más conocidas para mejorar video antiguo (ver [`docs/MEJORA_GRAFICA.md`](docs/MEJORA_GRAFICA.md)):

- **Real-ESRGAN / Video2X / waifu2x**: excelente calidad offline, pero no son en tiempo real, requieren recompresión lenta y no permiten comparar al vuelo.
- **madVR NGU**: cerrado y ligado a DirectShow.
- **Shaders GLSL para mpv (`gpu-next`)**: **Anime4K v4**, **ArtCNN**, **KrigBilateral**, FSRCNNX, CuNNy… Se ejecutan en la GPU en cada cuadro, se activan o desactivan al instante y no modifican los archivos.

**Decisión:** shaders GLSL en tiempo real dentro de libmpv `gpu-next`, con cadenas curadas:

| Preset | Cadena | Uso |
| --- | --- | --- |
| Original | Sin shaders | **Ajuste por defecto** para todo |
| Automático | Anime4K Equilibrado en animación; Original en el resto | Opción manual para quien quiere detección por género |
| Anime4K Equilibrado | Clamp → Restore CNN M → Upscale x2 M → AutoDownscalePre x2/x4 → Upscale x2 S | Anime antiguo o de baja resolución (Yu-Gi-Oh! 640×360) |
| Anime4K Máxima | Clamp → Restore CNN VL → Upscale x2 VL → AutoDownscalePre → Upscale x2 M | GPU dedicada potente |
| Anime4K Limpieza | Clamp → Upscale Denoise x2 M → AutoDownscalePre → Upscale x2 S | Capítulos muy comprimidos o con ruido |
| Cine · Nitidez | ArtCNN C4F16 DS + KrigBilateral | Imagen real |

Comprobado en una NVIDIA GTX 1650 SUPER con Yu-Gi-Oh! a 640×360 y 24 fps: **Anime4K Equilibrado y Máxima mantienen 24 fps con 0 cuadros descartados sostenidos**, decodificación `d3d11va` y salida `gpu-next`. El diagnóstico del reproductor (botón de actividad) muestra `vo`, API gráfica, `hwdec`, fps, cuadros descartados, resolución, códecs y shaders activos.

**API gráfica y compilación de shaders**: en Windows, `gpu-next` usa D3D11 por defecto y compila los shaders GLSL a HLSL/DXBC con el compilador de Direct3D; la cadena **Cine · Nitidez** (ArtCNN C4F16 DS, 7 pasadas convolucionales) tarda ~25–28 s la primera vez con la caché fría. MoHov detecta una GPU **NVIDIA** con Vulkan y usa `gpu-api=vulkan` automáticamente (con reintento a D3D11 si falla): los mismos shaders se compilan a SPIR-V en ~0,4–0,6 s y la caché (`%APPDATA%\MoHov\cache\shader-cache`) hace instantáneos los siguientes cambios. `MOHOV_GPU_API=vulkan|d3d11` permite forzar la API en pruebas. Los cambios de shaders se aplican en una sola escritura de `glsl-shaders` y el reproductor nunca ejecuta libmpv en el hilo principal.

---

## Uso

### Ratón y atajos del reproductor

| Acción | Resultado |
| --- | --- |
| Mover el ratón | Muestra la interfaz flotante; se oculta tras ~3 s de inactividad mientras reproduce |
| Arrastrar la barra superior del reproductor | Mueve la ventana mientras el video sigue reproduciéndose (los botones de la barra siguen funcionando con normalidad) |
| Clic simple sobre el video | Pausar / reanudar |
| Doble clic sobre el video | Entrar / salir de pantalla completa |
| Botones laterales del ratón | Atrás (botón 3) retrocede y Adelante (botón 4) avanza en la navegación interna de la app |
| Clic derecho | Deshabilitado en toda la interfaz (no abre menú contextual) |
| Botones de la barra inferior | Audio, subtítulos y mejora gráfica abren popovers flotantes que no redimensionan el video; episodios anterior/siguiente y botón «Saltar introducción / resumen / créditos» cuando hay datos (solo salta al pulsarlo) |
| Tres puntos en tarjetas y fichas | «Borrar del disco…» con confirmación; el título pasa al Historial con su póster |

| Tecla | Acción |
| --- | --- |
| `Espacio` / `K` | Pausar / reanudar |
| `←` / `→` | Retroceder / avanzar 10 s (`Shift` = 30 s) |
| `↑` / `↓` | Volumen ±5 % |
| `Re Pág` / `Av Pág` | Episodio anterior / siguiente |
| `M` | Silenciar |
| `E` | Alternar entre Original y la última mejora usada (en series se recuerda por serie; en películas es temporal) |
| `F` | Pantalla completa |
| `Esc` | Salir de pantalla completa, cerrar un panel o volver |

El volumen se mueve en saltos de 5 % (0, 5, 10… 100) y su valor final se muestra siempre junto al deslizador; el volumen heredado de versiones anteriores se redondea al múltiplo de 5 más cercano al abrir el reproductor.

### App Android

- Al reproducir, la app gira sola a **horizontal** a pantalla completa (inmersiva, sin la barra superior) y vuelve a vertical al salir; el brillo del sistema se restaura y la pantalla permanece encendida.
- **Desliza** el dedo en la mitad izquierda para el **brillo** y en la mitad derecha para el **volumen multimedia**; en horizontal, desliza para adelantar o retroceder. Un toque muestra u oculta los controles (pausa, ±10 s, barra de búsqueda, tiempos y silencio), que también se ocultan solos a los ~3,5 s. Un HUD central indica el porcentaje o el tiempo mientras ajustas.
- Las miniaturas de episodios que falten se extraen del propio video en el PC (o se descargan del proveedor como caché temporal) al pedirlas; las carátulas y miniaturas ya no se cortan al llegar por Wi-Fi.
- El botón Atrás físico cierra primero el reproductor y luego la ficha; el APK actualizado se descarga desde el propio servidor en `/app.apk` o se instala con el instalador de Windows.

### Bandeja del sistema

- Clic izquierdo en el icono de MoHov: mostrar u ocultar la ventana.
- Clic derecho: **Abrir MoHov** / **Salir de MoHov**.
- El botón `X` oculta en la bandeja (configurable). Al ocultarse se guarda el progreso, se detiene la reproducción y se libera la ventana/WebView2 para minimizar el consumo de RAM; al volver desde la bandeja la interfaz se abre de nuevo con tus datos intactos.
- «Iniciar automáticamente con Windows» registra `MoHov` en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` con el argumento `--startup`, que arranca la app minimizada en la bandeja.

---

## Requisitos y compilación

Requisitos: Windows 10/11 x64 con WebView2, Rust (probado con 1.98), Node.js 24+, Microsoft C++ Build Tools y conexión a internet para `cargo`/`npm`. Para recompilar la app Android (opcional; el APK ya está incluido): JDK 17+ y Android SDK con la plataforma 37.

```powershell
npm install
npm run build                 # frontend (tsc + vite)
cd src-tauri
cargo build --release         # ejecutable + libmpv-2.dll junto a él
cargo test                    # 34 pruebas de Rust
cd ..
npm test                      # 15 pruebas de frontend
powershell -File scripts\build-android.ps1   # APK release -> src-tauri/resources y instalador
npm run tauri build           # instalador NSIS en src-tauri/target/release/bundle/nsis
```

- `src-tauri/vendor/mpv/libmpv-2.dll` (125 MB, almacenado con **Git LFS**: ejecuta `git lfs install` antes de clonar) y `mpv.lib` se incluyen en el repositorio para que `cargo build` funcione sin descargas adicionales. El instalador NSIS copia `libmpv-2.dll` y `MoHov-android.apk` junto al `.exe`.
- Instalador y app Android publicados en [GitHub Releases](https://github.com/Hovilden/MoHov/releases). Instalación actual en `%LOCALAPPDATA%\MoHov` con acceso directo en Escritorio y Menú Inicio. Historial completo de versiones en [`CHANGELOG.md`](CHANGELOG.md).
- Los shaders se incrustan en el binario y se materializan en `%APPDATA%\MoHov\shaders`. La web móvil (`src-tauri/web/mobile.html`) se incrusta en el ejecutable y se sirve desde el servidor local.
- Datos de la app: `%APPDATA%\MoHov\` (`config.json`, `library.json`, `cache/images`, `cache/people`, `cache/history`, `cache/episode-stills`, `cache/series-episodes.json`, `cache/segments-cache.json`, `shaders`). El historial (`history`) vive dentro de `library.json`.

### Estructura

```
MoHov/
├─ src/                       Interfaz React + TypeScript
│  ├─ components/             TitleBar, Sidebar, TopBar, PosterCard, ActionMenu, StarRating, DeleteMediaDialog…
│  ├─ views/                  Home, Library, Search, History, Detail, Collection, Player, Settings, About
│  ├─ lib/                    api.ts, types.ts, format.ts, search.ts, collections.ts, navigationMemory.ts, theme.ts
│  └─ styles/                 base, layout, components, views, settings, about, player, polish
├─ src-tauri/
│  ├─ src/
│  │  ├─ main.rs              Arranque Tauri, plugins, ventana, eventos
│  │  ├─ commands.rs          Comandos IPC
│  │  ├─ library.rs           Estado, escaneo, progreso, ajustes, borrado seguro
│  │  ├─ history.rs           Historial, calificaciones y estadísticas por temporada
│  │  ├─ introdb.rs           Segmentos de introducción, resumen y créditos (IntroDB + caché)
│  │  ├─ server.rs            Servidor HTTP local (Wi-Fi) con streaming Range
│  │  ├─ scanner.rs           Análisis de carpetas de películas y series
│  │  ├─ jellyfin.rs          Detección y snapshot de Jellyfin (solo lectura)
│  │  ├─ metadata.rs          Cinemeta, TMDB, TVmaze, fotos de reparto y remapeo de episodios
│  │  ├─ player.rs            libmpv, superficie de video nativa, shaders y pistas
│  │  ├─ tray.rs              Bandeja, inicio automático, mostrar/ocultar
│  │  └─ models.rs, config.rs, images.rs, state.rs, util.rs
│  ├─ web/mobile.html         Web app móvil servida por el servidor local
│  ├─ resources/MoHov-android.apk  APK incluido en el instalador
│  ├─ shaders/                Anime4K v4 + ArtCNN + KrigBilateral (GLSL)
│  ├─ vendor/mpv/             libmpv-2.dll + mpv.lib
│  └─ tauri.conf.json
├─ android/                   Proyecto Android (Java + WebView, Gradle)
├─ tests/                     Pruebas de lógica del frontend
├─ docs/                      Arquitectura, análisis Jellyfin, mejora gráfica, pruebas
└─ licenses/                  GPL-3.0, LGPL de libmpv, MIT de shaders, OFL de Manrope…
```

Más detalle técnico en [`docs/ARQUITECTURA.md`](docs/ARQUITECTURA.md), resultados de pruebas en [`docs/PRUEBAS.md`](docs/PRUEBAS.md) y todos los cambios por versión en [`CHANGELOG.md`](CHANGELOG.md).

---

## Privacidad

MoHov no tiene cuentas, perfiles, nube propia ni telemetría. Todo se guarda en `%APPDATA%\MoHov`. Las únicas conexiones salientes son las consultas a Cinemeta, TVmaze, TMDB (si el usuario aporta su clave), IntroDB (tiempos de introducción, resumen y créditos) y la descarga de imágenes de portada. El servidor local Wi-Fi está desactivado por defecto y solo escucha en tu red mientras lo enciendes. Jellyfin se lee en modo de solo lectura.

## Licencia y créditos

MoHov se distribuye bajo **GNU GPL v3.0** (`licenses/GPL-3.0.txt`). Incluye o utiliza:

- **Tauri 2**, **React**, **Vite**, **TypeScript**, **Keyline Icons** (MIT), **Manrope**.
- **libmpv / mpv / FFmpeg** — `licenses/libmpv-LICENSE.LGPL`.
- **Anime4K v4** de bloc97 y colaboradores (MIT) — shaders en `src-tauri/shaders/`.
- **ArtCNN** de Artoriuz / Joao Chrisostomo (MIT).
- **KrigBilateral** de Shiandow (LGPL-3.0).
- **OpenPlayer** de AreChen (GPL-3.0) como referencia de arquitectura de reproducción Rust + libmpv.
- **Jellyfin** (proyecto independiente, sin afiliación ni aval).
- Metadatos: **Cinemeta / Stremio**, **TVmaze** y **TMDB** (este producto usa la API de TMDB pero no está avalado ni certificado por TMDB).
- **IntroDB** (introdb.app) — tiempos de introducción, resumen y créditos mediante su API pública.
- App Android en `android/` (Java + WebView, sin dependencias externas) y servidor local propio en Rust.

La estética de MoHov (perfiles de color, tipografía Manrope, superficies elevadas sin líneas divisorias, iconografía Keyline y barra lateral ligera) está inspirada en **Crimson.Hov**, sin reutilizar su código. El reproductor toma como referencia la arquitectura de **OpenPlayer** (video en una superficie nativa detrás de una interfaz flotante).

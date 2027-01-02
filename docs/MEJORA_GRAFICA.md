# Mejora gráfica de video: investigación y decisión

## Objetivo

Aumentar resolución, nitidez y claridad de contenido antiguo o de baja calidad —como **Yu-Gi-Oh! Duel Monsters**, cuyos archivos son 640×360 a ~300 kbps— sin recodificar, sin duplicar archivos y pudiendo comparar al instante.

## Alternativas evaluadas

| Enfoque | Ejemplos | Calidad | Tiempo real | Integración | Veredicto |
| --- | --- | --- | --- | --- | --- |
| Superresolución neuronal offline | **Real-ESRGAN** (xinntao), Real-CUGAN, **Video2X** (k4yt3x), waifu2x | Muy alta en imagen; en video requiere procesar cuadro a cuadro | No (segundos por cuadro en GPU; minutos/horas por episodio) | Requiere recompresión y duplicar espacio | Descartado para reproducir; útil como herramienta de exportación futura |
| Escalado por shaders CNN/GLSL en mpv | **Anime4K v4** (bloc97), **ArtCNN** (Artoriuz), FSRCNNX, CuNNy, KrigBilateral | Alta en tiempo real; Anime4K es referente para anime y restauración de líneas | Sí, en GPU | Nativa con `vo=gpu-next` y `glsl-shaders` | **Elegido** |
| Escalador integrado de libplacebo | `ewa_lanczos`, `ewa_lanczossharp`, `deband`, dithering | Buena para escalado general sin modelos | Sí | Ya activo en `gpu-next` | Base cuando no hay shaders |
| madVR (NGU Sharp, etc.) | madVR | Excelente | Sí | DirectShow/Windows, closed source, no libmpv | Descartado |
| Filtros FFmpeg (`scale=lanczos`, `unsharp`, `cas`) | FFmpeg | Mejora modesta | Sí | Requiere pipeline propio y no aprovecha shaders de mpv | Descartado como principal |

### Fuentes consultadas

- Anime4K — https://github.com/bloc97/Anime4K (v4, MIT; instrucciones GLSL/mpv y guía avanzada de modos A/B/C).
- ArtCNN — https://github.com/Artoriuz/ArtCNN (C4F16/C4F32; `DS` = denoising + sharpen; MIT).
- Guía de shaders de mpv.config — https://mpvconfig.github.io/docs/en/shaders.html (recomendaciones Anime4K para anime, FSRCNNX/ArtCNN para imagen real, rendimiento por GPU).
- KrigBilateral — shader de croma de Shiandow (LGPL-3.0).
- Real-ESRGAN — https://github.com/xinntao/Real-ESRGAN.
- Video2X — https://github.com/k4yt3x/video2x (AGPL-3.0, pipeline offline con ncnn/Vulkan).
- OpenPlayer — https://github.com/AreChen/OpenPlayer (reproductor Rust + libmpv + GPUI; referencia de arquitectura).

## Implementación en MoHov

- `vo=gpu-next` con decodificación por hardware (`d3d11va` en D3D11, `nvdec` en Vulkan con NVIDIA) y caché de shaders en `%APPDATA%\MoHov\cache\shader-cache`.
- **Vulkan automático en NVIDIA**: si hay GPU NVIDIA y `vulkan-1.dll`, se usa `gpu-api=vulkan` (con reintento a D3D11 si la inicialización falla). En D3D11 `gpu-next` traduce GLSL → SPIR-V → HLSL y compila con el compilador de Direct3D; con ArtCNN C4F16 DS (7 pasadas) eso supone ~25–28 s la primera vez. En Vulkan se salta HLSL/DXBC y la misma cadena compila en ~0,4–0,6 s. En equipos sin NVIDIA/Vulkan se mantiene D3D11.
- Shaders incrustados en el ejecutable y escritos en `%APPDATA%\MoHov\shaders`:
  - Anime4K v4: `Clamp_Highlights`, `Restore_CNN_M/VL`, `Upscale_CNN_x2_S/M/VL`, `Upscale_Denoise_CNN_x2_M`, `AutoDownscalePre_x2/x4`.
  - ArtCNN `C4F16_DS` + `KrigBilateral`.
- La cadena se aplica con **una sola escritura** de la propiedad `glsl-shaders` (antes `change-list clr` + `append` por shader) antes de cargar el archivo y puede cambiarse en caliente sin reiniciar el video, desde el hilo trabajador del reproductor (`mohov-player`) para no bloquear nunca la interfaz. Si el preset resuelto no cambia, no se recompila nada.

### Cadenas por preset

| Preset | Cadena | Pensado para |
| --- | --- | --- |
| **Original** (`off`) | Sin shaders | **Ajuste por defecto** para todo; comparación A/B y equipos modestos |
| **Automático** | `anime_fast` si el género incluye Animación/Anime; si no, `off` | Opción manual para quien quiere detección por género |
| **Anime4K Equilibrado** (`anime_fast`) | Clamp → Restore CNN M → Upscale x2 M → AutoDownscalePre x2 → AutoDownscalePre x4 → Upscale x2 S | Anime 360p–1080p; **Modo A (Fast)** de Anime4K v4 |
| **Anime4K Máxima** (`anime_hq`) | Clamp → Restore CNN VL → Upscale x2 VL → AutoDownscalePre x2 → AutoDownscalePre x4 → Upscale x2 M | **Modo A (HQ)**; GPU dedicada (GTX 1080 / RTX 3060 o superior) |
| **Anime4K Limpieza** (`anime_clean`) | Clamp → Upscale Denoise CNN x2 M → AutoDownscalePre x2/x4 → Upscale x2 S | **Modo C (Fast)**; fuentes ruidosas o muy comprimidas |
| **Cine · Nitidez** (`cine_sharp`) | ArtCNN C4F16 DS + KrigBilateral | Imagen real; preserva textura |

### Dónde se recuerda la elección

- `default_enhancement` empieza en `off` (**Original**) y es el preset general para películas y para series sin preferencia guardada.
- En una **serie**, el preset elegido en el reproductor (popover o tecla `E`) se guarda en `series_enhancements[serieId]` y se aplica a todos sus episodios siguientes, incluso tras reiniciar la app.
- En una **película**, el cambio en el reproductor es solo para esa reproducción: no modifica `default_enhancement` ni `series_enhancements`, así que no se contagia a otros títulos.
- El modo **Automático** sigue disponible si se elige a propósito, pero ya no es el valor de fábrica.

### Por qué estos modos

- **Modo A** de Anime4K está optimizado para anime 1080p y también para anime antiguo SD con desenfoque, artefactos de remuestreo y compresión; restaura líneas antes de escalar en dos pasos x2. Es el caso de Yu-Gi-Oh! 360p.
- **Restore CNN M (Fast)** es ~4× más ligero que VL y suficiente para GPUs medias; **HQ (VL)** ofrece más reconstrucción a costa de GPU. El modo Automático usa Fast para evitar tirones en equipos variados.
- **Modo C** antepone `Upscale Denoise CNN` para contenido con ruido/compresión severa.
- **ArtCNN** no se usa en anime porque Anime4K está especializado en líneas; para imagen real ArtCNN + Krig evita el aspecto “pintado” de Anime4K.

### Rendimiento medido (equipo de prueba)

| Equipo | Fuente | Preset | vo / hwdec / API | FPS | Caídas sostenidas |
| --- | --- | --- | --- | --- | --- |
| NVIDIA GTX 1650 SUPER | Yu-Gi-Oh! 640×360 H.264 24 fps | Anime4K Equilibrado | gpu-next / d3d11va / D3D11 | 24.0 | 0 |
| NVIDIA GTX 1650 SUPER | Yu-Gi-Oh! 640×360 H.264 24 fps | Anime4K Máxima | gpu-next / d3d11va / D3D11 | 24.0 | 0 (solo algunas durante la compilación inicial de shaders) |
| NVIDIA GTX 1650 SUPER | Yu-Gi-Oh! 640×360 H.264 24 fps | Cine · Nitidez | gpu-next / nvdec / **Vulkan** | 24.0 | 0 (6 al cambiar de preset) |
| NVIDIA GTX 1650 SUPER | Yu-Gi-Oh! 640×360 H.264 24 fps | Cine · Nitidez (caché fría) | gpu-next / nvdec / **Vulkan** | 24.0 | 0; compilación ~0,4–0,6 s |
| NVIDIA GTX 1650 SUPER | Yu-Gi-Oh! 640×360 H.264 24 fps | Cine · Nitidez (caché fría) | gpu-next / d3d11va / D3D11 | 24.0 tras compilar | ~25–28 s de compilación DXBC; interfaz siempre responde |
| NVIDIA GTX 1650 SUPER | Backrooms 1920×1040 H.264 23.976 fps | Original | gpu-next / d3d11va / D3D11 | 23.98 | 0 |

La primera compilación de una cadena GLSL en D3D11 puede tardar 1–3 s (Anime4K) o ~25–28 s (Cine · Nitidez, ArtCNN C4F16 DS) y provocar caídas puntuales; después queda en la caché de shaders de la GPU. Con Vulkan en NVIDIA, Cine compila en menos de un segundo incluso en frío. Desde 1.1.8 libmpv se ejecuta en un hilo dedicado con estado cacheado: aunque la compilación tarde (D3D11), la ventana no se congela. El modal **Diagnóstico del motor de video** (icono de actividad en el reproductor) muestra en vivo `vo`, API gráfica, `hwdec`, fps, cuadros descartados, resolución, códecs y shaders activos.

Desde 1.2.0 la app Android reproduce el archivo original directamente desde el PC por Wi‑Fi (sin shaders ni decodificación en el servidor): el servidor local envía el video con `TCP_NODELAY` y bloques de 256 KiB, y el reproductor móvil añade paso automático a horizontal, controles táctiles propios y gestos de brillo (lado izquierdo) y volumen (lado derecho). La web móvil pide las miniaturas de episodios con `?gen=1` y el servidor extrae un fotograma con libmpv (o descarga la imagen del proveedor) si aún no existen.

## Cómo comparar

1. Reproduce cualquier título (se abre en **Original** por defecto).
2. Pulsa `E`: alterna entre Original y la última mejora usada. En una serie esa elección queda guardada para la serie; en una película solo dura esa reproducción.
3. Abre el selector **Mejora gráfica** para elegir otro preset; el panel se abre dentro del pie sin tapar el video y muestra el estado resuelto.

## Mejoras futuras posibles

- **CuNNy** (variantes `-Q` con dp4a en Vulkan) y **ArtCNN C4F32** para GPUs más potentes.
- **FSRCNNX + SSimSuperRes** para imagen real de alta gama.
- Exportación offline opcional con Real-ESRGAN/Video2X para quien quiera un archivo remasterizado permanente (fuera del alcance de reproducción en tiempo real).
- Perfiles por película (las series ya recuerdan su preset por título).

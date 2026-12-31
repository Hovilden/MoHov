# Análisis de la instalación de Jellyfin

## Ubicación y configuración encontrada

| Elemento | Valor |
| --- | --- |
| Directorio de datos | `C:\ProgramData\Jellyfin\Server` |
| Servidor | `Hovflix` |
| Idioma de metadatos | `es-419` · país `AR` · UI `es-AR` |
| Base de datos | `data\jellyfin.db` (~9,7 MB + WAL) |
| Biblioteca de películas | `root\default\Películas\options.xml` → `F:\Movies` |
| Biblioteca de series | `root\default\Series\options.xml` → `F:\Series` |
| Clave TMDB | `<TmdbApiKey />` vacía en `plugins\configurations\Jellyfin.Plugin.Tmdb.xml` |

## Contenido importado

- **42 películas** (incluye 5 de la saga Crepúsculo y 2 de IT dentro de carpetas compartidas), todas con póster, fondo y logo locales; muchas con sinopsis, reparto, géneros, clasificación y proveedores IMDb/TMDB.
- **6 series**: From, Gravity Falls, La maldición de Widow's Bay, Scarpetta, Scooby-Doo! Misterios S.A. y Yu-Gi-Oh! Duel Monsters, con arte local (incluidos fondos con arte promocional).
- **316 episodios** con archivos: Gravity Falls (40), Scooby-Doo (52) y Yu-Gi-Oh! (224). Las otras tres series tienen ficha y arte, pero aún no tienen videos locales.
- **Carpetas de películas con varios videos**: `Crepúsculo` (5) e `IT` (2). MoHov crea una película por archivo y asocia el arte prefijado con el nombre de cada video.

## Cómo lo aprovecha MoHov (sin modificarlo)

1. **Detección**: `jellyfin::discover()` busca `Jellyfin\Server` en `%PROGRAMDATA%`, `%LOCALAPPDATA%` y `%APPDATA%`, lee `config/system.xml` y los `options.xml` de `root/default/*`, y deduce el tipo de carpeta (Películas / Series / Mixta).
2. **Primer arranque**: si MoHov no tiene carpetas, añade automáticamente `F:\Movies` y `F:\Series`.
3. **Importación de metadatos**: copia `jellyfin.db` + WAL + SHM a un directorio temporal, la abre en solo lectura con SQLite y genera `cache/jellyfin-snapshot.json`:
   - `Movies`: título, título original, año, sinopsis, nota, clasificación, duración, géneros, tagline, estudios, reparto, dirección, proveedores, códecs, dimensiones y rutas de imágenes (tipos 0 póster, 2/5 fondo, 4 logo).
   - `Series`: misma ficha + carpeta.
- `Episodes`: agrupados por ruta y por carpeta de serie.
4. **Caché de imágenes**: copia los archivos locales a `cache/images/<id>/{poster,backdrop,logo}` para que la biblioteca siga funcionando aunque Jellyfin no esté disponible o cambie de formato.
5. **Fotos del reparto**: copia las fotos locales de `metadata/People/<Inicial>/<Nombre>/folder.jpg` a `cache/people/` y las asocia a cada miembro del reparto. Si no existen, se usan las de TVmaze (series) o TMDB (si hay clave).
6. **Escaneo real**: los archivos y episodios siempre se obtienen del sistema de archivos; Jellyfin solo aporta metadatos. Si una carpeta o archivo desaparece de Jellyfin pero sigue en disco, MoHov lo muestra igualmente (y viceversa).

## Corrección del emparejamiento de episodios de Yu-Gi-Oh!

Los 224 archivos `Yu-Gi-Oh! Duel Monsters - 001.mp4` … `- 224.mp4` están en una sola carpeta `Season 1`, pero en realidad son los **224 episodios correlativos** de las 5 temporadas (49 + 48 + 47 + 40 + 40). Jellyfin los interpretó como temporadas 0, 1 y 2 y desplazó los metadatos: el archivo `- 163` recibía el título del episodio 63, mientras los archivos `- 100` a `- 199` quedaban como temporada 1 con números 0–99.

MoHov lo detecta y lo corrige en dos pasos:

1. **Deducción básica**: temporada desde la carpeta (`Season 1` → 1) y episodio desde el número final (`- 001` → 1). Solo acepta un episodio de Jellyfin si temporada y número coinciden; para los archivos 1–99 eso recupera los títulos y sinopsis en español correctos (Jellyfin los tenía en su temporada 1, episodios 1–99): «El temible dragón blanco de ojos azules», «La trampa de la venganza, ¡Arrasar! Parásitos», etc.
2. **Numeración absoluta** (`is_absolute_episode_numbering`): si una serie tiene ≥ 50 episodios correlativos 1…N en una única temporada, MoHov consulta la lista real de temporadas/episodios en Cinemeta (por IMDb) o TVmaze y recoloca cada archivo por su número global: 1–49 → T1, 50–97 → T2, 98–144 → T3, 145–184 → T4, 185–224 → T5. Conserva los títulos locales ya existentes y completa los genéricos («Episodio 101»…) con el nombre y la sinopsis del proveedor.

La lista de episodios del proveedor se guarda en `cache/series-episodes.json`, de modo que los escaneos posteriores aplican el remapeo al instante sin volver a consultar la red. Resultado verificado: 224 episodios repartidos en 49/48/47/40/40, sin duplicados, todos con título y sinopsis; el archivo 163 aparece como T4 E19 «Self Destruction» y el 189 como T5 E5 «Child's Play».

## Otras observaciones

- El texto de Jellyfin contiene algunas vocales mal codificadas (p. ej. “Yugi M?t?”); MoHov las conserva tal cual porque provienen de la base original.
- La clave TMDB de Jellyfin está vacía, pero Jellyfin 10.11 obtuvo metadatos igualmente. MoHov no extrae claves de Jellyfin: usa Cinemeta/TVmaze por defecto y permite introducir una clave TMDB propia en Configuración → Biblioteca.
- MoHov nunca escribe en `C:\ProgramData\Jellyfin` ni se conecta al servidor HTTP local.

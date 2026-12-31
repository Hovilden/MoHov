use crate::models::MediaItem;
use crate::util::{is_image_file, path_to_string, stable_id};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct LocalArt {
    pub poster: Option<PathBuf>,
    pub backdrop: Option<PathBuf>,
    pub logo: Option<PathBuf>,
}

fn image_ext(path: &Path) -> String {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()) {
        Some(e) if e == "jpeg" => "jpg".into(),
        Some(e) if !e.is_empty() => e,
        _ => "jpg".into(),
    }
}

/// Copia una imagen local a la caché de MoHov y devuelve su ruta absoluta.
/// Si ya existe una copia con el mismo tamaño, no vuelve a copiarla.
pub fn cache_local_image(src: &Path, images_dir: &Path, item_id: &str, name: &str) -> Option<String> {
    let meta = fs::metadata(src).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    let ext = image_ext(src);
    let dest_dir = images_dir.join(item_id);
    fs::create_dir_all(&dest_dir).ok()?;
    let dest = dest_dir.join(format!("{name}.{ext}"));
    let needs_copy = match fs::metadata(&dest) {
        Ok(existing) => existing.len() != meta.len(),
        Err(_) => true,
    };
    if needs_copy {
        // Eliminar variantes previas con otra extensión para no dejar basura.
        if let Ok(rd) = fs::read_dir(&dest_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.file_stem().and_then(|s| s.to_str()) == Some(name) && p != dest && is_image_file(&p) {
                    let _ = fs::remove_file(p);
                }
            }
        }
        if let Err(err) = fs::copy(src, &dest) {
            eprintln!("[MoHov] No se pudo copiar imagen {} -> {}: {err}", src.display(), dest.display());
            return None;
        }
    }
    Some(path_to_string(&dest))
}

/// Busca arte local (póster, fondo, logo) en una carpeta.
/// `file_stem`: si la carpeta contiene varias películas, solo se aceptan imágenes
/// prefijadas con ese nombre para no mezclar arte entre títulos.
pub fn find_local_art(dir: &Path, file_stem: Option<&str>, multi_title_folder: bool) -> LocalArt {
    let mut images: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_file() && is_image_file(&p) {
                images.push(p);
            }
        }
    }
    if images.is_empty() {
        return LocalArt::default();
    }
    let stem_lc = file_stem.map(|s| s.to_lowercase());

    let stem_matches = |name: &str| -> bool {
        match &stem_lc {
            Some(stem) => name.starts_with(&format!("{stem}-")) || name.starts_with(&format!("{stem}_")) || name.starts_with(&format!("{stem}.")),
            None => false,
        }
    };

    let pick = |tokens: &[&str], require_stem: bool| -> Option<PathBuf> {
        let mut best: Option<(u8, usize, PathBuf)> = None;
        for img in &images {
            let file_name = img.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
            let stem = img.file_stem().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
            let prefixed = stem_matches(&file_name);
            if require_stem && !prefixed {
                continue;
            }
            if multi_title_folder && !prefixed {
                continue;
            }
            // Evitar confundir miniaturas de episodios o imágenes de temporada.
            if stem.contains("thumb") || stem.contains("season") || stem.contains("still") || stem.contains("episode") {
                continue;
            }
            let mut rank: Option<u8> = None;
            for (i, token) in tokens.iter().enumerate() {
                let token = *token;
                if stem == token || stem.ends_with(&format!("-{token}")) || stem.ends_with(&format!("_{token}")) {
                    let r = if prefixed { 0 } else { 1 + i as u8 };
                    rank = Some(rank.map_or(r, |old| old.min(r)));
                } else if token.len() > 4 && (stem.contains(&format!("-{token}")) || stem.contains(&format!("_{token}")) || stem.contains(token)) {
                    let r = if prefixed { 10 } else { 20 + i as u8 };
                    rank = Some(rank.map_or(r, |old| old.min(r)));
                }
            }
            if let Some(r) = rank {
                let len = file_name.len();
                let better = match &best {
                    None => true,
                    Some((br, bl, _)) => r < *br || (r == *br && len < *bl),
                };
                if better {
                    best = Some((r, len, img.clone()));
                }
            }
        }
        best.map(|(_, _, p)| p)
    };

    let poster = pick(&["poster", "folder", "cover", "movie"], multi_title_folder);
    let backdrop = pick(&["backdrop", "fanart", "landscape", "background", "banner"], multi_title_folder);
    let logo = pick(&["logo", "clearlogo"], multi_title_folder);
    LocalArt { poster, backdrop, logo }
}

/// Busca la foto local de una persona en la carpeta `metadata/People` de Jellyfin.
/// La estructura es `People/<Inicial>/<Nombre>/folder.jpg`.
pub fn find_person_photo(people_dir: &Path, name: &str) -> Option<PathBuf> {
    let trimmed = name.trim();
    let first = trimmed.chars().next()?;
    let initial = first.to_uppercase().collect::<String>();
    let dir = people_dir.join(initial).join(trimmed);
    if !dir.is_dir() {
        return None;
    }
    for candidate in ["folder.jpg", "folder.jpeg", "folder.png", "folder.webp", "poster.jpg", "poster.png"] {
        let p = dir.join(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Copia a la caché de MoHov las fotos de los actores del reparto que aún no la tengan.
pub fn cache_cast_photos(item: &mut MediaItem, jellyfin_people_dir: Option<&Path>, people_cache_dir: &Path) {
    for member in &mut item.cast {
        if let Some(existing) = &member.photo {
            if existing.starts_with("http") || Path::new(existing).is_file() {
                continue;
            }
            member.photo = None;
        }
        if member.photo.is_some() {
            continue;
        }
        if let Some(src) = jellyfin_people_dir.and_then(|dir| find_person_photo(dir, &member.name)) {
            let pid = stable_id("pp", &member.name.to_lowercase());
            if let Some(dest) = cache_local_image(&src, people_cache_dir, &pid, "photo") {
                member.photo = Some(dest);
            }
        }
    }
}

/// Busca la miniatura local de un episodio junto al archivo de video.
pub fn find_episode_still(video_path: &Path) -> Option<String> {
    let dir = video_path.parent()?;
    let stem = video_path.file_stem()?.to_str()?;
    for suffix in ["-thumb", "-still", "_thumb", ""] {
        for ext in ["jpg", "jpeg", "png", "webp"] {
            let candidate = dir.join(format!("{stem}{suffix}.{ext}"));
            if candidate.is_file() {
                return Some(path_to_string(&candidate));
            }
        }
    }
    // Algunos packs usan "Nombre T01-E01-thumb.jpg" aunque el video sea ".mkv".
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path, bytes: usize) {
        fs::write(path, vec![0u8; bytes]).unwrap();
    }

    #[test]
    fn finds_local_art_for_single_and_multi_title_folders() {
        let dir = std::env::temp_dir().join(format!("mohov_art_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        touch(&dir.join("folder.jpg"), 10);
        touch(&dir.join("backdrop.jpg"), 10);
        touch(&dir.join("logo.png"), 10);
        let art = find_local_art(&dir, Some("Klaus (2019)"), false);
        assert!(art.poster.unwrap().ends_with("folder.jpg"));
        assert!(art.backdrop.unwrap().ends_with("backdrop.jpg"));
        assert!(art.logo.unwrap().ends_with("logo.png"));

        let dir2 = dir.join("multi");
        fs::create_dir_all(&dir2).unwrap();
        touch(&dir2.join("IT Chapter One (2017)-poster.jpg"), 10);
        touch(&dir2.join("IT Chapter Two (2019)-poster.jpg"), 10);
        touch(&dir2.join("IT Chapter One (2017)-backdrop.jpg"), 10);
        touch(&dir2.join("IT Chapter Two (2019)-backdrop.jpg"), 10);
        let art1 = find_local_art(&dir2, Some("IT Chapter One (2017)"), true);
        assert!(art1.poster.unwrap().ends_with("IT Chapter One (2017)-poster.jpg"));
        assert!(art1.backdrop.unwrap().ends_with("IT Chapter One (2017)-backdrop.jpg"));
        let _ = fs::remove_dir_all(&dir);
    }
}

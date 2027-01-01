use regex::Regex;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mkv", "mp4", "m4v", "avi", "mov", "webm", "wmv", "flv", "mpg", "mpeg", "ts", "m2ts",
    "vob", "ogv", "3gp",
];

pub const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp"];

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn mtime_secs(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn normalize_key_path(path: &str) -> String {
    let mut p = path.replace('/', "\\");
    if let Some(rest) = p.strip_prefix(r"\\?\") {
        p = rest.to_string();
    }
    while p.len() > 3 && p.ends_with('\\') {
        p.pop();
    }
    p.to_lowercase()
}

pub fn stable_id(prefix: &str, key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(normalize_key_path(key).as_bytes());
    let digest = hasher.finalize();
    let hex: String = digest.iter().take(8).map(|b| format!("{:02x}", b)).collect();
    format!("{}_{}", prefix, hex)
}

pub fn is_video_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| VIDEO_EXTENSIONS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn is_image_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXTENSIONS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

/// Minúsculas, sin acentos, solo letras/números separados por un espacio.
pub fn normalize_title(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let replaced: Option<&str> = match lower {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => Some("a"),
            'é' | 'è' | 'ë' | 'ê' => Some("e"),
            'í' | 'ì' | 'ï' | 'î' => Some("i"),
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => Some("o"),
            'ú' | 'ù' | 'ü' | 'û' => Some("u"),
            'ñ' => Some("n"),
            'ç' => Some("c"),
            'ý' | 'ÿ' => Some("y"),
            '&' => Some(" y "),
            _ => None,
        };
        if let Some(r) = replaced {
            out.push_str(r);
        } else if lower.is_alphanumeric() {
            out.push(lower);
        } else {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn similarity(a: &str, b: &str) -> f64 {
    let a = normalize_title(a);
    let b = normalize_title(b);
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    if a.contains(&b) || b.contains(&a) {
        let (short, long) = if a.len() < b.len() { (a.len(), b.len()) } else { (b.len(), a.len()) };
        return 0.72 + 0.25 * (short as f64 / long as f64);
    }
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let bigrams = |chars: &[char]| -> Vec<(char, char)> {
        if chars.len() < 2 {
            return Vec::new();
        }
        chars.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let ab = bigrams(&a_chars);
    let bb = bigrams(&b_chars);
    if ab.is_empty() || bb.is_empty() {
        return 0.0;
    }
    let mut used = vec![false; bb.len()];
    let mut common = 0usize;
    for x in &ab {
        for (i, y) in bb.iter().enumerate() {
            if !used[i] && x == y {
                used[i] = true;
                common += 1;
                break;
            }
        }
    }
    (2.0 * common as f64) / (ab.len() + bb.len()) as f64
}

pub fn xml_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("dat")
    ));
    fs::write(&tmp, bytes).map_err(|e| format!("No se pudo escribir {}: {e}", tmp.display()))?;
    if path.exists() {
        // En Windows, rename no reemplaza de forma atómica si el destino existe.
        let backup = path.with_extension("bak");
        let _ = fs::remove_file(&backup);
        if fs::rename(path, &backup).is_ok() {
            match fs::rename(&tmp, path) {
                Ok(()) => {
                    let _ = fs::remove_file(&backup);
                    return Ok(());
                }
                Err(_) => {
                    let _ = fs::rename(&backup, path);
                }
            }
        }
    }
    fs::rename(&tmp, path).map_err(|e| format!("No se pudo guardar {}: {e}", path.display()))
}

fn year_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?:^|[\s._(\[-])((?:19|20)\d{2})(?:$|[\s._)\]-])").unwrap())
}

fn noise_token(token: &str) -> bool {
    let t = token.to_lowercase();
    let t = t.trim_matches(|c: char| !c.is_alphanumeric());
    if t.is_empty() {
        return true;
    }
    // Resoluciones y códecs
    if Regex::new(r"^(?:480|576|720|1080|1440|2160|4320)[pi]?$").unwrap().is_match(t)
        || Regex::new(r"^\d{3,4}p$").unwrap().is_match(t)
        || t == "4k"
        || t == "8k"
        || t == "uhd"
        || t == "fhd"
        || t == "hd"
        || t == "sd"
        || t == "hdr"
        || t == "hdr10"
        || t == "dv"
        || t == "sdr"
        || t == "imax"
        || t == "3d"
        || t == "remux"
        || t == "webrip"
        || t == "web"
        || t == "webdl"
        || t == "bluray"
        || t == "bdrip"
        || t == "brrip"
        || t == "dvdrip"
        || t == "hdrip"
        || t == "hdtv"
        || t == "cam"
        || t == "hdcam"
        || t == "ts"
        || t == "x264"
        || t == "x265"
        || t == "h264"
        || t == "h265"
        || t == "hevc"
        || t == "avc"
        || t == "xvid"
        || t == "divx"
        || t == "aac"
        || t == "ac3"
        || t == "eac3"
        || t == "dts"
        || t == "truehd"
        || t == "atmos"
        || t == "10bit"
        || t == "8bit"
        || t == "proper"
        || t == "repack"
        || t == "uncut"
        || t == "extended"
        || t == "dual"
        || t == "lat"
        || t == "latino"
        || t == "castellano"
        || t == "spanish"
        || t == "ingles"
        || t == "english"
        || t == "sub"
        || t == "subs"
        || t == "subbed"
        || t == "dubbed"
        || t == "cine"
        || t == "calidad"
    {
        return true;
    }
    if t.starts_with("web-dl") || t.starts_with("webdl") || t.starts_with("dual") || t.starts_with("bys") {
        return true;
    }
    false
}

/// Deriva un título legible y el año probable a partir del nombre de un archivo.
pub fn parse_title_from_filename(file_stem: &str) -> (String, Option<i32>) {
    // Quitar corchetes/paréntesis con etiquetas técnicas
    let bracket = Regex::new(r"[\[\{][^\]\}]*[\]\}]").unwrap();
    let mut cleaned = bracket.replace_all(file_stem, " ").to_string();
    // Cortar en sufijos de calidad habituales
    let cut = Regex::new(
        r"(?i)(?:[\s._-]+)(?:2160p|1080p|1080i|720p|576p|480p|4k|uhd|web[-. ]?dl|webrip|bluray|blu[-. ]?ray|bdrip|brrip|dvdrip|hdrip|hdtv|remux|x264|x265|h\.?264|h\.?265|hevc|av1)(?:[\s._-]|$)",
    )
    .unwrap();
    if let Some(m) = cut.find(&cleaned) {
        // Conservar el año si quedó después del corte: se busca más abajo.
        let tail = &cleaned[m.start()..];
        let head = &cleaned[..m.start()];
        if head.trim_matches(|c: char| !c.is_alphanumeric()).chars().count() >= 2 {
            let year_from_tail = year_regex().captures(tail).and_then(|c| c.get(1)).and_then(|y| y.as_str().parse::<i32>().ok());
            cleaned = match year_from_tail {
                Some(y) => format!("{} ({})", head, y),
                None => head.to_string(),
            };
        }
    }
    let mut year: Option<i32> = None;
    let mut cut_at: Option<usize> = None;
    // 1) Prioridad al año entre paréntesis/corchetes: "Blade Runner 2049 (2017)" → 2017.
    let paren_re = Regex::new(r"[\(\[\{]\s*((?:19|20)\d{2})\s*[\)\]\}]").unwrap();
    if let Some(c) = paren_re.captures(&cleaned) {
        if let Some(m) = c.get(1) {
            year = m.as_str().parse::<i32>().ok();
            cut_at = c.get(0).map(|x| x.start());
        }
    }
    // 2) Si no hay paréntesis, el último año plausible del nombre.
    if year.is_none() {
        let mut last: Option<(usize, i32)> = None;
        for c in year_regex().captures_iter(&cleaned) {
            if let Some(m) = c.get(1) {
                if let Ok(y) = m.as_str().parse::<i32>() {
                    last = Some((m.start(), y));
                }
            }
        }
        if let Some((pos, y)) = last {
            year = Some(y);
            cut_at = Some(pos);
        }
    }
    if let Some(cut) = cut_at {
        let before = cleaned[..cut]
            .trim_end_matches(|c: char| " ._(-[{".contains(c))
            .to_string();
        if before.trim().chars().count() >= 2 {
            cleaned = before;
        }
    }
    // Reemplazar separadores por espacios y limpiar tokens de ruido al final
    let sep = Regex::new(r"[._]+").unwrap();
    let mut text = sep.replace_all(&cleaned, " ").to_string();
    text = text.replace(['(', ')', '[', ']', '{', '}'], " ");
    let mut words: Vec<String> = text.split_whitespace().map(|s| s.to_string()).collect();
    while let Some(last) = words.last() {
        let core = last.trim_matches(|c: char| !c.is_alphanumeric());
        if noise_token(core) {
            words.pop();
        } else {
            break;
        }
    }
    let mut title = words.join(" ");
    title = title.trim_matches(|c: char| " -_.,:;".contains(c)).to_string();
    if title.is_empty() {
        title = file_stem.to_string();
    }
    (title, year)
}

/// Quita etiquetas entre corchetes, paréntesis o llaves (grupo de fansub,
/// calidad, etc.) y normaliza los espacios resultantes.
fn strip_release_tags(input: &str) -> String {
    let bracket = Regex::new(r"[\[\(\{][^\]\)\}]*[\]\)\}]").unwrap();
    let without = bracket.replace_all(input, " ");
    without.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Recorta el nombre a partir de la primera marca técnica conocida
/// (1080p, x264, WEB-DL, audio 5.1…), que nunca forma parte del episodio.
fn strip_tech_suffix(input: &str) -> String {
    let tech = Regex::new(
        r"(?i)(?:[\s._-]+)(?:2160p|1080p|1080i|720p|576p|480p|4k|uhd|web[-. ]?dl|webrip|bluray|blu[-. ]?ray|bdrip|brrip|dvdrip|hdtv|remux|x264|x265|h\.?264|h\.?265|hevc|av1|10bit|8bit|5\.1|7\.1|aac|ac3|eac3|dts|truehd|atmos|dual|latino|castellano|spanish|subs?|subbed|dubbed)(?:[\s._-]|$)",
    )
    .unwrap();
    match tech.find(input) {
        Some(m) => input[..m.start()].trim().to_string(),
        None => input.trim().to_string(),
    }
}

/// Limpia el título de un episodio quitando etiquetas de grupo, el nombre de la
/// serie, códigos S01E02 / T01E02 / 1x02 / Episodio 7, números sueltos y ruido.
pub fn clean_episode_title(file_stem: &str, series_title: &str) -> String {
    // Las etiquetas tipo [Daemon Anime] o [Akira] suelen rodear el nombre real.
    let mut s = strip_release_tags(file_stem);
    let norm_series = normalize_title(series_title);
    // Si el nombre del archivo empieza con la serie (o una versión con puntos), cortarla.
    let prefix_re = Regex::new(&format!(r"(?i)^\s*{}\s*[-–—_.:]*\s*", regex::escape(series_title))).unwrap();
    s = prefix_re.replace(&s, "").to_string();
    // Algunos nombres usan puntos en vez de espacios: comparar normalizado.
    if normalize_title(&s).starts_with(&norm_series) && !norm_series.is_empty() {
        // Cortar por cantidad de palabras aproximada
        let mut count = 0usize;
        let mut idx = 0usize;
        let target = norm_series.split_whitespace().count();
        for (i, ch) in s.char_indices() {
            if ch.is_alphanumeric() && (i == 0 || !s[..i].chars().last().map(|c| c.is_alphanumeric()).unwrap_or(false)) {
                count += 1;
            }
            if count > target {
                idx = i;
                break;
            }
        }
        if idx > 0 {
            s = s[idx..].to_string();
        }
    }
    let code_re = Regex::new(
        r"(?i)\b(?:s\d{1,2}[ ._-]*e(?:p)?[ ._-]?\d{1,3}|t\d{1,2}[ ._-]*e(?:p)?[ ._-]?\d{1,3}|\d{1,2}\s*x\s*\d{1,3}|(?:temporada|season)\s*\d{1,2}\s*(?:[-–—:]\s*)?(?:(?:episodio|episode|cap[ií]tulo|cap|ep|e)\.?\s*)?\d{1,4}|(?:episodio|episode|cap[ií]tulo|cap|ep)\.?\s*[_-]?\s*\d{1,4}|#\s*\d{1,4})\b",
    )
    .unwrap();
    s = code_re.replace_all(&s, " ").to_string();
    // Separador + número al principio ("- 01 Título") o al final ("Título - 01").
    let lead_ep = Regex::new(r"(?i)^\s*[-–—]?\s*\d{1,4}(?:\s*v\d+)?\s*(?:[-–—_.:]\s*|\s+)").unwrap();
    s = lead_ep.replace(&s, "").to_string();
    let dash_ep = Regex::new(r"(?i)\s*[-–—]\s*\d{1,4}(?:\s*v\d+)?\s*$").unwrap();
    s = dash_ep.replace(&s, "").to_string();
    let tail_ep = Regex::new(r"(?i)[\s._-]+\d{1,4}(?:\s*v\d+)?\s*$").unwrap();
    s = tail_ep.replace(&s, "").to_string();
    let sep = Regex::new(r"[._]+").unwrap();
    s = sep.replace_all(&s, " ").to_string();
    let mut words: Vec<String> = s.split_whitespace().map(|w| w.trim_matches(|c: char| " -_.,:;".contains(c)).to_string()).collect();
    while let Some(last) = words.last() {
        if noise_token(last) {
            words.pop();
        } else {
            break;
        }
    }
    let out = words.join(" ").trim().to_string();
    if !out.is_empty() && out.len() <= 4 && out.chars().all(|c| c.is_ascii_digit()) {
        return String::new();
    }
    out
}

/// Patrón de temporada en un nombre de carpeta.
pub fn parse_season_dir(name: &str) -> Option<i32> {
    let lower = name.to_lowercase();
    let re = Regex::new(r"(?i)^\s*(?:season|temporada|temporad|temp|t)\s*[._-]?\s*(\d{1,2})\s*$").unwrap();
    if let Some(c) = re.captures(&lower) {
        return c.get(1).and_then(|m| m.as_str().parse::<i32>().ok());
    }
    if lower.contains("special") || lower.contains("especial") {
        return Some(0);
    }
    let re2 = Regex::new(r"(?i)(?:season|temporada)\s*[._-]?\s*(\d{1,2})").unwrap();
    re2.captures(&lower).and_then(|c| c.get(1)).and_then(|m| m.as_str().parse::<i32>().ok())
}

pub fn parse_episode_code(file_stem: &str) -> Option<(Option<i32>, i32)> {
    let valid_episode = |ep: i32| ep > 0 && ep < 1900;

    // 1) Códigos con temporada explícita. Se prueban sobre el nombre original
    //    para reconocer también [S01E02] aunque esté entre corchetes.
    let season_patterns: &[(&str, usize, usize)] = &[
        (r"(?i)(?:^|[^a-z0-9])s(\d{1,2})[\s._-]*e(?:p)?[\s._-]?(\d{1,3})(?:[^a-z0-9]|$)", 1, 2),
        (r"(?i)(?:^|[^a-z0-9])t(\d{1,2})[\s._-]*e(?:p)?[\s._-]?(\d{1,3})(?:[^a-z0-9]|$)", 1, 2),
        (r"(?i)(?:^|[^a-z0-9])(\d{1,2})\s*x\s*(\d{1,3})(?:[^a-z0-9]|$)", 1, 2),
        (
            r"(?i)\b(?:temporada|season)\s*(\d{1,2})[\s._-]*(?:episodio|episode|cap[ií]tulo|cap|ep|e)\.?[\s._-]?(\d{1,4})\b",
            1,
            2,
        ),
    ];
    for (pat, season_group, ep_group) in season_patterns {
        let re = Regex::new(pat).unwrap();
        if let Some(c) = re.captures(file_stem) {
            let ep = c.get(*ep_group).and_then(|m| m.as_str().parse::<i32>().ok());
            let season = c.get(*season_group).and_then(|m| m.as_str().parse::<i32>().ok());
            if let Some(ep) = ep {
                if valid_episode(ep) {
                    return Some((season, ep));
                }
            }
        }
    }

    // 2) Número de episodio en solitario dentro de corchetes/paréntesis:
    //    "[01]", "[12v2]", "(Ep 05)". No confunde años de 4 cifras ni "[1080p]".
    let bracket_ep = Regex::new(r"(?i)[\[\(\{]\s*(?:#|ep?\.?\s*|cap[ií]tulo\s*|cap\s*)?(\d{1,3})(?:\s*v\d+)?\s*[\]\)\}]").unwrap();
    if let Some(c) = bracket_ep.captures(file_stem) {
        if let Some(ep) = c.get(1).and_then(|m| m.as_str().parse::<i32>().ok()) {
            if valid_episode(ep) {
                return Some((None, ep));
            }
        }
    }

    // 3) Patrones de episodio único sobre el nombre sin etiquetas ni marcas técnicas.
    let no_tags = strip_release_tags(file_stem);
    let cleaned = strip_tech_suffix(&no_tags);
    let mut candidates: Vec<&str> = Vec::new();
    if !cleaned.is_empty() {
        candidates.push(cleaned.as_str());
    }
    if !no_tags.is_empty() && candidates.first().copied() != Some(no_tags.as_str()) {
        candidates.push(no_tags.as_str());
    }
    // El original solo como último recurso (puede contener etiquetas).
    if candidates.first().copied() != Some(file_stem) {
        candidates.push(file_stem);
    }

    let single_patterns: &[&str] = &[
        // "Episodio 7", "Episode 7", "Capítulo 7", "Cap 7", "Ep. 7"
        r"(?i)\b(?:episodio|episode|cap[ií]tulo|cap|ep)\.?\s*[._-]?\s*(\d{1,4})\b",
        // "E07", "E 07"
        r"(?i)\b(?:ep|e)[\s._-]?(\d{1,4})\b",
        // "#07"
        r"#\s*(\d{1,4})\b",
        // "Serie - 07", "Serie – 07", "Serie — 07v2"
        r"(?i)(?:^|[\s._-])[-–—]\s*(\d{1,4})(?:\s*v\d+)?\s*$",
        // "Serie 07", "Serie_07", "Serie.07v2"
        r"(?i)[\s._-](\d{1,4})(?:\s*v\d+)?\s*$",
        // "07 - Serie", "07. Serie"
        r"^\s*(\d{1,3})(?:\s*v\d+)?\s*[-–—._)]\s*",
    ];
    for candidate in candidates {
        for pat in single_patterns {
            let re = Regex::new(pat).unwrap();
            if let Some(c) = re.captures(candidate) {
                if let Some(ep) = c.get(1).and_then(|m| m.as_str().parse::<i32>().ok()) {
                    if valid_episode(ep) {
                        return Some((None, ep));
                    }
                }
            }
        }
    }
    None
}

pub fn is_sample_or_extra(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("sample") && !lower.contains("samples")
        || lower.starts_with("trailer")
        || lower == "trailers"
        || lower == "extras"
        || lower == "featurettes"
        || lower == "deleted scenes"
        || lower == "behind the scenes"
        || lower == "interviews"
        || lower == "shorts"
}

pub fn path_to_string(p: &Path) -> String {
    p.to_string_lossy().trim_start_matches(r"\\?\").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_accents_and_symbols() {
        assert_eq!(normalize_title("El Extraño Mundo de Jack & Coraline"), "el extrano mundo de jack y coraline");
        assert_eq!(normalize_title("  Yu-Gi-Oh!  "), "yu gi oh");
    }

    #[test]
    fn parses_titles_from_filenames() {
        assert_eq!(
            parse_title_from_filename("Backrooms.Sin.Salida.2026.1080P-Dual-Lat"),
            ("Backrooms Sin Salida".to_string(), Some(2026))
        );
        assert_eq!(
            parse_title_from_filename("Blade Runner 2049 (2017)"),
            ("Blade Runner 2049".to_string(), Some(2017))
        );
        assert_eq!(
            parse_title_from_filename("Klaus (2019)"),
            ("Klaus".to_string(), Some(2019))
        );
        assert_eq!(
            parse_title_from_filename("IT Chapter Two (2019)"),
            ("IT Chapter Two".to_string(), Some(2019))
        );
        assert_eq!(parse_title_from_filename("Ethergalactic"), ("Ethergalactic".to_string(), None));
        assert_eq!(
            parse_title_from_filename("LOOK.BACK.Continúa.Dibujando.2024.1080p-Dual-Lat"),
            ("LOOK BACK Continúa Dibujando".to_string(), Some(2024))
        );
    }

    #[test]
    fn parses_episode_codes() {
        assert_eq!(parse_episode_code("Gravity Falls T01-E03"), Some((Some(1), 3)));
        assert_eq!(parse_episode_code("Gravity Falls T01-E18"), Some((Some(1), 18)));
        assert_eq!(parse_episode_code("Yu-Gi-Oh! Duel Monsters - 001"), Some((None, 1)));
        assert_eq!(parse_episode_code("Show S02E11 1080p"), Some((Some(2), 11)));
        assert_eq!(parse_episode_code("Show 1x02"), Some((Some(1), 2)));
        assert_eq!(parse_episode_code("Show - Episodio 07"), Some((None, 7)));
    }

    #[test]
    fn parses_many_episode_naming_styles() {
        // Fansub con etiquetas delante y detrás (caso Shaman King).
        assert_eq!(parse_episode_code("[Daemon Anime] Shaman King - 01 [Akira]"), Some((None, 1)));
        assert_eq!(parse_episode_code("[Daemon Anime] Shaman King - 40 [Akira]"), Some((None, 40)));
        // Etiquetas de calidad y grupo al final.
        assert_eq!(parse_episode_code("[SubsPlease] Show - 12 (1080p) [ABCD1234]"), Some((None, 12)));
        assert_eq!(parse_episode_code("Show 07 [1080p]"), Some((None, 7)));
        assert_eq!(parse_episode_code("Show - 13 [WEB-DL][x264]"), Some((None, 13)));
        // Número entre corchetes.
        assert_eq!(parse_episode_code("Show [05]"), Some((None, 5)));
        assert_eq!(parse_episode_code("Show [12v2]"), Some((None, 12)));
        // Formatos de temporada y episodio.
        assert_eq!(parse_episode_code("Show T1E1"), Some((Some(1), 1)));
        assert_eq!(parse_episode_code("Show T01 E02"), Some((Some(1), 2)));
        assert_eq!(parse_episode_code("Show T02-E03"), Some((Some(2), 3)));
        assert_eq!(parse_episode_code("Show T1 EP4"), Some((Some(1), 4)));
        assert_eq!(parse_episode_code("Show Temporada 2 Capítulo 3"), Some((Some(2), 3)));
        assert_eq!(parse_episode_code("Show Season 1 Episode 4"), Some((Some(1), 4)));
        assert_eq!(parse_episode_code("Show 03x07"), Some((Some(3), 7)));
        // Etiquetas de episodio y números sueltos.
        assert_eq!(parse_episode_code("Show Ep. 09"), Some((None, 9)));
        assert_eq!(parse_episode_code("Show E10"), Some((None, 10)));
        assert_eq!(parse_episode_code("Show #11"), Some((None, 11)));
        assert_eq!(parse_episode_code("Show 12v2"), Some((None, 12)));
        assert_eq!(parse_episode_code("01 - Show"), Some((None, 1)));
        assert_eq!(parse_episode_code("07. Show"), Some((None, 7)));
        // No confundir años ni resoluciones con episodios.
        assert_eq!(parse_episode_code("Show (2019)"), None);
        assert_eq!(parse_episode_code("Show 1080p"), None);
        assert_eq!(parse_episode_code("Blade Runner 2049"), None);
    }

    #[test]
    fn cleans_fansub_episode_titles() {
        assert_eq!(clean_episode_title("[Daemon Anime] Shaman King - 01 [Akira]", "Shaman King"), "");
        assert_eq!(clean_episode_title("[SubsPlease] Show - 12 [Akira] (1080p)", "Show"), "");
        assert_eq!(clean_episode_title("[Group] Show T1E4 The Long Night [1080p]", "Show"), "The Long Night");
        assert_eq!(clean_episode_title("Show - 05 The Title", "Show"), "The Title");
    }

    #[test]
    fn parses_season_dirs() {
        assert_eq!(parse_season_dir("Season 01"), Some(1));
        assert_eq!(parse_season_dir("Season 2"), Some(2));
        assert_eq!(parse_season_dir("SEASON 1"), Some(1));
        assert_eq!(parse_season_dir("Temporada 3"), Some(3));
        assert_eq!(parse_season_dir("Specials"), Some(0));
        assert_eq!(parse_season_dir("Extras"), None);
    }

    #[test]
    fn cleans_episode_titles() {
        assert_eq!(clean_episode_title("Gravity Falls T01-E03", "Gravity Falls"), "");
        assert_eq!(clean_episode_title("Yu-Gi-Oh! Duel Monsters - 001", "Yu-Gi-Oh! Duel Monsters"), "");
        assert_eq!(clean_episode_title("Show S01E02 The Big Goodbye 1080p", "Show"), "The Big Goodbye");
    }

    #[test]
    fn stable_ids_are_deterministic_and_case_insensitive() {
        let a = stable_id("mv", r"F:\Movies\Klaus\Klaus.mp4");
        let b = stable_id("mv", "f:/movies/klaus/klaus.mp4");
        assert_eq!(a, b);
        assert!(a.starts_with("mv_"));
        assert_eq!(a.len(), 19);
    }
}

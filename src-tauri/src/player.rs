use crate::config::Paths;
use crate::models::{
    AppSettings, EnhancementInfo, PlaybackRequest, PlayerDiagnostics, PlayerState, TrackInfo,
};
use crate::util::write_atomic;
use libmpv2::Mpv;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, GetStockObject, BLACK_BRUSH};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, IsIconic, IsWindowVisible,
    RegisterClassW, SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW,
    SW_SHOWNOACTIVATE, WNDCLASSW, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP,
};

// ───────────────────────── Shaders incluidos ─────────────────────────

pub const SHADER_FILES: &[(&str, &str)] = &[
    ("Anime4K_Clamp_Highlights.glsl", include_str!("../shaders/Anime4K_Clamp_Highlights.glsl")),
    ("Anime4K_Restore_CNN_M.glsl", include_str!("../shaders/Anime4K_Restore_CNN_M.glsl")),
    ("Anime4K_Restore_CNN_VL.glsl", include_str!("../shaders/Anime4K_Restore_CNN_VL.glsl")),
    ("Anime4K_Upscale_CNN_x2_M.glsl", include_str!("../shaders/Anime4K_Upscale_CNN_x2_M.glsl")),
    ("Anime4K_Upscale_CNN_x2_S.glsl", include_str!("../shaders/Anime4K_Upscale_CNN_x2_S.glsl")),
    ("Anime4K_Upscale_CNN_x2_VL.glsl", include_str!("../shaders/Anime4K_Upscale_CNN_x2_VL.glsl")),
    ("Anime4K_Upscale_Denoise_CNN_x2_M.glsl", include_str!("../shaders/Anime4K_Upscale_Denoise_CNN_x2_M.glsl")),
    ("Anime4K_AutoDownscalePre_x2.glsl", include_str!("../shaders/Anime4K_AutoDownscalePre_x2.glsl")),
    ("Anime4K_AutoDownscalePre_x4.glsl", include_str!("../shaders/Anime4K_AutoDownscalePre_x4.glsl")),
    ("ArtCNN_C4F16_DS.glsl", include_str!("../shaders/ArtCNN_C4F16_DS.glsl")),
    ("KrigBilateral.glsl", include_str!("../shaders/KrigBilateral.glsl")),
];

/// Escribe los shaders incrustados en la carpeta de datos de la app.
pub fn materialize_shaders(paths: &Paths) -> Result<(), String> {
    fs::create_dir_all(&paths.shaders_dir).map_err(|e| format!("No se pudo crear carpeta de shaders: {e}"))?;
    fs::create_dir_all(&paths.shader_cache_dir).map_err(|e| format!("No se pudo crear caché de shaders: {e}"))?;
    for (name, content) in SHADER_FILES {
        let dest = paths.shaders_dir.join(name);
        let needs_write = match fs::read_to_string(&dest) {
            Ok(existing) => existing != *content,
            Err(_) => true,
        };
        if needs_write {
            write_atomic(&dest, content.as_bytes())?;
        }
    }
    Ok(())
}

pub fn shader_path(paths: &Paths, file: &str) -> String {
    paths.shaders_dir.join(file).to_string_lossy().replace('\\', "/")
}

// ───────────────────────── Presets de mejora gráfica ─────────────────────────

pub fn enhancement_catalog() -> Vec<EnhancementInfo> {
    vec![
        EnhancementInfo {
            id: "auto".into(),
            name: "Automático".into(),
            tagline: "Anime4K en animación".into(),
            description: "Aplica Anime4K Equilibrado a películas y series de animación y deja el resto tal cual. Es la opción recomendada para la mayoría de la biblioteca.".into(),
            gpu: "Variable".into(),
            anime: false,
            recommended: true,
            shaders: vec![],
        },
        EnhancementInfo {
            id: "anime_fast".into(),
            name: "Anime4K Equilibrado".into(),
            tagline: "Anime · 360p a 1080p".into(),
            description: "Modo A (rápido) de Anime4K v4: reconstruye líneas y compresión, y escala x2 en dos pasos. Pensado para anime antiguo o de baja resolución como Yu-Gi-Oh!.".into(),
            gpu: "Media · GTX 1650 / RX 580".into(),
            anime: true,
            recommended: true,
            shaders: vec![
                "Anime4K_Clamp_Highlights.glsl".into(),
                "Anime4K_Restore_CNN_M.glsl".into(),
                "Anime4K_Upscale_CNN_x2_M.glsl".into(),
                "Anime4K_AutoDownscalePre_x2.glsl".into(),
                "Anime4K_AutoDownscalePre_x4.glsl".into(),
                "Anime4K_Upscale_CNN_x2_S.glsl".into(),
            ],
        },
        EnhancementInfo {
            id: "anime_hq".into(),
            name: "Anime4K Máxima".into(),
            tagline: "Anime · máxima nitidez".into(),
            description: "Modo A (HQ) de Anime4K v4: redes neuronales más profundas para reconstruir líneas y escalar con la mayor calidad. Requiere una GPU dedicada potente.".into(),
            gpu: "Alta · GTX 1080 / RTX 3060".into(),
            anime: true,
            recommended: false,
            shaders: vec![
                "Anime4K_Clamp_Highlights.glsl".into(),
                "Anime4K_Restore_CNN_VL.glsl".into(),
                "Anime4K_Upscale_CNN_x2_VL.glsl".into(),
                "Anime4K_AutoDownscalePre_x2.glsl".into(),
                "Anime4K_AutoDownscalePre_x4.glsl".into(),
                "Anime4K_Upscale_CNN_x2_M.glsl".into(),
            ],
        },
        EnhancementInfo {
            id: "anime_clean".into(),
            name: "Anime4K Limpieza".into(),
            tagline: "Anime · ruido y compresión".into(),
            description: "Modo C (rápido) de Anime4K v4: reduce ruido y artefactos de compresión antes de escalar. Útil en capítulos muy comprimidos o con grano visible.".into(),
            gpu: "Media · GTX 1650 / RX 580".into(),
            anime: true,
            recommended: false,
            shaders: vec![
                "Anime4K_Clamp_Highlights.glsl".into(),
                "Anime4K_Upscale_Denoise_CNN_x2_M.glsl".into(),
                "Anime4K_AutoDownscalePre_x2.glsl".into(),
                "Anime4K_AutoDownscalePre_x4.glsl".into(),
                "Anime4K_Upscale_CNN_x2_S.glsl".into(),
            ],
        },
        EnhancementInfo {
            id: "cine_sharp".into(),
            name: "Cine · Nitidez".into(),
            tagline: "Imagen real · ArtCNN + Krig".into(),
            description: "ArtCNN C4F16 DS para luminancia (denoising y nitidez) y KrigBilateral para crominancia. Pensado para películas y series de imagen real; no usar en anime.".into(),
            gpu: "Media · GTX 1650 / RX 580".into(),
            anime: false,
            recommended: false,
            shaders: vec!["ArtCNN_C4F16_DS.glsl".into(), "KrigBilateral.glsl".into()],
        },
        EnhancementInfo {
            id: "off".into(),
            name: "Original".into(),
            tagline: "Sin filtros".into(),
            description: "Muestra la imagen original del archivo sin filtros de mejora gráfica.".into(),
            gpu: "Ninguna".into(),
            anime: false,
            recommended: false,
            shaders: vec![],
        },
    ]
}

pub fn resolve_preset(requested: &str, is_anime: bool) -> String {
    match requested {
        "anime_fast" | "anime_hq" | "anime_clean" | "cine_sharp" | "off" => requested.to_string(),
        "auto" | "" => {
            if is_anime {
                "anime_fast".into()
            } else {
                "off".into()
            }
        }
        // Un preset de anime solicitado explícitamente se respeta; cualquier otro valor cae en auto.
        _ => {
            if is_anime {
                "anime_fast".into()
            } else {
                "off".into()
            }
        }
    }
}

pub fn shader_chain(resolved: &str) -> Vec<&'static str> {
    match resolved {
        "anime_fast" => vec![
            "Anime4K_Clamp_Highlights.glsl",
            "Anime4K_Restore_CNN_M.glsl",
            "Anime4K_Upscale_CNN_x2_M.glsl",
            "Anime4K_AutoDownscalePre_x2.glsl",
            "Anime4K_AutoDownscalePre_x4.glsl",
            "Anime4K_Upscale_CNN_x2_S.glsl",
        ],
        "anime_hq" => vec![
            "Anime4K_Clamp_Highlights.glsl",
            "Anime4K_Restore_CNN_VL.glsl",
            "Anime4K_Upscale_CNN_x2_VL.glsl",
            "Anime4K_AutoDownscalePre_x2.glsl",
            "Anime4K_AutoDownscalePre_x4.glsl",
            "Anime4K_Upscale_CNN_x2_M.glsl",
        ],
        "anime_clean" => vec![
            "Anime4K_Clamp_Highlights.glsl",
            "Anime4K_Upscale_Denoise_CNN_x2_M.glsl",
            "Anime4K_AutoDownscalePre_x2.glsl",
            "Anime4K_AutoDownscalePre_x4.glsl",
            "Anime4K_Upscale_CNN_x2_S.glsl",
        ],
        "cine_sharp" => vec!["ArtCNN_C4F16_DS.glsl", "KrigBilateral.glsl"],
        _ => vec![],
    }
}

fn apply_shader_chain(mpv: &Mpv, resolved: &str, paths: &Paths) -> Result<(), String> {
    mpv.command("change-list", &["glsl-shaders", "clr", ""])
        .map_err(|e| format!("No se pudieron limpiar los shaders: {e:?}"))?;
    for file in shader_chain(resolved) {
        let full = shader_path(paths, file);
        if !Path::new(&full).is_file() {
            return Err(format!("Falta el shader {}", file));
        }
        mpv.command("change-list", &["glsl-shaders", "append", &full])
            .map_err(|e| format!("No se pudo cargar el shader {file}: {e:?}"))?;
    }
    Ok(())
}

// ───────────────────────── Ventana hija nativa ─────────────────────────

static HOST_CLASS: OnceLock<Result<(), String>> = OnceLock::new();

unsafe extern "system" fn host_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        windows_sys::Win32::UI::WindowsAndMessaging::WM_ERASEBKGND => 1,
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn ensure_host_class() -> Result<(), String> {
    HOST_CLASS
        .get_or_init(|| {
            let class_name: Vec<u16> = "MoHovVideoSurface\0".encode_utf16().collect();
            unsafe {
                let hinst = GetModuleHandleW(std::ptr::null());
                if hinst.is_null() {
                    return Err("GetModuleHandleW devolvió NULL".into());
                }
                let wc = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(host_wndproc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinst,
                    hIcon: std::ptr::null_mut(),
                    hCursor: std::ptr::null_mut(),
                    hbrBackground: GetStockObject(BLACK_BRUSH) as _,
                    lpszMenuName: std::ptr::null(),
                    lpszClassName: class_name.as_ptr(),
                };
                let atom = RegisterClassW(&wc);
                if atom == 0 {
                    // Si ya estaba registrada (por otra instancia en el mismo proceso), continuar.
                    let err = GetLastError();
                    if err != 1410 {
                        return Err(format!("RegisterClassW falló ({err:?})"));
                    }
                }
                Ok(())
            }
        })
        .clone()
}

fn create_host_window(_parent: isize) -> Result<isize, String> {
    ensure_host_class()?;
    let class_name: Vec<u16> = "MoHovVideoSurface\0".encode_utf16().collect();
    let title: Vec<u16> = "MoHovVideo\0".encode_utf16().collect();
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        // La ventana de video es una ventana de nivel superior sin bordes que se coloca
    // JUSTO DETRÁS de la ventana principal (transparente en la zona del reproductor).
    // Así el WebView2 dibuja encima su interfaz flotante y sigue recibiendo clics.
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
        0,
        0,
        2,
        2,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        hinst,
        std::ptr::null_mut(),
    );
        if hwnd.is_null() {
            return Err(format!("No se pudo crear la superficie de video ({:?})", GetLastError()));
        }
        Ok(hwnd as isize)
    }
}

fn host_hide(host: isize) {
    if host != 0 {
        unsafe {
            ShowWindow(host as HWND, SW_HIDE);
        }
    }
}

fn host_destroy(host: isize) {
    if host != 0 {
        unsafe {
            DestroyWindow(host as HWND);
        }
    }
}

// ───────────────────────── Sesión de reproducción ─────────────────────────

/// Cierra libmpv esperando de verdad a que su hilo de reproducción termine.
/// libmpv2 libera con `mpv_destroy` en su `Drop`, que no espera; aquí se usa
/// `mpv_terminate_destroy` y se evita la doble liberación con `ManuallyDrop`.
pub(crate) fn close_mpv(mpv: Mpv) {
    let _ = mpv.command("quit", &[]);
    let raw = mpv.ctx.as_ptr();
    let _guard = std::mem::ManuallyDrop::new(mpv);
    unsafe {
        libmpv2_sys::mpv_terminate_destroy(raw);
    }
}

struct PlayerSession {
    mpv: Mpv,
    request: PlaybackRequest,
    requested_enhancement: String,
    resolved_enhancement: String,
    opened_at: Instant,
}

#[derive(Default)]
pub struct PlayerManager {
    session: Option<PlayerSession>,
    host_hwnd: Option<isize>,
    parent_hwnd: Option<isize>,
    last_error: Option<String>,
    surface_suppressed: bool,
}

pub struct ProgressSnapshot {
    pub request: PlaybackRequest,
    pub position: f64,
    pub duration: f64,
}

fn get_f64(mpv: &Mpv, prop: &str) -> Option<f64> {
    mpv.get_property::<f64>(prop).ok()
}

fn get_i64(mpv: &Mpv, prop: &str) -> Option<i64> {
    mpv.get_property::<i64>(prop).ok()
}

fn get_bool(mpv: &Mpv, prop: &str) -> Option<bool> {
    mpv.get_property::<bool>(prop).ok()
}

fn get_string(mpv: &Mpv, prop: &str) -> Option<String> {
    mpv.get_property::<String>(prop).ok()
}

fn raw_tracks(mpv: &Mpv) -> Vec<serde_json::Value> {
    let Ok(raw) = mpv.get_property::<String>("track-list") else {
        return Vec::new();
    };
    serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

fn parse_tracks(mpv: &Mpv) -> (Vec<TrackInfo>, Vec<TrackInfo>) {
    let mut audio = Vec::new();
    let mut subs = Vec::new();
    let list = raw_tracks(mpv);
    for t in &list {
        let kind = t.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if kind != "audio" && kind != "sub" {
            continue;
        }
        if t.get("albumart").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let Some(id) = t.get("id").and_then(|v| v.as_i64()) else { continue };
        let title = t.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let lang = t.get("lang").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let codec = t.get("codec").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let selected = t.get("selected").and_then(|v| v.as_bool()).unwrap_or(false);
        let external = t.get("external").and_then(|v| v.as_bool()).unwrap_or(false);
        let lang_label = language_label(&lang);
        let mut parts: Vec<String> = Vec::new();
        if !lang_label.is_empty() {
            parts.push(lang_label);
        }
        if !title.is_empty() && !title.eq_ignore_ascii_case(&lang) {
            parts.push(title.clone());
        }
        let mut label = parts.join(" · ");
        if label.is_empty() {
            label = if kind == "audio" { format!("Pista {}", id) } else { format!("Subtítulo {}", id) };
        }
        if !codec.is_empty() {
            label.push_str(&format!(" · {}", codec.to_uppercase()));
        }
        if external {
            label.push_str(" (externo)");
        }
        let info = TrackInfo { id, kind: kind.to_string(), label, title, language: lang, codec, selected, external };
        if kind == "audio" {
            audio.push(info);
        } else {
            subs.push(info);
        }
    }
    (audio, subs)
}

/// Agrupa códigos de idioma (ISO 639-1/639-2, variantes regionales) en una clave común.
fn lang_group(code: &str) -> String {
    match code.trim().to_lowercase().as_str() {
        "spa" | "es" | "es-es" | "es-mx" | "es-419" | "es-ar" | "spanish" | "lat" | "spa-la" | "latino" => "es".into(),
        "eng" | "en" | "en-us" | "en-gb" | "english" => "en".into(),
        "jpn" | "ja" | "japanese" => "ja".into(),
        "fra" | "fre" | "fr" | "french" => "fr".into(),
        "por" | "pt" | "pt-br" | "portuguese" => "pt".into(),
        "deu" | "ger" | "de" | "german" => "de".into(),
        "ita" | "it" | "italian" => "it".into(),
        other => other.to_string(),
    }
}

fn preferred_track(tracks: &[serde_json::Value], kind: &str, prefs_csv: &str) -> Option<i64> {
    let prefs: Vec<String> = prefs_csv
        .split(',')
        .map(lang_group)
        .filter(|p| !p.is_empty())
        .collect();
    if prefs.is_empty() {
        return None;
    }
    let mut best: Option<(usize, u8, i64)> = None;
    for t in tracks {
        if t.get("type").and_then(|v| v.as_str()) != Some(kind) {
            continue;
        }
        if t.get("albumart").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let Some(id) = t.get("id").and_then(|v| v.as_i64()) else { continue };
        let lang = lang_group(t.get("lang").and_then(|v| v.as_str()).unwrap_or(""));
        let Some(pos) = prefs.iter().position(|p| *p == lang) else { continue };
        let external = if t.get("external").and_then(|v| v.as_bool()).unwrap_or(false) { 1u8 } else { 0u8 };
        let cand = (pos, external, id);
        if best.as_ref().map_or(true, |b| cand < *b) {
            best = Some(cand);
        }
    }
    best.map(|(_, _, id)| id)
}

/// Elige las pistas de audio y subtítulos según los idiomas preferidos del usuario.
/// Se ejecuta después de cargar el archivo, cuando libmpv ya conoce todas las pistas
/// (incluidas las externas detectadas junto al video). Así una pista externa sin
/// idioma no desplaza a la pista en español incrustada en el archivo.
fn apply_preferred_tracks(mpv: &Mpv, audio_prefs: &str, sub_prefs: &str) {
    let tracks = raw_tracks(mpv);
    if tracks.is_empty() {
        return;
    }
    if let Some(aid) = preferred_track(&tracks, "audio", audio_prefs) {
        let current = tracks
            .iter()
            .find(|t| t.get("type").and_then(|v| v.as_str()) == Some("audio") && t.get("selected").and_then(|v| v.as_bool()).unwrap_or(false))
            .and_then(|t| t.get("id").and_then(|v| v.as_i64()));
        if current != Some(aid) {
            let _ = mpv.command("set", &["aid", &aid.to_string()]);
        }
    }
    if let Some(sid) = preferred_track(&tracks, "sub", sub_prefs) {
        let current = tracks
            .iter()
            .find(|t| t.get("type").and_then(|v| v.as_str()) == Some("sub") && t.get("selected").and_then(|v| v.as_bool()).unwrap_or(false))
            .and_then(|t| t.get("id").and_then(|v| v.as_i64()));
        if current != Some(sid) {
            let _ = mpv.command("set", &["sid", &sid.to_string()]);
        }
    }
}

fn language_label(code: &str) -> String {
    match code.to_lowercase().as_str() {
        "spa" | "es" | "es-es" | "es-mx" | "es-419" | "spanish" => "Español".into(),
        "lat" | "spa-la" => "Español (Latinoamérica)".into(),
        "eng" | "en" | "english" => "Inglés".into(),
        "jpn" | "ja" | "japanese" => "Japonés".into(),
        "fra" | "fr" | "french" => "Francés".into(),
        "por" | "pt" | "portuguese" => "Portugués".into(),
        "ger" | "de" | "german" => "Alemán".into(),
        "ita" | "it" | "italian" => "Italiano".into(),
        "und" | "" => "".into(),
        other => other.to_uppercase(),
    }
}

impl PlayerManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// ID del título que se está reproduciendo ahora mismo (si hay sesión).
    pub fn current_media_id(&self) -> Option<&str> {
        self.session.as_ref().map(|s| s.request.media_id.as_str())
    }

    /// Coloca la superficie de video justo detrás de la ventana principal, cubriendo
    /// su área cliente. Debe llamarse al abrir, mover, redimensionar o restaurar.
    pub fn sync_video_surface(&mut self) {
        let (Some(host), Some(parent)) = (self.host_hwnd, self.parent_hwnd) else {
            return;
        };
        if self.session.is_none() || self.surface_suppressed {
            return;
        }
        unsafe {
            let main = parent as HWND;
            if IsIconic(main) != 0 || IsWindowVisible(main) == 0 {
                ShowWindow(host as HWND, SW_HIDE);
                return;
            }
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetClientRect(main, &mut rc) == 0 {
                return;
            }
            let width = (rc.right - rc.left).max(1);
            let height = (rc.bottom - rc.top).max(1);
            let mut origin = POINT { x: 0, y: 0 };
            if ClientToScreen(main, &mut origin) == 0 {
                return;
            }
            // hWndInsertAfter = ventana principal → la superficie queda inmediatamente detrás.
            SetWindowPos(
                host as HWND,
                main,
                origin.x,
                origin.y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    pub fn hide_video_surface(&mut self) {
        if let Some(host) = self.host_hwnd {
            host_hide(host);
        }
    }

    /// Oculta o vuelve a mostrar la superficie nativa sin detener la reproducción.
    pub fn set_surface_visible(&mut self, visible: bool) {
        self.surface_suppressed = !visible;
        if let Some(host) = self.host_hwnd {
            if self.session.is_some() {
                unsafe {
                    ShowWindow(host as HWND, if visible { SW_SHOW } else { SW_HIDE });
                }
                if visible {
                    self.sync_video_surface();
                }
            }
        }
    }

    /// Compatibilidad: la superficie siempre cubre el cliente de la ventana principal.
    pub fn set_region(&mut self, _x: f64, _y: f64, _w: f64, _h: f64, _scale: f64) -> Result<(), String> {
        self.sync_video_surface();
        Ok(())
    }

    pub fn open(
        &mut self,
        parent_hwnd: isize,
        paths: &Paths,
        settings: &AppSettings,
        request: PlaybackRequest,
    ) -> Result<PlayerState, String> {
        let file_path = Path::new(&request.file_path);
        if !file_path.is_file() {
            return Err(format!("El archivo no existe: {}", request.file_path));
        }
        // Si quedaba una sesión anterior, cerrarla del todo antes de crear otra.
        if self.session.is_some() {
            let _ = self.stop_and_collect();
        }
        materialize_shaders(paths)?;

        // Reutilizar o crear la ventana de video de nivel superior.
        if self.host_hwnd.is_none() || self.parent_hwnd != Some(parent_hwnd) {
            if let Some(old) = self.host_hwnd.take() {
                host_destroy(old);
            }
            let host = create_host_window(parent_hwnd)?;
            self.host_hwnd = Some(host);
            self.parent_hwnd = Some(parent_hwnd);
        }
        let host = self.host_hwnd.unwrap();
        unsafe {
            // Mostrar la superficie un instante detrás de la ventana principal para que
            // libmpv pueda crear su ventana de salida; luego se ajusta al área cliente.
            ShowWindow(host as HWND, SW_SHOWNOACTIVATE);
            if self.surface_suppressed {
                self.surface_suppressed = false;
            }
            SetWindowPos(
                host as HWND,
                parent_hwnd as HWND,
                0,
                0,
                2,
                2,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }

        let requested = request
            .enhancement
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| settings.default_enhancement.clone());
        let requested = if requested.trim().is_empty() { "off".to_string() } else { requested };
        let resolved = resolve_preset(&requested, request.is_anime);
        let mpv_log = std::env::var("MOHOV_MPV_LOG").ok().filter(|s| !s.trim().is_empty());
        let shader_cache = paths.shader_cache_dir.to_string_lossy().replace('\\', "/");
        let hwdec = if settings.hardware_decoding { "auto-safe" } else { "no" };
        let alang = if settings.audio_language.trim().is_empty() { "spa,es,lat,eng".to_string() } else { settings.audio_language.clone() };
        let slang = if settings.subtitle_language.trim().is_empty() { "spa,es,lat,eng".to_string() } else { settings.subtitle_language.clone() };
        let sid = if settings.subtitles_enabled { "auto" } else { "no" };

        let init_result = Mpv::with_initializer(|init| {
            // Opciones esenciales: si fallan, la reproducción no sería fiable.
            init.set_option("wid", host.to_string())?;
            init.set_option("vo", "gpu-next")?;
            init.set_option("hwdec", hwdec)?;
            init.set_option("config", "no")?;
            init.set_option("load-scripts", "no")?;
            init.set_option("terminal", "no")?;
            init.set_option("input-default-bindings", "no")?;
            init.set_option("input-vo-keyboard", "no")?;
            init.set_option("osc", "no")?;
            init.set_option("keep-open", "yes")?;
            init.set_option("idle", "yes")?;
            init.set_option("force-window", "yes")?;
            // Opciones verificadas contra libmpv 2.6 / mpv 0.42 (ver scripts/opts de prueba).
            init.set_option("volume", format!("{:.1}", settings.volume.clamp(0.0, 100.0)).as_str())?;
            init.set_option("mute", "no")?;
            init.set_option("audio-client-name", "MoHov")?;
            init.set_option("sub-auto", "fuzzy")?;
            init.set_option("slang", slang.as_str())?;
            init.set_option("alang", alang.as_str())?;
            init.set_option("sid", sid)?;
            init.set_option("aid", "auto")?;
            init.set_option("gpu-shader-cache-dir", shader_cache.as_str())?;
            init.set_option("gpu-shader-cache", "yes")?;
            // Reproducción local: una caché acotada reduce el consumo de RAM de libmpv.
            init.set_option("demuxer-max-bytes", "64MiB")?;
            init.set_option("demuxer-max-back-bytes", "16MiB")?;
            init.set_option("cache", "yes")?;
            let _ = init.set_option("save-position-on-quit", "no");
            let _ = init.set_option("resume-playback", "no");
            let _ = init.set_option("ytdl", "no");
            let _ = init.set_option("input-cursor", "no");
            let _ = init.set_option("input-builtin-bindings", "no");
            let _ = init.set_option("cursor-autohide", "no");
            if let Some(log) = &mpv_log {
                let log_clean = log.replace('\\', "/");
                let _ = init.set_option("log-file", log_clean.as_str());
                let _ = init.set_option("msg-level", "all=v");
            }
            Ok(())
        });

        let mpv = match init_result {
            Ok(m) => m,
            Err(e) => {
                unsafe {
                    EnableWindow(host as HWND, 0);
                    ShowWindow(host as HWND, SW_HIDE);
                }
                return Err(format!("No se pudo iniciar el motor de video libmpv: {e:?}"));
            }
        };

        if let Err(e) = apply_shader_chain(&mpv, &resolved, paths) {
            close_mpv(mpv);
            unsafe {
                ShowWindow(host as HWND, SW_HIDE);
            }
            return Err(e);
        }

        let forward = request.file_path.replace('\\', "/");
        let load_result = if request.resume_from > 2.0 {
            let opts = format!("start={:.3}", request.resume_from);
            mpv.command("loadfile", &[&forward, "replace", "-1", &opts])
        } else {
            mpv.command("loadfile", &[&forward, "replace"])
        };
        if let Err(e) = load_result {
            close_mpv(mpv);
            unsafe {
                ShowWindow(host as HWND, SW_HIDE);
            }
            return Err(format!("No se pudo abrir el archivo: {e:?}"));
        }

        // Esperar brevemente a que libmpv enumere las pistas y aplicar los idiomas preferidos.
        for _ in 0..24 {
            let tracks = raw_tracks(&mpv);
            if tracks.iter().any(|t| matches!(t.get("type").and_then(|v| v.as_str()), Some("video") | Some("audio"))) {
                if settings.subtitles_enabled {
                    apply_preferred_tracks(&mpv, &alang, &slang);
                } else {
                    apply_preferred_tracks(&mpv, &alang, "");
                }
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }

        self.last_error = None;
        self.surface_suppressed = false;
        self.session = Some(PlayerSession {
            mpv,
            request,
            requested_enhancement: requested,
            resolved_enhancement: resolved,
            opened_at: Instant::now(),
        });
        self.sync_video_surface();
        Ok(self.state())    }

    pub fn state(&self) -> PlayerState {
        let Some(sess) = &self.session else {
            return PlayerState::default();
        };
        let mpv = &sess.mpv;
        let position = get_f64(mpv, "time-pos").unwrap_or(0.0);
        let duration = get_f64(mpv, "duration").unwrap_or(0.0);
        let paused = get_bool(mpv, "pause").unwrap_or(false);
        let buffering = get_bool(mpv, "paused-for-cache").unwrap_or(false);
        let eof = get_bool(mpv, "eof-reached").unwrap_or(false);
        let idle = get_bool(mpv, "idle-active").unwrap_or(false);
        let ended = eof || (idle && sess.opened_at.elapsed().as_secs_f64() > 1.0);
        let (audio_tracks, subtitle_tracks) = parse_tracks(mpv);
        let not_started = duration <= 0.0 && position <= 0.0 && !ended;
        let error = if not_started && sess.opened_at.elapsed().as_secs_f64() > 10.0 {
            Some("El video tardó demasiado en iniciar. Revisa que el archivo no esté dañado.".to_string())
        } else {
            self.last_error.clone()
        };
        PlayerState {
            active: true,
            starting: not_started && error.is_none(),
            paused,
            buffering,
            ended,
            position,
            duration,
            volume: get_f64(mpv, "volume").unwrap_or(0.0),
            muted: get_bool(mpv, "mute").unwrap_or(false),
            title: sess.request.title.clone(),
            subtitle: sess.request.display_subtitle(),
            media_id: sess.request.media_id.clone(),
            episode_id: sess.request.episode_id.clone(),
            file_path: sess.request.file_path.clone(),
            requested_enhancement: sess.requested_enhancement.clone(),
            resolved_enhancement: sess.resolved_enhancement.clone(),
            is_anime: sess.request.is_anime,
            audio_tracks,
            subtitle_tracks,
            error,
        }
    }

    pub fn pause(&mut self, paused: Option<bool>) -> Result<PlayerState, String> {
        let Some(sess) = &self.session else {
            return Err("No hay reproducción activa".into());
        };
        let current = get_bool(&sess.mpv, "pause").unwrap_or(false);
        let want = paused.unwrap_or(!current);
        sess.mpv
            .command("set", &["pause", if want { "yes" } else { "no" }])
            .map_err(|e| format!("No se pudo cambiar pausa: {e:?}"))?;
        // Si estaba en EOF y se reanuda, mpv necesita un pequeño seek para salir de keep-open.
        if !want && get_bool(&sess.mpv, "eof-reached").unwrap_or(false) {
            let dur = get_f64(&sess.mpv, "duration").unwrap_or(0.0);
            if dur > 1.0 {
                let _ = sess.mpv.command("seek", &["0.0", "absolute"]);
            }
        }
        Ok(self.state())
    }

    pub fn seek(&mut self, seconds: f64) -> Result<PlayerState, String> {
        let Some(sess) = &self.session else {
            return Err("No hay reproducción activa".into());
        };
        let target = seconds.max(0.0);
        sess.mpv
            .command("seek", &[&format!("{:.3}", target), "absolute", "exact"])
            .map_err(|e| format!("No se pudo buscar: {e:?}"))?;
        Ok(self.state())
    }

    pub fn set_volume(&mut self, volume: f64) -> Result<PlayerState, String> {
        let Some(sess) = &self.session else {
            return Err("No hay reproducción activa".into());
        };
        let v = volume.clamp(0.0, 100.0);
        sess.mpv
            .set_property("volume", v)
            .map_err(|e| format!("No se pudo cambiar el volumen: {e:?}"))?;
        Ok(self.state())
    }

    pub fn set_muted(&mut self, muted: bool) -> Result<PlayerState, String> {
        let Some(sess) = &self.session else {
            return Err("No hay reproducción activa".into());
        };
        sess.mpv
            .set_property("mute", muted)
            .map_err(|e| format!("No se pudo silenciar: {e:?}"))?;
        Ok(self.state())
    }

    pub fn set_track(&mut self, kind: &str, id: Option<i64>) -> Result<PlayerState, String> {
        let Some(sess) = &self.session else {
            return Err("No hay reproducción activa".into());
        };
        let prop = match kind {
            "audio" => "aid",
            "subtitle" | "sub" => "sid",
            _ => return Err("Tipo de pista inválido".into()),
        };
        let value = id.map(|v| v.to_string()).unwrap_or_else(|| "no".to_string());
        sess.mpv
            .command("set", &[prop, &value])
            .map_err(|e| format!("No se pudo cambiar la pista: {e:?}"))?;
        Ok(self.state())
    }

    pub fn set_enhancement(&mut self, preset: &str, paths: &Paths) -> Result<PlayerState, String> {
        let Some(sess) = &mut self.session else {
            return Err("No hay reproducción activa".into());
        };
        let resolved = resolve_preset(preset, sess.request.is_anime);
        apply_shader_chain(&sess.mpv, &resolved, paths)?;
        sess.resolved_enhancement = resolved;
        sess.requested_enhancement = preset.to_string();
        Ok(self.state())
    }

    pub fn diagnostics(&self) -> PlayerDiagnostics {
        let Some(sess) = &self.session else {
            return PlayerDiagnostics::default();
        };
        let mpv = &sess.mpv;
        let shaders = get_string(mpv, "glsl-shaders")
            .unwrap_or_default()
            .split(';')
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.rsplit(['/', '\\']).next().unwrap_or(s).to_string())
            .collect();
        PlayerDiagnostics {
            active: true,
            resolved_enhancement: sess.resolved_enhancement.clone(),
            requested_enhancement: sess.requested_enhancement.clone(),
            applied_shaders: shaders,
            vo: get_string(mpv, "current-vo").unwrap_or_default(),
            hwdec: get_string(mpv, "hwdec-current").unwrap_or_default(),
            fps: get_f64(mpv, "estimated-vf-fps").unwrap_or(0.0),
            dropped_frames: get_i64(mpv, "frame-drop-count").unwrap_or(0),
            decoder_dropped_frames: get_i64(mpv, "decoder-frame-drop-count").unwrap_or(0),
            video_width: get_i64(mpv, "width").unwrap_or(0),
            video_height: get_i64(mpv, "height").unwrap_or(0),
            video_codec: get_string(mpv, "video-codec").unwrap_or_default(),
            audio_codec: get_string(mpv, "audio-codec").unwrap_or_default(),
            pixel_format: get_string(mpv, "video-params/pixelformat").unwrap_or_default(),
            frame_count: get_i64(mpv, "frame-count").unwrap_or(0),
        }
    }

    /// Detiene la reproducción y devuelve los datos para guardar el progreso.
    pub fn stop_and_collect(&mut self) -> Option<ProgressSnapshot> {
        let sess = self.session.take()?;
        let request = sess.request.clone();
        let position = get_f64(&sess.mpv, "time-pos").unwrap_or(0.0);
        let duration = get_f64(&sess.mpv, "duration").unwrap_or(0.0);
        // Cierre síncrono: mpv_terminate_destroy espera a que terminen los hilos de
        // reproducción; el Drop de libmpv2 usa mpv_destroy (asíncrono) y dejaba hilos
        // y memoria vivos tras cambiar de episodio.
        close_mpv(sess.mpv);
        self.surface_suppressed = false;
        if let Some(host) = self.host_hwnd {
            host_hide(host);
        }
        Some(ProgressSnapshot { request, position, duration })
    }

    /// Cierra libmpv y destruye la ventana hija (al salir de la app).
    pub fn shutdown(&mut self) {
        let _ = self.stop_and_collect();
        if let Some(host) = self.host_hwnd.take() {
            host_destroy(host);
        }
        self.parent_hwnd = None;
    }

    pub fn snapshot_progress(&self) -> Option<ProgressSnapshot> {
        let sess = self.session.as_ref()?;
        Some(ProgressSnapshot {
            request: sess.request.clone(),
            position: get_f64(&sess.mpv, "time-pos").unwrap_or(0.0),
            duration: get_f64(&sess.mpv, "duration").unwrap_or(0.0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_preset_selects_anime_for_animation() {
        assert_eq!(resolve_preset("auto", true), "anime_fast");
        assert_eq!(resolve_preset("auto", false), "off");
        assert_eq!(resolve_preset("anime_hq", true), "anime_hq");
        assert_eq!(resolve_preset("cine_sharp", true), "cine_sharp");
        assert_eq!(resolve_preset("off", true), "off");
        assert_eq!(resolve_preset("desconocido", true), "anime_fast");
    }

    #[test]
    fn chains_reference_existing_shaders() {
        for info in enhancement_catalog() {
            if info.id == "auto" {
                continue;
            }
            let chain = shader_chain(&info.id);
            for f in &chain {
                assert!(SHADER_FILES.iter().any(|(name, _)| name == f), "shader faltante {f}");
            }
            if info.id == "off" {
                assert!(chain.is_empty());
            } else {
                assert!(!chain.is_empty());
                assert_eq!(info.shaders.len(), chain.len());
            }
        }
    }
}

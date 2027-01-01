use crate::config::Paths;
use crate::models::{
    AppSettings, EnhancementInfo, PlaybackRequest, PlayerDiagnostics, PlayerState, TrackInfo,
};
use crate::util::write_atomic;
use libmpv2::Mpv;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use tauri::AppHandle;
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
    // Validar todos los archivos antes de tocar la propiedad: si faltara alguno,
    // la cadena anterior queda intacta en lugar de dejar el reproductor sin shaders.
    let mut chain = Vec::new();
    for file in shader_chain(resolved) {
        let full = shader_path(paths, file);
        if !Path::new(&full).is_file() {
            return Err(format!("Falta el shader {file}"));
        }
        chain.push(full);
    }
    // Una sola escritura atómica de la lista completa: evita recompilar la cadena a
    // medias entre `clr` y cada `append` (con Cine · Nitidez eso costaba decenas de
    // segundos y congelaba la interfaz cuando se hacía desde el hilo principal).
    let value = chain.join(";");
    mpv.set_property("glsl-shaders", value.as_str())
        .map_err(|e| format!("No se pudieron aplicar los shaders: {e:?}"))?;
    Ok(())
}

// ───────────────────────── Selección de API gráfica ─────────────────────────

/// Detecta si hay una GPU NVIDIA y el runtime de Vulkan disponible. En ese caso
/// `gpu-next` usa Vulkan (compilación de shaders por SPIR-V, mucho más rápida que
/// D3D11/HLSL, donde ArtCNN puede tardar decenas de segundos la primera vez).
#[cfg(windows)]
fn nvidia_vulkan_available() -> bool {
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    if !Path::new(&system_root).join("System32").join("vulkan-1.dll").is_file() {
        return false;
    }
    use winreg::enums::HKEY_LOCAL_MACHINE;
    let hklm = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(class) = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}") else {
        return false;
    };
    for name in class.enum_keys().flatten() {
        if !name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(adapter) = class.open_subkey(&name) else { continue };
        for field in ["ProviderName", "DriverDesc"] {
            if let Ok(value) = adapter.get_value::<String, _>(field) {
                if value.to_ascii_lowercase().contains("nvidia") {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(not(windows))]
fn nvidia_vulkan_available() -> bool {
    false
}

fn env_gpu_api() -> Option<String> {
    std::env::var("MOHOV_GPU_API")
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
        .filter(|v| !v.is_empty())
}

/// API gráfica a solicitar a libmpv. `MOHOV_GPU_API=vulkan|d3d11` permite forzarla
/// (pruebas); el valor `auto` o ausente elige Vulkan en equipos NVIDIA con Vulkan
/// y deja el valor por defecto de mpv (D3D11) en el resto.
fn preferred_gpu_api() -> Option<String> {
    match env_gpu_api().as_deref() {
        Some("vulkan") => Some("vulkan".to_string()),
        Some("d3d11") => Some("d3d11".to_string()),
        Some("auto") | None => {
            static NVIDIA_VULKAN: OnceLock<bool> = OnceLock::new();
            if *NVIDIA_VULKAN.get_or_init(nvidia_vulkan_available) {
                Some("vulkan".to_string())
            } else {
                None
            }
        }
        _ => None,
    }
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

/// Ejecuta una operación Win32 en el hilo principal (dueño de la ventana de video) y
/// espera su resultado. Las ventanas Win32 deben crearse y destruirse en un hilo que
/// bombee mensajes; el hilo del reproductor no lo hace, así que crear la superficie
/// allí provocaba bloqueos en llamadas cruzadas como ShowWindow o SetWindowPos.
fn run_on_main_sync<T: Send + 'static>(app: &AppHandle, f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    let (tx, rx) = mpsc::sync_channel(1);
    app.run_on_main_thread(move || {
        let _ = tx.send(f());
    })
    .map_err(|e| format!("No se pudo preparar la superficie de video: {e}"))?;
    rx.recv_timeout(Duration::from_secs(4))
        .map_err(|_| "El hilo principal no respondió al preparar la superficie de video".to_string())
}

fn create_host_window_on_main(app: &AppHandle, parent: isize) -> Result<isize, String> {
    run_on_main_sync(app, move || create_host_window(parent))?
}

fn destroy_host_window_on_main(app: &AppHandle, host: isize) {
    if host != 0 {
        let _ = run_on_main_sync(app, move || host_destroy(host));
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
    gpu_api: String,
    opened_at: Instant,
}

#[derive(Default)]
struct PlayerManager {
    session: Option<PlayerSession>,
    host_hwnd: Option<isize>,
    parent_hwnd: Option<isize>,
    last_error: Option<String>,
}

pub struct ProgressSnapshot {
    pub request: PlaybackRequest,
    pub position: f64,
    pub duration: f64,
}

/// Estado de la superficie de video nativa, compartido entre el hilo trabajador
/// del reproductor y el hilo principal (eventos de ventana, bandeja, diagnóstico).
/// Solo usa atómicos: los eventos de ventana nunca esperan a libmpv ni a sus locks.
pub struct SurfaceState {
    host: AtomicIsize,
    parent: AtomicIsize,
    has_session: AtomicBool,
    suppressed: AtomicBool,
}

impl SurfaceState {
    pub fn new() -> Self {
        Self {
            host: AtomicIsize::new(0),
            parent: AtomicIsize::new(0),
            has_session: AtomicBool::new(false),
            suppressed: AtomicBool::new(false),
        }
    }

    fn set_host(&self, host: isize, parent: isize) {
        self.host.store(host, Ordering::SeqCst);
        self.parent.store(parent, Ordering::SeqCst);
    }

    fn clear_host(&self) {
        self.host.store(0, Ordering::SeqCst);
        self.parent.store(0, Ordering::SeqCst);
    }

    fn set_session(&self, active: bool) {
        self.has_session.store(active, Ordering::SeqCst);
    }

    /// Coloca la superficie de video justo detrás de la ventana principal cubriendo
    /// su área cliente. Seguro desde cualquier hilo y sin locks.
    pub fn sync(&self) {
        let host = self.host.load(Ordering::SeqCst);
        let parent = self.parent.load(Ordering::SeqCst);
        if host == 0 || parent == 0 || !self.has_session.load(Ordering::SeqCst) || self.suppressed.load(Ordering::SeqCst) {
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

    pub fn hide(&self) {
        let host = self.host.load(Ordering::SeqCst);
        if host != 0 {
            host_hide(host);
        }
    }

    /// Oculta o vuelve a mostrar la superficie nativa sin detener la reproducción.
    pub fn set_visible(&self, visible: bool) {
        self.suppressed.store(!visible, Ordering::SeqCst);
        let host = self.host.load(Ordering::SeqCst);
        if host != 0 && self.has_session.load(Ordering::SeqCst) {
            unsafe {
                ShowWindow(host as HWND, if visible { SW_SHOW } else { SW_HIDE });
            }
            if visible {
                self.sync();
            }
        }
    }
}

impl Default for SurfaceState {
    fn default() -> Self {
        Self::new()
    }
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

    pub fn open(
        &mut self,
        parent_hwnd: isize,
        paths: &Paths,
        settings: &AppSettings,
        request: PlaybackRequest,
        surface: &SurfaceState,
        app: &AppHandle,
    ) -> Result<PlayerState, String> {
        let file_path = Path::new(&request.file_path);
        if !file_path.is_file() {
            return Err(format!("El archivo no existe: {}", request.file_path));
        }
        // Si quedaba una sesión anterior, cerrarla del todo antes de crear otra.
        if self.session.is_some() {
            let _ = self.stop_and_collect(surface);
        }
        materialize_shaders(paths)?;

        // Reutilizar o crear la ventana de video de nivel superior. Se crea y destruye
        // siempre en el hilo principal (ver run_on_main_sync).
        if self.host_hwnd.is_none() || self.parent_hwnd != Some(parent_hwnd) {
            if let Some(old) = self.host_hwnd.take() {
                surface.clear_host();
                destroy_host_window_on_main(app, old);
            }
            let host = create_host_window_on_main(app, parent_hwnd)?;
            self.host_hwnd = Some(host);
            self.parent_hwnd = Some(parent_hwnd);
        }
        let host = self.host_hwnd.unwrap();
        surface.set_host(host, parent_hwnd);
        surface.set_session(false);
        // Una sesión nueva siempre vuelve a mostrar la superficie (aunque la anterior
        // se ocultara para el diagnóstico o al salir a la bandeja).
        surface.set_visible(true);
        unsafe {
            // Mostrar la superficie un instante detrás de la ventana principal para que
            // libmpv pueda crear su ventana de salida; luego se ajusta al área cliente.
            ShowWindow(host as HWND, SW_SHOWNOACTIVATE);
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

        let try_init = |gpu_api: Option<&str>| -> Result<Mpv, String> {
            Mpv::with_initializer(|init| {
                // Opciones esenciales: si fallan, la reproducción no sería fiable.
                init.set_option("wid", host.to_string())?;
                init.set_option("vo", "gpu-next")?;
                if let Some(api) = gpu_api {
                    init.set_option("gpu-api", api)?;
                }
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
            })
            .map_err(|e| format!("{e:?}"))
        };

        // En equipos NVIDIA con Vulkan se usa Vulkan (compilación de shaders mucho más
        // rápida, sin bloquear el video decenas de segundos con Cine · Nitidez). Si la
        // inicialización con Vulkan falla y no se forzó por variable de entorno, se
        // reintenta con la API por defecto (D3D11).
        let forced_vulkan = env_gpu_api().as_deref() == Some("vulkan");
        let wanted = preferred_gpu_api();
        let (mpv, used_gpu_api) = match wanted.as_deref() {
            Some("vulkan") => match try_init(Some("vulkan")) {
                Ok(m) => (m, "vulkan".to_string()),
                Err(err) if forced_vulkan => {
                    unsafe {
                        EnableWindow(host as HWND, 0);
                        ShowWindow(host as HWND, SW_HIDE);
                    }
                    return Err(format!("No se pudo iniciar el motor de video libmpv con Vulkan: {err}"));
                }
                Err(err) => {
                    eprintln!("[MoHov] Vulkan no disponible ({err}); se usa D3D11.");
                    match try_init(None) {
                        Ok(m) => (m, "d3d11".to_string()),
                        Err(e) => {
                            unsafe {
                                EnableWindow(host as HWND, 0);
                                ShowWindow(host as HWND, SW_HIDE);
                            }
                            return Err(format!("No se pudo iniciar el motor de video libmpv: {e}"));
                        }
                    }
                }
            },
            Some("d3d11") => match try_init(Some("d3d11")) {
                Ok(m) => (m, "d3d11".to_string()),
                Err(e) => {
                    unsafe {
                        EnableWindow(host as HWND, 0);
                        ShowWindow(host as HWND, SW_HIDE);
                    }
                    return Err(format!("No se pudo iniciar el motor de video libmpv: {e}"));
                }
            },
            _ => match try_init(None) {
                Ok(m) => (m, "d3d11".to_string()),
                Err(e) => {
                    unsafe {
                        EnableWindow(host as HWND, 0);
                        ShowWindow(host as HWND, SW_HIDE);
                    }
                    return Err(format!("No se pudo iniciar el motor de video libmpv: {e}"));
                }
            },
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
        self.session = Some(PlayerSession {
            mpv,
            request,
            requested_enhancement: requested,
            resolved_enhancement: resolved,
            gpu_api: used_gpu_api,
            opened_at: Instant::now(),
        });
        surface.set_session(true);
        surface.sync();
        Ok(self.state())
    }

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
            gpu_api: sess.gpu_api.clone(),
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

    /// Aplica un preset de mejora. Si el resultado resuelto no cambia (mismo preset o
    /// `auto` que resuelve al mismo que ya estaba), no toca la cadena GLSL ni provoca
    /// recompilaciones innecesarias. Devuelve solo los nombres para que el hilo
    /// trabajador construya el estado sin consultar mpv.
    pub fn set_enhancement(&mut self, preset: &str, paths: &Paths) -> Result<EnhancementApplied, String> {
        let Some(sess) = &mut self.session else {
            return Err("No hay reproducción activa".into());
        };
        let resolved = resolve_preset(preset, sess.request.is_anime);
        if resolved != sess.resolved_enhancement {
            apply_shader_chain(&sess.mpv, &resolved, paths)?;
            sess.resolved_enhancement = resolved.clone();
        }
        sess.requested_enhancement = preset.to_string();
        Ok(EnhancementApplied {
            requested: sess.requested_enhancement.clone(),
            resolved: sess.resolved_enhancement.clone(),
        })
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
            gpu_api: sess.gpu_api.clone(),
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
    pub fn stop_and_collect(&mut self, surface: &SurfaceState) -> Option<ProgressSnapshot> {
        self.stop_and_collect_inner(surface, true)
    }

    fn stop_and_collect_inner(&mut self, surface: &SurfaceState, hide_host: bool) -> Option<ProgressSnapshot> {
        let sess = self.session.take()?;
        let request = sess.request.clone();
        let position = get_f64(&sess.mpv, "time-pos").unwrap_or(0.0);
        let duration = get_f64(&sess.mpv, "duration").unwrap_or(0.0);
        surface.set_session(false);
        if hide_host {
            if let Some(host) = self.host_hwnd {
                host_hide(host);
            }
        }
        // Cierre síncrono: mpv_terminate_destroy espera a que terminen los hilos de
        // reproducción; el Drop de libmpv2 usa mpv_destroy (asíncrono) y dejaba hilos
        // y memoria vivos tras cambiar de episodio.
        close_mpv(sess.mpv);
        Some(ProgressSnapshot { request, position, duration })
    }

    /// Cierra libmpv y suelta la superficie (al salir de la app). No destruye ni oculta
    /// la ventana hija: evita llamadas cruzadas de Win32 mientras el hilo principal está
    /// esperando el cierre y el proceso termina justo después.
    pub fn shutdown(&mut self, surface: &SurfaceState) -> Option<ProgressSnapshot> {
        let snap = self.stop_and_collect_inner(surface, false);
        surface.clear_host();
        self.host_hwnd = None;
        self.parent_hwnd = None;
        snap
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

#[derive(Clone, Debug)]
struct EnhancementApplied {
    requested: String,
    resolved: String,
}

/// Resultado de abrir una sesión: la instantánea de la sesión anterior (si la había)
/// y el resultado de abrir la nueva.
pub struct OpenReply {
    pub previous: Option<ProgressSnapshot>,
    pub result: Result<PlayerState, String>,
}

enum PlayerJob {
    Open {
        app: AppHandle,
        parent: isize,
        settings: AppSettings,
        paths: Paths,
        request: PlaybackRequest,
        reply: SyncSender<OpenReply>,
    },
    Stop { reply: SyncSender<Option<ProgressSnapshot>> },
    Shutdown { reply: SyncSender<Option<ProgressSnapshot>> },
    Pause { paused: Option<bool>, reply: SyncSender<Result<PlayerState, String>> },
    Seek { seconds: f64, reply: SyncSender<Result<PlayerState, String>> },
    SetVolume { volume: f64, reply: SyncSender<Result<PlayerState, String>> },
    SetMuted { muted: bool, reply: SyncSender<Result<PlayerState, String>> },
    SetTrack { kind: String, id: Option<i64>, reply: SyncSender<Result<PlayerState, String>> },
    SetEnhancement { preset: String, paths: Paths, reply: SyncSender<Result<PlayerState, String>> },
    Snapshot { reply: SyncSender<Option<ProgressSnapshot>> },
}

struct Envelope {
    client: u64,
    seq: u64,
    urgent: bool,
    job: PlayerJob,
}

fn store_state(shared: &Mutex<PlayerState>, state: PlayerState) {
    let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
    *guard = state;
}

fn load_state(shared: &Mutex<PlayerState>) -> PlayerState {
    shared.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn store_diag(shared: &Mutex<PlayerDiagnostics>, diag: PlayerDiagnostics) {
    let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
    *guard = diag;
}

fn load_diag(shared: &Mutex<PlayerDiagnostics>) -> PlayerDiagnostics {
    shared.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Servicio del reproductor: todas las operaciones con libmpv se ejecutan en un hilo
/// dedicado (`mohov-player`) y en el orden en que el frontend las envía (cliente +
/// secuencia). La interfaz nunca espera a libmpv en el hilo principal: lee el estado
/// cacheado al instante y las órdenes lentas (abrir, cambiar shaders, cerrar) se
/// completan en segundo plano sin congelar la ventana.
pub struct PlayerService {
    tx: Mutex<Sender<Envelope>>,
    surface: Arc<SurfaceState>,
    shared_state: Arc<Mutex<PlayerState>>,
    shared_diag: Arc<Mutex<PlayerDiagnostics>>,
}

impl PlayerService {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<Envelope>();
        let surface = Arc::new(SurfaceState::new());
        let shared_state = Arc::new(Mutex::new(PlayerState::default()));
        let shared_diag = Arc::new(Mutex::new(PlayerDiagnostics::default()));
        let s_surface = surface.clone();
        let s_state = shared_state.clone();
        let s_diag = shared_diag.clone();
        if let Err(err) = thread::Builder::new()
            .name("mohov-player".into())
            .spawn(move || worker_loop(rx, s_surface, s_state, s_diag))
        {
            eprintln!("[MoHov] No se pudo iniciar el hilo del reproductor: {err}");
        }
        Self {
            tx: Mutex::new(tx),
            surface,
            shared_state,
            shared_diag,
        }
    }

    pub fn surface(&self) -> &Arc<SurfaceState> {
        &self.surface
    }

    pub fn cached_state(&self) -> PlayerState {
        load_state(&self.shared_state)
    }

    pub fn cached_diagnostics(&self) -> PlayerDiagnostics {
        load_diag(&self.shared_diag)
    }

    /// ID del título en reproducción según el último estado conocido.
    pub fn current_media_id(&self) -> Option<String> {
        let state = self.cached_state();
        if state.active && !state.media_id.is_empty() {
            Some(state.media_id)
        } else {
            None
        }
    }

    fn send(&self, client: u64, seq: u64, urgent: bool, job: PlayerJob) {
        let guard = self.tx.lock().unwrap_or_else(|e| e.into_inner());
        if guard.send(Envelope { client, seq, urgent, job }).is_err() {
            eprintln!("[MoHov] El hilo del reproductor no está disponible");
        }
    }

    pub fn open(
        &self,
        client: u64,
        seq: u64,
        app: AppHandle,
        parent: isize,
        settings: AppSettings,
        paths: Paths,
        request: PlaybackRequest,
    ) -> Receiver<OpenReply> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(client, seq, false, PlayerJob::Open { app, parent, settings, paths, request, reply });
        rx
    }

    pub fn stop(&self, client: u64, seq: u64) -> Receiver<Option<ProgressSnapshot>> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(client, seq, false, PlayerJob::Stop { reply });
        rx
    }

    pub fn pause(&self, client: u64, seq: u64, paused: Option<bool>) -> Receiver<Result<PlayerState, String>> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(client, seq, false, PlayerJob::Pause { paused, reply });
        rx
    }

    pub fn seek(&self, client: u64, seq: u64, seconds: f64) -> Receiver<Result<PlayerState, String>> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(client, seq, false, PlayerJob::Seek { seconds, reply });
        rx
    }

    pub fn set_volume(&self, client: u64, seq: u64, volume: f64) -> Receiver<Result<PlayerState, String>> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(client, seq, false, PlayerJob::SetVolume { volume, reply });
        rx
    }

    pub fn set_muted(&self, client: u64, seq: u64, muted: bool) -> Receiver<Result<PlayerState, String>> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(client, seq, false, PlayerJob::SetMuted { muted, reply });
        rx
    }

    pub fn set_track(&self, client: u64, seq: u64, kind: String, id: Option<i64>) -> Receiver<Result<PlayerState, String>> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(client, seq, false, PlayerJob::SetTrack { kind, id, reply });
        rx
    }

    pub fn set_enhancement(&self, client: u64, seq: u64, preset: String, paths: Paths) -> Receiver<Result<PlayerState, String>> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(client, seq, false, PlayerJob::SetEnhancement { preset, paths, reply });
        rx
    }

    pub fn snapshot(&self, client: u64, seq: u64) -> Receiver<Option<ProgressSnapshot>> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(client, seq, false, PlayerJob::Snapshot { reply });
        rx
    }

    /// Detiene la reproducción de inmediato (bandeja, borrado, salida). Las órdenes
    /// pendientes del frontend se descartan para que no puedan reabrir el reproductor.
    pub fn stop_urgent_blocking(&self, timeout: Duration) -> Option<ProgressSnapshot> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(0, 0, true, PlayerJob::Stop { reply });
        rx.recv_timeout(timeout).ok().flatten()
    }

    pub fn shutdown_blocking(&self, timeout: Duration) -> Option<ProgressSnapshot> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.send(0, 0, true, PlayerJob::Shutdown { reply });
        rx.recv_timeout(timeout).ok().flatten()
    }
}

impl Default for PlayerService {
    fn default() -> Self {
        Self::new()
    }
}

fn refresh_cache(
    mgr: &mut PlayerManager,
    shared_state: &Mutex<PlayerState>,
    shared_diag: &Mutex<PlayerDiagnostics>,
    diag_tick: &mut u32,
) {
    if mgr.session.is_some() {
        let st = mgr.state();
        store_state(shared_state, st);
        *diag_tick = diag_tick.wrapping_add(1);
        if *diag_tick % 4 == 1 {
            let d = mgr.diagnostics();
            store_diag(shared_diag, d);
        }
    } else {
        if load_state(shared_state).active {
            store_state(shared_state, PlayerState::default());
        }
        if load_diag(shared_diag).active {
            store_diag(shared_diag, PlayerDiagnostics::default());
        }
    }
}

fn process_job(
    mgr: &mut PlayerManager,
    job: PlayerJob,
    surface: &SurfaceState,
    shared_state: &Mutex<PlayerState>,
    shared_diag: &Mutex<PlayerDiagnostics>,
) -> bool {
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match job {
        PlayerJob::Open { app, parent, settings, paths, request, reply } => {
            let previous = mgr.stop_and_collect(surface);
            if previous.is_some() {
                store_state(shared_state, PlayerState::default());
            }
            let result = mgr.open(parent, &paths, &settings, request, surface, &app);
            if let Ok(st) = &result {
                store_state(shared_state, st.clone());
            }
            let _ = reply.send(OpenReply { previous, result });
            false
        }
        PlayerJob::Stop { reply } => {
            let snap = mgr.stop_and_collect(surface);
            store_state(shared_state, PlayerState::default());
            store_diag(shared_diag, PlayerDiagnostics::default());
            let _ = reply.send(snap);
            false
        }
        PlayerJob::Shutdown { reply } => {
            let snap = mgr.shutdown(surface);
            store_state(shared_state, PlayerState::default());
            store_diag(shared_diag, PlayerDiagnostics::default());
            let _ = reply.send(snap);
            true
        }
        PlayerJob::Pause { paused, reply } => {
            let result = mgr.pause(paused);
            if let Ok(st) = &result {
                store_state(shared_state, st.clone());
            }
            let _ = reply.send(result);
            false
        }
        PlayerJob::Seek { seconds, reply } => {
            let result = mgr.seek(seconds);
            if let Ok(st) = &result {
                store_state(shared_state, st.clone());
            }
            let _ = reply.send(result);
            false
        }
        PlayerJob::SetVolume { volume, reply } => {
            let result = mgr.set_volume(volume);
            if let Ok(st) = &result {
                store_state(shared_state, st.clone());
            }
            let _ = reply.send(result);
            false
        }
        PlayerJob::SetMuted { muted, reply } => {
            let result = mgr.set_muted(muted);
            if let Ok(st) = &result {
                store_state(shared_state, st.clone());
            }
            let _ = reply.send(result);
            false
        }
        PlayerJob::SetTrack { kind, id, reply } => {
            let result = mgr.set_track(&kind, id);
            if let Ok(st) = &result {
                store_state(shared_state, st.clone());
            }
            let _ = reply.send(result);
            false
        }
        PlayerJob::SetEnhancement { preset, paths, reply } => {
            match mgr.set_enhancement(&preset, &paths) {
                Ok(applied) => {
                    let mut st = load_state(shared_state);
                    if !st.active {
                        st = mgr.state();
                    }
                    st.requested_enhancement = applied.requested;
                    st.resolved_enhancement = applied.resolved;
                    store_state(shared_state, st.clone());
                    let _ = reply.send(Ok(st));
                }
                Err(err) => {
                    let _ = reply.send(Err(err));
                }
            }
            false
        }
        PlayerJob::Snapshot { reply } => {
            let _ = reply.send(mgr.snapshot_progress());
            false
        }
    }));
    match outcome {
        Ok(stop) => stop,
        Err(_) => {
            eprintln!("[MoHov] Error interno en el hilo del reproductor");
            false
        }
    }
}

fn worker_loop(
    rx: Receiver<Envelope>,
    surface: Arc<SurfaceState>,
    shared_state: Arc<Mutex<PlayerState>>,
    shared_diag: Arc<Mutex<PlayerDiagnostics>>,
) {
    let mut mgr = PlayerManager::new();
    let mut pending: BTreeMap<u64, (u64, PlayerJob)> = BTreeMap::new();
    let mut client: Option<u64> = None;
    let mut next_seq: Option<u64> = None;
    let mut gap_deadline: Option<Instant> = None;
    let mut last_refresh = Instant::now() - Duration::from_millis(300);
    let mut diag_tick: u32 = 0;

    loop {
        let timeout = if let Some(dl) = gap_deadline {
            dl.saturating_duration_since(Instant::now()).max(Duration::from_millis(1))
        } else if mgr.session.is_some() {
            // 4 refrescos/s reproduciendo; ~1/s en pausa para reducir consumo.
            let interval = if load_state(&shared_state).paused { 900 } else { 250 };
            let remaining = Duration::from_millis(interval).saturating_sub(last_refresh.elapsed());
            if remaining.is_zero() {
                Duration::from_millis(1)
            } else {
                remaining
            }
        } else {
            Duration::from_secs(2)
        };

        match rx.recv_timeout(timeout) {
            Ok(env) => {
                last_refresh = Instant::now();
                if env.urgent {
                    // Una orden urgente (bandeja/borrado/salida) descarta lo pendiente.
                    pending.clear();
                    gap_deadline = None;
                    let stop = process_job(&mut mgr, env.job, &surface, &shared_state, &shared_diag);
                    if stop {
                        break;
                    }
                    client = Some(env.client);
                    next_seq = Some(env.seq.wrapping_add(1));
                    continue;
                }
                match client {
                    None => {
                        client = Some(env.client);
                        next_seq = Some(env.seq);
                    }
                    Some(cur) if cur != env.client => {
                        // Nueva sesión de frontend (recarga de WebView): terminar primero
                        // lo pendiente del cliente anterior en orden de secuencia.
                        let mut stop = false;
                        while let Some((_, (_, job))) = pending.pop_first() {
                            if process_job(&mut mgr, job, &surface, &shared_state, &shared_diag) {
                                stop = true;
                                break;
                            }
                        }
                        if stop {
                            break;
                        }
                        client = Some(env.client);
                        next_seq = Some(env.seq);
                        gap_deadline = None;
                    }
                    _ => {}
                }
                let expected = next_seq.unwrap_or(env.seq);
                if env.seq < expected {
                    // Orden repetida o tardía: se atiende sin alterar la secuencia.
                    if process_job(&mut mgr, env.job, &surface, &shared_state, &shared_diag) {
                        break;
                    }
                    continue;
                }
                pending.insert(env.seq, (env.client, env.job));
                let mut stop = false;
                while let Some(want) = next_seq {
                    let Some((_, job)) = pending.remove(&want) else { break };
                    let should_stop = process_job(&mut mgr, job, &surface, &shared_state, &shared_diag);
                    next_seq = Some(want.wrapping_add(1));
                    if should_stop {
                        stop = true;
                        break;
                    }
                }
                if stop {
                    break;
                }
                gap_deadline = if pending.is_empty() {
                    None
                } else {
                    Some(Instant::now() + Duration::from_millis(30))
                };
                last_refresh = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some(dl) = gap_deadline {
                    if Instant::now() >= dl {
                        gap_deadline = None;
                        if let Some((seq, (_, job))) = pending.pop_first() {
                            next_seq = Some(seq.wrapping_add(1));
                            let mut stop = process_job(&mut mgr, job, &surface, &shared_state, &shared_diag);
                            while !stop {
                                let Some(want) = next_seq else { break };
                                let Some((_, next_job)) = pending.remove(&want) else { break };
                                stop = process_job(&mut mgr, next_job, &surface, &shared_state, &shared_diag);
                                next_seq = Some(want.wrapping_add(1));
                            }
                            if stop {
                                break;
                            }
                            if !pending.is_empty() {
                                gap_deadline = Some(Instant::now() + Duration::from_millis(30));
                            }
                            last_refresh = Instant::now();
                            continue;
                        }
                    }
                }
                if gap_deadline.is_none() && pending.is_empty() {
                    refresh_cache(&mut mgr, &shared_state, &shared_diag, &mut diag_tick);
                    last_refresh = Instant::now();
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                mgr.shutdown(&surface);
                break;
            }
        }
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

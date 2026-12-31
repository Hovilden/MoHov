use crate::models::AppSettings;
use crate::state::AppState;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime};

pub const MAIN_LABEL: &str = "main";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "MoHov";

// ───────────────────────── Inicio automático con Windows ─────────────────────────

#[cfg(windows)]
fn current_exe_string() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("No se pudo obtener el ejecutable: {e}"))?;
    Ok(exe.to_string_lossy().to_string())
}

#[cfg(windows)]
pub fn autostart_supported() -> bool {
    true
}

#[cfg(not(windows))]
pub fn autostart_supported() -> bool {
    false
}

#[cfg(windows)]
pub fn is_autostart_enabled() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match hkcu.open_subkey(RUN_KEY) {
        Ok(key) => key.get_value::<String, _>(RUN_VALUE).is_ok(),
        Err(_) => false,
    }
}

#[cfg(not(windows))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(windows)]
pub fn apply_autostart(enabled: bool) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(RUN_KEY)
        .map_err(|e| format!("No se pudo abrir el registro de inicio automático: {e}"))?;
    if enabled {
        let exe = current_exe_string()?;
        let command = format!("\"{}\" --startup", exe);
        key.set_value(RUN_VALUE, &command)
            .map_err(|e| format!("No se pudo activar el inicio automático: {e}"))?;
    } else {
        match key.delete_value(RUN_VALUE) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(format!("No se pudo desactivar el inicio automático: {err}")),
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn apply_autostart(_enabled: bool) -> Result<(), String> {
    Err("El inicio automático solo está implementado para Windows".into())
}

// ───────────────────────── Mostrar / ocultar ventana ─────────────────────────

/// Crea la ventana principal a partir de la configuración de `tauri.conf.json`.
/// La ventana no se crea automáticamente al arrancar: si la app se inicia en la
/// bandeja no se levanta WebView2 y el consumo de memoria es mínimo.
pub fn create_main_window<R: Runtime>(app: &AppHandle<R>) -> Result<tauri::WebviewWindow<R>, String> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == MAIN_LABEL)
        .cloned()
        .ok_or_else(|| "No se encontró la configuración de la ventana principal.".to_string())?;
    tauri::WebviewWindowBuilder::from_config(app, &config)
        .map_err(|e| format!("No se pudo preparar la ventana principal: {e}"))?
        .build()
        .map_err(|e| format!("No se pudo crear la ventana principal: {e}"))
}

pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(state) = app.try_state::<AppState>() {
        state.tray_hidden.store(false, std::sync::atomic::Ordering::SeqCst);
    }
    let win = match app.get_webview_window(MAIN_LABEL) {
        Some(win) => win,
        None => match create_main_window(app) {
            Ok(win) => win,
            Err(err) => {
                eprintln!("[MoHov] {err}");
                return;
            }
        },
    };
    let _ = win.unminimize();
    let _ = win.show();
    #[cfg(windows)]
    {
        force_foreground(&win);
    }
    let _ = win.set_focus();
    // Restaurar la superficie de video si había una sesión activa (detrás de la ventana).
    if let Some(state) = app.try_state::<AppState>() {
        crate::library::sync_video_surface(&state);
    }
    let _ = app.emit("mohov://window-shown", ());
}

#[cfg(windows)]
fn force_foreground<R: Runtime>(win: &tauri::WebviewWindow<R>) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };
    let Ok(hwnd) = win.hwnd() else { return };
    let raw = hwnd.0 as isize as HWND;
    unsafe {
        if IsIconic(raw) != 0 {
            ShowWindow(raw, SW_RESTORE);
        }
        ShowWindow(raw, SW_SHOW);
        BringWindowToTop(raw);
        SetForegroundWindow(raw);
    }
}

pub fn hide_to_tray<R: Runtime>(app: &AppHandle<R>) {
    // Guardar el progreso, cerrar libmpv y destruir la ventana/WebView para que
    // en la bandeja solo quede el proceso Rust (sin los procesos de WebView2).
    if let Some(state) = app.try_state::<AppState>() {
        state.tray_hidden.store(true, std::sync::atomic::Ordering::SeqCst);
        crate::library::stop_player(app, &state);
        crate::library::hide_video_surface(&state);
    }
    if let Some(win) = app.get_webview_window(MAIN_LABEL) {
        let _ = win.hide();
        let _ = win.destroy();
    }
    // Recortar el working set del proceso Rust cuando ya no hay WebView2.
    #[cfg(windows)]
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(900));
        trim_working_set();
    });
}

#[cfg(windows)]
pub(crate) fn trim_working_set() {
    use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}

pub fn quit_app<R: Runtime>(app: &AppHandle<R>) {
    if let Some(state) = app.try_state::<AppState>() {
        state.shutting_down.store(true, std::sync::atomic::Ordering::SeqCst);
        crate::library::stop_player_on_exit(app, &state);
    }
    for (_, win) in app.webview_windows() {
        let _ = win.hide();
    }
    app.exit(0);
}

// ───────────────────────── Bandeja del sistema ─────────────────────────

pub fn build_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "tray_show", "Abrir MoHov", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "tray_quit", "Salir de MoHov", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &separator, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("mohov-tray")
        .tooltip("MoHov — Biblioteca multimedia")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray_show" => {
                let app = app.clone();
                std::thread::spawn(move || show_main(&app));
            }
            "tray_quit" => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                // Crear o destruir la ventana fuera del callback del icono evita
                // bloquear el bucle de mensajes de Tauri/WebView2.
                let app = tray.app_handle().clone();
                std::thread::spawn(move || {
                    let visible = app
                        .get_webview_window(MAIN_LABEL)
                        .and_then(|w| w.is_visible().ok())
                        .unwrap_or(false);
                    if visible {
                        hide_to_tray(&app);
                    } else {
                        show_main(&app);
                    }
                });
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

// ───────────────────────── Utilidades de arranque ─────────────────────────

pub fn launched_minimized(settings: &AppSettings) -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = args.iter().any(|a| a == "--startup" || a == "--minimized" || a == "--minimised");
    flag || settings.start_minimized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_startup_flags() {
        let mut s = AppSettings::default();
        s.start_minimized = false;
        // Sin flags, no arranca minimizado.
        assert!(!launched_minimized(&s));
        s.start_minimized = true;
        assert!(launched_minimized(&s));
    }
}

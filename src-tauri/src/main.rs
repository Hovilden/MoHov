#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod config;
mod history;
mod images;
mod introdb;
mod jellyfin;
mod library;
mod metadata;
mod models;
mod player;
mod scanner;
mod server;
mod state;
mod stills;
mod tray;
mod util;

use state::AppState;
use std::sync::atomic::Ordering;
use tauri::{Manager, RunEvent, WindowEvent};

fn main() {
    let app_state = AppState::new();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Solo encola la orden: el hilo trabajador de ventana la ejecuta fuera
            // del WndProc del plugin (crear ahí dentro bloqueaba WebView2).
            tray::show_main(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED,
                )
                .build(),
        )
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::frontend_ready,
            commands::log_frontend_error,
            commands::rescan_library,
            commands::add_library_folder,
            commands::remove_library_folder,
            commands::complete_metadata,
            commands::get_item_detail,
            commands::save_user_settings,
            commands::search_online,
            commands::get_online_detail,
            commands::apply_online_match,
            commands::save_progress,
            commands::player_save_progress,
            commands::set_watched,
            commands::dismiss_continue_watching,
            commands::rate_media,
            commands::add_online_history,
            commands::delete_media,
            commands::remove_history_entry,
            commands::get_media_segments,
            commands::local_server_start,
            commands::local_server_stop,
            commands::local_server_status,
            commands::player_open,
            commands::player_set_region,
            commands::player_set_surface_visible,
            commands::player_get_state,
            commands::player_pause,
            commands::player_seek,
            commands::player_set_volume,
            commands::player_set_muted,
            commands::player_set_track,
            commands::player_set_enhancement,
            commands::player_stop,
            commands::player_diagnostics,
            commands::set_volume_preference,
            commands::open_data_dir,
            commands::open_in_explorer,
            commands::open_external,
            commands::ensure_episode_still,
            commands::estimate_delete_size,
            commands::window_show,
            commands::window_hide_to_tray,
            commands::app_quit,
            commands::is_shutting_down,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            tray::init_window_worker(handle.clone());
            tray::build_tray(&handle)?;
            // La ventana se crea bajo demanda: si la app arranca minimizada en la
            // bandeja no se inicia WebView2 (consumo de RAM mínimo). En un arranque
            // normal se crea oculta y el frontend la muestra en `frontend_ready`.
            let force_show = std::env::var("MOHOV_FORCE_SHOW").is_ok();
            let launch_minimized = handle.state::<AppState>().launch_minimized;
            if !launch_minimized || force_show {
                if let Err(err) = tray::create_main_window(&handle) {
                    eprintln!("[MoHov] {err}");
                }
            } else {
                // Arranque directo a la bandeja: recortar el working set cuando el
                // escaneo inicial ya terminó.
                #[cfg(windows)]
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    tray::trim_working_set();
                });
            }
            // La biblioteca se carga/escanea en segundo plano para que la ventana
            // aparezca de inmediato.
            std::thread::spawn(move || {
                library::init_background(handle);
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            let app = window.app_handle();
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    let state = app.state::<AppState>();
                    let close_to_tray = state.settings.lock().map(|s| s.close_to_tray).unwrap_or(true);
                    let shutting_down = state.shutting_down.load(Ordering::SeqCst);
                    if close_to_tray && !shutting_down {
                        api.prevent_close();
                        crate::library::hide_video_surface(&state);
                        tray::hide_to_tray(app);
                    }
                }
                WindowEvent::Moved(_)
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Focused(_)
                | WindowEvent::Destroyed => {
                    if let Some(state) = app.try_state::<AppState>() {
                        crate::library::sync_video_surface(&state);
                    }
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("No se pudo iniciar MoHov");

    app.run(|app_handle, event| match event {
        RunEvent::ExitRequested { api, .. } => {
            // Al destruir la ventana para quedar en la bandeja, Tauri intenta salir
            // al quedarse sin ventanas: mantener vivo el proceso de la bandeja.
            if let Some(state) = app_handle.try_state::<AppState>() {
                let hidden = state.tray_hidden.load(Ordering::SeqCst);
                let shutting_down = state.shutting_down.load(Ordering::SeqCst);
                if hidden && !shutting_down {
                    api.prevent_exit();
                }
            }
        }
        RunEvent::Exit => {
            if let Some(state) = app_handle.try_state::<AppState>() {
                crate::server::stop(&state);
                if !state.shutting_down.swap(true, Ordering::SeqCst) {
                    library::stop_player_on_exit(app_handle, &state);
                }
            }
        }
        _ => {}
    });
}

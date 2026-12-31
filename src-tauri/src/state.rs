use crate::config::{load_library, load_settings, Paths};
use crate::models::{AppSettings, LibraryData};
use crate::player::{materialize_shaders, PlayerManager};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

pub struct AppState {
    pub paths: Paths,
    pub settings: Mutex<AppSettings>,
    pub library: Mutex<LibraryData>,
    pub player: Mutex<PlayerManager>,
    pub server: crate::server::ServerControl,
    pub scanning: AtomicBool,
    pub initializing: AtomicBool,
    pub shutting_down: AtomicBool,
    /// `true` mientras la app está oculta en la bandeja sin ventana (WebView liberado).
    pub tray_hidden: AtomicBool,
    pub launch_minimized: bool,
}

impl AppState {
    pub fn new() -> Self {
        let paths = Paths::discover();
        if let Err(err) = paths.ensure() {
            eprintln!("[MoHov] {err}");
        }
        if let Err(err) = materialize_shaders(&paths) {
            eprintln!("[MoHov] No se pudieron preparar los shaders: {err}");
        }
        let settings = load_settings(&paths);
        let library = load_library(&paths);
        let launch_minimized = crate::tray::launched_minimized(&settings);
        Self {
            paths,
            settings: Mutex::new(settings),
            library: Mutex::new(library),
            player: Mutex::new(PlayerManager::new()),
            server: crate::server::ServerControl::new(),
            scanning: AtomicBool::new(false),
            initializing: AtomicBool::new(true),
            shutting_down: AtomicBool::new(false),
            tray_hidden: AtomicBool::new(false),
            launch_minimized,
        }
    }
}

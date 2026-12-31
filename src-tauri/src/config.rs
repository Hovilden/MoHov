use crate::models::{AppPathsInfo, AppSettings, LibraryData};
use crate::util::write_atomic;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub images_dir: PathBuf,
    pub people_dir: PathBuf,
    pub history_images_dir: PathBuf,
    pub episode_stills_dir: PathBuf,
    pub shaders_dir: PathBuf,
    pub shader_cache_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub config_file: PathBuf,
    pub library_file: PathBuf,
    pub jellyfin_snapshot_file: PathBuf,
    pub episode_cache_file: PathBuf,
    pub segments_cache_file: PathBuf,
    pub settings_backup_file: PathBuf,
}

impl Paths {
    pub fn discover() -> Self {
        // %APPDATA%\MoHov — persistente y fácil de encontrar para el usuario.
        let data_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("MoHov");
        let cache_dir = data_dir.join("cache");
        let images_dir = cache_dir.join("images");
        let people_dir = cache_dir.join("people");
        let history_images_dir = cache_dir.join("history");
        let episode_stills_dir = cache_dir.join("episode-stills");
        let shaders_dir = data_dir.join("shaders");
        let shader_cache_dir = cache_dir.join("shader-cache");
        let logs_dir = data_dir.join("logs");
        let config_file = data_dir.join("config.json");
        let library_file = data_dir.join("library.json");
        let jellyfin_snapshot_file = cache_dir.join("jellyfin-snapshot.json");
        let episode_cache_file = cache_dir.join("series-episodes.json");
        let segments_cache_file = cache_dir.join("segments-cache.json");
        let settings_backup_file = data_dir.join("config.backup.json");
        Self {
            data_dir,
            cache_dir,
            images_dir,
            people_dir,
            history_images_dir,
            episode_stills_dir,
            shaders_dir,
            shader_cache_dir,
            logs_dir,
            config_file,
            library_file,
            jellyfin_snapshot_file,
            episode_cache_file,
            segments_cache_file,
            settings_backup_file,
        }
    }

    pub fn ensure(&self) -> Result<(), String> {
        for dir in [
            &self.data_dir,
            &self.cache_dir,
            &self.images_dir,
            &self.people_dir,
            &self.history_images_dir,
            &self.episode_stills_dir,
            &self.shaders_dir,
            &self.shader_cache_dir,
            &self.logs_dir,
        ] {
            fs::create_dir_all(dir).map_err(|e| format!("No se pudo crear {}: {e}", dir.display()))?;
        }
        Ok(())
    }

    pub fn info(&self) -> AppPathsInfo {
        AppPathsInfo {
            data_dir: self.data_dir.to_string_lossy().to_string(),
            cache_dir: self.cache_dir.to_string_lossy().to_string(),
            logs_dir: self.logs_dir.to_string_lossy().to_string(),
            config_file: self.config_file.to_string_lossy().to_string(),
            library_file: self.library_file.to_string_lossy().to_string(),
        }
    }
}

pub fn load_settings(paths: &Paths) -> AppSettings {
    for candidate in [&paths.config_file, &paths.settings_backup_file] {
        if let Ok(raw) = fs::read_to_string(candidate) {
            match serde_json::from_str::<AppSettings>(&raw) {
                Ok(settings) => return settings,
                Err(err) => {
                    eprintln!("[MoHov] config inválida en {}: {err}", candidate.display());
                }
            }
        }
    }
    AppSettings::default()
}

pub fn save_settings(paths: &Paths, settings: &AppSettings) -> Result<(), String> {
    let raw = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
    write_atomic(&paths.config_file, &raw)?;
    // Copia de respaldo tolerante a fallos.
    let _ = fs::write(&paths.settings_backup_file, &raw);
    Ok(())
}

pub fn load_library(paths: &Paths) -> LibraryData {
    if let Ok(raw) = fs::read_to_string(&paths.library_file) {
        match serde_json::from_str::<LibraryData>(&raw) {
            Ok(mut lib) => {
                if lib.version == 0 {
                    lib.version = 1;
                }
                return lib;
            }
            Err(err) => {
                eprintln!("[MoHov] library.json inválida: {err}");
                let backup = paths.library_file.with_extension("corrupt.json");
                let _ = fs::copy(&paths.library_file, backup);
            }
        }
    }
    LibraryData {
        version: 1,
        ..Default::default()
    }
}

pub fn save_library(paths: &Paths, library: &LibraryData) -> Result<(), String> {
    let raw = serde_json::to_vec(library).map_err(|e| e.to_string())?;
    write_atomic(&paths.library_file, &raw)
}


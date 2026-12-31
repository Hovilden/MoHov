use crate::player::close_mpv;
use libmpv2::events::Event;
use libmpv2::Mpv;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Solo se extrae un fotograma a la vez: cada extracción usa libmpv sin ventana
/// y el resultado queda cacheado en `cache/episode-stills/<episodeId>/still.jpg`.
static EXTRACT_LOCK: Mutex<()> = Mutex::new(());

/// Extrae un fotograma de un punto medio (con variación pseudoaleatoria estable
/// por episodio) usando `vo=image` y `frames=1` de libmpv, sin audio ni ventana.
pub fn extract_mid_frame(
    video: &Path,
    runtime_min: Option<i32>,
    stills_dir: &Path,
    episode_id: &str,
) -> Result<String, String> {
    if !video.is_file() {
        return Err("El archivo del episodio no existe.".into());
    }
    let _guard = EXTRACT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dest_dir = stills_dir.join(episode_id);
    fs::create_dir_all(&dest_dir).map_err(|e| format!("No se pudo crear la carpeta de miniaturas: {e}"))?;
    let tmp_dir = stills_dir.join(format!(".tmp-{}-{}", std::process::id(), episode_id));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("No se pudo preparar la miniatura: {e}"))?;

    let total = runtime_min
        .filter(|m| *m > 0)
        .map(|m| m as f64 * 60.0)
        .unwrap_or(23.0 * 60.0);
    // Punto "aleatorio" dentro de la zona media (42 %–58 %), estable por episodio.
    let seed = episode_id
        .bytes()
        .fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
    let frac = 0.42 + (seed % 17) as f64 / 100.0;
    let first = (total * frac).max(5.0);
    let starts = [first, (total * 0.25).max(3.0), 2.0];

    let mut produced: Option<PathBuf> = None;
    for start in starts {
        let candidate = tmp_dir.join("00000001.jpg");
        let _ = fs::remove_file(&candidate);
        run_mpv_frame(video, &tmp_dir, start);
        if let Ok(meta) = fs::metadata(&candidate) {
            if meta.len() > 500 {
                produced = Some(candidate);
                break;
            }
        }
    }
    let Some(src) = produced else {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err("No se pudo extraer un fotograma del episodio.".into());
    };
    let dest = dest_dir.join("still.jpg");
    let _ = fs::remove_file(&dest);
    if let Err(err) = fs::rename(&src, &dest).or_else(|_| fs::copy(&src, &dest).map(|_| ())) {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(format!("No se pudo guardar la miniatura: {err}"));
    }
    let _ = fs::remove_dir_all(&tmp_dir);
    Ok(dest.to_string_lossy().to_string())
}

fn run_mpv_frame(video: &Path, out_dir: &Path, start: f64) {
    let out = out_dir.to_string_lossy().replace('\\', "/");
    let init = Mpv::with_initializer(|init| {
        init.set_option("config", "no")?;
        init.set_option("load-scripts", "no")?;
        init.set_option("terminal", "no")?;
        init.set_option("vo", "image")?;
        init.set_option("vo-image-format", "jpg")?;
        init.set_option("vo-image-jpeg-quality", "84")?;
        init.set_option("vo-image-outdir", out.as_str())?;
        init.set_option("frames", "1")?;
        init.set_option("hwdec", "no")?;
        init.set_option("audio", "no")?;
        init.set_option("sid", "no")?;
        init.set_option("osd-level", "0")?;
        Ok(())
    });
    let Ok(mpv) = init else { return };
    let file = video.to_string_lossy().replace('\\', "/");
    let start_opt = format!("start={start:.2}");
    if mpv
        .command("loadfile", &[&file, "replace", "-1", &start_opt])
        .is_err()
    {
        close_mpv(mpv);
        return;
    }
    let candidate = out_dir.join("00000001.jpg");
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        match mpv.wait_event(0.25) {
            Some(Ok(Event::EndFile(_))) | Some(Ok(Event::Shutdown)) => break,
            Some(Err(_)) => break,
            _ => {}
        }
        if candidate.is_file() {
            std::thread::sleep(Duration::from_millis(80));
            break;
        }
    }
    close_mpv(mpv);
}

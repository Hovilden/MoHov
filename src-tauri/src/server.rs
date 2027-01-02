use crate::models::{MediaKind, ServerStatus};
use crate::state::AppState;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const MOBILE_HTML: &str = include_str!("../web/mobile.html");
const MAX_CONCURRENT_CONNECTIONS: usize = 48;
static ACTIVE_CONNECTIONS: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct ServerInner {
    stop: Option<Arc<AtomicBool>>,
    join: Option<JoinHandle<()>>,
    port: Option<u16>,
}

/// Control del servidor HTTP local para la app Android y cualquier navegador del Wi-Fi.
#[derive(Default)]
pub struct ServerControl {
    inner: Mutex<ServerInner>,
}

impl ServerControl {
    pub fn new() -> Self {
        Self::default()
    }
}

fn local_ipv4s() -> Vec<String> {
    let mut ips: Vec<String> = Vec::new();
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                if let IpAddr::V4(v4) = addr.ip() {
                    if !v4.is_loopback() && !v4.is_link_local() {
                        ips.push(v4.to_string());
                    }
                }
            }
        }
    }
    if let Ok(host) = std::env::var("COMPUTERNAME") {
        if let Ok(addrs) = (host.as_str(), 0u16).to_socket_addrs() {
            for a in addrs {
                if let IpAddr::V4(v4) = a.ip() {
                    let s = v4.to_string();
                    if !v4.is_loopback() && !v4.is_link_local() && !ips.contains(&s) {
                        ips.push(s);
                    }
                }
            }
        }
    }
    ips
}

fn local_urls(port: u16) -> Vec<String> {
    local_ipv4s().into_iter().map(|ip| format!("http://{ip}:{port}")).collect()
}

pub fn status(state: &AppState) -> ServerStatus {
    let Ok(inner) = state.server.inner.lock() else {
        return ServerStatus::default();
    };
    match inner.port {
        Some(port) => ServerStatus {
            running: true,
            port,
            urls: local_urls(port),
            message: None,
        },
        None => ServerStatus {
            running: false,
            port: 0,
            urls: Vec::new(),
            message: None,
        },
    }
}

pub fn stop(state: &AppState) {
    let (flag, join) = match state.server.inner.lock() {
        Ok(mut inner) => (inner.stop.take(), inner.join.take()),
        Err(_) => (None, None),
    };
    if let Some(flag) = flag {
        flag.store(true, Ordering::SeqCst);
    }
    if let Some(join) = join {
        let _ = join.join();
    }
    if let Ok(mut inner) = state.server.inner.lock() {
        inner.port = None;
    }
}

pub fn start(app: &AppHandle, state: &AppState, port: u16) -> Result<ServerStatus, String> {
    if port < 1024 {
        return Err("Usa un puerto entre 1024 y 65535.".into());
    }
    stop(state);
    let listener = TcpListener::bind(("0.0.0.0", port))
        .map_err(|e| format!("No se pudo abrir el puerto {port}: {e}. Prueba con otro puerto."))?;
    listener.set_nonblocking(true).map_err(|e| format!("No se pudo configurar el servidor: {e}"))?;
    let flag = Arc::new(AtomicBool::new(false));
    let loop_flag = flag.clone();
    let app_handle = app.clone();
    let join = thread::Builder::new()
        .name("mohov-local-server".into())
        .spawn(move || accept_loop(listener, app_handle, loop_flag))
        .map_err(|e| format!("No se pudo iniciar el servidor: {e}"))?;
    {
        let mut inner = state.server.inner.lock().map_err(|_| "Servidor bloqueado".to_string())?;
        inner.stop = Some(flag);
        inner.join = Some(join);
        inner.port = Some(port);
    }
    Ok(status(state))
}

fn accept_loop(listener: TcpListener, app: AppHandle, stop: Arc<AtomicBool>) {
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((mut stream, _peer)) => {
                // Sin Nagle: los bloques grandes de video salen seguidos por Wi-Fi sin
                // esperas de confirmación (antes el streaming por LAN iba a tirones).
                let _ = stream.set_nodelay(true);
                // Límite de conexiones simultáneas: evita acumular hilos si un cliente
                // abre muchas conexiones lentas o colgadas.
                let active = ACTIVE_CONNECTIONS.fetch_add(1, Ordering::SeqCst) + 1;
                if active > MAX_CONCURRENT_CONNECTIONS {
                    ACTIVE_CONNECTIONS.fetch_sub(1, Ordering::SeqCst);
                    let _ = send_text(&mut stream, "GET", 503, "Servidor ocupado, inténtalo de nuevo.");
                    continue;
                }
                let app_handle = app.clone();
                let spawned = thread::Builder::new().name("mohov-http".into()).spawn(move || {
                    let _ = handle_connection(stream, &app_handle);
                    ACTIVE_CONNECTIONS.fetch_sub(1, Ordering::SeqCst);
                });
                if spawned.is_err() {
                    ACTIVE_CONNECTIONS.fetch_sub(1, Ordering::SeqCst);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(25)),
            Err(_) => thread::sleep(Duration::from_millis(60)),
        }
    }
}

fn mime_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref() {
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        Some("mov") => "video/quicktime",
        Some("ts") => "video/mp2t",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("apk") => "application/vnd.android.package-archive",
        Some("html") => "text/html; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn status_reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        204 => "No Content",
        206 => "Partial Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        416 => "Range Not Satisfiable",
        503 => "Service Unavailable",
        500 => "Internal Server Error",
        _ => "OK",
    }
}

fn write_head(stream: &mut TcpStream, code: u16, headers: &[(&str, String)]) -> io::Result<()> {
    let mut head = format!("HTTP/1.1 {code} {}\r\n", status_reason(code));
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("Connection: close\r\n\r\n");
    stream.write_all(head.as_bytes())
}

fn send_bytes(
    stream: &mut TcpStream,
    method: &str,
    code: u16,
    content_type: &str,
    extra: &[(&str, String)],
    body: &[u8],
) -> io::Result<()> {
    let mut headers: Vec<(&str, String)> = vec![
        ("Content-Type", content_type.to_string()),
        ("Content-Length", body.len().to_string()),
        ("Cache-Control", "no-store".to_string()),
    ];
    headers.extend(extra.iter().cloned());
    write_head(stream, code, &headers)?;
    if method != "HEAD" {
        stream.write_all(body)?;
    }
    stream.flush()
}

fn send_json(stream: &mut TcpStream, method: &str, code: u16, body: String) -> io::Result<()> {
    send_bytes(stream, method, code, "application/json; charset=utf-8", &[], body.as_bytes())
}

fn send_text(stream: &mut TcpStream, method: &str, code: u16, body: &str) -> io::Result<()> {
    send_bytes(stream, method, code, "text/plain; charset=utf-8", &[], body.as_bytes())
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&input[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn parse_range(header: &str, total: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    let first = spec.split(',').next()?.trim();
    let (a, b) = first.split_once('-')?;
    if total == 0 {
        return None;
    }
    if a.is_empty() {
        let suffix: u64 = b.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total.saturating_sub(suffix);
        Some((start, total - 1))
    } else {
        let start: u64 = a.parse().ok()?;
        if start >= total {
            return None;
        }
        let end: u64 = if b.is_empty() { total - 1 } else { b.parse::<u64>().ok()?.min(total - 1) };
        if end < start {
            return None;
        }
        Some((start, end))
    }
}

fn handle_connection(mut stream: TcpStream, app: &AppHandle) -> io::Result<()> {
    // El listener es no bloqueante; en Windows el socket aceptado puede heredar ese
    // modo. Sin volver a bloqueante, write_all devuelve WouldBlock en cuanto se llena
    // el búfer de envío y la conexión se cortaba a mitad de una imagen o de un video
    // (el reproductor tenía que reconectar y parecía lento por Wi-Fi).
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(60)));
    let reader_stream = stream.try_clone()?;
    let mut reader = BufReader::new(reader_stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_ascii_uppercase();
    let target = parts.next().unwrap_or("/").to_string();
    let mut content_length = 0usize;
    let mut range_header: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let value = v.trim();
            if key == "content-length" {
                content_length = value.parse::<usize>().unwrap_or(0);
            } else if key == "range" {
                range_header = Some(value.to_string());
            }
        }
    }
    if content_length > 64 * 1024 {
        return send_text(&mut stream, &method, 400, "Solicitud demasiado grande");
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body)?;
    }

    let (raw_path, query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target.as_str(), ""),
    };
    let path = percent_decode(raw_path);
    let is_head = method == "HEAD";

    match (method.as_str(), path.as_str()) {
        ("GET" | "HEAD", "/") => send_bytes(
            &mut stream,
            &method,
            200,
            "text/html; charset=utf-8",
            &[("Cache-Control", "no-cache".into())],
            MOBILE_HTML.as_bytes(),
        ),
        ("GET" | "HEAD", "/api/ping") => {
            let body = json!({"ok": true, "app": "MoHov", "name": "MoHov", "version": env!("CARGO_PKG_VERSION")}).to_string();
            send_json(&mut stream, &method, 200, body)
        }
        ("GET" | "HEAD", "/api/library") => {
            let state = app.state::<AppState>();
            let body = library_json(&state);
            send_json(&mut stream, &method, 200, body)
        }
        ("POST", "/api/progress") => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct ProgressBody {
                media_id: String,
                episode_id: Option<String>,
                label: Option<String>,
                position: f64,
                duration: f64,
            }
            let state = app.state::<AppState>();
            match serde_json::from_slice::<ProgressBody>(&body) {
                Ok(p) => {
                    let label = p.label.unwrap_or_else(|| "MoHov".into());
                    match crate::library::save_progress_for(&state, &p.media_id, p.episode_id.as_deref(), &label, p.position, p.duration) {
                        Ok(_) => {
                            let payload = crate::library::build_payload(&state);
                            crate::library::emit_library(app, &payload);
                            send_json(&mut stream, &method, 200, json!({"ok": true}).to_string())
                        }
                        Err(err) => send_json(&mut stream, &method, 500, json!({"ok": false, "error": err}).to_string()),
                    }
                }
                Err(err) => send_json(&mut stream, &method, 400, json!({"ok": false, "error": err.to_string()}).to_string()),
            }
        }
        ("GET" | "HEAD", "/app.apk") => match apk_path(app) {
            Some(p) => serve_file(
                &mut stream,
                &method,
                &p,
                "application/vnd.android.package-archive",
                "no-store",
                &[("Content-Disposition", "attachment; filename=\"MoHov-android.apk\"".into())],
            ),
            None => send_text(&mut stream, &method, 404, "La app Android no está incluida en esta instalación."),
        },
        ("GET" | "HEAD", p) if p.starts_with("/img/") => {
            let state = app.state::<AppState>();
            // La web móvil pide las miniaturas de episodios con `?gen=1`: si el episodio
            // aún no tiene miniatura, el servidor extrae un fotograma del video (o, si
            // falla, descarga la imagen del proveedor) y la deja en caché temporal.
            let img = if p.starts_with("/img/e/") && query_has_flag(query, "gen") {
                resolve_episode_still(&state, p, true)
            } else {
                resolve_image(&state, p)
            };
            match img {
                Some(img) => serve_file(
                    &mut stream,
                    &method,
                    &img,
                    mime_for(&img),
                    "public, max-age=3600",
                    &[],
                ),
                None => send_text(&mut stream, &method, 404, "Imagen no encontrada"),
            }
        }
        ("GET" | "HEAD", p) if p.starts_with("/stream/") => {
            let state = app.state::<AppState>();
            match resolve_video(&state, p) {
                Some(file) => serve_video(&mut stream, &method, &file, range_header.as_deref()),
                None => send_text(&mut stream, &method, 404, "Video no encontrado"),
            }
        }
        ("GET" | "HEAD", "/favicon.ico") => send_bytes(&mut stream, &method, 204, "image/x-icon", &[], &[]),
        _ => {
            let _ = query;
            if is_head {
                send_text(&mut stream, &method, 404, "No encontrado")
            } else {
                send_text(&mut stream, &method, 404, "No encontrado")
            }
        }
    }
}

fn apk_path(app: &AppHandle) -> Option<PathBuf> {
    if let Ok(dir) = app.path().resource_dir() {
        let p = dir.join("MoHov-android.apk");
        if p.is_file() {
            return Some(p);
        }
    }
    let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources").join("MoHov-android.apk");
    if dev.is_file() {
        return Some(dev);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("MoHov-android.apk");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// `true` si la query contiene `clave=1`, `clave=true` o solo `clave`.
fn query_has_flag(query: &str, key: &str) -> bool {
    query.split('&').any(|part| {
        let (k, v) = match part.split_once('=') {
            Some((k, v)) => (k, v),
            None => (part, "1"),
        };
        k == key && matches!(v, "1" | "true" | "yes")
    })
}

fn resolve_image(state: &AppState, path: &str) -> Option<PathBuf> {
    let rest = path.strip_prefix("/img/")?;
    let (kind, id) = rest.split_once('/')?;
    let id = id.split('/').next().unwrap_or(id);
    match kind {
        "m" | "b" => {
            let lib = state.library.lock().ok()?;
            let item = lib.items.iter().find(|i| i.id == id)?;
            let src = if kind == "m" { item.poster.as_ref() } else { item.backdrop.as_ref().or(item.poster.as_ref()) }?;
            let p = PathBuf::from(src);
            p.is_file().then_some(p)
        }
        "e" => resolve_episode_still(state, path, false),
        _ => None,
    }
}

/// Resuelve la miniatura de un episodio. Si no existe y `allow_generate` está activo,
/// intenta primero extraer un fotograma del video local (caché en `episode-stills`) y,
/// si no puede, descarga la imagen del proveedor como caché temporal. Como último
/// recurso devuelve el póster de la serie.
fn resolve_episode_still(state: &AppState, path: &str, allow_generate: bool) -> Option<PathBuf> {
    let rest = path.strip_prefix("/img/e/")?;
    let id = rest.split('/').next().unwrap_or(rest);
    let found = {
        let lib = state.library.lock().ok()?;
        let mut found = None;
        for item in &lib.items {
            if let Some(ep) = item.episodes.iter().find(|e| e.id == id) {
                found = Some((
                    ep.still.as_ref().map(PathBuf::from).filter(|p| p.is_file()),
                    item.poster.as_ref().map(PathBuf::from).filter(|p| p.is_file()),
                    ep.file_path.clone(),
                    ep.runtime_min,
                ));
                break;
            }
        }
        found
    };
    let (existing, poster, file_path, runtime_min) = found?;
    if let Some(p) = existing {
        return Some(p);
    }
    if allow_generate {
        let mut generated: Option<String> = None;
        if let Some(file) = file_path.filter(|p| Path::new(p).is_file()) {
            if let Ok(out) = crate::stills::extract_mid_frame(
                Path::new(&file),
                runtime_min,
                &state.paths.episode_stills_dir,
                id,
            ) {
                generated = Some(out);
            }
        }
        if generated.is_none() {
            // Respaldo: imagen del proveedor (Cinemeta/Metahub o TVmaze) como caché temporal.
            let item = state.library.lock().ok().and_then(|lib| {
                lib.items
                    .iter()
                    .find(|i| i.episodes.iter().any(|e| e.id == id))
                    .cloned()
            });
            if let Some(item) = item {
                if let Some(ep) = item.episodes.iter().find(|e| e.id == id) {
                    generated = crate::metadata::download_provider_episode_still(
                        &state.paths.episode_cache_file,
                        &state.paths.episode_stills_dir,
                        &item,
                        ep.season,
                        ep.episode,
                        id,
                    );
                }
            }
        }
        if let Some(out) = generated {
            if let Ok(mut lib) = state.library.lock() {
                let item_id = lib
                    .items
                    .iter()
                    .find(|i| i.episodes.iter().any(|e| e.id == id))
                    .map(|i| i.id.clone());
                if let Some(item_id) = item_id {
                    if let Some(it) = lib.items.iter_mut().find(|i| i.id == item_id) {
                        if let Some(e) = it.episodes.iter_mut().find(|e| e.id == id) {
                            e.still = Some(out.clone());
                        }
                    }
                    let _ = crate::config::save_library(&state.paths, &lib);
                }
            }
            let p = PathBuf::from(out);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    poster
}

fn resolve_video(state: &AppState, path: &str) -> Option<PathBuf> {
    let rest = path.strip_prefix("/stream/")?;
    let (kind, id) = rest.split_once('/')?;
    let id = id.split('/').next().unwrap_or(id);
    let lib = state.library.lock().ok()?;
    match kind {
        "m" => {
            let item = lib.items.iter().find(|i| i.id == id && i.kind == MediaKind::Movie)?;
            let p = PathBuf::from(item.file_path.as_ref()?);
            p.is_file().then_some(p)
        }
        "e" => {
            for item in &lib.items {
                if let Some(ep) = item.episodes.iter().find(|e| e.id == id) {
                    let p = PathBuf::from(ep.file_path.as_ref()?);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

/// Copia hasta `length` bytes en bloques grandes (256 KiB). Con `TCP_NODELAY` y
/// bloques amplios el streaming por Wi-Fi aprovecha todo el ancho de banda disponible
/// (el `io::copy` de 8 KiB con Nagle iba lento y a tirones en LAN).
fn copy_stream(reader: &mut impl Read, writer: &mut impl Write, mut remaining: u64) -> io::Result<()> {
    let mut buf = vec![0u8; 256 * 1024];
    while remaining > 0 {
        let want = remaining.min(buf.len() as u64) as usize;
        let n = reader.read(&mut buf[..want])?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        remaining -= n as u64;
    }
    Ok(())
}

/// Sirve un archivo estático en streaming (sin cargarlo entero en memoria).
fn serve_file(
    stream: &mut TcpStream,
    method: &str,
    file: &Path,
    content_type: &str,
    cache_control: &str,
    extra: &[(&str, String)],
) -> io::Result<()> {
    let mut f = File::open(file)?;
    let len = f.metadata()?.len();
    let mut headers: Vec<(&str, String)> = vec![
        ("Content-Type", content_type.to_string()),
        ("Content-Length", len.to_string()),
        ("Cache-Control", cache_control.to_string()),
    ];
    headers.extend(extra.iter().cloned());
    write_head(stream, 200, &headers)?;
    if method != "HEAD" && len > 0 {
        copy_stream(&mut f, stream, len)?;
    }
    stream.flush()
}

fn serve_video(stream: &mut TcpStream, method: &str, file: &Path, range_header: Option<&str>) -> io::Result<()> {
    let mut f = File::open(file)?;
    let total = f.metadata()?.len();
    let mime = mime_for(file);
    let range = match range_header {
        Some(h) => match parse_range(h, total) {
            Some(r) => Some(r),
            None => {
                let headers = vec![
                    ("Content-Type", mime.to_string()),
                    ("Content-Range", format!("bytes */{total}")),
                    ("Accept-Ranges", "bytes".into()),
                    ("Content-Length", "0".into()),
                ];
                write_head(stream, 416, &headers)?;
                return stream.flush();
            }
        },
        None => None,
    };
    let (start, end) = range.unwrap_or((0, total.saturating_sub(1)));
    let length = if total == 0 { 0 } else { end - start + 1 };
    let code = if range.is_some() { 206 } else { 200 };
    let mut headers: Vec<(&str, String)> = vec![
        ("Content-Type", mime.to_string()),
        ("Accept-Ranges", "bytes".into()),
        ("Content-Length", length.to_string()),
        ("Cache-Control", "no-store".into()),
    ];
    if range.is_some() {
        headers.push(("Content-Range", format!("bytes {start}-{end}/{total}")));
    }
    write_head(stream, code, &headers)?;
    if method != "HEAD" && length > 0 {
        f.seek(SeekFrom::Start(start))?;
        copy_stream(&mut f, stream, length)?;
    }
    stream.flush()
}

fn opt_url(path: &Option<String>, fallback: String) -> String {
    match path {
        Some(p) if Path::new(p).is_file() => fallback,
        _ => fallback,
    }
}

/// Construye el catálogo que consume la app Android / web móvil.
fn library_json(state: &AppState) -> String {
    let lib = state.library.lock().map(|l| l.clone()).unwrap_or_default();
    let mut movies: Vec<Value> = Vec::new();
    let mut series: Vec<Value> = Vec::new();
    for item in &lib.items {
        let poster = opt_url(&item.poster, format!("/img/m/{}", item.id));
        let backdrop = opt_url(&item.backdrop, format!("/img/b/{}", item.id));
        match item.kind {
            MediaKind::Movie => {
                movies.push(json!({
                    "id": item.id,
                    "kind": "movie",
                    "title": item.title,
                    "year": item.year,
                    "rating": item.rating,
                    "overview": item.overview,
                    "runtimeMin": item.runtime_min,
                    "genres": item.genres,
                    "poster": poster,
                    "backdrop": backdrop,
                    "file": format!("/stream/m/{}", item.id),
                }));
            }
            MediaKind::Series => {
                let mut seasons: BTreeMap<i32, Vec<Value>> = BTreeMap::new();
                for ep in &item.episodes {
                    let path_ok = ep.file_path.as_ref().map(|p| Path::new(p).is_file()).unwrap_or(false);
                    if !path_ok {
                        continue;
                    }
                    seasons.entry(ep.season).or_default().push(json!({
                        "id": ep.id,
                        "season": ep.season,
                        "episode": ep.episode,
                        "title": ep.title,
                        "overview": ep.overview,
                        "runtimeMin": ep.runtime_min,
                        "still": format!("/img/e/{}", ep.id),
                        "file": format!("/stream/e/{}", ep.id),
                    }));
                }
                let season_list: Vec<Value> = seasons
                    .into_iter()
                    .map(|(season, episodes)| json!({"season": season, "episodes": episodes}))
                    .collect();
                series.push(json!({
                    "id": item.id,
                    "kind": "series",
                    "title": item.title,
                    "year": item.year,
                    "rating": item.rating,
                    "overview": item.overview,
                    "genres": item.genres,
                    "poster": poster,
                    "backdrop": backdrop,
                    "seasons": season_list,
                }));
            }
        }
    }
    let progress: Vec<Value> = lib
        .progress
        .values()
        .map(|p| {
            json!({
                "mediaId": p.media_id,
                "episodeId": p.episode_id,
                "label": p.label,
                "position": p.position,
                "duration": p.duration,
                "finished": p.finished,
                "hiddenFromContinue": p.hidden_from_continue,
                "updatedAt": p.updated_at,
            })
        })
        .collect();
    json!({
        "movies": movies,
        "series": series,
        "progress": progress,
        "version": env!("CARGO_PKG_VERSION"),
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_http_ranges() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range("bytes=500-", 1000), Some((500, 999)));
        assert_eq!(parse_range("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=0-5000", 1000), Some((0, 999)));
        assert_eq!(parse_range("bytes=1000-", 1000), None);
        assert_eq!(parse_range("bytes=500-100", 1000), None);
        assert_eq!(parse_range("nope", 1000), None);
    }

    #[test]
    fn decodes_percent_encoding() {
        assert_eq!(percent_decode("/stream/e/ep_abc"), "/stream/e/ep_abc");
        assert_eq!(percent_decode("/a%20b"), "/a b");
    }

    #[test]
    fn serves_large_file_completely() {
        use std::io::Read as _;
        let dir = std::env::temp_dir().join(format!("mohov_srv_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.jpg");
        let data: Vec<u8> = (0..900_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, &data).unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let p2 = path.clone();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.set_nodelay(true);
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf).unwrap();
            serve_file(&mut stream, "GET", &p2, "image/jpeg", "public, max-age=3600", &[]).map_err(|e| e.to_string())
        });
        let mut client = TcpStream::connect(addr).unwrap();
        client.write_all(b"GET /img HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut resp = Vec::new();
        client.read_to_end(&mut resp).unwrap();
        let r = server.join().unwrap();
        let sep = resp.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let body = &resp[sep + 4..];
        println!("serve_file result: {:?}, body len: {}, expected: {}", r, body.len(), data.len());
        assert_eq!(body.len(), data.len());
        assert_eq!(body, &data[..]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_still_generation_flag() {
        assert!(query_has_flag("gen=1", "gen"));
        assert!(query_has_flag("foo=bar&gen=true", "gen"));
        assert!(query_has_flag("gen", "gen"));
        assert!(!query_has_flag("", "gen"));
        assert!(!query_has_flag("gen=0", "gen"));
        assert!(!query_has_flag("other=1", "gen"));
        assert!(!query_has_flag("xgen=1", "gen"));
    }
}

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let mpv_dir = manifest.join("vendor").join("mpv");

    // libmpv se enlaza contra la biblioteca de importación generada desde libmpv-2.dll.
    #[cfg(windows)]
    {
        println!("cargo:rustc-link-search=native={}", mpv_dir.display());
        println!("cargo:rerun-if-changed={}", mpv_dir.join("mpv.lib").display());
        println!("cargo:rerun-if-changed={}", mpv_dir.join("libmpv-2.dll").display());

        // Copiar la DLL junto al ejecutable compilado (dev, tests y release) para que
        // el cargador de Windows la encuentre al arrancar desde target/<perfil>/.
        if let Ok(out_dir) = std::env::var("OUT_DIR") {
            let out = PathBuf::from(out_dir);
            // OUT_DIR = target/<perfil>/build/<crate>-<hash>/out
            if let Some(profile_dir) = out.ancestors().nth(3) {
                let runtime = mpv_dir.join("libmpv-2.dll");
                let dest = profile_dir.join("libmpv-2.dll");
                if runtime.is_file() {
                    let needs_copy = match (std::fs::metadata(&runtime), std::fs::metadata(&dest)) {
                        (Ok(src), Ok(dst)) => src.len() != dst.len(),
                        (Ok(_), Err(_)) => true,
                        _ => false,
                    };
                    if needs_copy {
                        if let Err(err) = std::fs::copy(&runtime, &dest) {
                            println!("cargo:warning=No se pudo copiar libmpv-2.dll: {err}");
                        }
                    }
                }
            }
        }
    }

    // Copiar la app Android (si existe) junto al ejecutable para que el servidor local
    // pueda ofrecerla en /app.apk también en desarrollo.
    let apk = manifest.join("resources").join("MoHov-android.apk");
    println!("cargo:rerun-if-changed={}", apk.display());
    if let Ok(out_dir) = std::env::var("OUT_DIR") {
        let out = PathBuf::from(out_dir);
        if let Some(profile_dir) = out.ancestors().nth(3) {
            let dest = profile_dir.join("MoHov-android.apk");
            if apk.is_file() {
                let needs_copy = match (std::fs::metadata(&apk), std::fs::metadata(&dest)) {
                    (Ok(src), Ok(dst)) => src.len() != dst.len(),
                    (Ok(_), Err(_)) => true,
                    _ => false,
                };
                if needs_copy {
                    if let Err(err) = std::fs::copy(&apk, &dest) {
                        println!("cargo:warning=No se pudo copiar MoHov-android.apk: {err}");
                    }
                }
            }
        }
    }

    tauri_build::build();
}

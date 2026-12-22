//! Los extras de Vortexine's OS que eran bash, un módulo y un binario por comando. Bajan con `curl` y usan los mismos
//! programas, archivos, textos y códigos de salida que tenían.
//!
//! - [`mods`]: mods de Minecraft desde Modrinth (`bin/vortex-mods`).
//! - [`onedrive`]: OneDrive como una carpeta más, con rclone (`bin/vortex-onedrive`).

pub mod mods;
pub mod onedrive;

use std::io::Write;

/// Los argumentos del programa, como texto.
pub fn argumentos() -> Vec<String> {
    std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

/// Escribe en la salida de una sola vez; si quien lee ya cerró (`| head`), no pasa nada.
pub fn decir(texto: &str) {
    let mut s = std::io::stdout().lock();
    let _ = s.write_all(texto.as_bytes()).and_then(|()| s.flush());
}

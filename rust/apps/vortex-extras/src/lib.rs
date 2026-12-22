//! Los extras de Vortexine's OS que eran bash, un módulo y un binario por comando. Bajan con `curl` y usan los mismos
//! programas, archivos, textos y códigos de salida que tenían.
//!
//! - [`mods`]: mods de Minecraft desde Modrinth (`bin/vortex-mods`).
//! - [`onedrive`]: OneDrive como una carpeta más, con rclone (`bin/vortex-onedrive`).
//! - [`otaku`]: el modo otaku (`bin/vortex-otaku`).

pub mod mods;
pub mod onedrive;
pub mod otaku;

/// Los argumentos del programa, como texto.
pub fn argumentos() -> Vec<String> {
    std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

pub use vortex_escritorio::decir;

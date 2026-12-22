//! Los ayudantes del shell que eran scripts de Python (`shell/src/**/*.py`), en un solo binario. Cada orden recibe los
//! mismos argumentos y escribe lo mismo que su script:
//!
//! ```text
//! vortex-shell-rs [--src DIR] updater [--state-dir DIR] [--delay | --save-notified VERSIÓN]
//! vortex-shell-rs             musica DIR metronomo BPM COMPÁS [FIGURA] | DIR parar | afinador
//! vortex-shell-rs [--src DIR] apptheme list | apply … | undo ID… | customize ID | reset ID
//! vortex-shell-rs             temas CARPETA_SISTEMA CARPETA_TUYA CACHÉ
//! vortex-shell-rs             ddg BÚSQUEDA
//! ```
//!
//! `--src` es la carpeta `src` del shell que llama (los scripts la sacaban de dónde estaban ellos); sin ella, la del
//! paquete: /usr/share/serpantinum/src.

pub mod apptheme;
pub mod ddg;
pub mod musica;
pub mod sistema;
pub mod temas;
pub mod updater;

use std::io::Write;
use std::path::PathBuf;

const USO: &str = "uso: vortex-shell-rs [--src DIR] updater | musica | apptheme | temas | ddg …";

/// Escribe en la salida y la vacía. Falso si quien leía ya cerró.
pub fn decir(texto: &str) -> bool {
    let mut s = std::io::stdout().lock();
    s.write_all(texto.as_bytes()).and_then(|()| s.flush()).is_ok()
}

pub fn principal(args: &[String]) -> i32 {
    let (src, args) = match args {
        [a, dir, resto @ ..] if a == "--src" => (PathBuf::from(dir), resto),
        _ => (PathBuf::from("/usr/share/serpantinum/src"), args),
    };
    let resto = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("updater") => updater::orden(&src, resto),
        Some("musica") => musica::orden(resto),
        Some("apptheme") => apptheme::orden(&src, resto),
        Some("temas") => temas::orden(resto),
        Some("ddg") => ddg::orden(resto),
        _ => {
            eprintln!("{USO}");
            2
        }
    }
}

//! `vortex-codify`: el editor de código de Vortexine's.
//!
//!     vortex-codify                 abre la ventana
//!     vortex-codify CARPETA         abre esa carpeta
//!     vortex-codify ARCHIVO         abre ese archivo (y su carpeta)
//!     vortex-codify --bloques       empieza en la pestaña de bloques
//!     vortex-codify --version

mod arranque;
mod puente;

use std::path::PathBuf;

/// Los QML: VORTEX_CODIFY_QML, los del repo (al compilar desde aquí) o /usr/share/vortex-codify.
fn carpeta_qml() -> Option<PathBuf> {
    let repo = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/qml"));
    std::env::var_os("VORTEX_CODIFY_QML")
        .map(PathBuf::from)
        .into_iter()
        .chain([repo, PathBuf::from("/usr/share/vortex-codify/qml")])
        .find(|q| q.join("Main.qml").is_file())
}

/// Donde están el resaltado de Vex y el tema de Codify (`org.kde.syntax-highlighting/…`). Instalado van
/// en /usr/share (ahí ya los encuentra KSyntaxHighlighting); desde el repo hay que decirle dónde.
fn datos_del_repo() -> Option<PathBuf> {
    let d = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../datos"));
    d.join("org.kde.syntax-highlighting/syntax/vex.xml")
        .is_file()
        .then_some(d)
}

fn main() {
    cxx_qt::init_crate!(vortex_codify_qt);
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("Vortex Codify {}", vortex_codify::VERSION);
        return;
    }
    let abrir = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .map(|a| {
            std::fs::canonicalize(a)
                .unwrap_or_else(|_| PathBuf::from(a))
                .to_string_lossy()
                .into_owned()
        })
        .unwrap_or_default();
    let datos = datos_del_repo()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(qml) = carpeta_qml() else {
        eprintln!("Vortex Codify no está instalado del todo: no encuentro su interfaz.");
        std::process::exit(1);
    };
    let prueba = std::env::var_os("VORTEX_CODIFY_PRUEBA").is_some();
    let bloques = args.iter().any(|a| a == "--bloques");
    let codigo = arranque::ffi::vortex_codify_correr(
        &qml.join("Main.qml").to_string_lossy(),
        &abrir,
        &datos,
        prueba,
        bloques,
    );
    std::process::exit(codigo);
}

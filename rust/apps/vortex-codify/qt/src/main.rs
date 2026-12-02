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

/// ¿Es el Codify instalado (/usr/bin/vortex-codify)? Entonces usa sus QML y su resaltado de /usr/share y no
/// los del repo donde se compiló: si el repo cambia después (git pull sin reinstalar), no cuadrarían.
fn instalado() -> bool {
    std::env::current_exe().is_ok_and(|e| e.starts_with("/usr"))
}

/// Los QML: VORTEX_CODIFY_QML, los instalados (si este es el instalado), los del repo o los instalados.
fn carpeta_qml() -> Option<PathBuf> {
    let sistema = PathBuf::from("/usr/share/vortex-codify/qml");
    let repo = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/qml"));
    let orden = if instalado() {
        [sistema, repo]
    } else {
        [repo, sistema]
    };
    std::env::var_os("VORTEX_CODIFY_QML")
        .map(PathBuf::from)
        .into_iter()
        .chain(orden)
        .find(|q| q.join("Main.qml").is_file())
}

/// Donde están el resaltado de Vex y el tema de Codify (`org.kde.syntax-highlighting/…`). Instalado van
/// en /usr/share (ahí ya los encuentra KSyntaxHighlighting); desde el repo hay que decirle dónde.
fn datos_del_repo() -> Option<PathBuf> {
    if instalado() {
        return None;
    }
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

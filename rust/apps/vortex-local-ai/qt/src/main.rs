//! `vortex-local-ai-rs`: Vortexine's Local AI. El lanzador `vortex-local-ai` (paquete vortex-local-ai) ejecuta
//! este binario.
//!
//! Sus QML viven en `qt/qml` y el paquete vortex-rust los instala en `/usr/share/vortex-local-ai-rs/qml`.

mod arranque;
mod boveda;
mod chat;
mod colores;
mod comun;
mod general;
mod lista;
mod modelos;
mod nube;

use std::path::PathBuf;
use vortex_local_ai::instancia;

/// Los QML: VORTEX_LOCAL_AI_QML, los que trae el repo (al compilar desde aquí) o /usr/share/vortex-local-ai-rs/qml.
fn carpeta_qml() -> Option<PathBuf> {
    let repo = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/qml"));
    std::env::var_os("VORTEX_LOCAL_AI_QML")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .into_iter()
        .chain([repo, PathBuf::from("/usr/share/vortex-local-ai-rs/qml")])
        .find(|q| q.join("Main.qml").is_file())
}

fn main() {
    cxx_qt::init_crate!(vortex_local_ai_qt);
    if std::env::args().any(|a| a == "--version") {
        println!("{} {} (Rust)", vortex_local_ai::NOMBRE, vortex_local_ai::VERSION);
        return;
    }
    // Si ya hay una abierta (de Rust o de Python), que se muestre esa y salir: una sola ventana por persona.
    if instancia::avisar_a_la_abierta(&instancia::ruta(&instancia::nombre())) {
        return;
    }
    let Some(qml) = carpeta_qml() else {
        eprintln!("Vortexine's Local AI no está instalada del todo: instálala con «vortex actualizar».");
        std::process::exit(1);
    };
    let _ = vortex_core::registro::iniciar("vortex-local-ai-rs");
    // Solo para `tests/interfaz.rs`: un guion de JavaScript que maneja la ventana (cpp/prueba.h).
    let guion = std::env::var("VORTEX_LOCAL_AI_PRUEBA").unwrap_or_default();
    let codigo = arranque::ffi::vortex_local_ai_correr(&qml.join("Main.qml").to_string_lossy(), &guion);
    std::process::exit(codigo);
}

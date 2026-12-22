//! `vortex-camera-rs`: Vortexine's Camera. El lanzador `vortex-camera` (que deja «vortex camara instalar»)
//! ejecuta este binario.
//!
//! Sus QML viven en `qt/qml` y el paquete vortex-rust los instala en `/usr/share/vortex-camera-rs/qml`.

mod arranque;
mod colores;
mod puente;

use std::path::PathBuf;
use vortex_camera::instancia;

/// Los QML: VORTEX_CAMERA_QML, los que trae el repo (al compilar desde aquí) o /usr/share/vortex-camera-rs/qml.
fn carpeta_qml() -> Option<PathBuf> {
    let repo = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/qml"));
    std::env::var_os("VORTEX_CAMERA_QML")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .into_iter()
        .chain([repo, PathBuf::from("/usr/share/vortex-camera-rs/qml")])
        .find(|q| q.join("Main.qml").is_file())
}

fn main() {
    cxx_qt::init_crate!(vortex_camera_qt);
    if std::env::args().any(|a| a == "--version") {
        println!("{} {} (Rust)", vortex_camera::NOMBRE, vortex_camera::VERSION);
        return;
    }
    // Si ya hay una abierta que se muestre esa y salir: dos ventanas abrirían dos
    // veces cada cámara.
    if instancia::avisar_a_la_abierta(&instancia::ruta(&instancia::nombre())) {
        return;
    }
    let Some(qml) = carpeta_qml() else {
        eprintln!("Vortexine's Camera no está instalada del todo: instálala con «vortex camara instalar».");
        std::process::exit(1);
    };
    let _ = vortex_core::registro::iniciar("vortex-camera-rs");
    let prueba = std::env::var_os("VORTEX_CAMERA_PRUEBA").is_some();
    let codigo = arranque::ffi::vortex_camera_correr(&qml.join("Main.qml").to_string_lossy(), prueba);
    std::process::exit(codigo);
}

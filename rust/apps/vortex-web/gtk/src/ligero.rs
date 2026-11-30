//! El modo ligero en cada página: YouTube en H.264 (`h264.js`). El otro pedazo, el filtro de avisos de
//! cookies, chats y videos pegados, lo pone la ventana junto con el de anuncios.
//!
//! H.264 solo vale la pena si la tarjeta de video lo decodifica (VA-API, NVDEC o V4L2): así el procesador
//! descansa. Sin eso no se fuerza: en una PC sin decodificador por hardware el video H.264 de WebKit
//! puede sonar sin verse (pasó en la VM), y VP9 por software funciona bien.

use gtk::{gio, glib};
use std::cell::Cell;

thread_local! {
    static H264: webkit6::UserScript = webkit6::UserScript::new(
        include_str!("h264.js"),
        webkit6::UserContentInjectedFrames::AllFrames,
        webkit6::UserScriptInjectionTime::Start,
        &[
            "https://youtube.com/*",
            "https://*.youtube.com/*",
            "https://*.youtube-nocookie.com/*",
        ],
        &[],
    );
    static POR_HARDWARE: Cell<bool> = const { Cell::new(false) };
}

/// Los decodificadores de H.264 por hardware de GStreamer (solo se registran si funcionan).
const DECODIFICADORES: [&str; 5] = [
    "vah264dec",
    "nvh264dec",
    "vaapih264dec",
    "v4l2slh264dec",
    "v4l2h264dec",
];

/// ¿La tarjeta de video decodifica H.264? (`false` hasta que se sepa)
pub fn h264_por_hardware() -> bool {
    POR_HARDWARE.with(Cell::get)
}

/// Pregunta a GStreamer, en otro hilo, si hay decodificador de H.264 por hardware; luego llama a `listo`.
pub fn revisar_hardware(listo: impl FnOnce(bool) + 'static) {
    glib::MainContext::default().spawn_local(async move {
        let si = gio::spawn_blocking(|| {
            DECODIFICADORES.iter().any(|d| {
                std::process::Command::new("gst-inspect-1.0")
                    .args(["--exists", d])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success())
            })
        })
        .await
        .unwrap_or(false);
        POR_HARDWARE.with(|c| c.set(si));
        listo(si);
    });
}

/// Pone o quita el script de H.264 (vale desde la siguiente carga de la página).
pub fn aplicar(ucm: &webkit6::UserContentManager, si: bool) {
    H264.with(|s| {
        ucm.remove_script(s);
        if si && h264_por_hardware() {
            ucm.add_script(s);
        }
    });
}

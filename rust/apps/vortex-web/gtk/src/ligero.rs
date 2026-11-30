//! El modo ligero en cada página: YouTube en H.264 (`h264.js`). El otro pedazo, el filtro de avisos de
//! cookies, chats y videos pegados, lo pone la ventana junto con el de anuncios.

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
}

/// Pone o quita el script de H.264 (vale desde la siguiente carga de la página).
pub fn aplicar(ucm: &webkit6::UserContentManager, si: bool) {
    H264.with(|s| {
        ucm.remove_script(s);
        if si {
            ucm.add_script(s);
        }
    });
}

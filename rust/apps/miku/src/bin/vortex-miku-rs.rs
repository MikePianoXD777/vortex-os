//! `vortex-miku-rs`: el comando `vortex-miku` (avatar, estado, modelo, voz, ia, cámara, compañera, habla-sola,
//! grabar, sentir…). `/usr/bin/vortex-miku` solo ejecuta este binario. `natural` y `elevenlabs` se le pasan a Python.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(vortex_miku::cli::principal(&args));
}

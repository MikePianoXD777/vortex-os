//! `vortex-disco-rs`: `bin/vortex-disco` ejecuta este binario.

fn main() {
    std::process::exit(vortex_juegos::disco::principal(
        &vortex_juegos::comun::argumentos(),
    ));
}

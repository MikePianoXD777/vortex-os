//! `vortex-clips-rs`: `bin/vortex-clips` ejecuta este binario.

fn main() {
    std::process::exit(vortex_juegos::clips::principal(
        &vortex_juegos::comun::argumentos(),
    ));
}

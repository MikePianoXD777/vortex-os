//! `vortex-partida-rs`: `bin/vortex-partida` ejecuta este binario.

fn main() {
    std::process::exit(vortex_juegos::partida::principal(
        &vortex_juegos::comun::argumentos(),
    ));
}

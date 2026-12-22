//! `vortex-guardados-rs`: `bin/vortex-guardados` ejecuta este binario.

fn main() {
    std::process::exit(vortex_juegos::guardados::principal(
        &vortex_juegos::comun::argumentos(),
    ));
}

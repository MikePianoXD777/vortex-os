//! `vortex-otaku-rs`: lo ejecuta `bin/vortex-otaku`.

fn main() {
    std::process::exit(vortex_extras::otaku::principal(&vortex_extras::argumentos()));
}

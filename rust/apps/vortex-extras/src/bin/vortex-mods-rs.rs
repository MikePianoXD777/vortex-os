//! `vortex-mods-rs`: lo ejecuta `bin/vortex-mods`.

fn main() {
    std::process::exit(vortex_extras::mods::principal(&vortex_extras::argumentos()));
}

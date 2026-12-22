//! `vortex-onedrive-rs`: lo ejecuta `bin/vortex-onedrive`.

fn main() {
    std::process::exit(vortex_extras::onedrive::principal(&vortex_extras::argumentos()));
}

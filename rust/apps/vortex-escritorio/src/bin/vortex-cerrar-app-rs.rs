//! `vortex-cerrar-app-rs`: lo ejecuta `bin/vortex-cerrar-app`.

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    std::process::exit(vortex_escritorio::cerrar_app::principal(&args));
}

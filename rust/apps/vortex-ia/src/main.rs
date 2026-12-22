//! `vortex-ia-rs`: la IA local. `bin/vortex-ia` ejecuta este binario.

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    std::process::exit(vortex_ia::principal(&args));
}

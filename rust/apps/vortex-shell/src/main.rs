//! `vortex-shell-rs`: los ayudantes del shell (QML y bash de `shell/`). Ver `lib.rs`.

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    std::process::exit(vortex_shell::principal(&args));
}

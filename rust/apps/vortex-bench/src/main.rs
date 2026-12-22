//! `vortex-bench-rs`: el medidor de ligereza. `bin/vortex-bench` (y «vortex bench») ejecuta este binario.

use serde_json::{Map, Value};
use vortex_bench::*;

fn leer(ruta: &str) -> Result<Map<String, Value>, String> {
    let t = std::fs::read_to_string(ruta).map_err(|e| e.to_string())?;
    serde_json::from_str(&t).map_err(|e| e.to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{AYUDA}");
        return;
    }
    if args.first().map(String::as_str) == Some("--comparar") {
        if args.len() != 3 {
            eprintln!("uso: vortex-bench --comparar ANTES.json DESPUES.json");
            std::process::exit(1);
        }
        match (leer(&args[1]), leer(&args[2])) {
            (Ok(a), Ok(b)) => print!("{}", comparar(&a, &b)),
            (Err(e), _) | (_, Err(e)) => {
                eprintln!("vortex-bench: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let (datos, orden) = separar_detalles(medir());
    let solo_json = args.iter().any(|a| a == "--json");
    if solo_json {
        // Solo JSON en stdout, para poder redirigirlo o pasarlo a jq.
        println!("{}", json_python(&datos, &orden));
    } else {
        print!("{}", mostrar(&datos, &orden));
    }
    if args.iter().any(|a| a == "--guardar") {
        let dir = carpeta();
        let _ = std::fs::create_dir_all(&dir);
        let distro = datos
            .iter()
            .find(|(k, _)| k == "distro")
            .map(|(_, v)| texto(v))
            .unwrap_or_default();
        let archivo = dir.join(nombre_guardado(&distro));
        if let Err(e) = std::fs::write(&archivo, json_python(&datos, &orden)) {
            eprintln!("vortex-bench: {e}");
            std::process::exit(1);
        }
        let aviso = format!("\nGuardado en {}", archivo.display());
        if solo_json {
            eprintln!("{aviso}");
        } else {
            println!("{aviso}");
        }
    }
}

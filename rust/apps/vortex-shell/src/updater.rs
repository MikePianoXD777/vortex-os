//! `updater.py`: si hay una versión nueva de Serpantinum en GitHub. Si el shell lo instaló un paquete (hay un archivo
//! `package-managed` junto a `src`), no se consulta nada.

use crate::decir;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use vortex_core::json::{dumps, flotante, obj, solo_ascii, v};

const VERSION_TXT: &str = "https://raw.githubusercontent.com/ilyamiro/serpantinum/master/version.txt";
const VERSION_DE_FABRICA: &str = "2.0.0";

/// Lo que sigue a una opción (`--state-dir DIR`).
fn valor<'a>(args: &'a [String], opcion: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| a == opcion)?;
    args.get(i + 1).map(String::as_str)
}

fn ahora() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Los números de una versión, para compararlas.
fn numeros(version: &str) -> Vec<u128> {
    let n: Vec<u128> = Regex::new("[0-9]+")
        .unwrap()
        .find_iter(version)
        .map(|m| m.as_str().parse().unwrap_or(u128::MAX))
        .collect();
    if n.is_empty() { vec![0] } else { n }
}

fn version_local(estado: &Path) -> String {
    std::fs::read_to_string(estado.join("version"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.strip_prefix("SERPANTINUM_VERSION="))
        .map(|r| r.trim().trim_matches('"').trim_matches('\''))
        .find(|r| !r.is_empty())
        .unwrap_or(VERSION_DE_FABRICA)
        .to_string()
}

fn version_en_github() -> Option<String> {
    let mut c = Command::new("curl");
    c.args(["-fsSL", "--max-time", "5", "-A", "updater-script", VERSION_TXT])
        .stdin(Stdio::null());
    let o = vortex_core::procesos::correr(&mut c, Duration::from_secs(8))?;
    let t = String::from_utf8(o.stdout).ok()?;
    o.status.success().then(|| t.trim().to_string())
}

/// Milisegundos que faltan para que pase una hora desde la última consulta.
fn espera_ms(estado: &Path) -> i64 {
    std::fs::read_to_string(estado.join("last_check"))
        .ok()
        .and_then(|t| t.trim().parse::<f64>().ok())
        .map(|antes| (3600.0 - (ahora() - antes)).max(0.0) * 1000.0)
        .filter(|ms| ms.is_finite())
        .map_or(0, |ms| ms as i64)
}

pub fn orden(src: &Path, args: &[String]) -> i32 {
    let estado = valor(args, "--state-dir").map_or_else(
        || vortex_core::rutas::home().join(".local/state/serpantinum"),
        PathBuf::from,
    );
    let trae = |x: &str| args.iter().any(|a| a == x);
    if trae("--save-notified") {
        if let Some(version) = valor(args, "--save-notified") {
            let _ = std::fs::create_dir_all(&estado);
            let _ = std::fs::write(estado.join("last_notified"), version);
        }
        return 0;
    }
    if trae("--delay") {
        decir(&format!("{}\n", espera_ms(&estado)));
        return 0;
    }
    let _ = std::fs::create_dir_all(&estado);
    let _ = std::fs::write(estado.join("last_check"), flotante(ahora()));
    let local = version_local(&estado);
    // El archivo está junto a la carpeta `src`, con los enlaces ya resueltos (como el realpath del script).
    let src = std::fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
    let de_paquete = src.parent().is_some_and(|p| p.join("package-managed").is_file());
    let remota = if de_paquete { None } else { version_en_github() }.unwrap_or_else(|| local.clone());
    let avisada = std::fs::read_to_string(estado.join("last_notified")).unwrap_or_default();
    let salida = obj([
        ("local", v(local.clone())),
        ("remote", v(remota.clone())),
        ("has_update", v(numeros(&remota) > numeros(&local))),
        ("last_notified", v(avisada.trim())),
    ]);
    decir(&(solo_ascii(&dumps(&salida, None)) + "\n"));
    0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn versiones() {
        assert!(numeros("2.10.0") > numeros("2.9.9"));
        assert!(numeros("v2.0.0-1") > numeros("2.0.0"));
        assert_eq!(numeros("nada"), [0]);
    }
}

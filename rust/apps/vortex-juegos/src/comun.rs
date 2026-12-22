//! Lo que comparten las cuatro órdenes: variables de entorno, lanzar programas y escribir.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Con qué nombre salen los avisos.
pub const APP: &str = "Vortexine's OS";

pub fn argumentos() -> Vec<String> {
    std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

/// `${NOMBRE:-fabrica}`: una variable vacía cuenta como que no está.
pub fn var(nombre: &str, fabrica: &str) -> String {
    match std::env::var_os(nombre) {
        Some(v) if !v.is_empty() => v.to_string_lossy().into_owned(),
        _ => fabrica.to_string(),
    }
}

pub fn ruta_var(nombre: &str) -> Option<PathBuf> {
    std::env::var_os(nombre)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Un número entero del entorno; si no se entiende, el de fábrica.
pub fn numero_var(nombre: &str, fabrica: i64) -> i64 {
    var(nombre, "").trim().parse().unwrap_or(fabrica)
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// `~/.local/state/vortex`
pub fn estado() -> PathBuf {
    ruta_var("XDG_STATE_HOME")
        .unwrap_or_else(|| home().join(".local/state"))
        .join("vortex")
}

/// Vídeos/Clips, donde guarda `vortex-clips`.
pub fn carpeta_clips() -> PathBuf {
    salida("xdg-user-dir", &["VIDEOS"])
        .filter(|(bien, _)| *bien)
        .map_or_else(|| home().join("Videos"), |(_, t)| PathBuf::from(t))
        .join("Clips")
}

/// `command -v`
pub fn existe(programa: &str) -> bool {
    vortex_core::procesos::cual(programa).is_some()
}

/// Un programa sin entrada ni salidas y con las señales como siempre (el servicio de los clips las bloquea).
pub fn orden(programa: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(programa);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    crate::sis::sin_mascara(&mut c);
    c
}

/// `$(programa args 2>/dev/null)` con límite de tiempo: si salió bien y lo que escribió, sin los saltos de línea
/// del final. Nada si no arrancó o si se pasó del límite.
pub fn salida_con(programa: &str, args: &[&str], limite: Duration) -> Option<(bool, String)> {
    let o = vortex_core::procesos::correr(orden(programa).args(args), limite)?;
    let mut t = String::from_utf8_lossy(&o.stdout).into_owned();
    t.truncate(t.trim_end_matches('\n').len());
    Some((o.status.success(), t))
}

pub fn salida(programa: &str, args: &[&str]) -> Option<(bool, String)> {
    salida_con(programa, args, Duration::from_secs(10))
}

/// `(programa args >/dev/null 2>&1 &)`: lo lanza y no lo espera.
pub fn aparte(programa: &str, args: &[&str]) {
    let _ = orden(programa).args(args).spawn();
}

/// Sigue en otro proceso de este mismo binario, para no detener a quien llamó (el `( … ) &` de bash).
pub fn seguir_aparte(args: &[&str], entrada: Stdio) {
    if let Ok(yo) = std::env::current_exe() {
        let _ = orden(yo).args(args).stdin(entrada).spawn();
    }
}

/// notify-send con los argumentos dados; devuelve el botón que se pulsó (vacío si no hubo).
pub fn avisar(args: &[&str]) -> String {
    let o = orden("notify-send")
        .args(["-a", APP])
        .args(args)
        .stdout(Stdio::piped())
        .output();
    o.map(|o| {
        String::from_utf8_lossy(&o.stdout)
            .trim_end_matches('\n')
            .to_string()
    })
    .unwrap_or_default()
}

/// Escribe de una vez; si quien lee ya cerró (`| grep -q .`), no pasa nada.
pub fn decir(texto: &str) {
    let mut s = std::io::stdout().lock();
    let _ = s.write_all(texto.as_bytes()).and_then(|()| s.flush());
}

/// Lo mismo, por la salida de errores.
pub fn quejarse(texto: &str) {
    let _ = std::io::stderr()
        .lock()
        .write_all(format!("{texto}\n").as_bytes());
}

/// El texto de un archivo, sin los saltos de línea del final (`$(cat archivo 2>/dev/null)`).
pub fn leer(ruta: &Path) -> String {
    let mut t = String::from_utf8_lossy(&std::fs::read(ruta).unwrap_or_default()).into_owned();
    t.truncate(t.trim_end_matches('\n').len());
    t
}

/// `[[ -s archivo ]]`
pub fn con_algo(ruta: &Path) -> bool {
    ruta.metadata().is_ok_and(|m| m.len() > 0)
}

pub fn solo_digitos(t: &str) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
}

/// Segundos desde 1970.
pub fn ahora() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

/// `find ARCHIVO -mmin -MINUTOS`: existe y cambió hace menos de esos minutos.
pub fn cambio_hace_menos(ruta: &Path, minutos: i64) -> bool {
    let Ok(m) = ruta.symlink_metadata().and_then(|m| m.modified()) else {
        return false;
    };
    let limite = Duration::from_secs(u64::try_from(minutos).unwrap_or(0) * 60);
    SystemTime::now().duration_since(m).map_or(true, |d| d < limite)
}

/// Los nombres de una carpeta, ordenados y sin los ocultos (el `carpeta/*` de bash).
pub fn nombres(carpeta: &Path) -> Vec<OsString> {
    let mut v: Vec<OsString> = std::fs::read_dir(carpeta)
        .map(|d| d.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default();
    v.retain(|n| !n.as_encoded_bytes().starts_with(b"."));
    v.sort();
    v
}

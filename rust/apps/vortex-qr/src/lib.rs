//! «Pasar al cel» (Vortex 2.7) sin su ventana: el servidor que da un solo archivo, el .zip cuando son varios, el
//! cortafuegos y la acción de Thunar. La ventana con el QR está en `qt/`.
//!
//! El enlace lleva una clave al azar, solo funciona mientras la ventana está abierta (15 min como máximo) y solo da
//! ese archivo.

pub mod servidor;
pub mod thunar;
pub mod zip;

use std::io::Read;
use std::net::UdpSocket;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use vortex_core::procesos::cual;

/// Los que se abren en el cortafuegos (ufw).
pub const PUERTOS: std::ops::RangeInclusive<u16> = 1760..=1764;

/// La carpeta de configuración de la persona (~/.config).
pub fn configuracion() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map_or_else(|| vortex_core::rutas::home().join(".config"), PathBuf::from)
}

/// Donde se arma el .zip mientras se pasa: `~/.cache/vortex-qr`, en el disco. No va en `/tmp` porque ahí todo vive en
/// la RAM y unos videos no caben. De paso borra lo que dejó una vez que se cerró a la fuerza (más de un día).
pub fn carpeta_de_trabajo() -> std::io::Result<PathBuf> {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map_or_else(|| vortex_core::rutas::home().join(".cache"), PathBuf::from)
        .join("vortex-qr");
    std::fs::create_dir_all(&cache)?;
    let viejo = std::time::Duration::from_secs(24 * 3600);
    for e in std::fs::read_dir(&cache)?.flatten() {
        let pasado = e.metadata().and_then(|m| m.modified());
        if pasado.is_ok_and(|t| t.elapsed().is_ok_and(|d| d > viejo)) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    Ok(cache)
}

pub fn aviso(titulo: &str, cuerpo: &str) {
    let _ = Command::new("notify-send")
        .args(["-a", "Vortexine's OS", "-i", "phone", titulo, cuerpo])
        .output();
    eprintln!("{titulo}: {cuerpo}");
}

/// La IP con la que este equipo sale a su red. El UDP no manda nada: solo elige la ruta.
pub fn ip_local() -> Option<String> {
    if let Ok(ip) = std::env::var("VORTEX_QR_IP")
        && !ip.is_empty()
    {
        return Some(ip);
    }
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("1.1.1.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback()).then(|| ip.to_string())
}

/// Con ufw prendido, los puertos se abren una sola vez (pide la contraseña).
pub fn abrir_cortafuegos() {
    let marca = configuracion().join("vortex/qr-ufw");
    if marca.exists() || cual("ufw").is_none() {
        return;
    }
    let bien = |c: &mut Command| c.stdout(Stdio::null()).status().is_ok_and(|s| s.success());
    if !bien(Command::new("systemctl").args(["is-active", "--quiet", "ufw"])) {
        return;
    }
    let regla = format!("{}:{}/tcp", PUERTOS.start(), PUERTOS.end());
    if bien(
        Command::new("pkexec")
            .args(["ufw", "allow", &regla])
            .stderr(Stdio::null()),
    ) {
        let _ = marca.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(marca, "");
    }
}

/// 16 letras al azar para el enlace (`secrets.token_urlsafe(12)`: 96 bits).
pub fn clave() -> std::io::Result<String> {
    const LETRAS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| LETRAS[usize::from(x & 63)] as char).collect())
}

pub fn tam_legible(bytes: u64) -> String {
    let mut n = bytes as f64;
    for unidad in ["B", "KB", "MB"] {
        if n < 1024.0 {
            return format!("{n:.0} {unidad}");
        }
        n /= 1024.0;
    }
    format!("{n:.1} GB")
}

/// Los argumentos que existen.
pub fn existentes(args: &[std::ffi::OsString]) -> Vec<PathBuf> {
    args.iter().map(PathBuf::from).filter(|p| p.exists()).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tamanos() {
        let t = |n| tam_legible(n);
        assert_eq!(
            [
                t(0),
                t(1023),
                t(1024),
                t(300_000),
                t(5 << 20),
                t(3 << 30),
                t(3 << 40)
            ],
            ["0 B", "1023 B", "1 KB", "293 KB", "5 MB", "3.0 GB", "3072.0 GB"]
        );
    }

    #[test]
    fn claves_distintas_que_sirven_en_un_enlace() {
        let (a, b) = (clave().unwrap(), clave().unwrap());
        assert_ne!(a, b);
        assert!(a.len() == 16 && a.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)));
    }
}

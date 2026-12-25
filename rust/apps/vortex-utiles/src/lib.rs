//! vortex-utiles (4.6): lo útil de cada día, sin nada corriendo de fondo. Cada parte corre cuando hace falta (un
//! temporizador o una vigilancia de carpeta de systemd, un atajo o un clic) y se cierra:
//!
//! - `descargas`: lo que bajas se ordena solo en Descargas (Imágenes, Videos, Música, Documentos, Instaladores,
//!   Comprimidos). La llama `vortex-descargas.path` cuando cambia la carpeta.
//! - `convertir FORMATO ARCHIVOS…` y `acciones`: «Convertir» en el clic derecho de Thunar.
//! - `instantanea crear|estado|quedarme` (root): un snapshot de btrfs antes de cada `vortex actualizar`, con una
//!   entrada en el menú de arranque para volver a como estaba.
//! - `cierres`: avisa cuando una app se cierra de golpe y ofrece un reporte. La llama `vortex-cierres.path`.
//! - `firmware`: una vez al mes revisa si hay firmware nuevo (fwupd) y avisa.
//! - `salida`: Super+Shift+B pasa el sonido a la siguiente salida (bocinas, audífonos…) y avisa cuál quedó.
//! - `wifi-qr`: el QR de tu Wi-Fi para conectar el cel sin escribir la contraseña.
//! - `pegar-limpio`: Super+Shift+V pega el portapapeles sin formato, sin espacios raros y sin rastreadores en los
//!   enlaces.
//! - `dns on|off|estado` (root para cambiarlo): el DNS que bloquea anuncios.
//! - `conteo enviar|estado|apagar|prender`: cuántas PCs usan Vortexine's, de forma anónima (ver `conteo.rs`).
//! - `swap estado|hace-falta|poner|encender|apagar` (5.1.8; root para cambiarlo): memoria de respaldo en disco,
//!   después de zram, para que la PC no se congele cuando se acaba la RAM.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub mod cierres;
pub mod conteo;
pub mod convertir;
pub mod descargas;
pub mod dns;
pub mod firmware;
pub mod instantanea;
pub mod pegar;
pub mod reimagined_activar;
pub mod salida;
pub mod semana;
pub mod swap;
pub mod wifi;

pub const APP: &str = "Vortexine's OS";

const USO: &str = "uso: vortex-utiles descargas | convertir png|jpg|webp|mp3|pdf ARCHIVOS… | acciones |
       instantanea crear|estado|quedarme | cierres | firmware [ver] | wifi-qr | pegar-limpio | salida | dns on|off|estado | conteo [enviar|estado|apagar|prender]
       | swap estado|hace-falta|poner|encender|apagar";

/// Un aviso de escritorio. Con acciones (clave, texto) espera a que la persona elija una y devuelve su clave
/// (o "" si lo cerró).
pub fn avisar(icono: &str, titulo: &str, cuerpo: &str, acciones: &[(&str, &str)]) -> String {
    let mut c = Command::new("notify-send");
    c.args(["-a", APP, "-i", icono]);
    for (clave, texto) in acciones {
        c.arg("-A").arg(format!("{clave}={texto}"));
    }
    c.arg(titulo)
        .arg(cuerpo)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    c.output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Lo que imprime un programa, solo si terminó bien.
pub fn salida(programa: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(programa)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Corre un programa y dice si terminó bien (sin mostrar nada).
pub fn correr(programa: &str, args: &[&str]) -> bool {
    Command::new(programa)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Si un programa está en el PATH.
pub fn existe(programa: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(programa).is_file()))
}

/// Lanza un programa aparte (se queda aunque este termine).
pub fn lanzar(programa: &str, args: &[&str]) {
    let _ = Command::new("setsid")
        .arg("-f")
        .arg(programa)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Un nombre libre junto a `p`: «foto.png», «foto (2).png», «foto (3).png»…
pub fn sin_choque(p: PathBuf) -> PathBuf {
    if !p.exists() && p.symlink_metadata().is_err() {
        return p;
    }
    let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|c| c.symlink_metadata().is_err())
        .unwrap_or(p)
}

pub fn principal(args: &[String]) -> i32 {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["descargas"] => descargas::principal(),
        ["convertir", formato, archivos @ ..] => convertir::principal(formato, archivos),
        ["acciones"] => convertir::poner_acciones(),
        ["instantanea", sub] => instantanea::principal(sub),
        ["cierres"] => cierres::principal(),
        ["firmware"] => firmware::principal(false),
        ["firmware", "ver"] => firmware::principal(true),
        ["wifi-qr"] => wifi::principal(),
        ["pegar-limpio"] => pegar::principal(),
        ["salida"] => salida::principal(),
        ["dns", sub] => dns::principal(sub),
        ["reimagined", resto @ ..] => reimagined_activar::principal(resto),
        ["conteo", resto @ ..] => conteo::principal(resto),
        ["swap", sub] => swap::principal(sub),
        _ => {
            eprintln!("{USO}");
            2
        }
    }
}

//! Descargas ordenadas (4.6): lo que bajas se acomoda solo en carpetas dentro de Descargas. La vigilancia de la
//! carpeta es de systemd (`vortex-descargas.path`): esto corre cuando algo cambia y se cierra.
//!
//! Espera a que cada archivo lleve [`ESPERA`] sin cambiar: así no se mueve una descarga a medias (Firefox deja un
//! archivo vacío con el nombre final y otro `.part`) ni el archivo que acabas de abrir desde el navegador.
//! Solo el primer nivel de Descargas; las carpetas, los ocultos y lo que no reconoce se quedan donde están.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use crate::{avisar, sin_choque};

/// Cuánto tiempo sin cambios antes de mover un archivo.
pub const ESPERA: Duration = Duration::from_secs(120);
/// Cuánto se queda esperando, como mucho, a que se terminen de bajar las cosas.
const ESPERA_MAXIMA: Duration = Duration::from_secs(30 * 60);

const IMAGENES: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "avif", "bmp", "svg", "tif", "tiff", "jfif",
];
const VIDEOS: &[&str] = &[
    "mp4", "mkv", "webm", "mov", "avi", "m4v", "wmv", "flv", "3gp", "mpg", "mpeg",
];
const MUSICA: &[&str] = &[
    "mp3", "flac", "ogg", "opus", "wav", "m4a", "aac", "wma", "mid", "midi",
];
const DOCUMENTOS: &[&str] = &[
    "pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp",
    "epub",
];
const INSTALADORES: &[&str] = &[
    "exe",
    "msi",
    "deb",
    "rpm",
    "appimage",
    "apk",
    "xapk",
    "flatpakref",
    "pkg",
    "dmg",
    "iso",
    "img",
    "jar",
];
const COMPRIMIDOS: &[&str] = &["zip", "rar", "7z", "tar", "gz", "tgz", "xz", "zst", "bz2"];
/// Descargas a medias de los navegadores y de qBittorrent.
const A_MEDIAS: &[&str] = &["part", "crdownload", "download", "opdownload", "tmp", "!qb"];

/// La carpeta (dentro de Descargas) que le toca a un archivo, o `None` si se queda donde está.
pub fn categoria(p: &Path) -> Option<&'static str> {
    let ext = p.extension()?.to_str()?.to_ascii_lowercase();
    let en = |lista: &[&str]| lista.contains(&ext.as_str());
    [
        ("Imágenes", IMAGENES),
        ("Videos", VIDEOS),
        ("Música", MUSICA),
        ("Documentos", DOCUMENTOS),
        ("Instaladores", INSTALADORES),
        ("Comprimidos", COMPRIMIDOS),
    ]
    .into_iter()
    .find(|(_, lista)| en(lista))
    .map(|(c, _)| c)
}

/// Lo que pasó en una vuelta: qué se movió (de, a) y cuánto falta para que lo pendiente esté listo.
#[derive(Debug, Default, PartialEq)]
pub struct Vuelta {
    pub movidos: Vec<(PathBuf, PathBuf)>,
    pub falta: Option<Duration>,
}

/// Una vuelta por la carpeta: mueve lo que llegó desde `desde` y ya lleva `espera` sin cambiar.
///
/// «Llegó» es el ctime (cuándo cambió su entrada en la carpeta): lo que ya estaba en Descargas al encender esto se
/// queda donde lo tenías; lo que bajas o mueves ahí después sí se ordena.
pub fn ordenar(dir: &Path, ahora: SystemTime, espera: Duration, desde: SystemTime) -> Vuelta {
    let mut v = Vuelta::default();
    let Ok(es) = fs::read_dir(dir) else { return v };
    let mut pendiente = |d: Duration| v.falta = Some(v.falta.map_or(d, |f| f.min(d)));
    let mut mover = Vec::new();
    for e in es.flatten() {
        let p = e.path();
        let nombre = e.file_name().to_string_lossy().into_owned();
        // Los ocultos, el reporte de «Algo no funciona» (que dice dónde quedó) y lo que no es un archivo normal.
        if nombre.starts_with('.') || nombre.starts_with("Reporte Vortexine") {
            continue;
        }
        let Ok(m) = fs::symlink_metadata(&p) else { continue };
        if !m.is_file() {
            continue;
        }
        let Some(cat) = categoria(&p) else { continue };
        let llego = SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(m.ctime()).unwrap_or(0));
        if llego < desde {
            continue;
        }
        // Firefox: «video.mp4» vacío mientras baja «video.mp4.part».
        let a_medias = A_MEDIAS
            .iter()
            .any(|x| dir.join(format!("{nombre}.{x}")).exists());
        if a_medias || m.len() == 0 {
            pendiente(espera);
            continue;
        }
        let edad = m
            .modified()
            .ok()
            .and_then(|t| ahora.duration_since(t).ok())
            .unwrap_or_default();
        if edad < espera {
            pendiente(espera - edad);
            continue;
        }
        mover.push((p, cat, nombre));
    }
    for (p, cat, nombre) in mover {
        let carpeta = dir.join(cat);
        if fs::create_dir_all(&carpeta).is_err() {
            continue;
        }
        let destino = sin_choque(carpeta.join(&nombre));
        if fs::rename(&p, &destino).is_ok() {
            v.movidos.push((p, destino));
        }
    }
    v
}

pub fn principal() -> i32 {
    let home = vortex_core::rutas::home();
    let config_vortex = vortex_core::rutas::config();
    if config_vortex.join("descargas-sin-ordenar").exists() {
        return 0;
    }
    let config = config_vortex
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join(".config"));
    let Some(dir) = vortex_limpieza::carpeta_descargas(&home, &config) else {
        return 0;
    };
    // Desde cuándo se ordena: la primera vez que corre (lo de antes se queda como estaba).
    let estado = vortex_core::rutas::estado();
    let desde_f = estado.join("descargas-ordenadas-desde");
    let desde = match fs::read_to_string(&desde_f)
        .ok()
        .and_then(|t| t.trim().parse::<u64>().ok())
    {
        Some(s) => SystemTime::UNIX_EPOCH + Duration::from_secs(s),
        None => {
            let ahora = SystemTime::now();
            let s = ahora
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let _ = fs::create_dir_all(&estado);
            let _ = fs::write(&desde_f, s.to_string());
            // Lo que llegó justo antes (lo que despertó a la vigilancia) sí cuenta.
            ahora - Duration::from_secs(10)
        }
    };
    let inicio = SystemTime::now();
    let mut movidos = Vec::new();
    loop {
        let v = ordenar(&dir, SystemTime::now(), ESPERA, desde);
        movidos.extend(v.movidos);
        let Some(falta) = v.falta else { break };
        if inicio.elapsed().unwrap_or_default() > ESPERA_MAXIMA {
            break;
        }
        sleep(falta.max(Duration::from_secs(3)) + Duration::from_secs(1));
    }
    // La primera vez se dice, para que nadie busque su archivo donde ya no está.
    let marca = vortex_core::rutas::estado().join("descargas-ordenadas-avisado");
    if let Some((_, destino)) = movidos.first()
        && !marca.exists()
    {
        if let Some(d) = marca.parent() {
            let _ = fs::create_dir_all(d);
        }
        let _ = fs::write(&marca, "");
        let donde = destino
            .strip_prefix(&dir)
            .map(|r| r.display().to_string())
            .unwrap_or_default();
        avisar(
            "folder-download",
            "Tus descargas se ordenan solas",
            &format!(
                "Quedó en Descargas/{donde}. Las fotos van a Imágenes, los PDF a Documentos, los instaladores a \
                 Instaladores… Para apagarlo: «vortex descargas-ordenadas off»."
            ),
            &[],
        );
    }
    for (de, a) in &movidos {
        println!("{} → {}", de.display(), a.display());
    }
    0
}

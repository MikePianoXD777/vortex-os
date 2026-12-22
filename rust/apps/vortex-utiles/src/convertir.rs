//! «Convertir» en el clic derecho de Thunar (4.6): imágenes a PNG, JPG o WebP (magick), audio y video a MP3
//! (ffmpeg) y varios PDF en uno (pdfunite). El original se queda; lo nuevo sale junto, con otro nombre si choca.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{avisar, sin_choque};

/// El lugar nuevo de `origen` con la extensión `ext`.
pub fn destino(origen: &Path, ext: &str) -> PathBuf {
    sin_choque(origen.with_extension(ext))
}

fn ok(c: &mut Command) -> bool {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c.status().is_ok_and(|s| s.success())
}

/// Convierte un archivo; devuelve el nuevo.
pub fn convertir_uno(formato: &str, origen: &Path) -> Option<PathBuf> {
    let nuevo = destino(origen, formato);
    let hecho = match formato {
        // El JPG no tiene transparencia: lo transparente queda blanco (no negro).
        "jpg" => ok(Command::new("magick")
            .arg(origen)
            .args(["-background", "white", "-flatten", "-quality", "90"])
            .arg(&nuevo)),
        "webp" => ok(Command::new("magick")
            .arg(origen)
            .args(["-quality", "85"])
            .arg(&nuevo)),
        // [0]: de un GIF animado o un TIFF de varias páginas, la primera.
        "png" => ok(Command::new("magick")
            .arg(format!("{}[0]", origen.display()))
            .arg(&nuevo)),
        "mp3" => ok(Command::new("ffmpeg")
            .args(["-nostdin", "-loglevel", "error", "-i"])
            .arg(origen)
            .args(["-vn", "-codec:a", "libmp3lame", "-q:a", "2"])
            .arg(&nuevo)),
        _ => false,
    };
    if hecho && nuevo.exists() {
        Some(nuevo)
    } else {
        let _ = fs::remove_file(&nuevo);
        None
    }
}

/// Junta varios PDF en «Unidos.pdf» (junto al primero), en orden por nombre.
pub fn unir_pdf(archivos: &[PathBuf]) -> Option<PathBuf> {
    let mut lista: Vec<&PathBuf> = archivos.iter().collect();
    lista.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    let dir = lista.first()?.parent()?;
    let nuevo = sin_choque(dir.join("Unidos.pdf"));
    ok(Command::new("pdfunite").args(&lista).arg(&nuevo)).then_some(nuevo)
}

pub fn principal(formato: &str, archivos: &[&str]) -> i32 {
    let archivos: Vec<PathBuf> = archivos
        .iter()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect();
    if archivos.is_empty() {
        eprintln!("vortex-utiles convertir: no hay archivos");
        return 2;
    }
    let nombre = formato.to_uppercase();
    if formato == "pdf" {
        if archivos.len() < 2 {
            avisar("application-pdf", "Unir PDF", "Elige dos PDF o más.", &[]);
            return 1;
        }
        return match unir_pdf(&archivos) {
            Some(n) => {
                avisar(
                    "application-pdf",
                    "PDF unidos",
                    &format!("Quedaron en «{}».", nombre_de(&n)),
                    &[],
                );
                0
            }
            None => {
                avisar(
                    "dialog-error",
                    "No pude unir los PDF",
                    "Alguno está dañado o protegido.",
                    &[],
                );
                1
            }
        };
    }
    // Lo que ya está en ese formato se queda igual (sin una copia idéntica al lado).
    let mismo = |p: &PathBuf| {
        let e = p
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        e == formato || (formato == "jpg" && e == "jpeg")
    };
    let archivos: Vec<PathBuf> = archivos.into_iter().filter(|p| !mismo(p)).collect();
    if archivos.is_empty() {
        avisar(
            "emblem-ok-symbolic",
            &format!("Ya están en {nombre}"),
            "No hubo nada que convertir.",
            &[],
        );
        return 0;
    }
    let (mut bien, mut mal) = (Vec::new(), Vec::new());
    for a in &archivos {
        match convertir_uno(formato, a) {
            Some(n) => bien.push(n),
            None => mal.push(nombre_de(a)),
        }
    }
    match (bien.as_slice(), mal.is_empty()) {
        ([uno], true) => avisar(
            "emblem-ok-symbolic",
            &format!("Listo: {nombre}"),
            &format!("«{}»", nombre_de(uno)),
            &[],
        ),
        (_, true) => avisar(
            "emblem-ok-symbolic",
            &format!("Listo: {} a {nombre}", bien.len()),
            "Quedaron junto a los originales.",
            &[],
        ),
        _ => avisar(
            "dialog-warning",
            &format!("No pude convertir {} a {nombre}", mal.len()),
            &mal.join(", "),
            &[],
        ),
    };
    i32::from(!mal.is_empty())
}

fn nombre_de(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Las acciones de Thunar: (id, nombre, comando, condiciones, patrones).
const ACCIONES: &[(&str, &str, &str, &str, &str)] = &[
    ("vortex-convertir-png", "A PNG", "png", "<image-files/>", IMAGEN),
    ("vortex-convertir-jpg", "A JPG", "jpg", "<image-files/>", IMAGEN),
    (
        "vortex-convertir-webp",
        "A WebP (más ligero)",
        "webp",
        "<image-files/>",
        IMAGEN,
    ),
    (
        "vortex-convertir-mp3",
        "A MP3 (solo el audio)",
        "mp3",
        "<audio-files/><video-files/>",
        "*",
    ),
    (
        "vortex-unir-pdf",
        "Unir los PDF en uno",
        "pdf",
        "<other-files/>",
        "*.pdf;*.PDF",
    ),
];
const IMAGEN: &str = "*.png;*.jpg;*.jpeg;*.webp;*.heic;*.heif;*.avif;*.bmp;*.gif;*.tif;*.tiff;*.jfif;\
*.PNG;*.JPG;*.JPEG;*.WEBP;*.HEIC;*.HEIF;*.AVIF;*.BMP;*.GIF;*.TIF;*.TIFF";

/// `uca.xml` con las acciones de «Convertir» que falten (sin tocar las tuyas), o `None` si no hace falta
/// cambiar nada o no es un uca.xml que entendamos.
pub fn con_acciones(xml: &str) -> Option<String> {
    let i = xml.rfind("</actions>")?;
    let nuevas: String = ACCIONES
        .iter()
        .filter(|(id, ..)| !xml.contains(&format!("<unique-id>{id}</unique-id>")))
        .map(|(id, nombre, formato, condiciones, patrones)| {
            format!(
                "<action>\n\t<icon>document-save-as</icon>\n\t<name>{nombre}</name>\n\t<submenu>Convertir</submenu>\n\
                 \t<unique-id>{id}</unique-id>\n\t<command>vortex-utiles convertir {formato} %F</command>\n\
                 \t<description>Vortexine's: el original se queda</description>\n\t<range></range>\n\
                 \t<patterns>{patrones}</patterns>\n\t{condiciones}\n</action>\n"
            )
        })
        .collect();
    (!nuevas.is_empty()).then(|| format!("{}{nuevas}{}", &xml[..i], &xml[i..]))
}

/// Pone las acciones en `~/.config/Thunar/uca.xml` (lo corre `vortex` al iniciar sesión y al actualizar).
pub fn poner_acciones() -> i32 {
    let uca = vortex_core::rutas::config()
        .parent()
        .map(|c| c.join("Thunar/uca.xml"))
        .unwrap_or_default();
    // Si no se entiende no se toca: reemplazarlo borraría las acciones que la persona puso en Thunar.
    let Ok(mut xml) = vortex_core::config::leer_para_editar(&uca) else {
        return 1;
    };
    if xml.is_empty() {
        xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<actions>\n</actions>\n".to_string();
    }
    if let Some(nuevo) = con_acciones(&xml) {
        if let Some(d) = uca.parent() {
            let _ = fs::create_dir_all(d);
        }
        if vortex_core::config::escribir_seguro(&uca, nuevo).is_err() {
            return 1;
        }
    }
    0
}

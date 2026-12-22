//! El snapshot de antes de actualizar (4.6). `vortex actualizar` corre `sudo vortex-utiles instantanea crear` antes
//! de tocar paquetes: una copia instantánea de btrfs del sistema (no de tu carpeta personal, que es otro
//! subvolumen) y una entrada en el menú de arranque «Vortexine's OS (antes de actualizar)», con su propio kernel.
//! Si la actualización rompe algo, eliges esa entrada al prender y entras a tu sistema como estaba. Desde ahí,
//! `vortex volver-atras` (`instantanea quedarme`) lo deja así para siempre.
//!
//! Solo con btrfs y systemd-boot (lo que instala Vortexine's); si no, no hace nada. Se guarda una sola (la de la
//! última actualización): al principio no ocupa nada, y luego solo lo que cambió.

use std::fs;
use std::path::{Path, PathBuf};

use crate::{avisar, correr, salida};

/// El subvolumen del snapshot y el que guarda el sistema roto al volver atrás.
pub const SUBVOL: &str = "@vortex-antes";
pub const ROTO: &str = "@vortex-roto";
/// La entrada del menú. Sin `default` en loader.conf, systemd-boot arranca la primera: primero van las que tienen
/// `sort-key` y luego las demás por nombre comparado como versión, de mayor a menor. «-» es menor que cualquier
/// letra o número, así que esta queda al final y nunca es la que arranca sola (probado en la VM con `bootctl list`
/// y reiniciando; «0-» y «zz-» quedaban primero, y bootctl ignora los nombres que empiezan con «~»).
pub const ENTRADA: &str = "-vortex-antes.conf";
/// Las de las primeras pruebas (nunca salieron): si están, se borran.
const ENTRADAS_VIEJAS: [&str; 2] = ["0-vortex-antes.conf", "zz-vortex-antes.conf"];
/// La carpeta (en la partición de arranque) con el kernel de antes.
pub const CARPETA: &str = "vortex-antes";
const MONTAJE: &str = "/run/vortex-instantanea";
const EFIVAR_ELEGIDA: &str =
    "/sys/firmware/efi/efivars/LoaderEntrySelected-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f";

/// `/etc/fstab` del snapshot: la línea de `/` monta `subvol` (y pierde `subvolid`, que sería el de antes).
pub fn fstab_con_subvol(fstab: &str, subvol: &str) -> String {
    let mut out = String::new();
    for l in fstab.lines() {
        let campos: Vec<&str> = l.split_whitespace().collect();
        if !l.trim_start().starts_with('#') && campos.len() >= 4 && campos[1] == "/" && campos[2] == "btrfs" {
            let opciones = con_subvol(campos[3], subvol);
            let mut nuevos: Vec<&str> = campos.clone();
            nuevos[3] = &opciones;
            out.push_str(&nuevos.join(" "));
        } else {
            out.push_str(l);
        }
        out.push('\n');
    }
    out
}

/// Una lista de opciones de montaje separadas por comas con `subvol=/NOMBRE` en vez del que tenía.
fn con_subvol(opciones: &str, subvol: &str) -> String {
    let mut v: Vec<String> = opciones
        .split(',')
        .filter(|o| !o.is_empty() && !o.starts_with("subvol=") && !o.starts_with("subvolid="))
        .map(str::to_string)
        .collect();
    v.insert(0, format!("subvol=/{subvol}"));
    v.join(",")
}

/// Las opciones del kernel con `rootflags` apuntando a `subvol`.
pub fn opciones_con_subvol(opciones: &str, subvol: &str) -> String {
    let mut puesto = false;
    let mut v: Vec<String> = opciones
        .split_whitespace()
        .map(|t| match t.strip_prefix("rootflags=") {
            Some(f) => {
                puesto = true;
                format!("rootflags={}", con_subvol(f, subvol))
            }
            None => t.to_string(),
        })
        .collect();
    if !puesto {
        v.push(format!("rootflags=subvol=/{subvol}"));
    }
    v.join(" ")
}

/// El subvolumen en las opciones de montaje («subvol=/@» → «@»).
pub fn subvol_de(opciones: &str) -> Option<String> {
    opciones
        .split(',')
        .find_map(|o| o.strip_prefix("subvol="))
        .map(|s| s.trim_start_matches('/').to_string())
}

/// Una entrada de systemd-boot leída: (clave, valor) en orden.
pub fn leer_entrada(texto: &str) -> Vec<(String, String)> {
    texto
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| {
            let l = l.trim();
            let (k, v) = l.split_once(char::is_whitespace)?;
            Some((k.to_string(), v.trim().to_string()))
        })
        .collect()
}

/// La entrada del snapshot a partir de la de siempre: su título, el kernel y los initrd copiados a
/// `/vortex-antes/` y las opciones con el subvolumen del snapshot. Sin `sort-key`, `version` ni `machine-id`,
/// para que quede al final del menú.
pub fn entrada_snapshot(original: &[(String, String)], titulo: &str) -> String {
    let mut out = format!("title {titulo}\n");
    for (k, v) in original {
        match k.as_str() {
            "linux" | "initrd" => {
                let base = v.rsplit('/').next().unwrap_or(v);
                out.push_str(&format!("{k} /{CARPETA}/{base}\n"));
            }
            "options" => out.push_str(&format!("options {}\n", opciones_con_subvol(v, SUBVOL))),
            "devicetree" | "architecture" => out.push_str(&format!("{k} {v}\n")),
            _ => {}
        }
    }
    out
}

/// La raíz: (dispositivo, subvolumen).
fn raiz() -> Option<(String, String)> {
    let s = salida("findmnt", &["-no", "FSTYPE,SOURCE,OPTIONS", "/"])?;
    let mut c = s.split_whitespace();
    if c.next()? != "btrfs" {
        return None;
    }
    let fuente = c.next()?;
    let dev = fuente.split('[').next()?.to_string();
    let subvol = subvol_de(c.next()?)?;
    Some((dev, subvol))
}

fn ruta_boot() -> Option<PathBuf> {
    let b = salida("bootctl", &["--print-boot-path"])?;
    let b = PathBuf::from(b.trim());
    b.join("loader/entries").is_dir().then_some(b)
}

/// La entrada con la que arrancó la PC (la variable de systemd-boot), o la primera que no sea nuestra.
fn entrada_actual(entradas: &Path) -> Option<PathBuf> {
    if let Ok(b) = fs::read(EFIVAR_ELEGIDA)
        && b.len() > 4
    {
        let u: Vec<u16> = b[4..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let id = String::from_utf16_lossy(&u).trim_end_matches('\0').to_string();
        for p in [entradas.join(&id), entradas.join(format!("{id}.conf"))] {
            if p.is_file() && !id.contains("vortex-antes") {
                return Some(p);
            }
        }
    }
    let mut todas: Vec<PathBuf> = fs::read_dir(entradas)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            n.ends_with(".conf") && !n.contains("vortex-antes") && !n.contains("fallback")
        })
        .collect();
    todas.sort();
    todas.pop()
}

fn soy_root() -> bool {
    salida("id", &["-u"]).is_some_and(|u| u.trim() == "0")
}

fn montar_arriba(dev: &str) -> bool {
    let _ = fs::create_dir_all(MONTAJE);
    correr("mount", &["-o", "subvolid=5", dev, MONTAJE])
}

fn desmontar() {
    correr("umount", &[MONTAJE]);
    let _ = fs::remove_dir(MONTAJE);
}

fn borrar_subvol(p: &Path) {
    if p.exists() {
        let s = p.to_string_lossy();
        if !correr("btrfs", &["subvolume", "delete", "--recursive", &s]) {
            correr("btrfs", &["subvolume", "delete", &s]);
        }
    }
}

fn libre(dir: &Path) -> u64 {
    salida("df", &["-B1", "--output=avail", &dir.to_string_lossy()])
        .and_then(|s| s.lines().nth(1).and_then(|l| l.trim().parse().ok()))
        .unwrap_or(0)
}

/// ¿Cabe la copia del kernel y, después, el kernel nuevo de la actualización? La copia ocupa `peso` y
/// pacman y mkinitcpio necesitan otro tanto mientras cambian el kernel: si /boot se llena a la mitad, la
/// PC se queda sin kernel y sin entradas de arranque (systemd-boot esconde las que no tienen su kernel).
/// Por eso se pide el doble del peso más 64 MB de margen.
pub fn cabe_copia(libre: u64, peso: u64) -> bool {
    libre >= peso.saturating_mul(2).saturating_add(64 * 1024 * 1024)
}

fn fecha() -> String {
    salida("date", &["+%d/%m a las %H:%M"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// El snapshot de antes de actualizar.
fn crear() -> Result<String, String> {
    let (dev, subvol) = raiz().ok_or("el sistema no está en btrfs: no hay snapshot")?;
    if subvol.is_empty() {
        return Err("el sistema no está en un subvolumen (@): no hay snapshot".into());
    }
    if subvol == SUBVOL {
        return Err("estás en el sistema de antes de actualizar: no se toca su snapshot".into());
    }
    let boot = ruta_boot().ok_or("no uso systemd-boot: no hay snapshot")?;
    let entradas = boot.join("loader/entries");
    let actual = entrada_actual(&entradas).ok_or("no encontré la entrada de arranque")?;
    let original = leer_entrada(&fs::read_to_string(&actual).map_err(|e| e.to_string())?);
    let archivos: Vec<PathBuf> = original
        .iter()
        .filter(|(k, _)| k == "linux" || k == "initrd")
        .map(|(_, v)| boot.join(v.trim_start_matches('/')))
        .collect();
    if archivos.is_empty() || archivos.iter().any(|a| !a.is_file()) {
        return Err("la entrada de arranque no tiene su kernel".into());
    }
    // La copia vieja del kernel se va primero: el espacio que cuenta es el de después.
    let carpeta = boot.join(CARPETA);
    let _ = fs::remove_dir_all(&carpeta);
    let _ = fs::remove_file(entradas.join(ENTRADA));
    for v in ENTRADAS_VIEJAS {
        let _ = fs::remove_file(entradas.join(v));
    }
    let peso: u64 = archivos
        .iter()
        .filter_map(|a| a.metadata().ok())
        .map(|m| m.len())
        .sum();
    if !cabe_copia(libre(&boot), peso) {
        return Err(
            "la partición de arranque está muy llena: no hago la copia del kernel para que quepa el nuevo"
                .into(),
        );
    }

    if !montar_arriba(&dev) {
        return Err("no pude montar el disco".into());
    }
    let arriba = Path::new(MONTAJE);
    borrar_subvol(&arriba.join(ROTO));
    borrar_subvol(&arriba.join(SUBVOL));
    let destino = arriba.join(SUBVOL);
    let hecho = correr(
        "btrfs",
        &["subvolume", "snapshot", "/", &destino.to_string_lossy()],
    );
    if hecho {
        let fstab = destino.join("etc/fstab");
        if let Ok(t) = fs::read_to_string(&fstab) {
            let _ = vortex_core::config::escribir_seguro(&fstab, fstab_con_subvol(&t, SUBVOL));
        }
    }
    desmontar();
    if !hecho {
        return Err("btrfs no pudo hacer el snapshot".into());
    }

    fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
    let mut origen = format!("subvol\t{subvol}\n");
    for a in &archivos {
        let base = a
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        fs::copy(a, carpeta.join(&base)).map_err(|e| format!("no pude copiar el kernel: {e}"))?;
        origen.push_str(&format!("{base}\t{}\n", a.display()));
    }
    let _ = fs::write(carpeta.join("origen"), origen);
    let cuando = fecha();
    let titulo = format!("Vortexine's OS (como estaba el {cuando}, antes de actualizar)");
    fs::write(entradas.join(ENTRADA), entrada_snapshot(&original, &titulo)).map_err(|e| e.to_string())?;
    let _ = fs::create_dir_all("/var/lib/vortex");
    let _ = fs::write("/var/lib/vortex/instantanea", format!("{cuando}\n"));
    Ok(cuando)
}

/// Desde el snapshot: lo deja como el sistema de siempre. El actualizado se guarda como `@vortex-roto` hasta la
/// próxima actualización.
fn quedarme() -> Result<(), String> {
    let (dev, subvol) = raiz().ok_or("el sistema no está en btrfs")?;
    if subvol != SUBVOL {
        return Err(
            "esto se usa arrancando desde «antes de actualizar» (en el menú al prender la PC)".into(),
        );
    }
    let boot = ruta_boot().ok_or("no encontré la partición de arranque")?;
    let carpeta = boot.join(CARPETA);
    let origen = fs::read_to_string(carpeta.join("origen")).map_err(|_| "falta la copia del kernel")?;
    let principal = origen
        .lines()
        .find_map(|l| l.strip_prefix("subvol\t"))
        .unwrap_or("@")
        .to_string();
    if !montar_arriba(&dev) {
        return Err("no pude montar el disco".into());
    }
    let arriba = Path::new(MONTAJE);
    borrar_subvol(&arriba.join(ROTO));
    let movido = fs::rename(arriba.join(&principal), arriba.join(ROTO)).is_ok();
    let nuevo = arriba.join(&principal);
    let hecho = movido
        && correr(
            "btrfs",
            &[
                "subvolume",
                "snapshot",
                &arriba.join(SUBVOL).to_string_lossy(),
                &nuevo.to_string_lossy(),
            ],
        );
    if hecho {
        let fstab = nuevo.join("etc/fstab");
        if let Ok(t) = fs::read_to_string(&fstab) {
            let _ = vortex_core::config::escribir_seguro(&fstab, fstab_con_subvol(&t, &principal));
        }
    } else if movido {
        let _ = fs::rename(arriba.join(ROTO), &nuevo);
    }
    // Las entradas de kernels que el sistema de antes no tiene (kernel-install: «version») ya no arrancan.
    let modulos = nuevo.join("usr/lib/modules");
    desmontar_despues(hecho, &boot, &carpeta, &origen, &modulos)?;
    Ok(())
}

fn desmontar_despues(
    hecho: bool,
    boot: &Path,
    carpeta: &Path,
    origen: &str,
    modulos: &Path,
) -> Result<(), String> {
    if !hecho {
        desmontar();
        return Err("btrfs no pudo cambiar el sistema; no se tocó nada".into());
    }
    let entradas = boot.join("loader/entries");
    if let Ok(es) = fs::read_dir(&entradas) {
        for e in es.flatten() {
            let p = e.path();
            if p.file_name().is_some_and(|n| n == ENTRADA) {
                continue;
            }
            let version = fs::read_to_string(&p).ok().and_then(|t| {
                leer_entrada(&t)
                    .into_iter()
                    .find(|(k, _)| k == "version")
                    .map(|(_, v)| v)
            });
            if let Some(v) = version
                && !modulos.join(&v).is_dir()
            {
                let _ = fs::remove_file(&p);
            }
        }
    }
    desmontar();
    // El kernel de antes vuelve a su lugar (el sistema de antes espera ese).
    for l in origen.lines().filter(|l| !l.starts_with("subvol\t")) {
        if let Some((base, ruta)) = l.split_once('\t') {
            let ruta = Path::new(ruta);
            if let Some(d) = ruta.parent() {
                let _ = fs::create_dir_all(d);
            }
            fs::copy(carpeta.join(base), ruta).map_err(|e| format!("no pude regresar el kernel: {e}"))?;
        }
    }
    let _ = fs::remove_file(entradas.join(ENTRADA));
    let _ = fs::remove_dir_all(carpeta);
    Ok(())
}

pub fn principal(sub: &str) -> i32 {
    match sub {
        "crear" | "quedarme" if !soy_root() => {
            eprintln!("vortex-utiles instantanea {sub}: hace falta root (sudo)");
            2
        }
        "crear" => match crear() {
            Ok(cuando) => {
                println!(
                    "Snapshot listo: si algo sale mal, al prender elige «Vortexine's OS (como estaba el {cuando}…)»."
                );
                0
            }
            Err(e) => {
                println!("Sin snapshot: {e}.");
                0
            }
        },
        "quedarme" => match quedarme() {
            Ok(()) => {
                println!("Listo: al reiniciar, tu sistema queda como estaba antes de actualizar.");
                println!(
                    "Lo actualizado se guarda hasta la próxima actualización por si lo quieres revisar."
                );
                0
            }
            Err(e) => {
                eprintln!("No se pudo: {e}.");
                1
            }
        },
        "estado" => {
            match raiz() {
                Some((_, s)) if s == SUBVOL => println!("Estás en el sistema de antes de actualizar."),
                Some(_) => match fs::read_to_string("/var/lib/vortex/instantanea") {
                    Ok(c) => println!("Hay un snapshot de antes de actualizar: {}", c.trim()),
                    Err(_) => println!("Todavía no hay snapshot (se hace solo en cada «vortex actualizar»)."),
                },
                None => println!("El sistema no está en btrfs: no hay snapshots."),
            }
            0
        }
        // Al iniciar sesión: si arrancaste desde el snapshot, se dice qué hacer.
        "aviso" => {
            if raiz().is_some_and(|(_, s)| s == SUBVOL) {
                avisar(
                    "document-revert",
                    "Estás en tu sistema de antes de actualizar",
                    "Para quedarte así, abre una terminal y escribe «vortex volver-atras». Si solo reinicias, \
                     vuelves al sistema actualizado.",
                    &[],
                );
            }
            0
        }
        _ => {
            eprintln!("uso: vortex-utiles instantanea crear|quedarme|estado|aviso");
            2
        }
    }
}

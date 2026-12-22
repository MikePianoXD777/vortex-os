//! Memoria de respaldo en disco (5.1.8). zram (de cachyos-settings) ya comprime en la RAM lo que no se usa,
//! pero cuando RAM + zram se llenan no queda adónde mandar nada: el kernel empieza a tirar la caché de los
//! programas (que luego vuelve a leer del disco una y otra vez) y la PC se congela antes de que salte el OOM.
//! Un archivo de swap en el disco, con prioridad MÁS BAJA que zram, es el colchón: zram se usa primero y el
//! disco solo cuando zram ya no alcanza. Así la PC se pone lenta en vez de quedarse trabada.
//!
//! Solo en PCs con 16 GB o menos y con espacio libre de sobra (el archivo ocupa como mucho el 10 % del disco y
//! deja libre el 20 %, entre 10 y 20 GiB), solo en la raíz `/` del sistema (nunca en otros
//! discos). Lo pone `vortex actualizar` (y el instalador) solo si hace falta; `vortex swap apagar` lo quita y
//! ya no vuelve.
//!
//! En btrfs el archivo vive en su propio subvolumen (`/swap`): un swapfile no puede estar en un subvolumen
//! al que se le hace snapshot (la copia de antes de actualizar, `instantanea.rs`), y los subvolúmenes anidados
//! no entran en el snapshot de `/`. `btrfs filesystem mkswapfile` lo crea sin copia al escribir (NOCOW).
//!
//! Subcomandos: `estado`, `hace-falta` (sale con 0 si hay algo que hacer; sin root), `poner`, `encender` y
//! `apagar` (los tres con root).

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use crate::{correr, salida};

pub const CARPETA: &str = "/swap";
pub const ARCHIVO: &str = "/swap/swapfile";
/// `systemd-escape -p --suffix=swap /swap/swapfile`.
pub const UNIDAD: &str = "/etc/systemd/system/swap-swapfile.swap";
const NOMBRE_UNIDAD: &str = "swap-swapfile.swap";
/// Si existe, la persona lo apagó (`vortex swap apagar`) y no se vuelve a poner solo.
pub const APAGADO: &str = "/var/lib/vortex/swap-apagado";
/// zram lleva 100 (zram-generator de cachyos-settings): el disco va después.
pub const PRIORIDAD: i32 = 10;
const _: () = assert!(PRIORIDAD < 100, "el disco va después de zram");
const GIB: u64 = 1 << 30;
/// «16 GB o menos»: una PC de 16 GB reporta ~15,5 GiB (el firmware y la gráfica integrada se quedan una parte).
pub const RAM_MAX: u64 = 17 * GIB;
/// Tamaño = la RAM, con estos topes (en GiB).
pub const TAMANO_MAX: u64 = 8;
pub const TAMANO_MIN: u64 = 2;
/// Lo que debe quedar libre en el disco después de crear el archivo: el 20 % del disco, entre 10 y 20 GiB. Con
/// un margen fijo de 10 GiB, un disco de 64 GB de la Lite (5.1.7) se quedaba casi lleno tras las primeras
/// actualizaciones y snapshots; en discos grandes, 20 GiB ya sobran.
pub const MARGEN_MIN: u64 = 10;
pub const MARGEN_MAX: u64 = 20;
pub const MARGEN_PCT: u64 = 20;
/// El archivo nunca ocupa más de este % del disco (en uno de 64 GB, 5 GiB como mucho).
pub const DISCO_PCT: u64 = 10;
/// Donde un swapfile funciona bien (ext4, xfs y btrfs de un solo disco; f2fs también).
const SISTEMAS: [&str; 4] = ["btrfs", "ext4", "xfs", "f2fs"];

const USO: &str = "uso: vortex-utiles swap estado|hace-falta|poner|encender|apagar";

/// Lo que se mira para decidir (todo leído antes, para poder probarlo sin tocar el sistema).
#[derive(Debug, Clone, Default)]
pub struct Estado {
    pub apagado: bool,
    pub ram: u64,
    /// Swaps activos que no son zram (rutas de `/proc/swaps`).
    pub en_disco: Vec<String>,
    pub archivo: bool,
    pub unidad: bool,
    pub libre: u64,
    /// El tamaño total de `/`.
    pub disco: u64,
    pub sistema: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// No hay nada que hacer (y por qué).
    Nada(String),
    /// El archivo ya está: solo falta su unidad o encenderlo.
    Activar,
    /// Crear el archivo de tantos GiB.
    Crear(u64),
}

/// La RAM total, en bytes, de `/proc/meminfo`.
pub fn ram(meminfo: &str) -> u64 {
    meminfo
        .lines()
        .find_map(|l| l.strip_prefix("MemTotal:"))
        .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
        .map_or(0, |kb| kb * 1024)
}

/// Los swaps activos que no son zram (la primera columna de `/proc/swaps`).
pub fn en_disco(swaps: &str) -> Vec<String> {
    swaps
        .lines()
        .skip(1)
        .filter_map(|l| l.split_whitespace().next())
        .filter(|r| !r.starts_with("/dev/zram"))
        .map(str::to_string)
        .collect()
}

/// El tamaño (bytes) del archivo encendido, de `/proc/swaps` (que dice KiB). Sin root, `/swap` no se puede leer.
pub fn tamano_activo(swaps: &str) -> Option<u64> {
    swaps.lines().skip(1).find_map(|l| {
        let mut c = l.split_whitespace();
        (c.next()? == ARCHIVO).then_some(())?;
        c.nth(1)?.parse::<u64>().ok().map(|kb| kb * 1024)
    })
}

/// Lo que debe quedar libre en un disco de `disco` bytes (GiB).
pub fn margen(disco: u64) -> u64 {
    (disco * MARGEN_PCT / 100 / GIB).clamp(MARGEN_MIN, MARGEN_MAX)
}

/// El tamaño en GiB: la RAM redondeada hacia arriba, entre TAMANO_MIN y TAMANO_MAX, sin pasar de DISCO_PCT del
/// disco, y más chico si no deja `margen` libre. `None` si ni el mínimo cabe.
pub fn tamano(ram: u64, libre: u64, disco: u64) -> Option<u64> {
    let tope = (disco * DISCO_PCT / 100 / GIB).min(TAMANO_MAX);
    let mut gb = ram.div_ceil(GIB).clamp(TAMANO_MIN, TAMANO_MAX).min(tope);
    let margen = margen(disco);
    while gb >= TAMANO_MIN {
        if libre >= (gb + margen) * GIB {
            return Some(gb);
        }
        gb -= 1;
    }
    None
}

pub fn decidir(e: &Estado) -> Decision {
    if e.apagado {
        return Decision::Nada("lo apagaste (vortex swap encender lo vuelve a poner)".into());
    }
    if e.en_disco.iter().any(|r| r == ARCHIVO) {
        return if e.unidad {
            Decision::Nada("ya está encendido".into())
        } else {
            Decision::Activar
        };
    }
    if !e.en_disco.is_empty() {
        return Decision::Nada(format!("ya hay swap en el disco ({})", e.en_disco.join(", ")));
    }
    if e.ram == 0 || e.ram > RAM_MAX {
        return Decision::Nada(format!("con {} GB de RAM no hace falta", e.ram.div_ceil(GIB)));
    }
    if e.archivo {
        return Decision::Activar;
    }
    if !SISTEMAS.contains(&e.sistema.as_str()) {
        return Decision::Nada(format!(
            "el sistema de archivos de / ({}) no sirve para esto",
            e.sistema
        ));
    }
    match tamano(e.ram, e.libre, e.disco) {
        Some(gb) => Decision::Crear(gb),
        None => Decision::Nada("no hay espacio libre de sobra en el disco".into()),
    }
}

/// El texto de la unidad de systemd que enciende el archivo al arrancar.
pub fn unidad() -> String {
    format!(
        "# Vortexine's OS: memoria de respaldo en disco. Se quita con «vortex swap apagar».\n\
         [Unit]\n\
         Description=Vortexine's OS: memoria de respaldo en disco\n\
         ConditionPathExists={ARCHIVO}\n\
         \n\
         [Swap]\n\
         What={ARCHIVO}\n\
         Priority={PRIORIDAD}\n\
         \n\
         [Install]\n\
         WantedBy=swap.target\n"
    )
}

fn leer() -> Estado {
    let df = salida("df", &["--output=avail,size", "-B1", "/"]).unwrap_or_default();
    let mut c = df
        .lines()
        .nth(1)
        .unwrap_or("")
        .split_whitespace()
        .map(|v| v.parse().unwrap_or(0));
    let (libre, disco) = (c.next().unwrap_or(0), c.next().unwrap_or(0));
    Estado {
        apagado: Path::new(APAGADO).exists(),
        ram: ram(&fs::read_to_string("/proc/meminfo").unwrap_or_default()),
        en_disco: en_disco(&fs::read_to_string("/proc/swaps").unwrap_or_default()),
        archivo: Path::new(ARCHIVO).is_file(),
        unidad: Path::new(UNIDAD).is_file(),
        libre,
        disco,
        sistema: salida("findmnt", &["-no", "FSTYPE", "/"])
            .map(|s| s.trim().to_string())
            .unwrap_or_default(),
    }
}

fn borrar(ruta: &str) {
    let _ = fs::remove_file(ruta);
}

/// En btrfs, la raíz de un subvolumen siempre tiene el inodo 256.
fn es_subvolumen(p: &Path) -> bool {
    fs::metadata(p).is_ok_and(|m| m.is_dir() && m.ino() == 256)
}

/// `/swap` ya existe con algo que no es nuestro: no se toca.
fn carpeta_ajena() -> bool {
    fs::read_dir(CARPETA).is_ok_and(|mut d| d.any(|x| x.is_ok_and(|x| x.file_name() != "swapfile")))
}

fn crear(gb: u64, btrfs: bool) -> Result<(), String> {
    let carpeta = Path::new(CARPETA);
    if btrfs {
        if carpeta.exists() && !es_subvolumen(carpeta) {
            // Una carpeta vacía (la que deja un snapshot en el lugar de un subvolumen anidado) se cambia por el
            // subvolumen (las que tienen algo las descarta `carpeta_ajena` antes).
            fs::remove_dir(carpeta).map_err(|e| e.to_string())?;
        }
        if !carpeta.exists() && !correr("btrfs", &["subvolume", "create", CARPETA]) {
            return Err(format!("btrfs no pudo crear el subvolumen {CARPETA}"));
        }
        let tam = format!("{gb}g");
        if !correr(
            "btrfs",
            &[
                "filesystem",
                "mkswapfile",
                "--size",
                &tam,
                "--uuid",
                "clear",
                ARCHIVO,
            ],
        ) {
            return Err("btrfs no pudo crear el archivo (¿el sistema está en varios discos?)".into());
        }
    } else {
        fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
        let _ = fs::set_permissions(carpeta, fs::Permissions::from_mode(0o700));
        let tam = format!("{gb}G");
        if !correr("fallocate", &["-l", &tam, ARCHIVO]) {
            return Err("no pude apartar el espacio (fallocate)".into());
        }
        fs::set_permissions(ARCHIVO, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        if !correr("mkswap", &[ARCHIVO]) {
            return Err("mkswap falló".into());
        }
    }
    Ok(())
}

fn activar() -> Result<(), String> {
    fs::write(UNIDAD, unidad()).map_err(|e| format!("no pude escribir {UNIDAD} ({e})"))?;
    correr("systemctl", &["daemon-reload"]);
    if !correr("systemctl", &["enable", "--now", NOMBRE_UNIDAD]) {
        return Err("no se pudo encender (swapon)".into());
    }
    Ok(())
}

/// Quita todo: apaga el swap, borra la unidad, el archivo y su subvolumen.
fn quitar() -> Result<(), String> {
    if en_disco(&fs::read_to_string("/proc/swaps").unwrap_or_default())
        .iter()
        .any(|r| r == ARCHIVO)
        && !correr("swapoff", &[ARCHIVO])
    {
        return Err(
            "no se pudo apagar: lo que está en el disco no cabe ahora en la RAM; cierra algo y repite".into(),
        );
    }
    correr("systemctl", &["disable", NOMBRE_UNIDAD]);
    borrar(UNIDAD);
    correr("systemctl", &["daemon-reload"]);
    borrar(ARCHIVO);
    let carpeta = Path::new(CARPETA);
    if es_subvolumen(carpeta) {
        correr("btrfs", &["subvolume", "delete", CARPETA]);
    } else {
        let _ = fs::remove_dir(carpeta);
    }
    Ok(())
}

fn poner() -> i32 {
    let e = leer();
    let r = match decidir(&e) {
        Decision::Nada(motivo) => {
            println!("Memoria de respaldo en disco: nada que hacer ({motivo}).");
            return 0;
        }
        Decision::Activar => activar(),
        Decision::Crear(_) if carpeta_ajena() => {
            println!("Memoria de respaldo en disco: nada que hacer ({CARPETA} ya tiene otras cosas).");
            return 0;
        }
        Decision::Crear(gb) => crear(gb, e.sistema == "btrfs").and_then(|()| {
            activar()
                .map(|()| println!("Memoria de respaldo en disco: {gb} GB en {ARCHIVO} (después de zram)."))
        }),
    };
    match r {
        Ok(()) => 0,
        Err(motivo) => {
            // Que no quede nada a medias.
            let _ = quitar();
            eprintln!("No pude poner la memoria de respaldo en disco: {motivo}.");
            1
        }
    }
}

fn estado() -> i32 {
    let e = leer();
    if let Some(tam) = tamano_activo(&fs::read_to_string("/proc/swaps").unwrap_or_default()) {
        let tam = tam.div_ceil(GIB);
        println!("encendido: {tam} GB en {ARCHIVO}, después de zram (prioridad {PRIORIDAD})");
    } else {
        match decidir(&e) {
            Decision::Nada(motivo) => println!("apagado: {motivo}"),
            Decision::Activar => println!("apagado: el archivo está; «vortex actualizar» lo enciende"),
            Decision::Crear(gb) => println!("apagado: «vortex actualizar» lo pone ({gb} GB)"),
        }
    }
    0
}

pub fn principal(sub: &str) -> i32 {
    match sub {
        "estado" => estado(),
        "hace-falta" => i32::from(matches!(decidir(&leer()), Decision::Nada(_))),
        "poner" => poner(),
        "encender" => {
            borrar(APAGADO);
            poner()
        }
        "apagar" => {
            if let Err(e) = quitar() {
                eprintln!("{e}");
                return 1;
            }
            let _ = fs::create_dir_all("/var/lib/vortex");
            if let Err(e) = fs::write(APAGADO, "") {
                eprintln!("No pude apagarlo ({e}): hace falta sudo.");
                return 1;
            }
            println!("Memoria de respaldo en disco quitada. «vortex swap encender» la vuelve a poner.");
            0
        }
        _ => {
            eprintln!("{USO}");
            2
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn base() -> Estado {
        Estado {
            ram: 8 * GIB - (300 << 20),
            libre: 100 * GIB,
            disco: 240 * GIB,
            sistema: "btrfs".into(),
            ..Estado::default()
        }
    }

    #[test]
    fn lee_ram_y_swaps() {
        assert_eq!(
            ram("MemTotal:       8000000 kB\nMemFree: 1 kB\n"),
            8_000_000 * 1024
        );
        let swaps = "Filename\tType\tSize\tUsed\tPriority\n/dev/zram0 partition 8G 0 100\n/swap/swapfile file 8G 0 10\n";
        assert_eq!(en_disco(swaps), vec![ARCHIVO.to_string()]);
        let swaps = "Filename\tType\tSize\tUsed\tPriority\n/swap/swapfile file 4194300 0 10\n";
        assert_eq!(tamano_activo(swaps).map(|b| b.div_ceil(GIB)), Some(4));
    }

    #[test]
    fn tamano_con_topes_y_margen() {
        let d = 240 * GIB;
        assert_eq!(tamano(4 * GIB - 1, 100 * GIB, d), Some(4));
        assert_eq!(tamano(GIB, 100 * GIB, d), Some(TAMANO_MIN));
        assert_eq!(tamano(16 * GIB, 100 * GIB, d), Some(TAMANO_MAX));
        // Disco de 240 GiB: margen 20 (tope). Caben 23 GiB: 3 de archivo + 20 de margen.
        assert_eq!(tamano(8 * GIB, 23 * GIB, d), Some(3));
        assert_eq!(tamano(8 * GIB, 21 * GIB, d), None);
        // Disco de 64 GB (59 GiB, el de la Lite): archivo de 5 GiB como mucho y 11 GiB de margen.
        let chico = 59 * GIB;
        assert_eq!(margen(chico), 11);
        assert_eq!(tamano(8 * GIB, 40 * GIB, chico), Some(5));
        assert_eq!(tamano(8 * GIB, 14 * GIB, chico), Some(3));
        assert_eq!(tamano(8 * GIB, 12 * GIB, chico), None);
        // Disco de 32 GB: el tope del 10 % (2 GiB) aún cabe si hay espacio; margen 10.
        assert_eq!(tamano(8 * GIB, 14 * GIB, 29 * GIB), Some(2));
    }

    #[test]
    fn decide() {
        assert_eq!(decidir(&base()), Decision::Crear(8));
        let mut e = base();
        e.ram = 31 * GIB;
        assert!(matches!(decidir(&e), Decision::Nada(_)), "con 32 GB no se pone");
        let mut e = base();
        e.apagado = true;
        assert!(matches!(decidir(&e), Decision::Nada(_)));
        let mut e = base();
        e.en_disco = vec!["/dev/sda3".into()];
        assert!(matches!(decidir(&e), Decision::Nada(_)), "ya hay swap en disco");
        let mut e = base();
        e.sistema = "ntfs3".into();
        assert!(matches!(decidir(&e), Decision::Nada(_)));
        let mut e = base();
        e.archivo = true;
        assert_eq!(decidir(&e), Decision::Activar);
        let mut e = base();
        e.en_disco = vec![ARCHIVO.into()];
        assert_eq!(decidir(&e), Decision::Activar, "encendido a mano pero sin unidad");
        e.unidad = true;
        assert!(matches!(decidir(&e), Decision::Nada(_)));
    }

    #[test]
    fn unidad_despues_de_zram() {
        let u = unidad();
        assert!(u.contains("What=/swap/swapfile"));
        assert!(u.contains("Priority=10"));
    }
}

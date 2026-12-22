//! vortex-guardados (4.0): el respaldo de tus partidas guardadas. Cada vez que abres un juego se hace una copia de
//! sus guardados, sin avisos y con la prioridad más baja.
//!
//! ```text
//! vortex-guardados antes CLASE [PID]      la copia de un juego que se abre (la llama vortex-gestor)
//! vortex-guardados lista                  los juegos con copias, y cuántas
//! vortex-guardados restaurar [JUEGO [N]]  devuelve una copia (la más nueva, o la N de «lista»); sin JUEGO, lo
//!                                         elige con una ventana. Antes guarda lo que tienes ahora
//! ```
//!
//! Qué se copia: los guardados de Proton/Wine (Documentos, Saved Games y AppData del prefijo), la nube de Steam y
//! las carpetas conocidas de algunos juegos de Linux. Solo si algo cambió desde la última copia; se guardan las
//! últimas 5 de cada juego, y si pasan de 500 MB no se respaldan (casi siempre son cachés).
//!
//! En la carpeta de cada juego: `FECHA.tar.gz` y `FECHA.carpetas` (qué carpetas trae, una por línea), `.nombre`,
//! `.huella` (de lo que había en la última copia) y `.grande` si pasó del límite.
//!
//! Lo que nunca debe pasar:
//! - Una copia a medias (disco lleno) no cuenta como copia ni saca a una buena: si tar se queja, se lee entera
//!   antes de aceptarla.
//! - Restaurar no toca nada hasta comprobar que la copia elegida se lee completa y que cada archivo que va a pisar
//!   ya está en otra copia. Las viejas se quitan hasta el final, cuando todo salió bien.

use crate::comun::{self, avisar, decir, existe, leer, numero_var, quejarse, ruta_var, var};
use crate::sis;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;

const USO: &str = "uso: vortex-guardados antes CLASE [PID] | lista | restaurar [JUEGO [N]]";
const FUERA: [&str; 8] = [
    "*/[Cc]ache*",
    "*/GPUCache",
    "*/[Ss]hader[Cc]ache*",
    "*/Crashes",
    "*/Temp",
    "*/Microsoft",
    "*/Packages",
    "*/CrashDumps",
];

struct Guardados {
    destino: PathBuf,
    steam: PathBuf,
    proc: PathBuf,
    copias: usize,
    limite_mb: u64,
    minutos: i64,
}

pub fn principal(args: &[String]) -> i32 {
    let entero = |n, f: u16| u64::try_from(numero_var(n, f.into())).unwrap_or(f.into());
    let g = Guardados {
        destino: ruta_var("VORTEX_GUARDADOS_DIR").unwrap_or_else(|| {
            ruta_var("XDG_DATA_HOME")
                .unwrap_or_else(|| comun::home().join(".local/share"))
                .join("vortex/partidas-guardadas")
        }),
        steam: ruta_var("VORTEX_STEAM").unwrap_or_else(|| comun::home().join(".local/share/Steam")),
        proc: PathBuf::from(var("VORTEX_PROC", "/proc")),
        // Nunca menos de una: la recién hecha se queda.
        copias: usize::try_from(entero("VORTEX_GUARDADOS_COPIAS", 5))
            .unwrap_or(5)
            .max(1),
        limite_mb: entero("VORTEX_GUARDADOS_LIMITE_MB", 500),
        // Abrir y cerrar un juego a cada rato no llena el disco
        minutos: numero_var("VORTEX_GUARDADOS_MINUTOS", 60),
    };
    let de = |i: usize| args.get(i).map_or("", String::as_str);
    match de(0) {
        "antes" => g.antes(de(1), de(2)),
        "lista" | "" => g.lista(),
        "restaurar" => return g.restaurar(de(1), if de(2).is_empty() { "1" } else { de(2) }),
        _ => {
            quejarse(USO);
            return 2;
        }
    }
    0
}

#[derive(PartialEq)]
enum Copia {
    Hecha,
    SinCambios,
    /// Muy seguida, muy grande o sin nada que copiar.
    Saltada,
    Fallo,
}

impl Guardados {
    // --------------------------------------------------------------------------- qué guardados tiene un juego

    /// Las bibliotecas de Steam (la de siempre y las que diga libraryfolders.vdf).
    fn bibliotecas(&self) -> Vec<PathBuf> {
        let mut v = vec![self.steam.clone()];
        let vdf = fs::read(self.steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
        v.extend(
            vdf.split(|b| *b == b'\n')
                .filter_map(|l| valor_vdf(l, "path"))
                .map(|p| PathBuf::from(OsString::from_vec(p.to_vec()))),
        );
        v
    }

    fn nombre_steam(&self, id: &str) -> String {
        self.bibliotecas()
            .iter()
            .find_map(|b| fs::read(b.join(format!("steamapps/appmanifest_{id}.acf"))).ok())
            .and_then(|t| {
                t.split(|b| *b == b'\n')
                    .find_map(|l| valor_vdf(l, "name"))
                    .map(|n| String::from_utf8_lossy(n).into_owned())
            })
            .unwrap_or_default()
    }

    /// Una variable del entorno de un proceso (los juegos de Proton y Wine llevan WINEPREFIX y el id de Steam).
    fn entorno_de(&self, pid: &str, variable: &str) -> Option<OsString> {
        if !comun::solo_digitos(pid) || matches!(pid.trim_start_matches('0'), "" | "1") {
            return None;
        }
        let e = fs::read(self.proc.join(pid).join("environ")).ok()?;
        e.split(|b| matches!(b, 0 | b'\n'))
            .find_map(|l| l.strip_prefix(variable.as_bytes())?.strip_prefix(b"="))
            .map(|v| OsStr::from_bytes(v).to_os_string())
    }

    /// Un id → los guardados de ese juego: prefijo de Proton y nube de Steam.
    fn carpetas_steam(&self, id: &str) -> Vec<PathBuf> {
        let mut v = Vec::new();
        for b in self.bibliotecas() {
            v.extend(dentro_de_prefijo(
                &b.join("steamapps/compatdata").join(id).join("pfx"),
            ));
        }
        let usuarios = self.steam.join("userdata");
        for u in comun::nombres(&usuarios) {
            let d = usuarios.join(u).join(id).join("remote");
            if d.is_dir() {
                v.push(d);
            }
        }
        v
    }

    fn antes(&self, clase: &str, pid: &str) {
        if clase.is_empty() {
            return;
        }
        let id = clase
            .strip_prefix("steam_app_")
            .filter(|i| comun::solo_digitos(i))
            .map(String::from)
            .or_else(|| {
                let i = self.entorno_de(pid, "SteamAppId")?.into_string().ok()?;
                (comun::solo_digitos(&i) && i != "0").then_some(i)
            });
        let (mut nombre, mut carpetas) = (String::new(), Vec::new());
        if let Some(id) = &id {
            nombre = self.nombre_steam(id);
            carpetas = self.carpetas_steam(id);
        }
        // Heroic, Lutris, Bottles…: el prefijo de Wine en el entorno del juego
        if carpetas.is_empty()
            && let Some(p) = self.entorno_de(pid, "WINEPREFIX").map(PathBuf::from)
            && p.is_dir()
        {
            carpetas = dentro_de_prefijo(&p);
            if nombre.is_empty() {
                let raiz = if p.ends_with("pfx") {
                    p.parent().unwrap_or(&p)
                } else {
                    &p
                };
                nombre = raiz
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
            }
        }
        carpetas.extend(conocida(clase).filter(|c| c.is_dir()));
        // «.carpetas» lleva una por línea: una carpeta con un salto de línea en el nombre no se podría devolver.
        carpetas.retain(|c| !c.as_os_str().as_bytes().contains(&b'\n'));
        if carpetas.is_empty() {
            return;
        }
        if nombre.is_empty() {
            nombre = clase.to_string();
        }
        // Sin romper la partida que empieza: la prioridad más baja, de CPU y de disco (ionice -c3, renice 19).
        let yo = std::process::id().to_string();
        comun::salida("ionice", &["-c3", "-p", &yo]);
        comun::salida("renice", &["-n", "19", "-p", &yo]);
        let mut carpeta = slug(&nombre);
        if let Some(id) = &id {
            carpeta = format!("{carpeta}-{id}");
        } else if carpeta.is_empty() {
            // Un nombre sin letras latinas («東方»): sin esto, todos caerían sueltos en la misma carpeta.
            carpeta = format!("juego-{}", &hex(&Sha256::digest(&nombre))[..8]);
        }
        let dir = self.destino.join(carpeta);
        if self.copiar(&nombre, &dir, &carpetas, false) == Copia::Hecha {
            self.quitar_viejas(&dir);
        }
    }

    // --------------------------------------------------------------------------- copiar

    /// Hace una copia nueva; no quita ninguna. `antes_de_restaurar`: la que protege lo que tienes ahora, sin
    /// límite de tamaño ni de cada cuánto.
    fn copiar(&self, nombre: &str, dir: &Path, carpetas: &[PathBuf], antes_de_restaurar: bool) -> Copia {
        if fs::create_dir_all(dir).is_err() {
            return Copia::Fallo;
        }
        let grande = dir.join(".grande");
        if !antes_de_restaurar && grande.exists() {
            return Copia::Saltada;
        }
        // Las que siguen ahí: una carpeta que desapareció no debe estropear la copia de las demás.
        let hay: Vec<&PathBuf> = carpetas.iter().filter(|c| c.symlink_metadata().is_ok()).collect();
        if hay.is_empty() {
            return Copia::Saltada;
        }
        let h = huella(carpetas);
        if h == leer(&dir.join(".huella")) {
            return Copia::SinCambios;
        }
        if !antes_de_restaurar
            && copias_de(dir)
                .iter()
                .any(|c| comun::cambio_hace_menos(c, self.minutos))
        {
            return Copia::Saltada;
        }
        // Con el disco lleno, reescribirlo lo dejaría vacío: solo si cambió.
        if leer(&dir.join(".nombre")) != nombre {
            let _ = fs::write(dir.join(".nombre"), nombre);
        }
        let pid = std::process::id();
        let tmp = dir.join(format!(".nueva.{pid}.tar.gz"));
        // Rutas desde la raíz (sin la «/»): al restaurar, cada cosa vuelve a su sitio.
        let bien = comun::orden("tar")
            .args(["-C", "/", "-czf"])
            .arg(&tmp)
            .args(FUERA.map(|f| format!("--exclude={f}")))
            .args(hay.iter().map(|c| c.strip_prefix("/").unwrap_or(c)))
            .status()
            .is_ok_and(|s| s.success());
        // tar sale con error si un archivo cambió mientras se leía (la copia sirve) o si se acabó el disco (no).
        if !bien && miembros(&tmp).is_none() {
            let _ = fs::remove_file(&tmp);
            return Copia::Fallo;
        }
        let tamano = tmp.metadata().map_or(0, |m| m.len());
        if !antes_de_restaurar && tamano > self.limite_mb.saturating_mul(1024 * 1024) {
            let _ = fs::remove_file(&tmp);
            let _ = fs::write(&grande, "");
            return Copia::Saltada;
        }
        let hora = sis::marca_de_hora();
        let mut base = dir.join(&hora);
        if con_final(&base, ".tar.gz").exists() {
            base = dir.join(format!("{hora}-{pid}")); // dos copias en el mismo segundo
        }
        let mut lista = Vec::new();
        for c in carpetas {
            lista.extend_from_slice(c.as_os_str().as_bytes());
            lista.push(b'\n');
        }
        let de_carpetas = con_final(&base, ".carpetas");
        if fs::write(&de_carpetas, lista).is_err() || fs::rename(&tmp, con_final(&base, ".tar.gz")).is_err() {
            let _ = fs::remove_file(&de_carpetas);
            let _ = fs::remove_file(&tmp);
            return Copia::Fallo;
        }
        let _ = fs::write(dir.join(".huella"), h);
        Copia::Hecha
    }

    /// Solo se guardan las últimas.
    fn quitar_viejas(&self, dir: &Path) {
        for vieja in copias_de(dir).iter().skip(self.copias) {
            let _ = fs::remove_file(vieja);
            let _ = fs::remove_file(carpetas_de(vieja));
        }
    }

    // --------------------------------------------------------------------------- lista y restaurar

    fn juegos(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = comun::nombres(&self.destino)
            .iter()
            .map(|n| self.destino.join(n))
            .collect();
        v.retain(|d| d.is_dir());
        v
    }

    fn lista(&self) {
        if !self.destino.is_dir() {
            decir("Todavía no hay copias: se hacen solas cuando abres un juego.\n");
            return;
        }
        for d in self.juegos() {
            let copias = copias_de(&d);
            let Some(ultima) = copias.first() else { continue };
            let mut nombre = leer(&d.join(".nombre"));
            if nombre.is_empty() {
                nombre = nombre_de(&d);
            }
            decir(&format!(
                "{nombre}  ({} copias; la última: {})\n",
                copias.len(),
                dia_y_hora(ultima)
            ));
        }
    }

    /// La carpeta de un juego por su nombre (o parte de él).
    fn buscar(&self, texto: &str) -> Option<PathBuf> {
        let t = minusculas(texto);
        self.juegos()
            .into_iter()
            .find(|d| minusculas(&leer(&d.join(".nombre"))).contains(&t) || nombre_de(d).contains(&t))
    }

    fn elegir_juego(&self) -> Result<String, i32> {
        if !existe("zenity") {
            quejarse(
                "Dime el juego: vortex-guardados restaurar «Hades»  (los que hay: vortex-guardados lista)",
            );
            return Err(2);
        }
        let opciones: Vec<String> = self
            .juegos()
            .iter()
            .map(|d| d.join(".nombre"))
            .filter(|n| n.is_file())
            .map(|n| leer(&n))
            .collect();
        if opciones.is_empty() {
            quejarse("Todavía no hay copias.");
            return Err(1);
        }
        let o = comun::orden("zenity")
            .args(["--list", "--title=Restaurar partidas guardadas"])
            .args([
                "--text=¿De qué juego quieres volver a tus partidas?",
                "--column=Juego",
            ])
            .args(opciones)
            .stdout(Stdio::piped())
            .output();
        let o = o.ok().filter(|o| o.status.success()).ok_or(0)?;
        let juego = String::from_utf8_lossy(&o.stdout)
            .trim_end_matches('\n')
            .to_string();
        if juego.is_empty() { Err(0) } else { Ok(juego) }
    }

    fn restaurar(&self, juego: &str, n: &str) -> i32 {
        let elegido;
        let juego = if juego.is_empty() {
            match self.elegir_juego() {
                Ok(j) => elegido = j,
                Err(codigo) => return codigo,
            }
            &elegido
        } else {
            juego
        };
        let Some(dir) = self.buscar(juego) else {
            quejarse(&format!(
                "No tengo copias de «{juego}». Los que hay: vortex-guardados lista"
            ));
            return 1;
        };
        let cual = n.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
        let Some(copia) = cual.and_then(|i| copias_de(&dir).into_iter().nth(i)) else {
            quejarse(&format!("No hay una copia número {n} de «{juego}»."));
            return 1;
        };
        // Con el juego abierto, el juego pisaría lo restaurado al cerrar.
        if comun::salida("vortex", &["jugando"]).is_some_and(|s| s.0) {
            quejarse(
                "Estás jugando: cierra el juego y vuelve a intentarlo, o lo que restaure se perdería al cerrarlo.",
            );
            return 1;
        }
        let Some(trae) = miembros(&copia) else {
            quejarse("No pude abrir la copia. No toqué nada: tus partidas siguen como estaban.");
            return 1;
        };
        let mut nombre = leer(&dir.join(".nombre"));
        if nombre.is_empty() {
            nombre = nombre_de(&dir);
        }
        // Antes de pisar nada, lo que tienes ahora queda guardado como una copia más (por si te arrepientes).
        if let Err(porque) = self.proteger(&nombre, &dir, &copia, &trae) {
            quejarse(&format!(
                "{porque} No toqué nada: tus partidas siguen como estaban."
            ));
            return 1;
        }
        let bien = comun::orden("tar")
            .args(["-C", "/", "-xzf"])
            .arg(&copia)
            .stderr(Stdio::inherit())
            .status()
            .is_ok_and(|s| s.success());
        if !bien {
            quejarse(&format!(
                "No pude devolver la copia completa. Lo que tenías antes está guardado: es la copia 1 \
                 (vortex-guardados restaurar «{nombre}»)."
            ));
            return 1;
        }
        self.quitar_viejas(&dir);
        decir(&format!(
            "Listo: devolví tus partidas de «{nombre}» a como estaban el {}.\n",
            a_las(&base_de(&copia))
        ));
        if existe("notify-send") {
            let cuerpo = format!(
                "Tus guardados de «{nombre}» volvieron a como estaban. Lo que tenías antes quedó como otra copia, \
                 por si te arrepientes."
            );
            avisar(&["-i", "document-revert", "Partidas restauradas", &cuerpo]);
        }
        0
    }

    /// Copia lo que hay ahora y comprueba que cada archivo que la restauración va a pisar quedó en una copia.
    fn proteger(
        &self,
        nombre: &str,
        dir: &Path,
        copia: &Path,
        trae: &HashSet<Vec<u8>>,
    ) -> Result<(), String> {
        let en_disco = |m: &[u8]| Path::new("/").join(OsStr::from_bytes(m));
        let pisa: Vec<&Vec<u8>> = trae
            .iter()
            .filter(|m| !m.ends_with(b"/") && en_disco(m).symlink_metadata().is_ok())
            .collect();
        let mut carpetas: Vec<PathBuf> = fs::read(carpetas_de(copia))
            .unwrap_or_default()
            .split(|b| *b == b'\n')
            .filter(|l| !l.is_empty())
            .map(|l| PathBuf::from(OsStr::from_bytes(l)))
            .collect();
        if carpetas.is_empty() {
            // Se perdió la lista: las carpetas de arriba de la propia copia
            carpetas = raices(trae).iter().map(|m| en_disco(m)).collect();
        }
        let no_pude = "No pude guardar antes lo que tienes ahora (¿se llenó el disco?).";
        let mut hecho = self.copiar(nombre, dir, &carpetas, true);
        if pisa.is_empty() {
            // No hay nada que perder
            hecho = Copia::Saltada;
        }
        if hecho == Copia::Fallo {
            return Err(no_pude.into());
        }
        if !pisa.is_empty() {
            let esta = |de: Option<HashSet<Vec<u8>>>| de.is_some_and(|d| pisa.iter().all(|m| d.contains(*m)));
            let ultima = || copias_de(dir).first().and_then(|c| miembros(c));
            let mut completa = esta(ultima());
            if !completa && hecho == Copia::SinCambios {
                // La huella dice que ya estaba copiado, pero esa copia no se lee o ya no está: otra.
                let _ = fs::remove_file(dir.join(".huella"));
                completa = self.copiar(nombre, dir, &carpetas, true) == Copia::Hecha && esta(ultima());
            }
            if !completa {
                return Err(no_pude.into());
            }
        }
        // Lo que ocupa sin comprimir (los últimos 4 bytes del gzip) tiene que caber: a medias sería peor.
        let libre = carpetas
            .iter()
            .flat_map(|c| c.ancestors())
            .find(|c| c.is_dir())
            .and_then(sis::espacio_libre);
        if let (Some(libre), Some(ocupa)) = (libre, sin_comprimir(copia))
            && libre < ocupa
        {
            return Err("No hay espacio en el disco para devolver la copia.".into());
        }
        Ok(())
    }
}

// ------------------------------------------------------------------------------------- carpetas y nombres

/// `"clave"  "valor"` en un archivo de Steam.
fn valor_vdf<'a>(linea: &'a [u8], clave: &str) -> Option<&'a [u8]> {
    linea
        .trim_ascii_start()
        .strip_prefix(b"\"")?
        .strip_prefix(clave.as_bytes())?
        .strip_prefix(b"\"")?
        .trim_ascii_start()
        .strip_prefix(b"\"")?
        .strip_suffix(b"\"")
}

/// Las carpetas que valen la pena de un prefijo de Wine (la carpeta «pfx» o el WINEPREFIX).
fn dentro_de_prefijo(prefijo: &Path) -> Vec<PathBuf> {
    const DENTRO: [&str; 6] = [
        "Documents",
        "My Documents",
        "Saved Games",
        "AppData/Roaming",
        "AppData/LocalLow",
        "AppData/Local",
    ];
    let usuarios = prefijo.join("drive_c/users");
    comun::nombres(&usuarios)
        .into_iter()
        .filter(|u| u != "Public" && u != "Default")
        .flat_map(|u| DENTRO.map(|d| usuarios.join(&u).join(d)))
        .filter(|d| d.is_dir())
        .collect()
}

/// Carpetas de guardados de algunos juegos de Linux, por su clase de ventana.
fn conocida(clase: &str) -> Option<PathBuf> {
    let c = minusculas(clase);
    let d = if c.starts_with("terraria") || c.ends_with("terraria") {
        ".local/share/Terraria"
    } else if c.starts_with("stardew") {
        ".config/StardewValley"
    } else if c.contains("minecraft") {
        ".minecraft/saves"
    } else if c == "factorio" {
        ".factorio/saves"
    } else if c.strip_prefix("hollow").is_some_and(|r| r.contains("knight")) {
        ".config/unity3d/Team Cherry/Hollow Knight"
    } else {
        return None;
    };
    Some(comun::home().join(d))
}

/// `${x,,}`: letra por letra.
fn minusculas(t: &str) -> String {
    t.chars()
        .map(|c| {
            let mut m = c.to_lowercase();
            if m.len() == 1 { m.next().unwrap_or(c) } else { c }
        })
        .collect()
}

/// El nombre de la carpeta de un juego: «Mi Juego: Edición» → «mi-juego-edicion».
fn slug(nombre: &str) -> String {
    let mut r = String::new();
    for c in nombre.chars() {
        let c = match c {
            'á' | 'Á' => 'a',
            'é' | 'É' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'Ó' => 'o',
            'ú' | 'ü' | 'Ú' | 'Ü' => 'u',
            'ñ' | 'Ñ' => 'n',
            c => c.to_ascii_lowercase(),
        };
        if c.is_ascii_alphanumeric() {
            r.push(c);
        } else if !r.ends_with('-') {
            r.push('-');
        }
    }
    r.trim_matches('-').to_string()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn nombre_de(d: &Path) -> String {
    d.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn con_final(base: &Path, fin: &str) -> PathBuf {
    let mut r = base.as_os_str().to_os_string();
    r.push(fin);
    r.into()
}

/// El nombre de una copia, sin «.tar.gz».
fn base_de(copia: &Path) -> String {
    let n = nombre_de(copia);
    n.strip_suffix(".tar.gz").unwrap_or(&n).to_string()
}

fn carpetas_de(copia: &Path) -> PathBuf {
    con_final(&copia.with_file_name(base_de(copia)), ".carpetas")
}

/// «2026-12-22_04-05-06…» → fecha, horas, minutos y lo que sigue.
fn partes(base: &str) -> Option<(&str, &str, &str, &str)> {
    let (dia, hora) = base.split_once('_')?;
    let mut h = hora.splitn(3, '-');
    Some((dia, h.next()?, h.next()?, h.next()?))
}

/// «2026-12-22 04:05»
fn dia_y_hora(copia: &Path) -> String {
    match partes(&base_de(copia)) {
        Some((dia, h, m, _)) => format!("{dia} {h}:{m}"),
        None => copia.display().to_string(),
    }
}

/// «2026-12-22 a las 04:05:06»
fn a_las(base: &str) -> String {
    match partes(base) {
        Some((dia, h, m, s)) if s.len() == 2 => format!("{dia} a las {h}:{m}:{s}"),
        _ => base.replacen('_', " a las ", 1),
    }
}

// ------------------------------------------------------------------------------------- las copias

/// Las copias de un juego, la más nueva primero (`ls -1t *.tar.gz`).
fn copias_de(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = comun::nombres(dir)
        .into_iter()
        .filter(|n| n.as_bytes().ends_with(b".tar.gz"))
        .filter_map(|n| {
            let r = dir.join(n);
            let m = r.symlink_metadata().ok()?;
            Some((std::cmp::Reverse((m.mtime(), m.mtime_nsec())), r))
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, r)| r).collect()
}

/// La huella de lo que hay: nombre, tamaño y fecha de cada archivo, con el mismo formato de siempre
/// (`find -type f -printf '%p %s %T@\n' | sort | sha256sum | cut -c1-32`). No sigue enlaces.
fn huella(carpetas: &[PathBuf]) -> String {
    fn mirar(ruta: &Path, texto: &mut Vec<u8>) {
        let Ok(m) = ruta.symlink_metadata() else { return };
        if m.is_dir() {
            for e in fs::read_dir(ruta).into_iter().flatten().flatten() {
                mirar(&e.path(), texto);
            }
        } else if m.is_file() {
            texto.extend_from_slice(ruta.as_os_str().as_bytes());
            texto.extend(format!(" {} {}.{:09}0\n", m.size(), m.mtime(), m.mtime_nsec()).bytes());
        }
    }
    let mut texto = Vec::new();
    for c in carpetas {
        mirar(c, &mut texto);
    }
    let mut lineas: Vec<&[u8]> = texto.split_inclusive(|b| *b == b'\n').collect();
    lineas.sort_by_key(|l| &l[..l.len() - 1]);
    let mut s = Sha256::new();
    for l in lineas {
        s.update(l);
    }
    hex(&s.finalize())[..32].to_string()
}

/// Lo que trae una copia (rutas sin la «/»; las carpetas acaban en «/»), leyéndola entera. Nada si está dañada.
fn miembros(copia: &Path) -> Option<HashSet<Vec<u8>>> {
    let mut hijo = comun::orden("tar")
        .args(["--quoting-style=literal", "-tzf"])
        .arg(copia)
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let lineas = BufReader::new(hijo.stdout.take()?)
        .split(b'\n')
        .map_while(Result::ok)
        .collect();
    hijo.wait().ok()?.success().then_some(lineas)
}

/// Las carpetas de arriba: las que no están dentro de otra de la copia.
fn raices(trae: &HashSet<Vec<u8>>) -> Vec<&[u8]> {
    let mut carpetas: Vec<&[u8]> = trae
        .iter()
        .filter(|m| m.ends_with(b"/"))
        .map(Vec::as_slice)
        .collect();
    carpetas.sort_unstable();
    let mut r: Vec<&[u8]> = Vec::new();
    for c in carpetas {
        if !r.last().is_some_and(|u| c.starts_with(u)) {
            r.push(c);
        }
    }
    r
}

fn sin_comprimir(copia: &Path) -> Option<u64> {
    let mut f = File::open(copia).ok()?;
    f.seek(SeekFrom::End(-4)).ok()?;
    let mut b = [0; 4];
    f.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b).into())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_de_carpeta() {
        for (n, s) in [
            ("Mi Juego: Edición Épica", "mi-juego-edicion-epica"),
            ("  ¡Ñandú!  ", "nandu"),
            ("東方", ""),
            ("A--B", "a-b"),
        ] {
            assert_eq!(slug(n), s);
        }
    }

    #[test]
    fn horas_de_las_copias() {
        let c = Path::new("/x/2026-12-22_04-05-06.tar.gz");
        assert_eq!(dia_y_hora(c), "2026-12-22 04:05");
        assert_eq!(a_las(&base_de(c)), "2026-12-22 a las 04:05:06");
        assert_eq!(carpetas_de(c), Path::new("/x/2026-12-22_04-05-06.carpetas"));
        assert_eq!(
            a_las("2026-12-22_04-05-06-1234"),
            "2026-12-22 a las 04-05-06-1234"
        );
    }

    #[test]
    fn valores_de_steam() {
        assert_eq!(
            valor_vdf(b"\t\"name\"\t\t\"Portal 2\"", "name"),
            Some(&b"Portal 2"[..])
        );
        assert_eq!(valor_vdf(b"\t\"names\"\t\"x\"", "name"), None);
    }

    #[test]
    fn carpetas_de_arriba() {
        let t: HashSet<Vec<u8>> = ["a/b/", "a/b/c/", "a/b/c/f", "a/bc/", "z/"]
            .iter()
            .map(|s| s.as_bytes().to_vec())
            .collect();
        assert_eq!(raices(&t), [&b"a/b/"[..], b"a/bc/", b"z/"]);
    }
}

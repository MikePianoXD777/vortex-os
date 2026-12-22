//! Leer y sacar zip y tar como lo hacía `zipfile`/`tarfile` de Python: el tar en streaming (un .tar.gz enorme no
//! se descomprime entero), cada miembro revisado al llegar, sin «..», sin rutas absolutas y sin enlaces. También
//! contar las filas de un CSV como `csv.reader`.

use crate::util::{Error, Resultado, tamano};
use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};

// ---------------------------------------------------------------------- zip

struct MiembroZip {
    nombre: String,
    metodo: u16,
    banderas: u16,
    comprimido: u64,
    tamano: u64,
    atributos: u32,
    local: u64,
}

fn le16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn le32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// La lista del directorio central, si es un zip (el `zipfile.is_zipfile` + `infolist()` de Python).
fn zip_miembros(p: &Path) -> Option<Vec<MiembroZip>> {
    use std::io::{Seek, SeekFrom};
    let mut f = fs::File::open(p).ok()?;
    let largo = f.metadata().ok()?.len();
    let atras = largo.min(65_557);
    f.seek(SeekFrom::Start(largo - atras)).ok()?;
    let mut cola = vec![0u8; atras as usize];
    f.read_exact(&mut cola).ok()?;
    let i = (0..cola.len().saturating_sub(21))
        .rev()
        .find(|&i| le32(&cola, i) == 0x0605_4b50)?;
    let total = le16(&cola, i + 10) as usize;
    let tam_cd = le32(&cola, i + 12) as u64;
    let inicio_cd = le32(&cola, i + 16) as u64;
    if inicio_cd + tam_cd > largo {
        return None;
    }
    f.seek(SeekFrom::Start(inicio_cd)).ok()?;
    let mut cd = vec![0u8; tam_cd as usize];
    f.read_exact(&mut cd).ok()?;
    let mut out = Vec::with_capacity(total);
    let mut j = 0;
    while j + 46 <= cd.len() && le32(&cd, j) == 0x0201_4b50 {
        let banderas = le16(&cd, j + 8);
        let (n, e, c) = (
            le16(&cd, j + 28) as usize,
            le16(&cd, j + 30) as usize,
            le16(&cd, j + 32) as usize,
        );
        let crudo = cd.get(j + 46..j + 46 + n)?;
        let nombre = if banderas & 0x800 != 0 {
            String::from_utf8_lossy(crudo).into_owned()
        } else {
            crudo.iter().map(|b| cp437(*b)).collect()
        };
        out.push(MiembroZip {
            nombre,
            metodo: le16(&cd, j + 10),
            banderas,
            comprimido: le32(&cd, j + 20) as u64,
            tamano: le32(&cd, j + 24) as u64,
            atributos: le32(&cd, j + 38),
            local: le32(&cd, j + 42) as u64,
        });
        j += 46 + n + e + c;
    }
    Some(out)
}

/// Los nombres viejos de zip vienen en la página de códigos 437 (lo más común: ASCII).
fn cp437(b: u8) -> char {
    const ALTO: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";
    if b < 128 {
        b as char
    } else {
        ALTO.chars().nth((b - 128) as usize).unwrap_or('?')
    }
}

fn abrir_miembro(p: &Path, m: &MiembroZip) -> io::Result<Box<dyn Read>> {
    use std::io::{Seek, SeekFrom};
    if m.banderas & 1 != 0 {
        return Err(io::Error::other(format!(
            "File {:?} is encrypted, password required for extraction",
            m.nombre
        )));
    }
    let mut f = fs::File::open(p)?;
    f.seek(SeekFrom::Start(m.local))?;
    let mut cab = [0u8; 30];
    f.read_exact(&mut cab)?;
    if le32(&cab, 0) != 0x0403_4b50 {
        return Err(io::Error::other("Bad magic number for file header"));
    }
    let salto = 30 + le16(&cab, 26) as u64 + le16(&cab, 28) as u64;
    f.seek(SeekFrom::Start(m.local + salto))?;
    let datos = f.take(m.comprimido);
    match m.metodo {
        0 => Ok(Box::new(datos)),
        8 => Ok(Box::new(flate2::read::DeflateDecoder::new(datos))),
        _ => Err(io::Error::other("That compression method is not supported")),
    }
}

// ---------------------------------------------------------------------- tar

struct MiembroTar {
    nombre: String,
    tipo: u8,
    tamano: u64,
}

impl MiembroTar {
    fn es_archivo(&self) -> bool {
        matches!(self.tipo, b'0' | 0 | b'7')
    }
    fn es_carpeta(&self) -> bool {
        self.tipo == b'5'
    }
    fn es_enlace(&self) -> bool {
        matches!(self.tipo, b'1' | b'2')
    }
}

/// Un tar que se lee de una sola pasada, comprimido o no (gz con flate2; bz2, xz y zst con su programa).
struct LectorTar {
    r: Box<dyn Read>,
    hijo: Option<Child>,
    pendiente: u64, // lo que queda del miembro actual (con relleno)
    restante: u64,  // lo que queda del contenido del miembro actual
    primero: bool,  // todavía no llega el primer miembro
}

fn octal(campo: &[u8]) -> Result<u64, String> {
    if campo.first().is_some_and(|b| b & 0x80 != 0) {
        // base-256 (GNU, archivos enormes)
        let mut n: u64 = 0;
        for (i, b) in campo.iter().enumerate() {
            n = (n << 8) | u64::from(if i == 0 { b & 0x7f } else { *b });
        }
        return Ok(n);
    }
    let t: String = campo
        .iter()
        .take_while(|b| **b != 0)
        .map(|b| *b as char)
        .collect();
    let t = t.trim();
    if t.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(t, 8).map_err(|_| "invalid header".to_string())
}

fn cadena(campo: &[u8]) -> String {
    let fin = campo.iter().position(|b| *b == 0).unwrap_or(campo.len());
    String::from_utf8_lossy(&campo[..fin]).into_owned()
}

impl LectorTar {
    fn abrir(p: &Path) -> Result<LectorTar, String> {
        let mut magia = [0u8; 6];
        let n = fs::File::open(p)
            .and_then(|mut f| f.read(&mut magia))
            .map_err(|e| crate::ws::texto_os(&e))?;
        let m = &magia[..n];
        let f = fs::File::open(p).map_err(|e| crate::ws::texto_os(&e))?;
        let programa = if m.starts_with(b"BZh") {
            Some("bzip2")
        } else if m.starts_with(b"\xfd7zXZ") || m.starts_with(b"\x5d\x00\x00\x80") {
            Some("xz")
        } else if m.starts_with(b"\x28\xb5\x2f\xfd") {
            Some("zstd")
        } else {
            None
        };
        let (r, hijo): (Box<dyn Read>, Option<Child>) = if m.starts_with(b"\x1f\x8b\x08") {
            (Box::new(flate2::read::MultiGzDecoder::new(f)), None)
        } else if let Some(prog) = programa {
            let mut h = Command::new(prog)
                .args(["-dc"])
                .stdin(Stdio::from(f))
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| format!("No support for {prog}"))?;
            let salida = h.stdout.take().ok_or("sin salida")?;
            (Box::new(salida), Some(h))
        } else {
            (Box::new(f), None)
        };
        // Como «r|*» de Python: si el primer bloque no es un tar, no se abre.
        Ok(LectorTar {
            r,
            hijo,
            pendiente: 0,
            restante: 0,
            primero: true,
        })
    }

    fn bloque(&mut self) -> io::Result<Option<[u8; 512]>> {
        let mut b = [0u8; 512];
        let mut leidos = 0;
        while leidos < 512 {
            let n = self.r.read(&mut b[leidos..])?;
            if n == 0 {
                return if leidos == 0 {
                    Ok(None)
                } else {
                    Err(io::Error::other("unexpected end of data"))
                };
            }
            leidos += n;
        }
        Ok(Some(b))
    }

    fn saltar_resto(&mut self) -> io::Result<()> {
        let mut quedan = self.pendiente;
        let mut basura = vec![0u8; 1 << 16];
        while quedan > 0 {
            let n = self.r.read(&mut basura[..quedan.min(1 << 16) as usize])?;
            if n == 0 {
                return Err(io::Error::other("unexpected end of data"));
            }
            quedan -= n as u64;
        }
        self.pendiente = 0;
        self.restante = 0;
        Ok(())
    }

    fn leer_datos(&mut self, n: u64) -> io::Result<Vec<u8>> {
        // Solo son nombres largos: un tamaño enorme en la cabecera pediría esa memoria de golpe y tumbaría
        // el servidor.
        if n > 1 << 20 {
            return Err(io::Error::other("invalid header"));
        }
        let mut b = vec![0u8; n as usize];
        self.r.read_exact(&mut b)?;
        let relleno = (512 - n % 512) % 512;
        let mut basura = vec![0u8; relleno as usize];
        self.r.read_exact(&mut basura)?;
        Ok(b)
    }

    /// El siguiente miembro (los de nombre largo de GNU y los pax se consumen aquí, como tarfile).
    fn siguiente(&mut self) -> Result<Option<MiembroTar>, String> {
        self.saltar_resto().map_err(|e| e.to_string())?;
        let mut nombre_largo: Option<String> = None;
        loop {
            let Some(b) = self.bloque().map_err(|e| e.to_string())? else {
                if self.primero {
                    return Err("empty file".into());
                }
                return Ok(None);
            };
            if b.iter().all(|x| *x == 0) {
                if self.primero {
                    return Err("empty file".into());
                }
                return Ok(None);
            }
            let guardada = octal(&b[148..156]).map_err(|_| "bad checksum".to_string())?;
            let suma: u64 = b
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    if (148..156).contains(&i) {
                        32
                    } else {
                        u64::from(*x)
                    }
                })
                .sum();
            let suma_con_signo: i64 = b
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    if (148..156).contains(&i) {
                        32
                    } else {
                        i64::from(*x as i8)
                    }
                })
                .sum();
            if guardada != suma && guardada as i64 != suma_con_signo {
                return Err("bad checksum".into());
            }
            self.primero = false;
            let tipo = b[156];
            let tamano = octal(&b[124..136]).map_err(|e| e.to_string())?;
            match tipo {
                b'L' => {
                    let d = self.leer_datos(tamano).map_err(|e| e.to_string())?;
                    nombre_largo = Some(cadena(&d));
                    continue;
                }
                b'x' | b'g' => {
                    let d = self.leer_datos(tamano).map_err(|e| e.to_string())?;
                    if tipo == b'x'
                        && let Some(path) = pax_path(&d)
                    {
                        nombre_largo = Some(path);
                    }
                    continue;
                }
                _ => {}
            }
            let mut nombre = cadena(&b[0..100]);
            let ustar = &b[257..263] == b"ustar\0" || &b[257..263] == b"ustar ";
            if &b[257..263] == b"ustar\0" {
                let prefijo = cadena(&b[345..500]);
                if !prefijo.is_empty() {
                    nombre = format!("{prefijo}/{nombre}");
                }
            }
            let _ = ustar;
            if let Some(l) = nombre_largo.take() {
                nombre = l;
            }
            let mut tipo = tipo;
            if (tipo == b'0' || tipo == 0) && nombre.ends_with('/') {
                tipo = b'5';
            }
            if tipo == b'5' {
                nombre = nombre.trim_end_matches('/').to_string();
            }
            let tamano = if matches!(tipo, b'0' | 0 | b'7') {
                tamano
            } else if matches!(tipo, b'1' | b'2' | b'5' | b'3' | b'4' | b'6') {
                0
            } else {
                tamano
            };
            self.restante = tamano;
            self.pendiente = tamano + (512 - tamano % 512) % 512;
            return Ok(Some(MiembroTar { nombre, tipo, tamano }));
        }
    }
}

impl Read for LectorTar {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.restante == 0 {
            return Ok(0);
        }
        let n = buf.len().min(self.restante as usize);
        let leidos = self.r.read(&mut buf[..n])?;
        if leidos == 0 {
            return Err(io::Error::other("unexpected end of data"));
        }
        self.restante -= leidos as u64;
        self.pendiente -= leidos as u64;
        Ok(leidos)
    }
}

impl Drop for LectorTar {
    fn drop(&mut self) {
        if let Some(h) = self.hijo.as_mut() {
            let _ = h.kill();
            let _ = h.wait();
        }
    }
}

fn pax_path(d: &[u8]) -> Option<String> {
    let t = String::from_utf8_lossy(d);
    let mut camino = None;
    let mut resto: &str = &t;
    while !resto.is_empty() {
        let (largo, _) = resto.split_once(' ')?;
        let n: usize = largo.parse().ok()?;
        let registro = resto.get(..n)?;
        resto = &resto[n..];
        let cuerpo = registro.split_once(' ')?.1.trim_end_matches('\n');
        if let Some(v) = cuerpo.strip_prefix("path=") {
            camino = Some(v.to_string());
        }
    }
    camino
}

// ---------------------------------------------------------------------- lo que usan las herramientas

/// Lo que trae un comprimido, una línea por miembro (como archivos_leer de Python).
pub fn listar(p: &Path) -> Result<Vec<String>, String> {
    if let Some(miembros) = zip_miembros(p) {
        return Ok(miembros
            .iter()
            .take(300)
            .map(|m| format!("{} ({})", m.nombre, tamano(m.tamano as f64)))
            .collect());
    }
    let mut t = LectorTar::abrir(p)?;
    let mut lista = Vec::new();
    while let Some(m) = t.siguiente()? {
        lista.push(format!(
            "{} ({}){}",
            m.nombre,
            tamano(m.tamano as f64),
            if m.es_enlace() { " [enlace]" } else { "" }
        ));
        if lista.len() >= 300 {
            lista.push("… (hay más)".into());
            break;
        }
    }
    Ok(lista)
}

fn fuera(n: &str) -> Error {
    Error(format!(
        "El comprimido trae una ruta que se sale de su carpeta («{n}»): no lo extraigo."
    ))
}

fn normalizar(p: &Path) -> PathBuf {
    let mut r = PathBuf::from("/");
    for c in p.components() {
        match c {
            Component::ParentDir => {
                r.pop();
            }
            Component::Normal(n) => r.push(n),
            _ => {}
        }
    }
    r
}

fn revisar_nombre(destino: &Path, n: &str) -> Resultado<PathBuf> {
    let n = n.replace('\\', "/");
    let unidad = n.len() >= 2 && n.as_bytes()[0].is_ascii_alphabetic() && n.as_bytes()[1] == b':';
    if n.is_empty() || n.starts_with('/') || unidad || n.split('/').any(|p| p == "..") {
        return Err(fuera(&n));
    }
    let base = fs::canonicalize(destino).unwrap_or_else(|_| normalizar(destino));
    let final_ = normalizar(&base.join(&n));
    // Si ya existe algo en el camino (un enlace), se sigue como resolve() de Python.
    let resuelto = fs::canonicalize(&final_).unwrap_or(final_.clone());
    if !resuelto.starts_with(&base) || !final_.starts_with(&base) {
        return Err(fuera(&n));
    }
    Ok(final_)
}

fn copiar(fuente: &mut dyn Read, final_: &Path, total: &mut u64, limite: u64) -> Resultado<()> {
    use std::io::Write;
    if let Some(p) = final_.parent() {
        fs::create_dir_all(p)
            .map_err(|e| Error(format!("No pude extraerlo: {}", crate::ws::texto_os(&e))))?;
    }
    let mut f = fs::File::create(final_)
        .map_err(|e| Error(format!("No pude extraerlo: {}", crate::ws::texto_os(&e))))?;
    let _ = fs::set_permissions(final_, fs::Permissions::from_mode(0o600));
    let mut trozo = vec![0u8; 1 << 16];
    loop {
        let n = fuente
            .read(&mut trozo)
            .map_err(|e| Error(format!("No pude extraerlo: {e}")))?;
        if n == 0 {
            return Ok(());
        }
        *total += n as u64;
        if *total > limite {
            return Err(Error(format!(
                "Descomprimido pasa de {}: no lo extraigo (¿una bomba zip?).",
                tamano(limite as f64)
            )));
        }
        f.write_all(&trozo[..n])
            .map_err(|e| Error(format!("No pude extraerlo: {}", crate::ws::texto_os(&e))))?;
    }
}

fn crear_destino(destino: &Path) -> Resultado<()> {
    fs::create_dir(destino).map_err(|e| Error(format!("No pude extraerlo: {}", crate::ws::texto_os(&e))))?;
    let _ = fs::set_permissions(destino, fs::Permissions::from_mode(0o700));
    Ok(())
}

/// Saca un zip o tar a `destino` (una carpeta nueva): (archivos, bytes). Si algo no cuadra, el que llama borra.
pub fn extraer(p: &Path, destino: &Path, limite: u64) -> Resultado<(u64, u64)> {
    let (mut n, mut total) = (0u64, 0u64);
    if let Some(miembros) = zip_miembros(p) {
        if miembros.len() > 10_000 {
            return Err(Error::new(
                "El comprimido trae más de 10 000 archivos: no lo extraigo.",
            ));
        }
        for m in &miembros {
            if (m.atributos >> 16) & 0o170000 == 0o120000 {
                return Err(Error(format!(
                    "El comprimido trae un enlace («{}»): no lo extraigo.",
                    m.nombre
                )));
            }
            revisar_nombre(destino, &m.nombre)?;
        }
        crear_destino(destino)?;
        for m in &miembros {
            let final_ = revisar_nombre(destino, &m.nombre)?;
            if m.nombre.ends_with('/') {
                fs::create_dir_all(&final_)
                    .map_err(|e| Error(format!("No pude extraerlo: {}", crate::ws::texto_os(&e))))?;
                continue;
            }
            let mut fuente = abrir_miembro(p, m).map_err(|e| Error(format!("No pude extraerlo: {e}")))?;
            copiar(&mut fuente, &final_, &mut total, limite)?;
            n += 1;
        }
    } else {
        // En streaming y en una sola pasada: cada miembro se revisa al llegar y se cortan las bombas sin
        // descomprimir todo antes.
        let mut t = LectorTar::abrir(p)
            .map_err(|e| Error(format!("No es un zip ni un tar que se pueda abrir: {e}")))?;
        let primero = t.siguiente();
        let primero = match primero {
            Ok(m) => m,
            Err(e) => return Err(Error(format!("No es un zip ni un tar que se pueda abrir: {e}"))),
        };
        crear_destino(destino)?;
        let mut miembros = 0;
        let mut actual = primero;
        while let Some(m) = actual {
            miembros += 1;
            if miembros > 10_000 {
                return Err(Error::new(
                    "El comprimido trae más de 10 000 archivos: no lo extraigo.",
                ));
            }
            if !(m.es_archivo() || m.es_carpeta()) {
                return Err(Error(format!(
                    "El comprimido trae un enlace o un archivo especial («{}»): no lo extraigo.",
                    m.nombre
                )));
            }
            let final_ = revisar_nombre(destino, &m.nombre)?;
            if m.es_carpeta() {
                fs::create_dir_all(&final_)
                    .map_err(|e| Error(format!("No pude extraerlo: {}", crate::ws::texto_os(&e))))?;
            } else {
                copiar(&mut t, &final_, &mut total, limite)?;
                n += 1;
            }
            actual = t
                .siguiente()
                .map_err(|e| Error(format!("No pude extraerlo: {e}")))?;
        }
    }
    fn carpetas_700(d: &Path) {
        if let Ok(l) = fs::read_dir(d) {
            for e in l.flatten() {
                let p = e.path();
                if p.is_dir() && !e.file_type().map(|t| t.is_symlink()).unwrap_or(false) {
                    let _ = fs::set_permissions(&p, fs::Permissions::from_mode(0o700));
                    carpetas_700(&p);
                }
            }
        }
    }
    carpetas_700(destino);
    Ok((n, total))
}

/// Las filas de un CSV como las cuenta `csv.reader` (comillas, `""`, saltos de línea dentro de comillas).
pub fn csv_filas(t: &str, sep: char) -> Vec<Vec<String>> {
    let mut filas = Vec::new();
    let mut fila: Vec<String> = Vec::new();
    let mut campo = String::new();
    let mut comillas = false;
    let mut empezo = false; // la línea tiene algo
    let mut cs = t.chars().peekable();
    while let Some(c) = cs.next() {
        if comillas {
            if c == '"' {
                if cs.peek() == Some(&'"') {
                    cs.next();
                    campo.push('"');
                } else {
                    comillas = false;
                }
            } else {
                campo.push(c);
            }
            continue;
        }
        match c {
            '"' if campo.is_empty() => {
                comillas = true;
                empezo = true;
            }
            '\r' | '\n' => {
                if c == '\r' && cs.peek() == Some(&'\n') {
                    cs.next();
                }
                if empezo {
                    fila.push(std::mem::take(&mut campo));
                    filas.push(std::mem::take(&mut fila));
                } else {
                    filas.push(Vec::new());
                }
                empezo = false;
            }
            x if x == sep => {
                fila.push(std::mem::take(&mut campo));
                empezo = true;
            }
            x => {
                campo.push(x);
                empezo = true;
            }
        }
    }
    if empezo || comillas {
        fila.push(campo);
        filas.push(fila);
    }
    filas
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn csv_como_python() {
        assert_eq!(csv_filas("a,b,c\n1,2,3\n", ',').len(), 2);
        let f = csv_filas("a,\"b,\nc\",d\n\nx", ',');
        assert_eq!(f.len(), 3);
        assert_eq!(f[0], ["a", "b,\nc", "d"]);
        assert!(f[1].is_empty());
        assert_eq!(csv_filas("a\tb\n", '\t')[0].len(), 2);
    }

    #[test]
    fn nombres_que_se_salen() {
        let d = tempfile::tempdir().unwrap();
        let dest = d.path().join("x-extraido");
        for malo in ["../a", "/etc/passwd", "C:/win", "a/../../b", ""] {
            assert!(revisar_nombre(&dest, malo).is_err(), "{malo}");
        }
        assert_eq!(
            revisar_nombre(&dest, "a/b.txt").unwrap(),
            normalizar(&fs::canonicalize(d.path()).unwrap().join("x-extraido/a/b.txt"))
        );
    }

    #[test]
    fn una_cabecera_enorme_no_pide_memoria() {
        let mut b = [0u8; 512];
        b[0] = b'x';
        b[124..136].copy_from_slice(b"77777777777\0");
        b[156] = b'L';
        let suma: u32 = b
            .iter()
            .enumerate()
            .map(|(i, x)| {
                if (148..156).contains(&i) {
                    32
                } else {
                    u32::from(*x)
                }
            })
            .sum();
        b[148..156].copy_from_slice(format!("{suma:06o}\0 ").as_bytes());
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("bomba.tar");
        fs::write(&p, b).unwrap();
        assert!(listar(&p).is_err());
    }
}

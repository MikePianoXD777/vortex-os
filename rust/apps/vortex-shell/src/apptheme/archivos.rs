//! Leer y escribir los archivos de la persona sin dañarlos: byte por byte (aunque no sean UTF-8), de una sola vez y
//! respetando enlaces y permisos.

use super::{Fallo, Resultado};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use vortex_core::json::{J, cargar};

/// Los bytes que no son UTF-8 se guardan en el texto como U+10FF00 + byte (el `surrogateescape` de Python) y vuelven
/// a ser el mismo byte al escribir.
const CRUDO: u32 = 0x10FF00;

fn es_crudo(c: char) -> bool {
    (CRUDO + 0x80..=CRUDO + 0xFF).contains(&(c as u32))
}

pub fn a_texto(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len());
    let crudos =
        |s: &mut String, b: &[u8]| s.extend(b.iter().filter_map(|b| char::from_u32(CRUDO + u32::from(*b))));
    for trozo in bytes.utf8_chunks() {
        for c in trozo.valid().chars() {
            if es_crudo(c) {
                crudos(&mut s, c.encode_utf8(&mut [0; 4]).as_bytes());
            } else {
                s.push(c);
            }
        }
        crudos(&mut s, trozo.invalid());
    }
    s
}

pub fn a_bytes(texto: &str) -> Vec<u8> {
    let mut b = Vec::with_capacity(texto.len());
    for c in texto.chars() {
        if es_crudo(c) {
            b.push((c as u32 - CRUDO) as u8);
        } else {
            b.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    b
}

/// El estado que dejó el de Python puede traer bytes sueltos como `\udcXX`, que no son JSON para Rust: se pasan a los
/// de aquí.
fn sueltos(t: &str) -> String {
    let codigo = |s: &str| {
        s.strip_prefix("\\u")
            .and_then(|r| r.get(..4))
            .and_then(|h| u32::from_str_radix(h, 16).ok())
    };
    let mut s = String::with_capacity(t.len());
    let mut resto = t;
    while let Some(i) = resto.find('\\') {
        s.push_str(&resto[..i]);
        resto = &resto[i..];
        let largo = match codigo(resto) {
            Some(0xD800..=0xDBFF) if matches!(codigo(&resto[6..]), Some(0xDC00..=0xDFFF)) => 12,
            Some(c @ 0xDC80..=0xDCFF) => {
                s.extend(char::from_u32(CRUDO + c - 0xDC00));
                resto = &resto[6..];
                continue;
            }
            Some(0xD800..=0xDFFF) => {
                s.push('\u{fffd}');
                resto = &resto[6..];
                continue;
            }
            Some(_) => 6,
            None => 1 + resto[1..].chars().next().map_or(0, char::len_utf8),
        };
        s.push_str(&resto[..largo]);
        resto = &resto[largo..];
    }
    s + resto
}

pub fn leer(ruta: &Path) -> Resultado<String> {
    std::fs::read(ruta).map(|b| a_texto(&b)).map_err(Fallo::en(ruta))
}

pub fn leer_json(ruta: &Path) -> Option<J> {
    cargar(&std::fs::read_to_string(ruta).ok()?)
}

pub fn leer_estado(ruta: &Path) -> Option<J> {
    cargar(&sueltos(&std::fs::read_to_string(ruta).ok()?))
}

pub fn huella(datos: &[u8]) -> String {
    Sha256::digest(datos).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn huella_de(ruta: &Path) -> Option<String> {
    std::fs::read(ruta).ok().map(|b| huella(&b))
}

/// `os.path.normpath`: quita «.», «..» y barras de más sin mirar el disco.
pub fn normalizar(ruta: &Path) -> PathBuf {
    let mut s = PathBuf::new();
    for c in ruta.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                s.pop();
            }
            otro => s.push(otro),
        }
    }
    s
}

/// La ruta de verdad, con los enlaces resueltos, aunque el final todavía no exista (`os.path.realpath`).
pub fn real(ruta: &Path) -> PathBuf {
    let mut falta: Vec<std::ffi::OsString> = Vec::new();
    let mut p = ruta.to_path_buf();
    for _ in 0..100 {
        if let Ok(r) = std::fs::canonicalize(&p) {
            falta.iter().rev().for_each(|x| p = p.join(x));
            return normalizar(&falta.iter().rev().fold(r, |a, x| a.join(x)));
        }
        // Un enlace a algo que no existe: se sigue a donde apunta.
        if let Ok(destino) = std::fs::read_link(&p) {
            p = p.parent().unwrap_or(Path::new("/")).join(destino);
            continue;
        }
        match p.components().next_back() {
            Some(c @ (Component::Normal(_) | Component::ParentDir)) => falta.push(c.as_os_str().to_owned()),
            _ => break,
        }
        p.pop();
    }
    normalizar(ruta)
}

pub fn es_enlace(ruta: &Path) -> bool {
    ruta.symlink_metadata().is_ok_and(|m| m.is_symlink())
}

/// Si se puede escribir el archivo (y su carpeta), o crearlo.
pub fn se_puede_escribir(ruta: &Path) -> bool {
    use crate::sistema::se_puede_escribir as puede;
    let r = real(ruta);
    let carpeta = r.parent().unwrap_or(&r);
    if r.exists() {
        return puede(&r) && puede(carpeta);
    }
    carpeta.ancestors().find(|a| a.exists()).is_some_and(puede)
}

/// Escribe el archivo entero de una vez (en uno temporal y cambiándolo), con los permisos que tenía.
pub fn escribir(ruta: &Path, datos: &[u8]) -> Resultado<()> {
    static N: AtomicU32 = AtomicU32::new(0);
    let carpeta = ruta.parent().unwrap_or(Path::new("/"));
    std::fs::create_dir_all(carpeta).map_err(Fallo::en(carpeta))?;
    let modo = std::fs::metadata(ruta).map_or(0o644, |m| m.permissions().mode() & 0o7777);
    let nombre = ruta.file_name().unwrap_or_default().to_string_lossy();
    let n = N.fetch_add(1, Ordering::SeqCst);
    let tmp = carpeta.join(format!(".{nombre}.{}-{n}.tmp", std::process::id()));
    let todo = || -> std::io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(datos)?;
        f.sync_all()?;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(modo))?;
        std::fs::rename(&tmp, ruta)
    };
    todo().map_err(|e| {
        if e.kind() != std::io::ErrorKind::AlreadyExists {
            let _ = std::fs::remove_file(&tmp);
        }
        Fallo::en(&tmp)(e)
    })
}

/// Escribe un archivo de la persona: si es un enlace, el archivo al que apunta.
pub fn escribir_texto(ruta: &Path, texto: &str) -> Resultado<()> {
    if es_enlace(ruta) {
        return escribir(&real(ruta), &a_bytes(texto));
    }
    escribir(ruta, &a_bytes(texto))
}

pub fn borrar(ruta: &Path) -> Resultado<()> {
    std::fs::remove_file(ruta).map_err(Fallo::en(ruta))
}

/// Un valor suelto o una lista, como lista (`as_list`).
pub fn como_lista(j: Option<&J>) -> Vec<J> {
    match j {
        None => Vec::new(),
        Some(x) if x.nulo() => Vec::new(),
        Some(J::Lista(l)) => l.clone(),
        Some(x) => vec![x.clone()],
    }
}

pub fn textos(j: Option<&J>) -> Vec<String> {
    como_lista(j)
        .iter()
        .filter_map(J::texto)
        .map(String::from)
        .collect()
}

/// Los archivos que cumplen un patrón con `*`, `?` o `[…]` en cualquier parte de la ruta, en orden (`glob.glob`).
pub fn buscar(patron: &Path) -> Vec<PathBuf> {
    let mut rutas = vec![PathBuf::new()];
    for c in patron.components() {
        let parte = c.as_os_str().to_string_lossy();
        if !parte.contains(['*', '?', '[']) {
            rutas.iter_mut().for_each(|r| r.push(c));
            continue;
        }
        let Ok(re) = regex::Regex::new(&patron_a_regex(&parte)) else {
            return Vec::new();
        };
        rutas = rutas
            .iter()
            .filter_map(|r| std::fs::read_dir(r).ok())
            .flat_map(|d| d.flatten().map(|e| e.path()))
            .filter(|p| {
                let n = p.file_name().unwrap_or_default().to_string_lossy();
                (parte.starts_with('.') || !n.starts_with('.')) && re.is_match(&n)
            })
            .collect();
    }
    rutas.retain(|r| r.symlink_metadata().is_ok());
    rutas.sort_by(|a, b| a.as_os_str().cmp(b.as_os_str()));
    rutas
}

fn patron_a_regex(p: &str) -> String {
    let mut s = String::from("(?s)^");
    let mut resto = p;
    while let Some(c) = resto.chars().next() {
        resto = &resto[c.len_utf8()..];
        match c {
            '*' => s += ".*",
            '?' => s.push('.'),
            '[' => match resto.char_indices().skip(1).find(|(_, c)| *c == ']') {
                Some((fin, _)) => {
                    let dentro = resto[..fin].replace('\\', "\\\\").replace('[', "\\[");
                    s += &match dentro.strip_prefix('!') {
                        Some(d) => format!("[^{d}]"),
                        None => format!("[{dentro}]"),
                    };
                    resto = &resto[fin + 1..];
                }
                None => s += "\\[",
            },
            c => s += &regex::escape(c.encode_utf8(&mut [0; 4])),
        }
    }
    s + "$"
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn bytes_de_ida_y_vuelta() {
        for b in [
            &b"hola \xff\xfe raro\n"[..],
            "ñ\u{10ff85}x".as_bytes(),
            b"\xe2\x82",
            b"",
        ] {
            assert_eq!(a_bytes(&a_texto(b)), b);
        }
    }

    #[test]
    fn estado_de_python_con_bytes_sueltos() {
        let j = cargar(&sueltos(
            r#"{"a": "x\udcffy", "b": "\ud83d\ude00\\udcff\n", "c": "\ud800"}"#,
        ))
        .unwrap();
        assert_eq!(a_bytes(j.get("a").unwrap().texto().unwrap()), b"x\xffy");
        assert_eq!(j.get("b").unwrap().texto(), Some("😀\\udcff\n"));
        assert_eq!(j.get("c").unwrap().texto(), Some("\u{fffd}"));
    }

    #[test]
    fn rutas_reales() {
        let t = tempfile::tempdir().unwrap();
        let t = t.path().canonicalize().unwrap();
        std::fs::create_dir(t.join("a")).unwrap();
        std::os::unix::fs::symlink("a/no-existe", t.join("roto")).unwrap();
        assert_eq!(real(&t.join("a/x/y")), t.join("a/x/y"));
        assert_eq!(real(&t.join("roto")), t.join("a/no-existe"));
        assert_eq!(normalizar(Path::new("/a/./b//../c")), Path::new("/a/c"));
    }

    #[test]
    fn patrones() {
        let t = tempfile::tempdir().unwrap();
        for d in ["b.default", "a.work", ".oculta"] {
            std::fs::create_dir(t.path().join(d)).unwrap();
            std::fs::write(t.path().join(d).join("prefs.js"), "").unwrap();
        }
        let l = |p: &str| -> Vec<String> {
            buscar(&t.path().join(p))
                .iter()
                .map(|x| x.strip_prefix(t.path()).unwrap().to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(l("*/prefs.js"), ["a.work/prefs.js", "b.default/prefs.js"]);
        assert_eq!(l("[!a].*/prefs.js"), ["b.default/prefs.js"]);
        assert_eq!(l("*/nada"), Vec::<String>::new());
    }
}

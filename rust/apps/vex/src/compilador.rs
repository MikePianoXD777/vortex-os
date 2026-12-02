//! De C a ejecutable: busca gcc (o clang), lo llama y guarda el resultado en una caché para que
//! `vex corre` sea instantáneo la segunda vez.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Un error al compilar: o el programa tiene un error (con su mensaje bonito), o falló algo del sistema.
pub enum Fallo {
    Programa(crate::Diag),
    Sistema(String),
}

/// El compilador de C a usar: `$VEX_CC`, o el primero que exista de cc, gcc y clang.
pub fn buscar_cc() -> Option<String> {
    if let Ok(cc) = std::env::var("VEX_CC")
        && !cc.is_empty()
    {
        return Some(cc);
    }
    let path = std::env::var_os("PATH")?;
    for nombre in ["cc", "gcc", "clang"] {
        for dir in std::env::split_paths(&path) {
            if dir.join(nombre).is_file() {
                return Some(nombre.to_string());
            }
        }
    }
    None
}

/// Compila código C a un ejecutable en `salida`.
pub fn c_a_ejecutable(c: &str, salida: &Path) -> Result<(), String> {
    let cc = buscar_cc().ok_or_else(|| {
        "No encontré un compilador de C (gcc o clang), y Vex lo necesita para crear el programa.\n\n\
         Pista: instálalo con: sudo pacman -S base-devel"
            .to_string()
    })?;
    if let Some(dir) = salida.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir).map_err(|e| format!("No pude crear {}: {e}", dir.display()))?;
    }
    // Se escribe a un archivo temporal y luego se renombra: así dos `vex corre` a la vez no chocan.
    let tmp = salida.with_extension(format!("tmp{}", std::process::id()));
    let mut hijo = Command::new(&cc)
        .args([
            "-O2",
            "-std=gnu11",
            "-fwrapv",
            "-fno-strict-aliasing",
            "-pthread",
            "-w",
            "-s",
            "-x",
            "c",
            "-",
            "-o",
        ])
        .arg(&tmp)
        .arg("-lm")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("No pude correr el compilador de C ({cc}): {e}"))?;
    if let Some(mut entrada) = hijo.stdin.take() {
        entrada
            .write_all(c.as_bytes())
            .map_err(|e| format!("No pude pasarle el código a {cc}: {e}"))?;
    }
    let res = hijo.wait_with_output().map_err(|e| format!("{cc} falló: {e}"))?;
    if !res.status.success() {
        let _ = std::fs::remove_file(&tmp);
        let err = String::from_utf8_lossy(&res.stderr);
        let resumen: String = err.lines().take(12).collect::<Vec<_>>().join("\n");
        return Err(format!(
            "Esto es un error de Vex, no tuyo: el C que generé no compiló.\n\
             Avísale a Mike con el programa que lo causó, por favor.\n\n{resumen}"
        ));
    }
    std::fs::rename(&tmp, salida).map_err(|e| format!("No pude guardar {}: {e}", salida.display()))?;
    Ok(())
}

/// Compila un programa de Vex a un ejecutable.
pub fn compilar(archivo: &str, fuente: &str, salida: &Path) -> Result<(), Fallo> {
    let c = crate::compilar_a_c(archivo, fuente).map_err(Fallo::Programa)?;
    c_a_ejecutable(&c, salida).map_err(Fallo::Sistema)
}

fn fnv(datos: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for d in datos {
        for b in d.iter() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100000001b3);
        }
        h ^= 0xff;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn carpeta_cache() -> PathBuf {
    if let Some(x) = std::env::var_os("XDG_CACHE_HOME").filter(|x| !x.is_empty()) {
        return PathBuf::from(x).join("vex");
    }
    if let Some(h) = std::env::var_os("HOME") {
        return PathBuf::from(h).join(".cache/vex");
    }
    std::env::temp_dir().join("vex")
}

/// Compila (o reusa de la caché) y devuelve la ruta del ejecutable.
pub fn compilar_con_cache(archivo: &str, fuente: &str) -> Result<PathBuf, Fallo> {
    let cc = buscar_cc().unwrap_or_default();
    let clave = fnv(&[
        crate::VERSION.as_bytes(),
        include_bytes!("runtime.c"),
        cc.as_bytes(),
        archivo.as_bytes(),
        fuente.as_bytes(),
    ]);
    let nombre = Path::new(archivo)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("programa");
    let ruta = carpeta_cache().join(format!("{nombre}-{clave:016x}"));
    if ruta.is_file() {
        return Ok(ruta);
    }
    compilar(archivo, fuente, &ruta)?;
    Ok(ruta)
}

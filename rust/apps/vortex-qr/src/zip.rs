//! Varios archivos o carpetas en un .zip, sin comprimir (fotos y videos ya lo están y así no tarda).
#![allow(unsafe_code)] // localtime_r: la hora de cada archivo, como la guarda un .zip

use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

fn hora_local(segundos: i64) -> DateTime {
    // SAFETY: localtime_r solo lee `segundos` y escribe en `t`.
    let t = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&segundos, &mut t);
        t
    };
    let n = |x: i32| x.try_into().unwrap_or(0);
    let ano = (t.tm_year + 1900).try_into().unwrap_or(0);
    // Un .zip no guarda fechas de antes de 1980: esas quedan en 1980.
    DateTime::from_date_and_time(
        ano,
        n(t.tm_mon + 1),
        n(t.tm_mday),
        n(t.tm_hour),
        n(t.tm_min),
        n(t.tm_sec),
    )
    .unwrap_or_default()
}

/// Lo que hay dentro de una carpeta, con todo y sus carpetas (sin entrar a las que son enlaces).
fn archivos(dir: &Path, l: &mut Vec<PathBuf>) {
    let Ok(d) = std::fs::read_dir(dir) else {
        return;
    };
    let mut dentro = Vec::new();
    for e in d.flatten() {
        let p = e.path();
        if p.is_file() {
            l.push(p);
        } else if e.file_type().is_ok_and(|t| t.is_dir()) {
            dentro.push(p);
        }
    }
    dentro.iter().for_each(|p| archivos(p, l));
}

pub fn empaquetar(rutas: &[PathBuf], carpeta: &Path) -> io::Result<PathBuf> {
    let nombre = match rutas {
        [una] => una.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        _ => "Archivos de Vortexine".into(),
    };
    let destino = carpeta.join(format!("{nombre}.zip"));
    let mut z = ZipWriter::new(File::create(&destino)?);
    let mut puestos = std::collections::HashSet::new();
    for ruta in rutas {
        let mut l = Vec::new();
        if ruta.is_dir() {
            archivos(ruta, &mut l);
        } else {
            l.push(ruta.clone());
        }
        let base = ruta.parent().unwrap_or(Path::new("/"));
        for f in l {
            let mut entrada = File::open(&f)?;
            let m = entrada.metadata()?;
            let dentro = f.strip_prefix(base).unwrap_or(&f).to_string_lossy().into_owned();
            // Dos archivos con el mismo nombre (de carpetas distintas): el segundo es «2 nombre».
            let mut n = 1;
            let mut como = dentro.clone();
            while !puestos.insert(como.clone()) {
                n += 1;
                como = format!("{n} {dentro}");
            }
            let opciones = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored)
                .unix_permissions(m.mode())
                .last_modified_time(hora_local(m.mtime()))
                .large_file(m.len() >= 1 << 31);
            z.start_file(como, opciones).map_err(io::Error::other)?;
            io::copy(&mut entrada, &mut z)?;
        }
    }
    z.finish().map_err(io::Error::other)?;
    Ok(destino)
}

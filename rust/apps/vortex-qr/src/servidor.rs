//! El servidor HTTP que da el archivo: solo ese, solo con la clave del enlace, y por pedazos si el cel reanuda.

use crate::PUERTOS;
use regex::Regex;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Cómo va la bajada, para la ventana.
#[derive(Default)]
pub struct Estado {
    pub bajando: AtomicBool,
    pub listo: AtomicBool,
}

struct Pase {
    archivo: PathBuf,
    tam: u64,
    nombre: String,
    ruta: String,
    estado: Arc<Estado>,
}

/// Escucha en el primer puerto libre (en su propio hilo) y dice cuál fue.
pub fn abrir(archivo: PathBuf, clave: &str, ip: &str, estado: Arc<Estado>) -> io::Result<u16> {
    let pase = Arc::new(Pase {
        tam: archivo.metadata()?.len(),
        nombre: codificar(&archivo.file_name().unwrap_or_default().to_string_lossy()),
        ruta: format!("/{clave}"),
        archivo,
        estado,
    });
    let escucha = PUERTOS
        .into_iter()
        .find_map(|p| TcpListener::bind((ip, p)).ok())
        .ok_or_else(|| io::Error::other("sin puertos libres"))?;
    let puerto = escucha.local_addr()?.port();
    std::thread::spawn(move || {
        for cel in escucha.incoming().flatten() {
            let pase = pase.clone();
            std::thread::spawn(move || {
                // Si se corta (o el navegador solo se asomó), la ventana sigue esperando.
                let _ = pase.atender(cel);
            });
        }
    });
    Ok(puerto)
}

/// El nombre en la cabecera, como lo pide el RFC 5987 (`urllib.parse.quote`).
fn codificar(t: &str) -> String {
    t.bytes()
        .map(|b| match b {
            b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'.' | b'-' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Lo que pide el cel: todo o, si se cortó el wifi y reanuda, desde donde iba. De qué byte a cuál (sin incluirlo).
/// Nada si no tiene sentido.
fn rango(pedido: Option<&str>, tam: u64) -> Option<(u64, u64)> {
    let Some(p) = pedido else {
        return Some((0, tam));
    };
    let c = Regex::new(r"^bytes=([0-9]+)-([0-9]*)$")
        .unwrap()
        .captures(p.trim())?;
    let desde = c[1].parse().ok()?;
    let hasta = match &c[2] {
        "" => tam,
        n => n.parse::<u64>().unwrap_or(u64::MAX).saturating_add(1).min(tam),
    };
    (desde < hasta).then_some((desde, hasta))
}

impl Pase {
    fn atender(&self, mut cel: TcpStream) -> io::Result<()> {
        let mut lee = BufReader::new(cel.try_clone()?.take(64 * 1024));
        let mut linea = String::new();
        lee.read_line(&mut linea)?;
        let mut partes = linea.split_whitespace();
        let (metodo, ruta) = (partes.next().unwrap_or(""), partes.next().unwrap_or(""));
        let mut pedido = None;
        loop {
            let mut l = String::new();
            if lee.read_line(&mut l)? == 0 || l.trim_end().is_empty() {
                break;
            }
            if let Some((k, x)) = l.split_once(':')
                && k.eq_ignore_ascii_case("range")
            {
                pedido.get_or_insert_with(|| x.trim().to_string());
            }
        }
        let vacio =
            |estado: &str| format!("HTTP/1.0 {estado}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        if metodo != "GET" && metodo != "HEAD" {
            return cel.write_all(vacio("501 Not Implemented").as_bytes());
        }
        if ruta.split('?').next() != Some(&self.ruta) {
            return cel.write_all(vacio("404 Not Found").as_bytes());
        }
        let tam = self.tam;
        let Some((desde, hasta)) = rango(pedido.as_deref(), tam) else {
            let r = format!(
                "HTTP/1.0 416 Range Not Satisfiable\r\nContent-Range: bytes */{tam}\r\nContent-Length: 0\r\n\r\n"
            );
            return cel.write_all(r.as_bytes());
        };
        let (estado, parcial) = match pedido {
            Some(_) => (
                "206 Partial Content",
                format!("Content-Range: bytes {desde}-{}/{tam}\r\n", hasta - 1),
            ),
            None => ("200 OK", String::new()),
        };
        let cabeceras = format!(
            "HTTP/1.0 {estado}\r\nContent-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\n\
             Content-Length: {}\r\n{parcial}Content-Disposition: attachment; filename*=UTF-8''{}\r\n\r\n",
            hasta - desde,
            self.nombre
        );
        cel.write_all(cabeceras.as_bytes())?;
        if metodo == "HEAD" {
            return Ok(());
        }
        self.estado.bajando.store(true, Ordering::SeqCst);
        let mut f = File::open(&self.archivo)?;
        f.seek(SeekFrom::Start(desde))?;
        let mandado = io::copy(&mut f.take(hasta - desde), &mut cel)?;
        // Termina quien llega al último byte: un pedacito del principio no cierra la ventana.
        if mandado == hasta - desde {
            self.estado.listo.store(hasta == tam, Ordering::SeqCst);
        }
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rangos() {
        for (p, r) in [
            (None, Some((0, 100))),
            (Some("bytes=0-9"), Some((0, 10))),
            (Some(" bytes=10- "), Some((10, 100))),
            (Some("bytes=99-500"), Some((99, 100))),
            (Some("bytes=100-"), None),
            (Some("bytes=9-3"), None),
            (Some("bytes=-5"), None),
            (Some("bytes=0-1,4-5"), None),
        ] {
            assert_eq!(rango(p, 100), r, "{p:?}");
        }
        assert_eq!(rango(None, 0), Some((0, 0)));
        assert_eq!(rango(Some("bytes=0-"), 0), None);
    }
}

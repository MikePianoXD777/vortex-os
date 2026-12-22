//! Cliente WebSocket mínimo (RFC 6455), solo lo que hace falta para hablar con un navegador en 127.0.0.1.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Mutex;
use std::time::Duration;

/// Los errores de la conexión (el `ConnectionError`/`OSError` de Python).
#[derive(Debug, Clone)]
pub struct Cerrado(pub String);

impl std::fmt::Display for Cerrado {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub struct WebSocket {
    escritor: Mutex<TcpStream>,
    lector: Mutex<(TcpStream, Vec<u8>)>,
}

impl WebSocket {
    pub fn conectar(puerto: u16, ruta: &str, timeout: Duration) -> Result<WebSocket, Cerrado> {
        let dir = SocketAddr::from(([127, 0, 0, 1], puerto));
        let mut s = TcpStream::connect_timeout(&dir, timeout).map_err(|e| Cerrado(texto_os(&e)))?;
        let _ = s.set_read_timeout(Some(timeout));
        let clave = crate::base64::codificar(&crate::util::azar(16));
        let saludo = format!(
            "GET {ruta} HTTP/1.1\r\nHost: 127.0.0.1:{puerto}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: {clave}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        s.write_all(saludo.as_bytes())
            .map_err(|e| Cerrado(texto_os(&e)))?;
        let mut resp: Vec<u8> = Vec::new();
        let mut trozo = [0u8; 4096];
        let fin = loop {
            if let Some(i) = buscar(&resp, b"\r\n\r\n") {
                break i;
            }
            let n = s.read(&mut trozo).map_err(|e| Cerrado(texto_os(&e)))?;
            if n == 0 {
                return Err(Cerrado("El navegador cerró la conexión.".into()));
            }
            resp.extend_from_slice(&trozo[..n]);
        };
        let cabecera = &resp[..fin];
        let resto = resp[fin + 4..].to_vec();
        let primera = cabecera.split(|b| *b == b'\n').next().unwrap_or_default();
        let mut primera = primera.strip_suffix(b"\r").unwrap_or(primera).to_vec();
        primera.push(b' ');
        if buscar(&primera, b" 101 ").is_none() {
            return Err(Cerrado(
                "El navegador no aceptó la conexión (¿otra sesión de Claude lo está usando?).".into(),
            ));
        }
        let aceptado = crate::base64::codificar(&crate::sha1::sha1(
            format!("{clave}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(),
        ));
        if buscar(cabecera, aceptado.as_bytes()).is_none() {
            return Err(Cerrado("Respuesta WebSocket inválida.".into()));
        }
        let _ = s.set_read_timeout(None);
        let escritor = s.try_clone().map_err(|e| Cerrado(texto_os(&e)))?;
        Ok(WebSocket {
            escritor: Mutex::new(escritor),
            lector: Mutex::new((s, resto)),
        })
    }

    fn leer(estado: &mut (TcpStream, Vec<u8>), n: usize) -> Result<Vec<u8>, Cerrado> {
        let (s, resto) = estado;
        let mut trozo = vec![0u8; 1 << 16];
        while resto.len() < n {
            let leidos = s.read(&mut trozo).map_err(|e| Cerrado(texto_os(&e)))?;
            if leidos == 0 {
                return Err(Cerrado("Se cerró la conexión con el navegador.".into()));
            }
            resto.extend_from_slice(&trozo[..leidos]);
        }
        Ok(resto.drain(..n).collect())
    }

    fn enmascarar(datos: &mut [u8], mascara: &[u8]) {
        for (i, b) in datos.iter_mut().enumerate() {
            *b ^= mascara[i % 4];
        }
    }

    pub fn enviar(&self, datos: &[u8], opcode: u8) -> Result<(), Cerrado> {
        let n = datos.len();
        let mut marco = vec![0x80 | opcode];
        if n < 126 {
            marco.push(0x80 | n as u8);
        } else if n < 1 << 16 {
            marco.push(0x80 | 126);
            marco.extend_from_slice(&(n as u16).to_be_bytes());
        } else {
            marco.push(0x80 | 127);
            marco.extend_from_slice(&(n as u64).to_be_bytes());
        }
        let mascara = crate::util::azar(4);
        marco.extend_from_slice(&mascara);
        let mut cuerpo = datos.to_vec();
        Self::enmascarar(&mut cuerpo, &mascara);
        marco.extend_from_slice(&cuerpo);
        let mut e = self.escritor.lock().unwrap_or_else(|p| p.into_inner());
        e.write_all(&marco).map_err(|e| Cerrado(texto_os(&e)))
    }

    pub fn enviar_texto(&self, t: &str) -> Result<(), Cerrado> {
        self.enviar(t.as_bytes(), 1)
    }

    /// El siguiente mensaje de texto (contesta los ping solo).
    pub fn recibir(&self) -> Result<String, Cerrado> {
        let mut estado = self.lector.lock().unwrap_or_else(|p| p.into_inner());
        let mut mensaje: Vec<u8> = Vec::new();
        loop {
            let cab = Self::leer(&mut estado, 2)?;
            let (b1, b2) = (cab[0], cab[1]);
            let (fin, op) = (b1 & 0x80 != 0, b1 & 0x0F);
            let mut n = u64::from(b2 & 0x7F);
            if n == 126 {
                let l = Self::leer(&mut estado, 2)?;
                n = u64::from(u16::from_be_bytes([l[0], l[1]]));
            } else if n == 127 {
                let l = Self::leer(&mut estado, 8)?;
                n = u64::from_be_bytes(l.try_into().unwrap_or([0; 8]));
            }
            let mascara = if b2 & 0x80 != 0 {
                Some(Self::leer(&mut estado, 4)?)
            } else {
                None
            };
            let mut datos = Self::leer(&mut estado, n as usize)?;
            if let Some(m) = mascara {
                Self::enmascarar(&mut datos, &m);
            }
            match op {
                8 => return Err(Cerrado("El navegador cerró la conexión.".into())),
                9 => {
                    self.enviar(&datos, 10)?;
                    continue;
                }
                10 => continue,
                1 | 2 => mensaje = datos,
                _ => mensaje.extend_from_slice(&datos),
            }
            if fin {
                return Ok(String::from_utf8_lossy(&mensaje).into_owned());
            }
        }
    }

    pub fn cerrar(&self) {
        let _ = self.enviar(b"\x03\xe8", 8);
        if let Ok(e) = self.escritor.lock() {
            let _ = e.shutdown(std::net::Shutdown::Both);
        }
    }
}

fn buscar(pajar: &[u8], aguja: &[u8]) -> Option<usize> {
    pajar.windows(aguja.len()).position(|w| w == aguja)
}

/// El texto de un error de sistema como lo da Python («[Errno 111] Connection refused»).
pub fn texto_os(e: &std::io::Error) -> String {
    match e.raw_os_error() {
        Some(n) => {
            let t = e.to_string();
            let t = t.split(" (os error").next().unwrap_or(&t).to_string();
            format!("[Errno {n}] {t}")
        }
        None if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::WouldBlock => {
            "timed out".into()
        }
        None => e.to_string(),
    }
}

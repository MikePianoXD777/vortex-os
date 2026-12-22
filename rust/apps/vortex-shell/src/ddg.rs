//! `get_ddg_links.py`: busca fondos en las imágenes de DuckDuckGo. Escribe una línea «miniatura|imagen» por cada una
//! de 1920×1080 o más; `ddg_search.sh` las va bajando. El panel lo pausa o lo corta con un archivo de control.

use crate::decir;
use regex::Regex;
use std::collections::HashSet;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use vortex_core::json::{J, cargar};

const PAUSA_MAX: Duration = Duration::from_secs(600);
const NAVEGADOR: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) \
                         Chrome/120.0.0.0 Safari/537.36";

fn carpeta() -> PathBuf {
    std::env::var_os("QS_RUN_WALLPAPER")
        .map_or_else(|| PathBuf::from("/tmp/quickshell/wallpaper"), PathBuf::from)
}

/// «run», «pause» o «stop».
fn control() -> String {
    std::fs::read_to_string(carpeta().join("ddg_search_control"))
        .map_or_else(|_| "run".into(), |t| t.trim().to_string())
}

/// `urllib.parse.quote`: todo menos letras, números, `_.-~` y lo que se diga.
fn codificar(t: &str, ademas: &str) -> String {
    let mut s = String::new();
    for b in t.bytes() {
        let c = b as char;
        if b.is_ascii_alphanumeric() || "_.-~".contains(c) || (b.is_ascii() && ademas.contains(c)) {
            s.push(c);
        } else {
            s += &format!("%{b:02X}");
        }
    }
    s
}

/// `urllib.parse.urlencode`: como `codificar`, con «+» en los espacios.
fn parametros(pares: &[(&str, &str)]) -> String {
    let c = |t: &str| codificar(t, " ").replace(' ', "+");
    let l: Vec<String> = pares.iter().map(|(k, x)| format!("{}={}", c(k), c(x))).collect();
    l.join("&")
}

/// Las galletas de DuckDuckGo entre una petición y otra, en un archivo que se borra al terminar.
struct Galletas(Option<PathBuf>);

impl Galletas {
    fn nuevas() -> Self {
        use std::os::unix::fs::OpenOptionsExt;
        let r = std::env::temp_dir().join(format!("vortex-ddg-{}.galletas", std::process::id()));
        let _ = std::fs::remove_file(&r);
        let bien = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&r)
            .is_ok();
        Self(bien.then_some(r))
    }
}

impl Drop for Galletas {
    fn drop(&mut self) {
        if let Some(r) = &self.0 {
            let _ = std::fs::remove_file(r);
        }
    }
}

fn bajar(url: &str, acepta: &str, viene_de: &str, galletas: &Galletas) -> Option<String> {
    let mut c = Command::new("curl");
    c.args([
        "-fsSL",
        "--connect-timeout",
        "10",
        "--max-time",
        "30",
        "-A",
        NAVEGADOR,
    ]);
    c.args(["-H", &format!("Accept: {acepta}")]);
    c.args(["-H", "Accept-Language: en-US,en;q=0.5"]);
    c.args(["-H", &format!("Referer: {viene_de}")]);
    if let Some(g) = &galletas.0 {
        c.arg("-b").arg(g).arg("-c").arg(g);
    }
    c.arg("--").arg(url).stdin(Stdio::null());
    let o = vortex_core::procesos::correr(&mut c, Duration::from_secs(35))?;
    o.status
        .success()
        .then(|| String::from_utf8(o.stdout).ok())
        .flatten()
}

/// La clave que DuckDuckGo pone en la página y pide en cada búsqueda.
pub fn vqd(html: &str) -> Option<String> {
    [r"vqd=([0-9a-zA-Z_-]+)", r#"vqd['"]?\s*:\s*['"]?([0-9a-zA-Z_-]+)"#]
        .iter()
        .find_map(|r| Some(Regex::new(r).unwrap().captures(html)?[1].to_string()))
}

/// `int(x)` de Python para lo que puede venir en el JSON.
fn entero(j: Option<&J>) -> Option<i64> {
    match j {
        None => Some(0),
        Some(J::V(serde_json::Value::Number(n))) => n.as_i64().or_else(|| n.as_f64().map(|x| x as i64)),
        Some(j) => j.texto()?.trim().parse().ok(),
    }
}

/// Una página de resultados: escribe los que sirven y devuelve la siguiente. Nada si hay que terminar.
fn pagina(t: &str, vistas: &mut HashSet<String>) -> Option<String> {
    let datos = cargar(t)?;
    for r in datos.get("results").and_then(J::lista).unwrap_or_default() {
        if entero(r.get("width"))? < 1920 || entero(r.get("height"))? < 1080 {
            continue;
        }
        let campo = |k: &str| r.get(k).and_then(J::texto).filter(|x| !x.is_empty());
        if let (Some(mini), Some(imagen)) = (campo("thumbnail"), campo("image"))
            && vistas.insert(imagen.to_string())
            && !decir(&format!("{mini}|{imagen}\n"))
        {
            return None; // ddg_search.sh ya cerró
        }
    }
    datos
        .get("next")
        .and_then(J::texto)
        .filter(|x| !x.is_empty())
        .map(String::from)
}

pub fn orden(args: &[String]) -> i32 {
    let Some(busqueda) = args.first() else {
        return 0;
    };
    let busqueda = format!("{} wallpaper", busqueda.trim());
    let galletas = Galletas::nuevas();
    let buscador = format!(
        "https://duckduckgo.com/?q={}&iar=images&iax=images&ia=images&kp=1",
        codificar(&busqueda, "/")
    );
    let html = "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8";
    let mut clave = None;
    for _ in 0..3 {
        match bajar(&buscador, html, "https://duckduckgo.com/", &galletas) {
            Some(t) => clave = vqd(&t),
            None => std::thread::sleep(Duration::from_secs(1)),
        }
        if clave.is_some() {
            break;
        }
    }
    let Some(clave) = clave else {
        return 0;
    };
    let mut siguiente: Option<String> = None;
    let mut vistas = HashSet::new();
    for _ in 0..5 {
        let mut estado = control();
        if estado == "stop" {
            break;
        }
        let pausa = Instant::now();
        while estado == "pause" {
            if pausa.elapsed() >= PAUSA_MAX {
                return 0;
            }
            std::thread::sleep(Duration::from_secs(1));
            estado = control();
        }
        let url = match &siguiente {
            Some(s) => {
                let mut u = format!("https://duckduckgo.com{s}");
                if !u.contains("p=1") {
                    u += "&p=1";
                }
                if !u.contains("vqd=") {
                    u += &format!("&vqd={clave}");
                }
                u
            }
            None => format!(
                "https://duckduckgo.com/i.js?{}",
                parametros(&[
                    ("l", "us-en"),
                    ("o", "json"),
                    ("q", &busqueda),
                    ("vqd", &clave),
                    ("f", ",,,"),
                    ("p", "1"),
                    ("ex", "-1"),
                ])
            ),
        };
        let acepta = "application/json, text/javascript, */*; q=0.01";
        siguiente = bajar(&url, acepta, &buscador, &galletas).and_then(|t| pagina(&t, &mut vistas));
        if siguiente.is_none() {
            break;
        }
    }
    0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn urls_como_urllib() {
        assert_eq!(codificar("montaña/azul 4k+", "/"), "monta%C3%B1a/azul%204k%2B");
        assert_eq!(
            parametros(&[("q", "a b/ñ"), ("f", ",,,")]),
            "q=a+b%2F%C3%B1&f=%2C%2C%2C"
        );
    }

    #[test]
    fn clave_de_la_pagina() {
        assert_eq!(vqd("x&vqd=4-12_a&y").as_deref(), Some("4-12_a"));
        assert_eq!(vqd("{vqd: \"4-9\"}").as_deref(), Some("4-9"));
        assert_eq!(vqd("nada"), None);
    }
}

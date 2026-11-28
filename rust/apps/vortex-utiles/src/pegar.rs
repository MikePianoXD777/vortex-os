//! Pegar limpio (4.6, Super+Shift+V): pega lo copiado como texto simple, sin el formato de la página, sin
//! espacios invisibles y sin los rastreadores de los enlaces (`?utm_source=…`, `fbclid`, `si=` de YouTube…). Lo
//! limpio se queda en el portapapeles. Solo corre al presionar el atajo.

use std::io::Write;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use crate::salida;

/// Parámetros de rastreo que se quitan de cualquier enlace.
const RASTREO: &[&str] = &[
    "fbclid",
    "gclid",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "yclid",
    "twclid",
    "ttclid",
    "igshid",
    "igsh",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "ref_src",
    "ref_url",
    "spm",
    "si_source",
    "trk",
    "mkt_tok",
];
/// Los que se quitan solo en ciertos sitios (en otros pueden ser parte de la página).
const RASTREO_SITIO: &[(&str, &[&str])] = &[
    ("youtube.com", &["si", "feature", "pp"]),
    ("youtu.be", &["si", "feature"]),
    ("spotify.com", &["si", "context"]),
    ("x.com", &["s", "t"]),
    ("twitter.com", &["s", "t"]),
    ("instagram.com", &["utm_source", "igsh"]),
    (
        "tiktok.com",
        &["_r", "_t", "is_from_webapp", "sender_device", "sender_web_id"],
    ),
    (
        "amazon.",
        &[
            "ref", "ref_", "pd_rd_r", "pd_rd_w", "pd_rd_wg", "pf_rd_p", "pf_rd_r", "psc", "th", "crid",
            "sprefix", "dib", "dib_tag",
        ],
    ),
];

fn es_rastreo(host: &str, clave: &str) -> bool {
    let c = clave.to_ascii_lowercase();
    c.starts_with("utm_")
        || RASTREO.contains(&c.as_str())
        || RASTREO_SITIO
            .iter()
            .any(|(sitio, claves)| host.contains(sitio) && claves.contains(&c.as_str()))
}

/// Un enlace sin sus parámetros de rastreo.
pub fn limpiar_enlace(url: &str) -> String {
    let (sin_ancla, ancla) = match url.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (url, None),
    };
    let Some((base, consulta)) = sin_ancla.split_once('?') else {
        return url.to_string();
    };
    let host = base
        .split("://")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .unwrap_or("")
        .to_ascii_lowercase();
    let quedan: Vec<&str> = consulta
        .split('&')
        .filter(|p| !p.is_empty())
        .filter(|p| !es_rastreo(&host, p.split('=').next().unwrap_or("")))
        .collect();
    let mut out = base.to_string();
    if !quedan.is_empty() {
        out.push('?');
        out.push_str(&quedan.join("&"));
    }
    if let Some(a) = ancla {
        out.push('#');
        out.push_str(a);
    }
    out
}

/// El texto limpio: espacios raros a espacios normales, sin caracteres invisibles ni espacios al final de cada
/// línea, saltos de línea de Windows a los normales y los enlaces sin rastreadores.
pub fn limpiar(texto: &str) -> String {
    let t: String = texto
        .replace("\r\n", "\n")
        .chars()
        .filter_map(|c| match c {
            '\u{00A0}' | '\u{2007}' | '\u{202F}' | '\u{2009}' | '\u{200A}' | '\u{3000}' => Some(' '),
            '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{00AD}' => None,
            '\r' => Some('\n'),
            c => Some(c),
        })
        .collect();
    let lineas: Vec<String> = t
        .split('\n')
        .map(|l| {
            l.split(' ')
                .map(|palabra| {
                    if palabra.starts_with("http://") || palabra.starts_with("https://") {
                        limpiar_enlace(palabra)
                    } else {
                        palabra.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
                .trim_end()
                .to_string()
        })
        .collect();
    lineas.join("\n").trim_matches('\n').to_string()
}

/// Las terminales pegan con Ctrl+Shift+V.
const TERMINALES: &[&str] = &[
    "kitty",
    "foot",
    "alacritty",
    "org.wezfurlong.wezterm",
    "ghostty",
    "com.mitchellh.ghostty",
    "konsole",
    "xterm",
    "org.gnome.ptyxis",
    "org.gnome.console",
];

pub fn principal() -> i32 {
    let Some(texto) = salida(
        "wl-paste",
        &["--no-newline", "--type", "text/plain;charset=utf-8"],
    )
    .or_else(|| salida("wl-paste", &["--no-newline", "--type", "text"])) else {
        return 1;
    };
    let limpio = limpiar(&texto);
    let Ok(mut hijo) = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return 1;
    };
    if let Some(mut e) = hijo.stdin.take() {
        let _ = e.write_all(limpio.as_bytes());
    }
    let _ = hijo.wait();
    let clase = salida("hyprctl", &["activewindow", "-j"])
        .and_then(|j| serde_json::from_str::<serde_json::Value>(&j).ok())
        .and_then(|v| v.get("class").and_then(|c| c.as_str()).map(str::to_lowercase))
        .unwrap_or_default();
    // Un momento para que sueltes Super y Shift.
    sleep(Duration::from_millis(150));
    let teclas: &[&str] = if TERMINALES.contains(&clase.as_str()) {
        &["-M", "ctrl", "-M", "shift", "v", "-m", "shift", "-m", "ctrl"]
    } else {
        &["-M", "ctrl", "v", "-m", "ctrl"]
    };
    i32::from(!crate::correr("wtype", teclas))
}

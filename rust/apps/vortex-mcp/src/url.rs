//! Las URLs como las ve `urllib.parse` de Python: partirlas, ocultar sus secretos, y saber si llevan a este
//! equipo, a la red local, a correo o a mensajes.

use regex::Regex;
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::LazyLock;

/// Lo que da `urllib.parse.urlsplit`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Partes {
    pub scheme: String,
    pub netloc: String,
    pub path: String,
    pub query: String,
    pub fragment: String,
}

const CARACTERES_ESQUEMA: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+-.";

/// `urllib.parse.urlsplit(url)` (con `allow_fragments=True`).
pub fn partir(url: &str) -> Partes {
    // Python quita los espacios y controles del principio y borra tabuladores y saltos de línea.
    let url: String = url
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    let mut resto = url.as_str();
    let mut scheme = String::new();
    if let Some(i) = resto.find(':')
        && i > 0
        && resto[..i].chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && resto[..i].chars().all(|c| CARACTERES_ESQUEMA.contains(c))
    {
        scheme = resto[..i].to_ascii_lowercase();
        resto = &resto[i + 1..];
    }
    let mut netloc = String::new();
    if let Some(r) = resto.strip_prefix("//") {
        let fin = r.find(['/', '?', '#']).unwrap_or(r.len());
        netloc = r[..fin].to_string();
        resto = &r[fin..];
    }
    let (resto, fragment) = match resto.split_once('#') {
        Some((a, b)) => (a, b.to_string()),
        None => (resto, String::new()),
    };
    let (path, query) = match resto.split_once('?') {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (resto.to_string(), String::new()),
    };
    Partes {
        scheme,
        netloc,
        path,
        query,
        fragment,
    }
}

impl Partes {
    fn sin_usuario(&self) -> &str {
        self.netloc
            .rsplit_once('@')
            .map_or(self.netloc.as_str(), |(_, h)| h)
    }

    /// `.hostname`: en minúsculas, sin usuario, sin puerto y sin corchetes (None si está vacío).
    pub fn hostname(&self) -> Option<String> {
        let h = self.sin_usuario();
        let h = if let Some(r) = h.strip_prefix('[') {
            r.split_once(']').map_or(r, |(a, _)| a)
        } else {
            h.split_once(':').map_or(h, |(a, _)| a)
        };
        (!h.is_empty()).then(|| h.to_lowercase())
    }

    /// `.port`: Ok(None) sin puerto; Err si no es un número de 0 a 65535 (Python lanza ValueError).
    #[allow(clippy::result_unit_err)] // como el ValueError de Python: solo importa que falló
    pub fn port(&self) -> Result<Option<u16>, ()> {
        let h = self.sin_usuario();
        let puerto = match h.split_once('[') {
            Some((_, entre)) => entre
                .split_once(']')
                .map_or("", |(_, b)| b)
                .split_once(':')
                .map_or("", |(_, p)| p),
            None => h.split_once(':').map_or("", |(_, p)| p),
        };
        if puerto.is_empty() {
            return Ok(None);
        }
        if !puerto.chars().all(|c| c.is_ascii_digit()) {
            return Err(());
        }
        puerto
            .parse::<u32>()
            .ok()
            .filter(|p| *p <= 65535)
            .map(|p| Some(p as u16))
            .ok_or(())
    }
}

/// `urllib.parse.unquote` (los `%XX` como UTF-8, con reemplazo si no son válidos).
pub fn unquote(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(a), Some(c)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push(a * 16 + c);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

/// `urllib.parse.parse_qsl(q, keep_blank_values=True)`.
pub fn parse_qsl(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (unquote(&k.replace('+', " ")), unquote(&v.replace('+', " ")))
        })
        .collect()
}

/// `urllib.parse.quote_plus(s, safe)`.
pub fn quote_plus(s: &str, safe: &str) -> String {
    let mut out = String::new();
    for &c in s.as_bytes() {
        let ch = c as char;
        if ch.is_ascii_alphanumeric() || "_.-~".contains(ch) || (c < 128 && safe.contains(ch)) {
            out.push(ch);
        } else if ch == ' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{c:02X}"));
        }
    }
    out
}

/// `urllib.parse.urlencode(pares, safe=…)`.
pub fn urlencode(pares: &[(String, String)], safe: &str) -> String {
    pares
        .iter()
        .map(|(k, v)| format!("{}={}", quote_plus(k, safe), quote_plus(v, safe)))
        .collect::<Vec<_>>()
        .join("&")
}

/// `urllib.parse.urlunsplit`.
pub fn unir(scheme: &str, netloc: &str, path: &str, query: &str, fragment: &str) -> String {
    let mut url = path.to_string();
    if !netloc.is_empty() || (!scheme.is_empty() && path.starts_with("//")) {
        let p = if !url.is_empty() && !url.starts_with('/') {
            format!("/{url}")
        } else {
            url
        };
        url = format!("//{netloc}{p}");
    }
    if !scheme.is_empty() {
        url = format!("{scheme}:{url}");
    }
    if !query.is_empty() {
        url = format!("{url}?{query}");
    }
    if !fragment.is_empty() {
        url = format!("{url}#{fragment}");
    }
    url
}

static PARAM_SENSIBLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)token|secret|passw|pwd|api[-_]?key|key$|session|auth|code|sig|signature|credential")
        .unwrap()
});
pub static CAB_SENSIBLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)authorization|cookie|token|secret|passw|api[-_]?key|session|csrf|xsrf|auth|signature")
        .unwrap()
});

/// Quita usuario:contraseña y los parámetros con pinta de secreto de una URL.
pub fn ocultar_url(url: &str) -> String {
    let u = partir(url);
    if !u.scheme.starts_with("http") {
        return crate::util::cortar(url, 300).to_string();
    }
    let mut netloc = u.hostname().unwrap_or_default();
    match u.port() {
        Ok(Some(p)) => netloc.push_str(&format!(":{p}")),
        Ok(None) => {}
        Err(()) => return crate::util::cortar(url, 300).to_string(),
    }
    let q: Vec<(String, String)> = parse_qsl(&u.query)
        .into_iter()
        .map(|(k, v)| {
            let v = if PARAM_SENSIBLE.is_match(&k) {
                "[oculto]".to_string()
            } else {
                v
            };
            (k, v)
        })
        .collect();
    let r = unir(&u.scheme, &netloc, &u.path, &urlencode(&q, "[]/:"), "");
    crate::util::cortar(&r, 500).to_string()
}

/// Lo único que el navegador de Claude abre y lee: http, https y about:blank.
pub fn url_permitida(url: &str) -> bool {
    let url = url.trim();
    if url.is_empty() || url == "about:blank" || url == "about:srcdoc" {
        return true;
    }
    matches!(partir(url).scheme.as_str(), "http" | "https")
}

/// Correo y mensajes: no se leen ni se abren.
pub const HOSTS_PRIVADOS: [&str; 12] = [
    "mail.google.com",
    "outlook.live.com",
    "outlook.office.com",
    "outlook.office365.com",
    "mail.yahoo.com",
    "mail.proton.me",
    "web.whatsapp.com",
    "web.telegram.org",
    "messenger.com",
    "www.messenger.com",
    "discord.com",
    "www.discord.com",
];
const RUTAS_PRIVADAS: [(&str, &str); 6] = [
    ("instagram.com", "/direct"),
    ("www.instagram.com", "/direct"),
    ("facebook.com", "/messages"),
    ("www.facebook.com", "/messages"),
    ("x.com", "/messages"),
    ("twitter.com", "/messages"),
];
const HOSTS_LOCALES: [&str; 4] = ["localhost", "127.0.0.1", "::1", "[::1]"];

pub fn privada(url: &str) -> bool {
    let u = partir(url);
    let h = u.hostname().unwrap_or_default();
    HOSTS_PRIVADOS.contains(&h.as_str())
        || RUTAS_PRIVADAS
            .iter()
            .any(|(ho, ru)| h == *ho && u.path.starts_with(ru))
}

pub fn es_local(url: &str) -> bool {
    HOSTS_LOCALES.contains(&partir(url).hostname().unwrap_or_default().as_str())
}

/// Si el nombre lleva a este equipo o a la red local (127.x, 10.x, 192.168.x, fe80::…).
pub fn es_interna(host: &str) -> bool {
    let host = host.trim_matches(['[', ']']).to_lowercase();
    if host.is_empty()
        || host == "localhost"
        || [".local", ".lan", ".internal", ".home"]
            .iter()
            .any(|s| host.ends_with(s))
    {
        return true;
    }
    let Ok(ips) = (host.as_str(), 0u16).to_socket_addrs() else {
        return false;
    };
    ips.map(|a| a.ip()).any(|ip| ip_interna(&ip))
}

/// is_private, is_loopback, is_link_local, is_reserved, is_unspecified o is_multicast del `ipaddress` de Python.
pub fn ip_interna(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            let n = u32::from(*v);
            let en = |red: u32, bits: u32| n >> (32 - bits) == red >> (32 - bits);
            v.is_loopback()
                || v.is_private()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_multicast()
                || o[0] == 0
                || o[0] >= 240
                || en(0xC000_0000, 29)
                || en(0xC000_00AA, 31)
                || en(0xC000_0200, 24)
                || en(0xC612_0000, 15)
                || en(0xC633_6400, 24)
                || en(0xCB00_7100, 24)
        }
        IpAddr::V6(v) => {
            if let Some(v4) = v.to_ipv4_mapped() {
                return ip_interna(&IpAddr::V4(v4));
            }
            let s = v.segments();
            v.is_loopback()
                || v.is_unspecified()
                || v.is_multicast()
                || (s[0] & 0xffc0) == 0xfe80
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] == 0x2001 && s[1] < 0x0200)
                || (s[0] == 0x2001 && s[1] == 0x0db8)
                || s[0] == 0x2002
                // is_reserved: todo lo que no es 2000::/3 (y no es de arriba)
                || s[0] < 0x2000
                || s[0] >= 0x4000
        }
    }
}

/// `urllib.parse.urljoin(base, otra)` (lo que hace falta para seguir una redirección).
pub fn unir_url(base: &str, otra: &str) -> String {
    let o = partir(otra);
    if !o.scheme.is_empty() {
        return otra.to_string();
    }
    let b = partir(base);
    if otra.starts_with("//") {
        return format!("{}:{otra}", b.scheme);
    }
    if otra.is_empty() {
        return base.to_string();
    }
    let (path, query) = if o.path.is_empty() {
        (
            b.path.clone(),
            if o.query.is_empty() {
                b.query.clone()
            } else {
                o.query.clone()
            },
        )
    } else if o.path.starts_with('/') {
        (normalizar_ruta(&o.path), o.query.clone())
    } else {
        let dir = b.path.rsplit_once('/').map_or("", |(d, _)| d);
        (normalizar_ruta(&format!("{dir}/{}", o.path)), o.query.clone())
    };
    unir(&b.scheme, &b.netloc, &path, &query, &o.fragment)
}

fn normalizar_ruta(p: &str) -> String {
    let mut partes: Vec<&str> = Vec::new();
    let segmentos: Vec<&str> = p.split('/').collect();
    for (i, s) in segmentos.iter().enumerate() {
        match *s {
            "." => {
                if i == segmentos.len() - 1 {
                    partes.push("");
                }
            }
            ".." => {
                if partes.len() > 1 {
                    partes.pop();
                }
                if i == segmentos.len() - 1 {
                    partes.push("");
                }
            }
            otro => partes.push(otro),
        }
    }
    let r = partes.join("/");
    if r.starts_with('/') { r } else { format!("/{r}") }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn partir_como_urllib() {
        let u = partir("HTTPS://Ana:clave@Ejemplo.COM:8443/a/b?x=1&token=s3#frag");
        assert_eq!(u.scheme, "https");
        assert_eq!(u.netloc, "Ana:clave@Ejemplo.COM:8443");
        assert_eq!(u.path, "/a/b");
        assert_eq!(u.query, "x=1&token=s3");
        assert_eq!(u.fragment, "frag");
        assert_eq!(u.hostname().as_deref(), Some("ejemplo.com"));
        assert_eq!(u.port(), Ok(Some(8443)));
        assert_eq!(partir("http://[::1]:8000/").hostname().as_deref(), Some("::1"));
        assert_eq!(partir("http://[::1]:8000/").port(), Ok(Some(8000)));
        assert_eq!(partir("http://h:abc/").port(), Err(()));
        assert_eq!(partir("about:blank").scheme, "about");
        assert_eq!(partir("localhost:8080").scheme, "localhost");
    }

    #[test]
    fn ocultar_url_quita_secretos() {
        assert_eq!(
            ocultar_url("https://ana:clave@ejemplo.com/a?x=1&token=s3cr3t&q=hola mundo#f"),
            "https://ejemplo.com/a?x=1&token=[oculto]&q=hola+mundo"
        );
        assert_eq!(ocultar_url("http://127.0.0.1:8765/"), "http://127.0.0.1:8765/");
        assert_eq!(ocultar_url("about:blank"), "about:blank");
        assert_eq!(ocultar_url("http://h:abc/x"), "http://h:abc/x");
        assert_eq!(
            ocultar_url("http://h/?code=1&a=%2F"),
            "http://h/?code=[oculto]&a=/"
        );
    }

    #[test]
    fn que_se_abre_y_que_no() {
        for (url, debe) in [
            ("file:///etc/passwd", false),
            ("view-source:http://x/", false),
            ("about:config", false),
            ("chrome://settings", false),
            ("javascript:alert(1)", false),
            ("data:text/html,hola", false),
            ("http://127.0.0.1/", true),
            ("https://ejemplo.com", true),
            ("about:blank", true),
            ("", true),
        ] {
            assert_eq!(url_permitida(url), debe, "{url}");
        }
        assert!(privada("https://mail.google.com/mail/u/0"));
        assert!(privada("https://www.instagram.com/direct/inbox"));
        assert!(!privada("https://www.instagram.com/vortex"));
        assert!(es_local("http://localhost:3000/"));
        assert!(!es_local("https://ejemplo.com/"));
        assert!(
            es_interna("localhost")
                && es_interna("nas.local")
                && es_interna("127.0.0.1")
                && es_interna("192.168.1.4")
        );
        assert!(es_interna("[::1]") && es_interna("10.0.0.1") && es_interna("fe80::1"));
        assert!(!es_interna("8.8.8.8") && !es_interna("2606:4700::1111"));
    }

    #[test]
    fn redirecciones_relativas() {
        assert_eq!(unir_url("http://h/a/b?x=1", "/c"), "http://h/c");
        assert_eq!(unir_url("http://h/a/b", "c?d=1"), "http://h/a/c?d=1");
        assert_eq!(unir_url("http://h/a/b", "../c"), "http://h/c");
        assert_eq!(unir_url("http://h/a", "https://otro/x"), "https://otro/x");
        assert_eq!(unir_url("https://h/a", "//otro/x"), "https://otro/x");
    }
}

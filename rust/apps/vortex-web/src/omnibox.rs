//! La barra de direcciones: decide si lo que escribiste es una dirección o una búsqueda, y parte una
//! dirección en dominio y resto para pintarla (el dominio en blanco, lo demás en gris).

/// El buscador de fábrica (Google) o el que elija la persona. `{}` es donde va lo buscado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buscador {
    pub nombre: String,
    pub plantilla: String,
}

impl Default for Buscador {
    fn default() -> Self {
        Self::google()
    }
}

impl Buscador {
    pub fn google() -> Self {
        Self {
            nombre: "Google".into(),
            plantilla: "https://www.google.com/search?q={}".into(),
        }
    }
    pub fn duckduckgo() -> Self {
        Self {
            nombre: "DuckDuckGo".into(),
            plantilla: "https://duckduckgo.com/?q={}".into(),
        }
    }
    pub fn brave() -> Self {
        Self {
            nombre: "Brave Search".into(),
            plantilla: "https://search.brave.com/search?q={}".into(),
        }
    }
    /// Los buscadores que se ofrecen en el menú.
    pub fn todos() -> Vec<Self> {
        vec![Self::google(), Self::duckduckgo(), Self::brave()]
    }
    /// La dirección de la búsqueda de `texto`.
    pub fn buscar(&self, texto: &str) -> String {
        self.plantilla.replace("{}", &codificar(texto.trim()))
    }
}

/// Codifica para la consulta de una URL (espacios como «+»).
pub fn codificar(texto: &str) -> String {
    let mut s = String::with_capacity(texto.len() * 3);
    for b in texto.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => s.push(b as char),
            b' ' => s.push('+'),
            _ => s.push_str(&format!("%{b:02X}")),
        }
    }
    s
}

const ESQUEMAS: [&str; 7] = [
    "http://",
    "https://",
    "file://",
    "about:",
    "data:",
    "view-source:",
    "webkit://",
];

/// Lo escrito en la barra → la dirección a abrir. `None` si está vacío.
pub fn interpretar(texto: &str, buscador: &Buscador) -> Option<String> {
    let t = texto.trim();
    if t.is_empty() {
        return None;
    }
    let minus = t.to_ascii_lowercase();
    if ESQUEMAS.iter().any(|e| minus.starts_with(e)) {
        return Some(t.to_string());
    }
    if t.starts_with('/') {
        return Some(format!("file://{t}"));
    }
    if t.contains(char::is_whitespace) {
        return Some(buscador.buscar(t));
    }
    let host = t.split(['/', '?', '#']).next().unwrap_or(t);
    let (nombre, puerto) = match host.rsplit_once(':') {
        Some((n, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (n, Some(p)),
        Some(_) => return Some(buscador.buscar(t)),
        None => (host, None),
    };
    let nombre_min = nombre.to_ascii_lowercase();
    let local = nombre_min == "localhost" || nombre_min.ends_with(".localhost") || es_ipv4(nombre);
    if local {
        return Some(format!("http://{t}"));
    }
    if parece_dominio(nombre) {
        // Con puerto se asume un servidor de la casa o de pruebas: http. Si no, https.
        return Some(if puerto.is_some() {
            format!("http://{t}")
        } else {
            format!("https://{t}")
        });
    }
    Some(buscador.buscar(t))
}

fn es_ipv4(s: &str) -> bool {
    let partes: Vec<&str> = s.split('.').collect();
    partes.len() == 4
        && partes
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 3 && p.parse::<u16>().is_ok_and(|n| n <= 255))
}

fn parece_dominio(s: &str) -> bool {
    let Some((resto, tld)) = s.rsplit_once('.') else {
        return false;
    };
    !resto.is_empty()
        && tld.len() >= 2
        && tld.chars().all(|c| c.is_alphabetic())
        && s.split('.').all(|parte| {
            !parte.is_empty()
                && !parte.starts_with('-')
                && !parte.ends_with('-')
                && parte.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
}

/// El dominio de una dirección, sin «www.» (vacío si no tiene).
pub fn dominio(url: &str) -> String {
    let sin_esquema = url.split_once("://").map(|(_, r)| r).unwrap_or("");
    let host = sin_esquema.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once('@').map(|(_, h)| h).unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host).to_ascii_lowercase();
    host.strip_prefix("www.").map(str::to_string).unwrap_or(host)
}

/// Para pintar en la barra: (dominio, resto). La «https://» y la «/» final no se enseñan.
pub fn partir_para_barra(url: &str) -> (String, String) {
    let Some((esquema, resto)) = url.split_once("://") else {
        return (String::new(), url.to_string());
    };
    let corte = resto.find(['/', '?', '#']).unwrap_or(resto.len());
    let (host, ruta) = resto.split_at(corte);
    let host = host.strip_prefix("www.").unwrap_or(host);
    let ruta = if ruta == "/" { "" } else { ruta };
    if esquema == "https" {
        (host.to_string(), ruta.to_string())
    } else {
        (format!("{esquema}://{host}"), ruta.to_string())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn i(t: &str) -> String {
        interpretar(t, &Buscador::google()).unwrap()
    }

    #[test]
    fn direcciones_y_busquedas() {
        assert_eq!(i("youtube.com"), "https://youtube.com");
        assert_eq!(
            i("es.wikipedia.org/wiki/Linux"),
            "https://es.wikipedia.org/wiki/Linux"
        );
        assert_eq!(i("https://web.whatsapp.com/"), "https://web.whatsapp.com/");
        assert_eq!(i("localhost:8765"), "http://localhost:8765");
        assert_eq!(i("192.168.1.10"), "http://192.168.1.10");
        assert_eq!(i("mi-servidor.lan:3000/x"), "http://mi-servidor.lan:3000/x");
        assert_eq!(i("about:blank"), "about:blank");
        assert_eq!(i("/home/vortex/a.pdf"), "file:///home/vortex/a.pdf");
        assert_eq!(i("vortexine os"), "https://www.google.com/search?q=vortexine+os");
        assert_eq!(i("linux"), "https://www.google.com/search?q=linux");
        assert_eq!(i("3.5"), "https://www.google.com/search?q=3.5");
        assert_eq!(
            i("¿qué es rust?"),
            "https://www.google.com/search?q=%C2%BFqu%C3%A9+es+rust%3F"
        );
        assert_eq!(i("niño.mx"), "https://niño.mx");
        assert!(interpretar("   ", &Buscador::google()).is_none());
    }

    #[test]
    fn dominio_y_barra() {
        assert_eq!(dominio("https://www.youtube.com/watch?v=1"), "youtube.com");
        assert_eq!(dominio("http://user@localhost:8080/"), "localhost");
        assert_eq!(dominio("about:blank"), "");
        assert_eq!(
            partir_para_barra("https://www.youtube.com/watch?v=1"),
            ("youtube.com".into(), "/watch?v=1".into())
        );
        assert_eq!(
            partir_para_barra("https://neusco.mx/"),
            ("neusco.mx".into(), "".into())
        );
        assert_eq!(
            partir_para_barra("http://localhost:8765/a"),
            ("http://localhost:8765".into(), "/a".into())
        );
    }
}

//! «Ver código de la página» (Ctrl+U): el HTML de una página resaltado por colores y partido en líneas
//! (cada una en su `<span class="l">`, para numerarlas con CSS). Lo que trae la página siempre sale
//! escapado: aquí no se ejecuta nada de ella.

/// Escapa texto para meterlo en HTML.
pub fn escapar(t: &str) -> String {
    let mut s = String::with_capacity(t.len() + t.len() / 8);
    for c in t.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            _ => s.push(c),
        }
    }
    s
}

/// Junta los pedazos en líneas: ningún `<span>` cruza un salto de línea.
struct Salida {
    lineas: Vec<String>,
    actual: String,
}

impl Salida {
    fn poner(&mut self, clase: Option<&str>, texto: &str) {
        for (i, parte) in texto.split('\n').enumerate() {
            if i > 0 {
                self.lineas.push(std::mem::take(&mut self.actual));
            }
            let parte = parte.strip_suffix('\r').unwrap_or(parte);
            if parte.is_empty() {
                continue;
            }
            match clase {
                Some(c) => {
                    self.actual.push_str("<span class=\"");
                    self.actual.push_str(c);
                    self.actual.push_str("\">");
                    self.actual.push_str(&escapar(parte));
                    self.actual.push_str("</span>");
                }
                None => self.actual.push_str(&escapar(parte)),
            }
        }
    }
}

fn empieza_sin_mayus(b: &[u8], i: usize, con: &str) -> bool {
    b.len() >= i + con.len() && b[i..i + con.len()].eq_ignore_ascii_case(con.as_bytes())
}

fn buscar_desde(t: &str, i: usize, que: &str) -> Option<usize> {
    t[i..].find(que).map(|p| i + p)
}

/// Dónde cierra `</nombre` (sin importar mayúsculas), desde `i`.
fn cierre_de(b: &[u8], i: usize, nombre: &str) -> Option<usize> {
    let mut j = i;
    while j + 2 + nombre.len() <= b.len() {
        if b[j] == b'<'
            && b[j + 1] == b'/'
            && b[j + 2..j + 2 + nombre.len()].eq_ignore_ascii_case(nombre.as_bytes())
        {
            return Some(j);
        }
        j += 1;
    }
    None
}

/// Las líneas del código resaltado, ya en HTML. Clases: `tag`, `atr`, `val`, `com` (comentario),
/// `doc` (doctype), `pun` (signos), `js` y `css` (lo de dentro de `<script>` y `<style>`).
pub fn resaltar(fuente: &str) -> Vec<String> {
    let b = fuente.as_bytes();
    let n = b.len();
    let mut s = Salida {
        lineas: Vec::new(),
        actual: String::new(),
    };
    let mut i = 0;
    let mut crudo: Option<String> = None;
    while i < n {
        if let Some(etiqueta) = crudo.take() {
            let fin = cierre_de(b, i, &etiqueta).unwrap_or(n);
            let clase = if etiqueta == "style" { "css" } else { "js" };
            s.poner(Some(clase), &fuente[i..fin]);
            i = fin;
            continue;
        }
        if b[i] != b'<' {
            let fin = buscar_desde(fuente, i, "<").unwrap_or(n);
            s.poner(None, &fuente[i..fin]);
            i = fin;
            continue;
        }
        if empieza_sin_mayus(b, i, "<!--") {
            let fin = buscar_desde(fuente, i + 4, "-->").map_or(n, |p| p + 3);
            s.poner(Some("com"), &fuente[i..fin]);
            i = fin;
            continue;
        }
        if empieza_sin_mayus(b, i, "<!") || empieza_sin_mayus(b, i, "<?") {
            let fin = buscar_desde(fuente, i, ">").map_or(n, |p| p + 1);
            s.poner(Some("doc"), &fuente[i..fin]);
            i = fin;
            continue;
        }
        let cierra = i + 1 < n && b[i + 1] == b'/';
        let inicio_nombre = i + 1 + usize::from(cierra);
        if inicio_nombre >= n || !b[inicio_nombre].is_ascii_alphabetic() {
            s.poner(None, "<");
            i += 1;
            continue;
        }
        s.poner(Some("pun"), if cierra { "</" } else { "<" });
        let mut j = inicio_nombre;
        while j < n && (b[j].is_ascii_alphanumeric() || b[j] == b'-' || b[j] == b':') {
            j += 1;
        }
        let nombre = fuente[inicio_nombre..j].to_ascii_lowercase();
        s.poner(Some("tag"), &fuente[inicio_nombre..j]);
        let mut autocierre = false;
        // Los atributos, hasta el «>».
        loop {
            if j >= n {
                break;
            }
            match b[j] {
                b'>' => {
                    s.poner(Some("pun"), ">");
                    j += 1;
                    break;
                }
                b'/' if j + 1 < n && b[j + 1] == b'>' => {
                    s.poner(Some("pun"), "/>");
                    autocierre = true;
                    j += 2;
                    break;
                }
                c if c.is_ascii_whitespace() || c == b'/' => {
                    let ini = j;
                    while j < n
                        && (b[j].is_ascii_whitespace() || (b[j] == b'/' && b.get(j + 1) != Some(&b'>')))
                    {
                        j += 1;
                    }
                    s.poner(None, &fuente[ini..j]);
                }
                b'=' => {
                    s.poner(Some("pun"), "=");
                    j += 1;
                    if j < n && (b[j] == b'"' || b[j] == b'\'') {
                        let comilla = b[j] as char;
                        let fin = fuente[j + 1..].find(comilla).map_or(n, |p| j + 1 + p + 1);
                        s.poner(Some("val"), &fuente[j..fin]);
                        j = fin;
                    } else {
                        let ini = j;
                        while j < n && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                            j += 1;
                        }
                        s.poner(Some("val"), &fuente[ini..j]);
                    }
                }
                _ => {
                    let ini = j;
                    while j < n && !b[j].is_ascii_whitespace() && !matches!(b[j], b'=' | b'>' | b'/') {
                        j += 1;
                    }
                    s.poner(Some("atr"), &fuente[ini..j]);
                }
            }
        }
        if !cierra && !autocierre && (nombre == "script" || nombre == "style") {
            crudo = Some(nombre);
        }
        i = j;
    }
    s.lineas.push(s.actual);
    s.lineas
}

fn peso(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0)).replace('.', ",")
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}

/// La página del visor: el código original y el de después de JavaScript, resaltados.
pub fn pagina(url: &str, sitio: &str, original: Option<&str>, actual: Option<&str>) -> String {
    let lineas_o = original.map(resaltar).unwrap_or_default();
    let lineas_a = actual.map(resaltar).unwrap_or_default();
    let html = |l: &[String]| {
        let mut s = String::with_capacity(l.iter().map(|x| x.len() + 24).sum());
        for x in l {
            s.push_str("<span class=\"l\">");
            s.push_str(x);
            s.push_str("</span>");
        }
        s
    };
    let ver_original = original.is_some();
    let aviso = if original.is_none() {
        "<div class=\"aviso\">No se pudo leer el código original de esta página; se muestra el de después de JavaScript.</div>"
    } else {
        ""
    };
    let plantilla = include_str!("codigo.html")
        .replace("@@TITULO@@", &escapar(&format!("Código de {sitio}")))
        .replace("@@SITIO@@", &escapar(sitio))
        .replace("@@URL@@", &escapar(url))
        .replace("@@AVISO@@", aviso)
        .replace("@@PULSADO_O@@", if ver_original { "true" } else { "false" })
        .replace("@@PULSADO_A@@", if ver_original { "false" } else { "true" })
        .replace("@@CLASE_O@@", if ver_original { "" } else { "oculto" })
        .replace("@@CLASE_A@@", if ver_original { "oculto" } else { "" })
        .replace("@@LINEAS_O@@", &lineas_o.len().to_string())
        .replace("@@LINEAS_A@@", &lineas_a.len().to_string())
        .replace("@@PESO_O@@", &peso(original.map_or(0, str::len)))
        .replace("@@PESO_A@@", &peso(actual.map_or(0, str::len)));
    // El código va al final y sin `replace`: así nada de lo que traiga la página cuenta como marcador.
    let (antes, resto) = plantilla.split_once("@@ORIGINAL@@").unwrap_or((&plantilla, ""));
    let (medio, despues) = resto.split_once("@@ACTUAL@@").unwrap_or((resto, ""));
    [antes, &html(&lineas_o), medio, &html(&lineas_a), despues].concat()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn etiquetas_y_atributos() {
        let l = resaltar(r#"<a href="/x" class=b>hola & adiós</a>"#);
        assert_eq!(l.len(), 1);
        assert_eq!(
            l[0],
            "<span class=\"pun\">&lt;</span><span class=\"tag\">a</span> <span class=\"atr\">href</span>\
             <span class=\"pun\">=</span><span class=\"val\">&quot;/x&quot;</span> <span class=\"atr\">class</span>\
             <span class=\"pun\">=</span><span class=\"val\">b</span><span class=\"pun\">&gt;</span>hola &amp; adiós\
             <span class=\"pun\">&lt;/</span><span class=\"tag\">a</span><span class=\"pun\">&gt;</span>"
        );
    }

    #[test]
    fn una_linea_por_linea_y_spans_cerrados() {
        let fuente = "<!doctype html>\n<!-- uno\ndos -->\n<p>\r\n</p>";
        let l = resaltar(fuente);
        assert_eq!(l.len(), fuente.lines().count());
        assert_eq!(l[1], "<span class=\"com\">&lt;!-- uno</span>");
        assert_eq!(l[2], "<span class=\"com\">dos --&gt;</span>");
        for linea in &l {
            assert_eq!(linea.matches("<span").count(), linea.matches("</span>").count());
        }
    }

    #[test]
    fn script_y_style_van_crudos() {
        let l = resaltar("<script>if (a < b) x = \"<p>\";</script><STYLE>p>a{}</STYLE>");
        let todo = l.join("");
        assert!(todo.contains("<span class=\"js\">if (a &lt; b) x = &quot;&lt;p&gt;&quot;;</span>"));
        assert!(todo.contains("<span class=\"css\">p&gt;a{}</span>"));
        assert!(todo.ends_with("<span class=\"pun\">&gt;</span>"));
    }

    #[test]
    fn no_se_rompe_con_basura() {
        for t in [
            "<",
            "<a",
            "<a href=\"",
            "< b",
            "a<3",
            "<!--",
            "<script>",
            "ñ<é ü=\"ö\">",
            "<a/b>",
        ] {
            let l = resaltar(t);
            assert!(!l.is_empty());
        }
    }

    #[test]
    fn el_codigo_no_cuenta_como_marcador() {
        let h = pagina(
            "https://a.mx/",
            "a.mx",
            Some("<p>@@ACTUAL@@</p>"),
            Some("<p>después</p>"),
        );
        assert!(h.contains("&gt;</span>@@ACTUAL@@<span"));
        assert!(h.contains("después"));
        assert!(!h.contains("@@ORIGINAL@@"));
        assert!(h.contains("<h1>Código de a.mx</h1>"));
    }

    #[test]
    fn sin_original_muestra_el_de_despues() {
        let h = pagina("https://a.mx/", "a.mx", None, Some("<p>x</p>"));
        assert!(h.contains("No se pudo leer el código original"));
        assert!(h.contains("<pre id=\"actual\" class=\"\""));
    }
}

//! Los mensajes de error de Vex: claros, en español y señalando el lugar exacto, al estilo de Elm.
//!
//! ```text
//! ── NOMBRE QUE NO CONOZCO ─────────────────────────── hola.vx:3:9
//!
//! No conozco «nombr».
//!
//!   3 │ muestra(nombr)
//!     │         ^^^^^
//!
//! Pista: ¿quisiste decir «nombre»?
//! ```

/// Un pedazo del archivo fuente, en bytes: `inicio..fin`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub inicio: usize,
    pub fin: usize,
}

impl Span {
    pub fn new(inicio: usize, fin: usize) -> Self {
        Span { inicio, fin }
    }

    /// El pedazo que va del inicio de `self` al fin de `otro`.
    pub fn hasta(self, otro: Span) -> Span {
        Span::new(self.inicio.min(otro.inicio), self.fin.max(otro.fin))
    }
}

/// Un error de compilación.
#[derive(Clone, Debug)]
pub struct Diag {
    /// Título corto en mayúsculas («NO SE PUEDE SUMAR»).
    pub titulo: String,
    pub span: Span,
    /// La explicación, en frases completas.
    pub mensaje: String,
    /// Una sugerencia de cómo arreglarlo.
    pub pista: Option<String>,
}

impl Diag {
    pub fn new(titulo: &str, span: Span, mensaje: impl Into<String>) -> Self {
        Diag {
            titulo: titulo.to_uppercase(),
            span,
            mensaje: mensaje.into(),
            pista: None,
        }
    }

    pub fn pista(mut self, pista: impl Into<String>) -> Self {
        self.pista = Some(pista.into());
        self
    }
}

pub type Res<T> = Result<T, Diag>;

/// Línea (desde 1) y columna (desde 1, en caracteres) de un byte del archivo.
pub fn linea_columna(fuente: &str, byte: usize) -> (usize, usize) {
    let byte = byte.min(fuente.len());
    let antes = &fuente[..fuente.floor_char_boundary(byte)];
    let linea = antes.matches('\n').count() + 1;
    let inicio_linea = antes.rfind('\n').map_or(0, |i| i + 1);
    let columna = antes[inicio_linea..].chars().count() + 1;
    (linea, columna)
}

/// El texto de la línea `n` (desde 1), sin el salto.
pub fn texto_linea(fuente: &str, n: usize) -> &str {
    fuente.lines().nth(n.saturating_sub(1)).unwrap_or("")
}

const ANCHO: usize = 64;

/// Dibuja el error para la terminal. Con `color`, usa los colores ANSI.
pub fn mostrar(d: &Diag, archivo: &str, fuente: &str, color: bool) -> String {
    let (rojo, cian, negrita, tenue, fin) = if color {
        ("\x1b[31m", "\x1b[36m", "\x1b[1m", "\x1b[2m", "\x1b[0m")
    } else {
        ("", "", "", "", "")
    };
    let (linea, columna) = linea_columna(fuente, d.span.inicio);
    let lugar = format!("{archivo}:{linea}:{columna}");
    let usado = 3 + d.titulo.chars().count() + 2 + lugar.chars().count();
    let guiones = "─".repeat(ANCHO.saturating_sub(usado).max(3));
    let mut s = format!("{cian}── {} {guiones} {lugar}{fin}\n\n", d.titulo);
    s.push_str(&d.mensaje);
    s.push_str("\n\n");

    // La línea con el error, y las flechitas debajo.
    let texto = texto_linea(fuente, linea);
    let ancho_num = linea.to_string().len();
    let visible: String = texto.replace('\t', "    ");
    s.push_str(&format!(
        "{tenue}{linea:>w$} │{fin} {visible}\n",
        w = ancho_num + 2
    ));
    let antes: String = texto.chars().take(columna - 1).collect();
    let sangria = antes.replace('\t', "    ").chars().count();
    // Cuántos caracteres subrayar: lo que abarca el span dentro de esta línea (mínimo 1).
    let inicio_linea_byte = d.span.inicio - antes.len().min(d.span.inicio);
    let fin_linea_byte = inicio_linea_byte + texto.len();
    let fin_span = d.span.fin.clamp(d.span.inicio, fin_linea_byte.max(d.span.inicio));
    let subrayado = fuente
        .get(d.span.inicio..fin_span)
        .map_or(1, |t| t.replace('\t', "    ").chars().count())
        .max(1);
    s.push_str(&format!(
        "{tenue}{:>w$} │{fin} {}{rojo}{negrita}{}{fin}\n",
        "",
        " ".repeat(sangria),
        "^".repeat(subrayado),
        w = ancho_num + 2
    ));
    if let Some(p) = &d.pista {
        s.push_str(&format!("\n{negrita}Pista:{fin} {p}\n"));
    }
    s
}

/// Distancia de edición entre dos palabras (para el «¿quisiste decir…?»). Dos letras cambiadas de
/// lugar («lagro» por «largo») cuentan como un solo error.
pub fn distancia(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, fila) in d.iter_mut().enumerate() {
        fila[0] = i;
    }
    for (j, x) in d[0].iter_mut().enumerate() {
        *x = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let costo = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j - 1] + costo)
                .min(d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[a.len()][b.len()]
}

/// El nombre más parecido a `buscado` entre `opciones`, si se parece lo suficiente.
pub fn parecido<'a>(buscado: &str, opciones: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let limite = (buscado.chars().count() / 3).clamp(1, 3);
    opciones
        .into_iter()
        .filter(|o| *o != buscado)
        .map(|o| (distancia(buscado, o), o))
        .filter(|(d, _)| *d <= limite)
        .min_by_key(|(d, o)| (*d, o.len()))
        .map(|(_, o)| o)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn linea_y_columna() {
        let f = "uno\ndós tres\n";
        assert_eq!(linea_columna(f, 0), (1, 1));
        assert_eq!(linea_columna(f, 4), (2, 1));
        // «dós» tiene un carácter de dos bytes: «tres» empieza en el byte 9, columna 5.
        assert_eq!(linea_columna(f, 9), (2, 5));
    }

    #[test]
    fn sugerencias() {
        assert_eq!(parecido("nombr", ["nombre", "numero"]), Some("nombre"));
        assert_eq!(parecido("xyz", ["nombre"]), None);
        assert_eq!(parecido("lagro", ["largo", "lee_linea"]), Some("largo"));
    }

    #[test]
    fn dibujo() {
        let f = "var x = 1\nmuestra(nombr)\n";
        let d = Diag::new("nombre que no conozco", Span::new(18, 23), "No conozco «nombr».")
            .pista("¿quisiste decir «nombre»?");
        let s = mostrar(&d, "hola.vx", f, false);
        assert!(s.contains("hola.vx:2:9"), "{s}");
        assert!(s.contains("  2 │ muestra(nombr)"), "{s}");
        assert!(s.contains("    │         ^^^^^"), "{s}");
        assert!(s.contains("Pista: ¿quisiste decir «nombre»?"), "{s}");
    }
}

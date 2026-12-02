//! Lo que ayuda mientras se escribe: los errores de Vex en vivo (en español, con su pista) y las
//! sugerencias para completar palabras.

use serde::Serialize;

/// Un error encontrado en el texto del editor.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Problema {
    /// Línea y columna (desde 1), para mostrarlas.
    pub linea: usize,
    pub columna: usize,
    /// Dónde está en el texto, en unidades de UTF-16 (como cuenta las posiciones el editor de Qt).
    pub inicio: usize,
    pub fin: usize,
    pub titulo: String,
    pub mensaje: String,
    pub pista: String,
}

/// Cuántas unidades de UTF-16 hay antes del byte `byte` de `texto`.
pub fn utf16_hasta(texto: &str, byte: usize) -> usize {
    let mut b = byte.min(texto.len());
    while !texto.is_char_boundary(b) {
        b -= 1;
    }
    texto[..b].chars().map(char::len_utf16).sum()
}

/// Revisa un programa de Vex sin compilarlo. Vacío = sin errores.
pub fn revisar_vex(fuente: &str) -> Vec<Problema> {
    match vex::revisar(fuente) {
        Ok(_) => Vec::new(),
        Err(d) => {
            let (linea, columna) = vex::diag::linea_columna(fuente, d.span.inicio);
            let inicio = utf16_hasta(fuente, d.span.inicio);
            let fin = utf16_hasta(fuente, d.span.fin.max(d.span.inicio + 1)).max(inicio + 1);
            vec![Problema {
                linea,
                columna,
                inicio,
                fin,
                titulo: d.titulo.clone(),
                mensaje: d.mensaje.clone(),
                pista: d.pista.clone().unwrap_or_default(),
            }]
        }
    }
}

/// Una sugerencia para completar.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Sugerencia {
    /// Lo que se escribe al aceptarla.
    pub texto: String,
    /// Qué es: «palabra», «función», «nombre del archivo».
    pub tipo: &'static str,
    /// Una línea de ayuda (cómo se usa).
    pub detalle: String,
}

const PALABRAS_DE: &[(&str, &[&str])] = &[
    (
        "python",
        &[
            "and",
            "as",
            "assert",
            "async",
            "await",
            "break",
            "class",
            "continue",
            "def",
            "del",
            "elif",
            "else",
            "except",
            "False",
            "finally",
            "for",
            "from",
            "global",
            "if",
            "import",
            "in",
            "is",
            "lambda",
            "None",
            "nonlocal",
            "not",
            "or",
            "pass",
            "print",
            "raise",
            "range",
            "return",
            "True",
            "try",
            "while",
            "with",
            "yield",
            "len",
            "input",
            "str",
            "int",
            "float",
            "list",
            "dict",
            "enumerate",
        ],
    ),
    (
        "rust",
        &[
            "as", "async", "await", "break", "const", "continue", "crate", "else", "enum", "false", "fn",
            "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
            "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
            "while", "println!", "format!", "vec!", "String", "Vec", "Option", "Result", "Some", "None",
            "Ok", "Err",
        ],
    ),
    (
        "c",
        &[
            "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else", "enum",
            "extern", "float", "for", "goto", "if", "include", "int", "long", "return", "short", "signed",
            "sizeof", "static", "struct", "switch", "typedef", "union", "unsigned", "void", "volatile",
            "while", "printf", "scanf", "malloc", "free",
        ],
    ),
    (
        "cpp",
        &[
            "auto",
            "bool",
            "break",
            "case",
            "catch",
            "class",
            "const",
            "constexpr",
            "continue",
            "default",
            "delete",
            "do",
            "double",
            "else",
            "enum",
            "false",
            "float",
            "for",
            "if",
            "include",
            "int",
            "namespace",
            "new",
            "nullptr",
            "private",
            "protected",
            "public",
            "return",
            "static",
            "std",
            "string",
            "struct",
            "switch",
            "template",
            "this",
            "throw",
            "true",
            "try",
            "using",
            "vector",
            "virtual",
            "void",
            "while",
            "cout",
            "cin",
            "endl",
        ],
    ),
    (
        "go",
        &[
            "break",
            "case",
            "chan",
            "const",
            "continue",
            "default",
            "defer",
            "else",
            "fallthrough",
            "for",
            "func",
            "go",
            "goto",
            "if",
            "import",
            "interface",
            "map",
            "package",
            "range",
            "return",
            "select",
            "struct",
            "switch",
            "type",
            "var",
            "fmt",
            "Println",
            "Printf",
            "string",
            "int",
            "error",
            "nil",
            "make",
            "append",
            "len",
        ],
    ),
    (
        "javascript",
        &[
            "async",
            "await",
            "break",
            "case",
            "catch",
            "class",
            "const",
            "continue",
            "default",
            "delete",
            "do",
            "else",
            "export",
            "extends",
            "false",
            "finally",
            "for",
            "function",
            "if",
            "import",
            "in",
            "instanceof",
            "let",
            "new",
            "null",
            "of",
            "return",
            "static",
            "super",
            "switch",
            "this",
            "throw",
            "true",
            "try",
            "typeof",
            "undefined",
            "var",
            "while",
            "console",
            "log",
            "document",
            "window",
        ],
    ),
    (
        "java",
        &[
            "abstract",
            "boolean",
            "break",
            "case",
            "catch",
            "char",
            "class",
            "continue",
            "default",
            "do",
            "double",
            "else",
            "enum",
            "extends",
            "final",
            "finally",
            "float",
            "for",
            "if",
            "implements",
            "import",
            "int",
            "interface",
            "long",
            "new",
            "null",
            "package",
            "private",
            "protected",
            "public",
            "return",
            "static",
            "String",
            "super",
            "switch",
            "this",
            "throw",
            "throws",
            "try",
            "void",
            "while",
            "System",
            "println",
        ],
    ),
    (
        "lua",
        &[
            "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local",
            "nil", "not", "or", "repeat", "return", "then", "true", "until", "while", "print", "pairs",
            "ipairs",
        ],
    ),
    (
        "bash",
        &[
            "if", "then", "else", "elif", "fi", "for", "while", "do", "done", "case", "esac", "function",
            "return", "local", "export", "echo", "read", "printf", "exit",
        ],
    ),
];

fn es_letra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Las palabras (nombres) que ya aparecen en el texto, sin repetir.
fn palabras_del_texto(texto: &str) -> Vec<String> {
    let mut v: Vec<String> = texto
        .split(|c: char| !es_letra(c))
        .filter(|w| w.chars().count() >= 3 && !w.starts_with(|c: char| c.is_ascii_digit()))
        .map(String::from)
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Sugerencias para lo que se está escribiendo (`prefijo`). Para Vex: sus palabras (en español y en
/// inglés), sus funciones con cómo se usan y los nombres del programa; para los demás lenguajes, sus
/// palabras clave más comunes y los nombres del archivo.
pub fn completar(prefijo: &str, texto: &str, lenguaje: &str) -> Vec<Sugerencia> {
    if prefijo.chars().count() < 2 {
        return Vec::new();
    }
    let p = prefijo.to_lowercase();
    let coincide = |w: &str| w.to_lowercase().starts_with(&p) && w != prefijo;
    let mut v: Vec<Sugerencia> = Vec::new();
    let mut agregar = |texto: &str, tipo: &'static str, detalle: &str| {
        if coincide(texto) && !v.iter().any(|s| s.texto == texto) {
            v.push(Sugerencia {
                texto: texto.to_string(),
                tipo,
                detalle: detalle.to_string(),
            });
        }
    };
    if lenguaje == "vex" {
        for (w, _) in vex::lexer::PALABRAS {
            agregar(w, "palabra", "");
        }
        for w in ["y", "o", "en", "tipo", "and", "or", "in", "type"] {
            agregar(w, "palabra", "");
        }
        for w in ["Entero", "Decimal", "Texto", "Logico", "Lista", "Mapa", "Canal"] {
            agregar(w, "tipo", "");
        }
        for (es, en, _, uso) in vex::builtins::TABLA {
            agregar(es, "función", uso);
            agregar(en, "función", uso);
        }
    } else if let Some((_, palabras)) = PALABRAS_DE.iter().find(|(l, _)| *l == lenguaje) {
        for w in *palabras {
            agregar(w, "palabra", "");
        }
    }
    for w in palabras_del_texto(texto) {
        agregar(&w, "nombre", "");
    }
    // Primero lo que empieza igual con mayúsculas y minúsculas, luego lo más corto.
    v.sort_by_key(|s| {
        (
            !s.texto.starts_with(prefijo),
            s.tipo == "nombre",
            s.texto.chars().count(),
        )
    });
    v.truncate(12);
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn errores_con_posicion_en_utf16() {
        assert!(revisar_vex("muestra(\"hola\")\n").is_empty());
        let fuente = "nombre = \"ñandú 😀\"\nmuestra(nombr)\n";
        let p = revisar_vex(fuente);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].linea, p[0].columna), (2, 9));
        assert_eq!(p[0].titulo, "NOMBRE QUE NO CONOZCO");
        assert!(p[0].pista.contains("nombre"));
        // «😀» ocupa dos unidades de UTF-16: el editor de Qt cuenta así.
        let u16: Vec<u16> = fuente.encode_utf16().collect();
        assert_eq!(String::from_utf16(&u16[p[0].inicio..p[0].fin]).unwrap(), "nombr");
    }

    #[test]
    fn completa_vex_en_los_dos_idiomas() {
        let s = completar("mu", "", "vex");
        assert_eq!(s[0].texto, "muestra");
        assert!(s[0].detalle.contains("escribe"));
        let s = completar("wh", "", "vex");
        assert!(s.iter().any(|x| x.texto == "while"));
        let s = completar("cont", "contador = 1\n", "vex");
        assert!(s.iter().any(|x| x.texto == "contador" && x.tipo == "nombre"));
        assert!(s.iter().any(|x| x.texto == "contiene"));
        assert!(completar("m", "", "vex").is_empty());
    }

    #[test]
    fn completa_otros_lenguajes() {
        assert!(completar("pri", "", "python").iter().any(|x| x.texto == "print"));
        assert!(completar("pri", "", "rust").iter().any(|x| x.texto == "println!"));
        assert!(
            completar("tot", "total = 0", "markdown")
                .iter()
                .any(|x| x.texto == "total")
        );
    }
}

//! El lexer: convierte el texto del programa en fichas (números, nombres, símbolos…).
//!
//! Las palabras clave existen en español y en inglés (`si`/`if`, `mientras`/`while`…). Algunas palabras
//! solo son especiales según el lugar (`en`/`in`, `y`/`and`, `o`/`or`, `tipo`/`type`): eso lo decide el
//! parser, así que aquí salen como nombres y se pueden usar como variables (`var y = 3`).

use crate::diag::{Diag, Res, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kw {
    Si,
    Sino,
    Mientras,
    Para,
    Devuelve,
    Rompe,
    Sigue,
    Lanza,
    Func,
    Var,
    Const,
    Verdadero,
    Falso,
    No,
}

/// Las palabras clave con todas sus formas.
pub const PALABRAS: &[(&str, Kw)] = &[
    ("si", Kw::Si),
    ("if", Kw::Si),
    ("sino", Kw::Sino),
    ("else", Kw::Sino),
    ("mientras", Kw::Mientras),
    ("while", Kw::Mientras),
    ("para", Kw::Para),
    ("for", Kw::Para),
    ("devuelve", Kw::Devuelve),
    ("return", Kw::Devuelve),
    ("rompe", Kw::Rompe),
    ("break", Kw::Rompe),
    ("sigue", Kw::Sigue),
    ("continue", Kw::Sigue),
    ("lanza", Kw::Lanza),
    ("spawn", Kw::Lanza),
    ("func", Kw::Func),
    ("fn", Kw::Func),
    ("var", Kw::Var),
    ("let", Kw::Var),
    ("const", Kw::Const),
    ("verdadero", Kw::Verdadero),
    ("true", Kw::Verdadero),
    ("falso", Kw::Falso),
    ("false", Kw::Falso),
    ("no", Kw::No),
    ("not", Kw::No),
];

/// Un pedazo de un texto entre comillas: letras tal cual, o código dentro de `{…}`.
#[derive(Clone, Debug, PartialEq)]
pub enum Parte {
    Letras(String),
    /// El código y el byte donde empieza dentro del archivo.
    Codigo(String, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Entero(i64),
    Decimal(f64),
    Texto(Vec<Parte>),
    Nombre(String),
    Kw(Kw),
    ParenA,
    ParenC,
    CorA,
    CorC,
    LlaveA,
    LlaveC,
    Coma,
    DosPuntos,
    Punto,
    PuntoPunto,
    PuntoPuntoIgual,
    Flecha,
    FinLinea,
    Mas,
    Menos,
    Por,
    Entre,
    Modulo,
    Igual,
    IgualIgual,
    Distinto,
    Menor,
    MenorIgual,
    Mayor,
    MayorIgual,
    MasIgual,
    MenosIgual,
    PorIgual,
    EntreIgual,
    ModuloIgual,
    YY,
    OO,
    Admiracion,
    /// `:=` de Go: solo para dar una pista.
    DosPuntosIgual,
    Fin,
}

impl Tok {
    /// Cómo se ve la ficha en un mensaje de error.
    pub fn describir(&self) -> String {
        match self {
            Tok::Entero(n) => format!("el número {n}"),
            Tok::Decimal(n) => format!("el número {n}"),
            Tok::Texto(_) => "un texto".into(),
            Tok::Nombre(n) => format!("«{n}»"),
            Tok::Kw(k) => format!(
                "la palabra «{}»",
                PALABRAS.iter().find(|(_, x)| x == k).map_or("?", |p| p.0)
            ),
            Tok::FinLinea => "el final de la línea".into(),
            Tok::Fin => "el final del archivo".into(),
            otro => format!("«{}»", simbolo(otro)),
        }
    }
}

fn simbolo(t: &Tok) -> &'static str {
    match t {
        Tok::ParenA => "(",
        Tok::ParenC => ")",
        Tok::CorA => "[",
        Tok::CorC => "]",
        Tok::LlaveA => "{",
        Tok::LlaveC => "}",
        Tok::Coma => ",",
        Tok::DosPuntos => ":",
        Tok::Punto => ".",
        Tok::PuntoPunto => "..",
        Tok::PuntoPuntoIgual => "..=",
        Tok::Flecha => "->",
        Tok::Mas => "+",
        Tok::Menos => "-",
        Tok::Por => "*",
        Tok::Entre => "/",
        Tok::Modulo => "%",
        Tok::Igual => "=",
        Tok::IgualIgual => "==",
        Tok::Distinto => "!=",
        Tok::Menor => "<",
        Tok::MenorIgual => "<=",
        Tok::Mayor => ">",
        Tok::MayorIgual => ">=",
        Tok::MasIgual => "+=",
        Tok::MenosIgual => "-=",
        Tok::PorIgual => "*=",
        Tok::EntreIgual => "/=",
        Tok::ModuloIgual => "%=",
        Tok::YY => "&&",
        Tok::OO => "||",
        Tok::Admiracion => "!",
        Tok::DosPuntosIgual => ":=",
        _ => "?",
    }
}

pub fn palabra_clave(nombre: &str) -> Option<Kw> {
    PALABRAS.iter().find(|(p, _)| *p == nombre).map(|(_, k)| *k)
}

struct Lexer<'a> {
    fuente: &'a str,
    pos: usize,
    /// Desplazamiento de `fuente` dentro del archivo (para el código dentro de `{…}` de un texto).
    base: usize,
    fichas: Vec<(Tok, Span)>,
}

/// Convierte el código en fichas. `base` es el byte del archivo donde empieza `fuente`.
pub fn lexear(fuente: &str, base: usize) -> Res<Vec<(Tok, Span)>> {
    let mut lx = Lexer {
        fuente,
        pos: 0,
        base,
        fichas: Vec::new(),
    };
    // `#!/usr/bin/env vex` al principio: se ignora.
    if fuente.starts_with("#!") {
        lx.pos = fuente.find('\n').unwrap_or(fuente.len());
    }
    lx.todo()?;
    Ok(lx.fichas)
}

impl Lexer<'_> {
    fn ver(&self) -> Option<char> {
        self.fuente[self.pos..].chars().next()
    }

    fn ver2(&self) -> Option<char> {
        let mut c = self.fuente[self.pos..].chars();
        c.next();
        c.next()
    }

    fn span(&self, inicio: usize) -> Span {
        Span::new(self.base + inicio, self.base + self.pos)
    }

    fn poner(&mut self, t: Tok, inicio: usize) {
        if t == Tok::FinLinea && matches!(self.fichas.last(), None | Some((Tok::FinLinea, _))) {
            return;
        }
        let s = self.span(inicio);
        self.fichas.push((t, s));
    }

    fn todo(&mut self) -> Res<()> {
        while let Some(c) = self.ver() {
            let inicio = self.pos;
            match c {
                '\n' | ';' => {
                    self.pos += 1;
                    self.poner(Tok::FinLinea, inicio);
                }
                ' ' | '\t' | '\r' => self.pos += 1,
                '#' => self.saltar_linea(),
                '/' if self.ver2() == Some('/') => self.saltar_linea(),
                '/' if self.ver2() == Some('*') => self.comentario_largo()?,
                '"' => {
                    let partes = self.texto()?;
                    self.poner(Tok::Texto(partes), inicio);
                }
                '0'..='9' => {
                    let t = self.numero()?;
                    self.poner(t, inicio);
                }
                c if c.is_alphabetic() || c == '_' => {
                    while let Some(c) = self.ver() {
                        if c.is_alphanumeric() || c == '_' {
                            self.pos += c.len_utf8();
                        } else {
                            break;
                        }
                    }
                    let palabra = &self.fuente[inicio..self.pos];
                    let t = match palabra_clave(palabra) {
                        Some(k) => Tok::Kw(k),
                        None => Tok::Nombre(palabra.to_string()),
                    };
                    self.poner(t, inicio);
                }
                _ => {
                    let t = self.simbolo(c, inicio)?;
                    self.poner(t, inicio);
                }
            }
        }
        let fin = self.pos;
        self.poner(Tok::FinLinea, fin);
        self.fichas.push((Tok::Fin, self.span(fin)));
        Ok(())
    }

    fn saltar_linea(&mut self) {
        while let Some(c) = self.ver() {
            if c == '\n' {
                break;
            }
            self.pos += c.len_utf8();
        }
    }

    fn comentario_largo(&mut self) -> Res<()> {
        let inicio = self.pos;
        let mut nivel = 0;
        while self.pos < self.fuente.len() {
            if self.fuente[self.pos..].starts_with("/*") {
                nivel += 1;
                self.pos += 2;
            } else if self.fuente[self.pos..].starts_with("*/") {
                nivel -= 1;
                self.pos += 2;
                if nivel == 0 {
                    return Ok(());
                }
            } else {
                self.pos += self.ver().map_or(1, char::len_utf8);
            }
        }
        Err(Diag::new(
            "comentario sin cerrar",
            Span::new(self.base + inicio, self.base + inicio + 2),
            "Este comentario empieza con /* pero nunca se cierra con */.",
        )
        .pista("Agrega */ donde termine el comentario."))
    }

    fn numero(&mut self) -> Res<Tok> {
        let inicio = self.pos;
        if self.fuente[self.pos..].starts_with("0x") {
            self.pos += 2;
            while matches!(self.ver(), Some(c) if c.is_ascii_hexdigit() || c == '_') {
                self.pos += 1;
            }
            let limpio: String = self.fuente[inicio + 2..self.pos]
                .chars()
                .filter(|c| *c != '_')
                .collect();
            return i64::from_str_radix(&limpio, 16).map(Tok::Entero).map_err(|_| {
                Diag::new(
                    "número muy grande",
                    self.span(inicio),
                    "Este número no cabe en un Entero.",
                )
            });
        }
        let mut decimal = false;
        while let Some(c) = self.ver() {
            if c.is_ascii_digit() || c == '_' {
                self.pos += 1;
            } else if c == '.' && !decimal && matches!(self.ver2(), Some(d) if d.is_ascii_digit()) {
                decimal = true;
                self.pos += 1;
            } else if (c == 'e' || c == 'E')
                && matches!(self.ver2(), Some(d) if d.is_ascii_digit() || d == '-' || d == '+')
            {
                decimal = true;
                self.pos += 2;
            } else {
                break;
            }
        }
        let limpio: String = self.fuente[inicio..self.pos]
            .chars()
            .filter(|c| *c != '_')
            .collect();
        if decimal {
            limpio
                .parse()
                .map(Tok::Decimal)
                .map_err(|_| Diag::new("número raro", self.span(inicio), "No entiendo este número."))
        } else {
            limpio.parse().map(Tok::Entero).map_err(|_| {
                Diag::new(
                    "número muy grande",
                    self.span(inicio),
                    "Este número no cabe en un Entero (el máximo es 9223372036854775807).",
                )
                .pista("Si necesitas números así de grandes, usa un Decimal: escribe un punto, como 1.0e20.")
            })
        }
    }

    fn texto(&mut self) -> Res<Vec<Parte>> {
        let inicio = self.pos;
        self.pos += 1;
        let mut partes = Vec::new();
        let mut actual = String::new();
        loop {
            let Some(c) = self.ver() else {
                return Err(self.texto_sin_cerrar(inicio));
            };
            match c {
                '"' => {
                    self.pos += 1;
                    break;
                }
                '\n' => return Err(self.texto_sin_cerrar(inicio)),
                '\\' => {
                    self.pos += 1;
                    let Some(e) = self.ver() else {
                        return Err(self.texto_sin_cerrar(inicio));
                    };
                    let real = match e {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '0' => '\0',
                        '\\' | '"' | '{' | '}' => e,
                        _ => {
                            return Err(Diag::new(
                                "escape que no conozco",
                                Span::new(self.base + self.pos - 1, self.base + self.pos + e.len_utf8()),
                                format!("«\\{e}» no es un escape que Vex conozca."),
                            )
                            .pista("Los escapes son \\n (nueva línea), \\t (tabulador), \\\" (comillas), \\\\ (diagonal) y \\{ \\} (llaves)."));
                        }
                    };
                    self.pos += e.len_utf8();
                    actual.push(real);
                }
                '{' if self.ver2() == Some('{') => {
                    self.pos += 2;
                    actual.push('{');
                }
                '}' if self.ver2() == Some('}') => {
                    self.pos += 2;
                    actual.push('}');
                }
                '{' => {
                    if !actual.is_empty() {
                        partes.push(Parte::Letras(std::mem::take(&mut actual)));
                    }
                    let llave = self.pos;
                    self.pos += 1;
                    let desde = self.pos;
                    let mut nivel = 1;
                    while let Some(c) = self.ver() {
                        match c {
                            '{' => nivel += 1,
                            '}' => {
                                nivel -= 1;
                                if nivel == 0 {
                                    break;
                                }
                            }
                            '"' => {
                                // Un texto dentro del código: se salta completo.
                                self.pos += 1;
                                while let Some(d) = self.ver() {
                                    if d == '\\' {
                                        self.pos += 1;
                                    } else if d == '"' || d == '\n' {
                                        break;
                                    }
                                    self.pos += self.ver().map_or(1, char::len_utf8);
                                }
                            }
                            '\n' => break,
                            _ => {}
                        }
                        self.pos += self.ver().map_or(1, char::len_utf8);
                    }
                    if self.ver() != Some('}') {
                        return Err(Diag::new(
                            "llave sin cerrar",
                            Span::new(self.base + llave, self.base + llave + 1),
                            "Dentro del texto abriste una { para meter un valor, pero no la cerraste.",
                        )
                        .pista("Cierra con }, o si querías una llave de verdad escribe {{."));
                    }
                    let codigo = &self.fuente[desde..self.pos];
                    if codigo.trim().is_empty() {
                        return Err(Diag::new(
                            "llaves vacías",
                            Span::new(self.base + llave, self.base + self.pos + 1),
                            "Entre las llaves de un texto va un valor, como {nombre}, y aquí no hay nada.",
                        )
                        .pista("Si querías escribir llaves de verdad, usa {{ y }}."));
                    }
                    partes.push(Parte::Codigo(codigo.to_string(), self.base + desde));
                    self.pos += 1;
                }
                _ => {
                    actual.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
        if !actual.is_empty() || partes.is_empty() {
            partes.push(Parte::Letras(actual));
        }
        Ok(partes)
    }

    fn texto_sin_cerrar(&self, inicio: usize) -> Diag {
        Diag::new(
            "texto sin cerrar",
            Span::new(self.base + inicio, self.base + inicio + 1),
            "Este texto empieza con comillas pero no se cierran antes de que acabe la línea.",
        )
        .pista("Agrega \" al final del texto. Si quieres un salto de línea dentro, escribe \\n.")
    }

    fn simbolo(&mut self, c: char, inicio: usize) -> Res<Tok> {
        let resto = &self.fuente[self.pos..];
        let dobles: &[(&str, Tok)] = &[
            ("..=", Tok::PuntoPuntoIgual),
            ("..", Tok::PuntoPunto),
            ("->", Tok::Flecha),
            ("==", Tok::IgualIgual),
            ("!=", Tok::Distinto),
            ("<=", Tok::MenorIgual),
            (">=", Tok::MayorIgual),
            ("+=", Tok::MasIgual),
            ("-=", Tok::MenosIgual),
            ("*=", Tok::PorIgual),
            ("/=", Tok::EntreIgual),
            ("%=", Tok::ModuloIgual),
            ("&&", Tok::YY),
            ("||", Tok::OO),
            (":=", Tok::DosPuntosIgual),
        ];
        for (s, t) in dobles {
            if resto.starts_with(s) {
                self.pos += s.len();
                return Ok(t.clone());
            }
        }
        let t = match c {
            '(' => Tok::ParenA,
            ')' => Tok::ParenC,
            '[' => Tok::CorA,
            ']' => Tok::CorC,
            '{' => Tok::LlaveA,
            '}' => Tok::LlaveC,
            ',' => Tok::Coma,
            ':' => Tok::DosPuntos,
            '.' => Tok::Punto,
            '+' => Tok::Mas,
            '-' => Tok::Menos,
            '*' => Tok::Por,
            '/' => Tok::Entre,
            '%' => Tok::Modulo,
            '=' => Tok::Igual,
            '<' => Tok::Menor,
            '>' => Tok::Mayor,
            '!' => Tok::Admiracion,
            _ => {
                let mut d = Diag::new(
                    "símbolo que no conozco",
                    Span::new(self.base + inicio, self.base + inicio + c.len_utf8()),
                    format!("No sé qué significa «{c}» en Vex."),
                );
                if c == '\'' {
                    d = d.pista("Los textos van entre comillas dobles: \"hola\".");
                } else if c == '“' || c == '”' {
                    d = d.pista(
                        "Esas son comillas «curvas» (de un procesador de texto). Usa las rectas: \"hola\".",
                    );
                }
                return Err(d);
            }
        };
        self.pos += c.len_utf8();
        Ok(t)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fichas(s: &str) -> Vec<Tok> {
        lexear(s, 0).unwrap().into_iter().map(|(t, _)| t).collect()
    }

    #[test]
    fn basico() {
        assert_eq!(
            fichas("var año = 1_000 // comentario\n"),
            vec![
                Tok::Kw(Kw::Var),
                Tok::Nombre("año".into()),
                Tok::Igual,
                Tok::Entero(1000),
                Tok::FinLinea,
                Tok::Fin
            ]
        );
    }

    #[test]
    fn rangos_y_decimales() {
        assert_eq!(
            fichas("0..10 1.5 2..=3"),
            vec![
                Tok::Entero(0),
                Tok::PuntoPunto,
                Tok::Entero(10),
                Tok::Decimal(1.5),
                Tok::Entero(2),
                Tok::PuntoPuntoIgual,
                Tok::Entero(3),
                Tok::FinLinea,
                Tok::Fin
            ]
        );
    }

    #[test]
    fn textos_con_valores() {
        let t = fichas(r#""Hola {nombre}, {{x}} \n""#);
        assert_eq!(
            t[0],
            Tok::Texto(vec![
                Parte::Letras("Hola ".into()),
                Parte::Codigo("nombre".into(), 7),
                Parte::Letras(", {x} \n".into())
            ])
        );
    }

    #[test]
    fn ingles_y_espanol() {
        assert_eq!(fichas("if")[0], Tok::Kw(Kw::Si));
        assert_eq!(fichas("si")[0], Tok::Kw(Kw::Si));
        assert_eq!(fichas("y")[0], Tok::Nombre("y".into()));
    }

    #[test]
    fn texto_sin_cerrar() {
        let e = lexear("muestra(\"hola)\n", 0).unwrap_err();
        assert_eq!(e.titulo, "TEXTO SIN CERRAR");
    }
}

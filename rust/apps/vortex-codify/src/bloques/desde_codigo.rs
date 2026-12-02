//! De código de Vex a bloques: así un programa escrito a mano se puede abrir en el lienzo (y las recetas
//! se escriben como código normal).
//!
//! Se usa el parser de Vex, y cada hueco se llena con el pedazo exacto del texto original (sus `Span`
//! incluyen los paréntesis). Lo que no tiene un bloque propio queda en un bloque «código» con su texto,
//! así que nada se pierde. Los comentarios de línea completa se vuelven bloques «nota».

use super::Nodo;
use vex::ast::{BinOp, ExprKind, Funcion, ParaIter, Programa, Stmt, TipoDecl, TipoExpr, UnOp};

/// Convierte un programa en bloques. Si tiene errores de escritura, devuelve el mensaje del primero.
pub fn convertir(fuente: &str) -> Result<Vec<Nodo>, String> {
    let prog = vex::parser::parsear(fuente).map_err(|d| {
        let (l, c) = vex::diag::linea_columna(fuente, d.span.inicio);
        format!("Línea {l}, columna {c}: {}", d.mensaje)
    })?;
    let mut c = Convertidor {
        f: fuente,
        notas: comentarios(fuente),
    };
    Ok(c.programa(&prog))
}

/// Los comentarios que ocupan una línea completa: (posición, texto sin las marcas).
fn comentarios(fuente: &str) -> Vec<(usize, String)> {
    let mut v = Vec::new();
    let mut pos = 0;
    for l in fuente.split_inclusive('\n') {
        let t = l.trim();
        let texto = t
            .strip_prefix("//")
            .or_else(|| t.strip_prefix('#').filter(|_| !t.starts_with("#!")));
        if let Some(texto) = texto {
            v.push((pos, texto.trim().to_string()));
        }
        pos += l.len();
    }
    v.reverse(); // se sacan del final (el más cercano al principio queda al último)
    v
}

struct Convertidor<'a> {
    f: &'a str,
    notas: Vec<(usize, String)>,
}

enum Arriba<'p> {
    Funcion(&'p Funcion),
    Tipo(&'p TipoDecl),
    Constante(&'p vex::ast::Constante),
    Orden(&'p Stmt),
}

fn nodo(b: &str, campos: &[(&str, String)]) -> Nodo {
    Nodo {
        b: b.to_string(),
        c: campos.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
        ..Nodo::default()
    }
}

fn texto_tipo(t: &TipoExpr) -> String {
    if t.args.is_empty() {
        t.nombre.clone()
    } else {
        let args: Vec<String> = t.args.iter().map(texto_tipo).collect();
        format!("{}[{}]", t.nombre, args.join(", "))
    }
}

/// Dónde empieza una orden (para ponerla en orden junto con las funciones y los comentarios).
fn posicion(s: &Stmt) -> usize {
    match s {
        Stmt::Var { span, .. } => span.inicio,
        Stmt::Asignar { destino, .. } => destino.span.inicio,
        Stmt::Expr(e) => e.span.inicio,
        Stmt::Si { span, .. }
        | Stmt::Mientras { span, .. }
        | Stmt::Para { span, .. }
        | Stmt::Devuelve { span, .. }
        | Stmt::Lanza { span, .. } => span.inicio,
        Stmt::Rompe(s) | Stmt::Sigue(s) => s.inicio,
    }
}

/// Sin los paréntesis de afuera, si los tiene y son un solo par.
fn sin_parentesis(t: &str) -> &str {
    let t = t.trim();
    if t.starts_with('(') && t.ends_with(')') {
        let adentro = &t[1..t.len() - 1];
        let mut nivel = 0i32;
        for c in adentro.chars() {
            match c {
                '(' => nivel += 1,
                ')' => {
                    nivel -= 1;
                    if nivel < 0 {
                        return t; // `(a) + (b)`: no son un solo par
                    }
                }
                _ => {}
            }
        }
        return adentro.trim();
    }
    t
}

impl<'a> Convertidor<'a> {
    fn t(&self, e: &vex::ast::Expr) -> String {
        self.f[e.span.inicio..e.span.fin].to_string()
    }

    /// Las notas que van antes de `pos`.
    fn notas_hasta(&mut self, pos: usize, v: &mut Vec<Nodo>) {
        while self.notas.last().is_some_and(|(p, _)| *p < pos) {
            let (_, texto) = self.notas.pop().unwrap_or_default();
            v.push(nodo("nota", &[("t", texto)]));
        }
    }

    fn programa(&mut self, p: &Programa) -> Vec<Nodo> {
        let mut arriba: Vec<(usize, Arriba)> = Vec::new();
        arriba.extend(p.funciones.iter().map(|f| (f.span.inicio, Arriba::Funcion(f))));
        arriba.extend(p.tipos.iter().map(|t| (t.span.inicio, Arriba::Tipo(t))));
        arriba.extend(p.constantes.iter().map(|c| (c.span.inicio, Arriba::Constante(c))));
        arriba.extend(p.principal.iter().map(|s| (posicion(s), Arriba::Orden(s))));
        arriba.sort_by_key(|(p, _)| *p);
        let mut v = Vec::new();
        for (pos, cosa) in arriba {
            self.notas_hasta(pos, &mut v);
            let n = match cosa {
                Arriba::Funcion(f) => self.funcion(f),
                Arriba::Tipo(t) => {
                    let campos: Vec<String> = t
                        .campos
                        .iter()
                        .map(|(n, ty, _)| format!("{n}: {}", texto_tipo(ty)))
                        .collect();
                    nodo(
                        "tipo",
                        &[("nombre", t.nombre.clone()), ("campos", campos.join(", "))],
                    )
                }
                Arriba::Constante(c) => nodo(
                    "constante",
                    &[("NOMBRE", c.nombre.clone()), ("valor", self.t(&c.valor))],
                ),
                Arriba::Orden(s) => self.orden(s),
            };
            v.push(n);
        }
        self.notas_hasta(usize::MAX, &mut v);
        v
    }

    fn funcion(&mut self, f: &Funcion) -> Nodo {
        let params: Vec<String> = f
            .params
            .iter()
            .map(|p| match &p.tipo {
                Some(t) => format!("{}: {}", p.nombre, texto_tipo(t)),
                None => p.nombre.clone(),
            })
            .collect();
        let mut n = match &f.ret {
            Some(r) => nodo(
                "funcion_tipada",
                &[
                    ("nombre", f.nombre.clone()),
                    ("params", params.join(", ")),
                    ("tipo", texto_tipo(r)),
                ],
            ),
            None if params.is_empty() => nodo("funcion_sin", &[("nombre", f.nombre.clone())]),
            None => nodo(
                "funcion",
                &[("nombre", f.nombre.clone()), ("params", params.join(", "))],
            ),
        };
        n.d = self.lista(&f.cuerpo);
        n
    }

    fn lista(&mut self, stmts: &[Stmt]) -> Vec<Nodo> {
        let mut v = Vec::new();
        for s in stmts {
            self.notas_hasta(posicion(s), &mut v);
            v.push(self.orden(s));
        }
        v
    }

    fn orden(&mut self, s: &Stmt) -> Nodo {
        match s {
            Stmt::Var {
                nombre,
                tipo,
                valor,
                constante,
                ..
            } => {
                if *constante {
                    nodo(
                        "constante",
                        &[("NOMBRE", nombre.clone()), ("valor", self.t(valor))],
                    )
                } else if let Some(t) = tipo {
                    nodo(
                        "crea_tipada",
                        &[
                            ("nombre", nombre.clone()),
                            ("tipo", texto_tipo(t)),
                            ("valor", self.t(valor)),
                        ],
                    )
                } else {
                    nodo("crea", &[("nombre", nombre.clone()), ("valor", self.t(valor))])
                }
            }
            Stmt::Asignar {
                destino, op, valor, ..
            } => self.asignar(destino, *op, valor),
            Stmt::Expr(e) => self.expresion(e),
            Stmt::Si { ramas, sino, .. } => self.si(ramas, sino.as_deref()),
            Stmt::Mientras { cond, cuerpo, .. } => {
                let c = self.t(cond);
                let mut n = if c == "verdadero" || c == "true" {
                    nodo("para_siempre", &[])
                } else if let ExprKind::Unario(UnOp::No, adentro) = &cond.kind {
                    let a = self.t(adentro);
                    nodo("hasta_que", &[("cond", sin_parentesis(&a).to_string())])
                } else {
                    nodo("mientras", &[("cond", c)])
                };
                n.d = self.lista(cuerpo);
                n
            }
            Stmt::Para {
                var,
                var2,
                iter,
                cuerpo,
                ..
            } => {
                let mut n = self.para(&var.0, var2.as_ref().map(|v| v.0.as_str()), iter);
                n.d = self.lista(cuerpo);
                n
            }
            Stmt::Devuelve { valor: Some(v), .. } => nodo("devuelve", &[("v", self.t(v))]),
            Stmt::Devuelve { valor: None, .. } => nodo("devuelve_nada", &[]),
            Stmt::Rompe(_) => nodo("rompe", &[]),
            Stmt::Sigue(_) => nodo("sigue", &[]),
            Stmt::Lanza { llamada, .. } => nodo("lanza", &[("llamada", self.t(llamada))]),
        }
    }

    fn asignar(&mut self, destino: &vex::ast::Expr, op: Option<BinOp>, valor: &vex::ast::Expr) -> Nodo {
        let d = self.t(destino);
        let v = self.t(valor);
        let es_nombre = matches!(destino.kind, ExprKind::Nombre(_));
        match (op, &destino.kind) {
            (None, ExprKind::Campo(x, campo, _)) => nodo(
                "cambia_campo",
                &[("campo", campo.clone()), ("x", self.t(x)), ("v", v)],
            ),
            (None, _) => nodo("crea", &[("nombre", d), ("valor", v)]),
            (Some(BinOp::Suma), _) if es_nombre && v == "1" => nodo("aumenta", &[("nombre", d)]),
            (Some(BinOp::Resta), _) if es_nombre && v == "1" => nodo("disminuye", &[("nombre", d)]),
            (Some(BinOp::Suma), _) => nodo("suma_a", &[("v", v), ("nombre", d)]),
            (Some(BinOp::Resta), _) => nodo("resta_a", &[("v", v), ("nombre", d)]),
            (Some(BinOp::Mult), _) => nodo("multiplica_a", &[("nombre", d), ("v", v)]),
            (Some(BinOp::Div), _) => nodo("divide_a", &[("nombre", d), ("v", v)]),
            (Some(o), _) => nodo("codigo", &[("c", format!("{d} {}= {v}", o.simbolo()))]),
        }
    }

    fn si(&mut self, ramas: &[(vex::ast::Expr, Vec<Stmt>)], sino: Option<&[Stmt]>) -> Nodo {
        let Some(((cond, cuerpo), resto)) = ramas.split_first() else {
            return nodo("codigo", &[("c", String::new())]);
        };
        let c = self.t(cond);
        let d = self.lista(cuerpo);
        if resto.is_empty() && sino.is_none() {
            let mut n = nodo("si", &[("cond", c)]);
            n.d = d;
            return n;
        }
        let mut n = nodo("si_sino", &[("cond", c)]);
        n.d = d;
        n.s = if resto.is_empty() {
            self.lista(sino.unwrap_or_default())
        } else {
            vec![self.si(resto, sino)]
        };
        n
    }

    fn para(&mut self, var: &str, var2: Option<&str>, iter: &ParaIter) -> Nodo {
        let v = var.to_string();
        match iter {
            ParaIter::Rango {
                desde,
                hasta,
                incluye,
            } => {
                let (a, b) = (self.t(desde), self.t(hasta));
                if var == "_vuelta" && a == "1" && *incluye {
                    nodo("repite", &[("n", b)])
                } else if *incluye {
                    nodo("para_rango", &[("i", v), ("a", a), ("b", b)])
                } else {
                    nodo("para_rango_sin", &[("i", v), ("a", a), ("b", b)])
                }
            }
            ParaIter::Expr(e) => {
                if let Some(x) = var2 {
                    return nodo("para_indice", &[("i", v), ("x", x.to_string()), ("l", self.t(e))]);
                }
                if let ExprKind::Metodo {
                    recv, nombre, args, ..
                } = &e.kind
                {
                    let r = self.t(recv);
                    match (nombre.as_str(), args.as_slice()) {
                        ("caracteres" | "chars", []) => return nodo("para_letras", &[("c", v), ("t", r)]),
                        ("lineas" | "lines", []) => return nodo("para_lineas", &[("l", v), ("t", r)]),
                        ("divide" | "split", [sep]) if self.t(sep) == "\" \"" => {
                            return nodo("para_palabras", &[("p", v), ("t", r)]);
                        }
                        _ => {}
                    }
                }
                nodo("para_lista", &[("x", v), ("l", self.t(e))])
            }
        }
    }

    /// Una expresión usada como orden (una llamada, casi siempre).
    fn expresion(&mut self, e: &vex::ast::Expr) -> Nodo {
        let codigo = || nodo("codigo", &[("c", self.t(e))]);
        match &e.kind {
            ExprKind::Llamada { nombre, args, .. } => {
                let a: Vec<String> = args.iter().map(|x| self.t(x)).collect();
                let b = vex::builtins::buscar(nombre).map(vex::builtins::nombre);
                match (b, a.as_slice()) {
                    (Some("muestra"), [x]) => nodo("muestra", &[("valor", x.clone())]),
                    (Some("muestra"), [x, y]) => nodo("muestra_dos", &[("a", x.clone()), ("b", y.clone())]),
                    (Some("muestra"), [x, y, z]) => nodo(
                        "muestra_tres",
                        &[("a", x.clone()), ("b", y.clone()), ("c", z.clone())],
                    ),
                    (Some("escribe"), [x]) => nodo("escribe", &[("valor", x.clone())]),
                    (Some("notifica"), [x, y]) => {
                        nodo("notifica", &[("titulo", x.clone()), ("texto", y.clone())])
                    }
                    (Some("hyprctl"), [x]) => nodo("hyprctl", &[("orden", x.clone())]),
                    (Some("duerme"), [x]) => nodo("espera", &[("ms", x.clone())]),
                    (Some("sal"), [x]) => nodo("termina", &[("c", x.clone())]),
                    (Some("sistema"), [x]) => nodo("sistema", &[("cmd", x.clone())]),
                    (Some("espera_todas"), []) => nodo("espera_todas", &[]),
                    (Some("escribe_archivo"), [r, t]) => {
                        nodo("escribe_archivo", &[("t", t.clone()), ("ruta", r.clone())])
                    }
                    (Some("agrega_archivo"), [r, t]) => {
                        nodo("agrega_archivo", &[("t", t.clone()), ("ruta", r.clone())])
                    }
                    (Some("borra_archivo"), [r]) => nodo("borra_archivo", &[("ruta", r.clone())]),
                    (Some("crea_carpeta"), [r]) => nodo("crea_carpeta", &[("ruta", r.clone())]),
                    (Some(_), _) => codigo(),
                    // Una función de quien escribe el programa.
                    (None, _) => nodo("llama", &[("f", nombre.clone()), ("args", a.join(", "))]),
                }
            }
            ExprKind::Metodo {
                recv, nombre, args, ..
            } => {
                let r = self.t(recv);
                let a: Vec<String> = args.iter().map(|x| self.t(x)).collect();
                let b = vex::builtins::buscar(nombre).map(vex::builtins::nombre);
                match (b, a.as_slice()) {
                    (Some("agrega"), [x]) => nodo("agrega", &[("v", x.clone()), ("l", r)]),
                    (Some("inserta"), [p, x]) => {
                        nodo("inserta", &[("v", x.clone()), ("pos", p.clone()), ("l", r)])
                    }
                    (Some("saca"), []) => nodo("saca", &[("l", r)]),
                    (Some("ordena"), []) => nodo("ordena", &[("l", r)]),
                    (Some("invierte"), []) => nodo("invierte", &[("l", r)]),
                    (Some("envia"), [x]) => nodo("envia", &[("v", x.clone()), ("c", r)]),
                    (Some("cierra"), []) => nodo("cierra_canal", &[("c", r)]),
                    _ => codigo(),
                }
            }
            _ => codigo(),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::bloques::generar;

    #[test]
    fn de_ida_y_vuelta() {
        let fuente = "\
// Un programa de prueba
tipo Punto {
    x: Entero
    y: Entero
}
func suma(a, b) {
    devuelve a + b
}
nombres: Lista[Texto] = []
nombres.agrega(\"Ana\")
total = 0
para i en 1..=3 {
    total += i
    si i == 2 { sigue }
}
si total > 5 {
    muestra(\"grande\")
} sino si total > 2 {
    muestra(\"mediano\")
} sino {
    muestra(\"chico\")
}
mientras no (total == 0) {
    total -= 1
}
p = Punto { x: 1, y: 2 }
p.x = 5
muestra(suma(p.x, p.y), total)
";
        let bloques = convertir(fuente).unwrap();
        let ids: Vec<&str> = bloques.iter().map(|n| n.b.as_str()).collect();
        assert_eq!(
            ids,
            [
                "nota",
                "tipo",
                "funcion",
                "crea_tipada",
                "agrega",
                "crea",
                "para_rango",
                "si_sino",
                "hasta_que",
                "crea",
                "cambia_campo",
                "muestra_dos"
            ]
        );
        let g = generar(&bloques);
        assert!(vex::revisar(&g.codigo).is_ok(), "{}", g.codigo);
        assert!(
            g.codigo
                .starts_with("// Un programa de prueba\ntipo Punto {\n    x: Entero\n    y: Entero\n}\n")
        );
        assert!(g.codigo.contains("} sino si total > 2 {\n"));
        assert!(g.codigo.contains("mientras no (total == 0) {\n    total -= 1\n}"));
        // Y otra vuelta da lo mismo.
        assert_eq!(generar(&convertir(&g.codigo).unwrap()).codigo, g.codigo);
    }

    #[test]
    fn errores_de_escritura() {
        let e = convertir("si x {\n").unwrap_err();
        assert!(e.starts_with("Línea "), "{e}");
    }
}

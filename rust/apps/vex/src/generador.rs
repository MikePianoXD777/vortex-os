//! El generador: traduce el programa revisado a C, que luego gcc convierte en un programa nativo.
//!
//! Reglas de memoria del C que sale de aquí:
//! - Cada expresión da un valor *prestado*: una variable, o un temporal que suelta la instrucción al
//!   terminar (los temporales se registran en el «marco» de la instrucción).
//! - Guardar un valor (en una variable, una lista, un campo) toma una referencia: si el valor es un
//!   temporal se le roba; si no, se hace `vx_retain`.
//! - Las variables locales se declaran al principio de la función y se sueltan todas en `vx_fin`, así
//!   que `devuelve`, `rompe` y `sigue` no tienen que soltar nada a mano.
//! - Las llamadas y lecturas de listas se guardan en temporales en el orden en que se escribieron, para
//!   que todo pase de izquierda a derecha.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::ast::BinOp;
use crate::builtins::B;
use crate::tipos::*;

const RUNTIME: &str = include_str!("runtime.c");

pub fn generar(p: &ProgTipado, archivo: &str, fuente: &str) -> String {
    let mut g = Gen {
        p,
        literales: Vec::new(),
        lit_idx: HashMap::new(),
        ayudas: String::new(),
        protos: String::new(),
        hechas: HashSet::new(),
        cuerpo: String::new(),
        sangria: 1,
        marcos: Vec::new(),
        n_tmp: 0,
        n_lanza: 0,
        locales: Vec::new(),
    };
    let mut funcs = String::new();
    let mut protos_f = String::new();
    for (i, f) in p.funcs.iter().enumerate() {
        let (firma, cuerpo) = g.funcion(i, f);
        let _ = writeln!(protos_f, "{firma};");
        funcs.push_str(&firma);
        funcs.push_str(" {\n");
        funcs.push_str(&cuerpo);
        funcs.push_str("}\n\n");
    }

    let mut out = String::with_capacity(RUNTIME.len() + funcs.len() + 4096);
    out.push_str(RUNTIME);
    out.push_str("\n/* ─────────────── El programa ─────────────── */\n\n");
    // Las líneas del archivo, para los errores al correr.
    out.push_str("static const char *const vx_fuente[] = {\n");
    let mut n_lineas = 0;
    for l in fuente.lines() {
        let _ = writeln!(out, "    {},", cadena_c(l.as_bytes()));
        n_lineas += 1;
    }
    out.push_str("    0\n};\n\n");
    // Los tipos de la persona.
    for i in 0..p.tipos.len() {
        let _ = writeln!(out, "typedef struct vs_{i} vs_{i};");
    }
    for (i, t) in p.tipos.iter().enumerate() {
        let _ = writeln!(out, "struct vs_{i} {{ /* {} */\n    vx_obj h;", t.nombre);
        for (k, (n, ty)) in t.campos.iter().enumerate() {
            let _ = writeln!(out, "    {} c{k}; /* {n} */", ctipo(ty));
        }
        out.push_str("};\n");
    }
    for (i, t) in p.tipos.iter().enumerate() {
        let _ = writeln!(
            out,
            "static void vs_{i}_drop(vx_obj *o) {{\n    vs_{i} *s = (vs_{i} *)o;"
        );
        for (k, (_, ty)) in t.campos.iter().enumerate() {
            if ty.es_objeto() {
                let _ = writeln!(out, "    vx_release(s->c{k});");
            }
        }
        out.push_str("    free(s);\n}\n");
        let params: Vec<String> = t
            .campos
            .iter()
            .enumerate()
            .map(|(k, (_, ty))| format!("{} a{k}", ctipo(ty)))
            .collect();
        let _ = writeln!(
            out,
            "static vs_{i} *vs_{i}_nuevo({}) {{\n    vs_{i} *s = (vs_{i} *)vx_alloc(sizeof(vs_{i}));\n    s->h.rc = 1;\n    s->h.drop = vs_{i}_drop;",
            if params.is_empty() {
                "void".to_string()
            } else {
                params.join(", ")
            }
        );
        for (k, (_, ty)) in t.campos.iter().enumerate() {
            if ty.es_objeto() {
                let _ = writeln!(out, "    vx_retain(a{k});");
            }
            let _ = writeln!(out, "    s->c{k} = a{k};");
        }
        out.push_str("    return s;\n}\n");
    }
    out.push('\n');
    // Literales de texto.
    for i in 0..g.literales.len() {
        let _ = writeln!(out, "static vx_text *vl_{i};");
    }
    out.push_str("static void vx_literales(void) {\n");
    for (i, l) in g.literales.iter().enumerate() {
        let _ = writeln!(
            out,
            "    vl_{i} = vx_text_lit({}, {});",
            cadena_c(l.as_bytes()),
            l.len()
        );
    }
    out.push_str("}\n\n");
    out.push_str(&g.protos);
    out.push_str(&protos_f);
    out.push('\n');
    out.push_str(&g.ayudas);
    out.push_str(&funcs);
    let _ = writeln!(
        out,
        "int main(int argc, char **argv) {{\n    vx_iniciar(argc, argv);\n    vx_archivo = {};\n    vx_lineas = vx_fuente;\n    vx_nlineas = {n_lineas};\n    vx_literales();\n    vf_{}();\n    vx_espera_todas();\n    fflush(stdout);\n    return 0;\n}}",
        cadena_c(archivo.as_bytes()),
        p.principal
    );
    out
}

/// Un texto como literal de C (con escapes octales para lo raro).
fn cadena_c(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() + 2);
    s.push('"');
    let mut previo_octal = false;
    for &c in b {
        match c {
            b'"' => s.push_str("\\\""),
            b'\\' => s.push_str("\\\\"),
            b'\n' => s.push_str("\\n"),
            b'\t' => s.push_str("\\t"),
            b'\r' => s.push_str("\\r"),
            b'?' => s.push_str("\\?"),
            0..=31 | 127 => {
                let _ = write!(s, "\\{c:03o}");
                previo_octal = true;
                continue;
            }
            _ => {
                // Bytes de UTF-8: se escriben en octal para que el C sea ASCII puro.
                if c >= 128 {
                    let _ = write!(s, "\\{c:03o}");
                    previo_octal = true;
                    continue;
                }
                let _ = previo_octal;
                s.push(c as char);
            }
        }
        previo_octal = false;
    }
    s.push('"');
    s
}

pub fn ctipo(t: &Ty) -> String {
    match t {
        Ty::Entero => "int64_t".into(),
        Ty::Decimal => "double".into(),
        Ty::Logico => "bool".into(),
        Ty::Texto => "vx_text *".into(),
        Ty::Nada => "void".into(),
        Ty::Lista(_) => "vx_list *".into(),
        Ty::Mapa(..) => "vx_map *".into(),
        Ty::Canal(_) => "vx_chan *".into(),
        Ty::Est(i) => format!("vs_{i} *"),
        Ty::Var(_) => "int64_t".into(),
    }
}

fn mangle(t: &Ty) -> String {
    match t {
        Ty::Entero => "I".into(),
        Ty::Decimal => "F".into(),
        Ty::Logico => "B".into(),
        Ty::Texto => "T".into(),
        Ty::Nada => "N".into(),
        Ty::Lista(e) => format!("L{}_", mangle(e)),
        Ty::Mapa(k, v) => format!("M{}{}_", mangle(k), mangle(v)),
        Ty::Canal(e) => format!("C{}_", mangle(e)),
        Ty::Est(i) => format!("S{i}_"),
        Ty::Var(_) => "V".into(),
    }
}

fn a_val(t: &Ty, c: &str) -> String {
    match t {
        Ty::Decimal => format!("((vx_val){{.f = {c}}})"),
        t if t.es_objeto() => format!("((vx_val){{.p = {c}}})"),
        _ => format!("((vx_val){{.i = (int64_t)({c})}})"),
    }
}

/// Cuántos bytes ocupa cada elemento de una lista de este tipo (los Lógicos van en 1).
fn esz(t: &Ty) -> u8 {
    if *t == Ty::Logico { 1 } else { 8 }
}

/// Leer el elemento `k` (ya revisado) de la lista `l` cuyos elementos son de tipo `t`.
fn elem_lista(t: &Ty, l: &str, k: &str) -> String {
    if *t == Ty::Logico {
        format!("((bool){l}->b[{k}])")
    } else {
        de_val(t, &format!("{l}->it[{k}]"))
    }
}

fn de_val(t: &Ty, c: &str) -> String {
    match t {
        Ty::Entero => format!("({c}).i"),
        Ty::Logico => format!("((bool)({c}).i)"),
        Ty::Decimal => format!("({c}).f"),
        otro => format!("(({})({c}).p)", ctipo(otro)),
    }
}

/// El nombre de C de algo escrito por la persona (sin acentos ni ñ).
fn limpio(n: &str) -> String {
    let mut s = String::new();
    for c in n.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            s.push(c);
        } else {
            let _ = write!(s, "_u{:x}", c as u32);
        }
    }
    s
}

/// Escribe un valor en una lista o un mapa (para las asignaciones a `x[i]`).
type Escritor = Box<dyn Fn(&str) -> String>;

struct Gen<'a> {
    p: &'a ProgTipado,
    literales: Vec<String>,
    lit_idx: HashMap<String, usize>,
    /// Funciones de ayuda por tipo (mostrar, copiar) y de `lanza`.
    ayudas: String,
    protos: String,
    hechas: HashSet<String>,
    cuerpo: String,
    sangria: usize,
    /// Temporales de cada instrucción que hay que soltar al terminarla.
    marcos: Vec<Vec<String>>,
    n_tmp: usize,
    n_lanza: usize,
    locales: Vec<Local>,
}

impl Gen<'_> {
    fn linea(&mut self, l: &str) {
        for _ in 0..self.sangria {
            self.cuerpo.push_str("    ");
        }
        self.cuerpo.push_str(l);
        self.cuerpo.push('\n');
    }

    fn tmp(&mut self) -> String {
        self.n_tmp += 1;
        format!("t{}", self.n_tmp)
    }

    fn local(&self, id: usize) -> String {
        format!("v{id}_{}", limpio(&self.locales[id].nombre))
    }

    fn literal(&mut self, s: &str) -> String {
        let n = self.literales.len();
        let i = *self.lit_idx.entry(s.to_string()).or_insert(n);
        if i == n {
            self.literales.push(s.to_string());
        }
        format!("vl_{i}")
    }

    fn abrir(&mut self) {
        self.marcos.push(Vec::new());
    }

    fn cerrar(&mut self) {
        let m = self.marcos.pop().unwrap_or_default();
        for t in m.iter().rev() {
            self.linea(&format!("vx_release({t});"));
        }
    }

    /// Guarda `codigo` en un temporal nuevo. Si es un objeto, la instrucción lo soltará al final.
    fn guardar(&mut self, ty: &Ty, codigo: &str) -> String {
        if *ty == Ty::Nada {
            self.linea(&format!("{codigo};"));
            return String::new();
        }
        let t = self.tmp();
        self.linea(&format!("{} {t} = {codigo};", ctipo(ty)));
        if ty.es_objeto() {
            self.marcos.last_mut().expect("marco").push(t.clone());
        }
        t
    }

    /// Como `guardar`, pero el valor es prestado (de una lista, un campo…): se le suma una referencia.
    fn guardar_prestado(&mut self, ty: &Ty, codigo: &str) -> String {
        let t = self.guardar(ty, codigo);
        if ty.es_objeto() {
            self.linea(&format!("vx_retain({t});"));
        }
        t
    }

    /// El valor de `e` con una referencia propia (para guardarlo en algún lado).
    fn propio(&mut self, e: &TExpr) -> String {
        let c = self.expr(e);
        if !e.ty.es_objeto() {
            return c;
        }
        if let Some(m) = self.marcos.last_mut()
            && let Some(pos) = m.iter().rposition(|t| *t == c)
        {
            m.remove(pos);
            return c;
        }
        self.linea(&format!("vx_retain({c});"));
        c
    }

    // ── Funciones ────────────────────────────────────────────────────────────────────────────

    fn funcion(&mut self, i: usize, f: &FnInst) -> (String, String) {
        self.locales = f.locales.clone();
        self.cuerpo.clear();
        self.sangria = 1;
        self.n_tmp = 0;
        let params: Vec<String> = f
            .params
            .iter()
            .map(|&id| {
                let l = &f.locales[id];
                if l.reasignado {
                    format!("{} p{id}", ctipo(&l.ty))
                } else {
                    format!("{} {}", ctipo(&l.ty), self.local(id))
                }
            })
            .collect();
        let firma = format!(
            "static {} vf_{i}({}) /* {} */",
            ctipo(&f.ret),
            if params.is_empty() {
                "void".into()
            } else {
                params.join(", ")
            },
            f.nombre
        );
        for (id, l) in f.locales.iter().enumerate() {
            if l.param {
                if l.reasignado {
                    let n = self.local(id);
                    self.linea(&format!("{} {n} = p{id};", ctipo(&l.ty)));
                    if l.ty.es_objeto() {
                        self.linea(&format!("vx_retain({n});"));
                    }
                }
                continue;
            }
            let n = self.local(id);
            self.linea(&format!("{} {n} = 0;", ctipo(&l.ty)));
        }
        if f.ret != Ty::Nada {
            self.linea(&format!("{} vx_ret = 0;", ctipo(&f.ret)));
        }
        let cuerpo = f.cuerpo.clone();
        self.bloque(&cuerpo);
        self.cuerpo.push_str("vx_fin:;\n");
        for (id, l) in f.locales.iter().enumerate() {
            if l.ty.es_objeto() && (!l.param || l.reasignado) {
                let n = self.local(id);
                self.linea(&format!("vx_release({n});"));
            }
        }
        if f.ret != Ty::Nada {
            self.linea("return vx_ret;");
        }
        (firma, std::mem::take(&mut self.cuerpo))
    }

    fn bloque(&mut self, stmts: &[TS]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn asignar_local(&mut self, id: usize, valor: &str) {
        let n = self.local(id);
        if self.locales[id].ty.es_objeto() {
            self.linea(&format!("vx_release({n});"));
        }
        self.linea(&format!("{n} = {valor};"));
    }

    fn stmt(&mut self, s: &TS) {
        match s {
            TS::Asignar(lugar, op, v, linea) => {
                self.abrir();
                self.asignacion(lugar, *op, v, *linea);
                self.cerrar();
            }
            TS::Expr(e) => {
                self.abrir();
                let _ = self.expr(e);
                self.cerrar();
            }
            TS::Si(ramas, sino) => self.si(ramas, sino.as_deref()),
            TS::Mientras(c, cuerpo) => {
                self.linea("for (;;) {");
                self.sangria += 1;
                self.abrir();
                let cc = self.expr(c);
                let t = self.tmp();
                self.linea(&format!("bool {t} = {cc};"));
                self.cerrar();
                self.linea(&format!("if (!{t}) break;"));
                self.bloque(cuerpo);
                self.sangria -= 1;
                self.linea("}");
            }
            TS::ParaRango {
                var,
                desde,
                hasta,
                incluye,
                cuerpo,
            } => {
                self.abrir();
                let d = self.expr(desde);
                let td = self.tmp();
                self.linea(&format!("int64_t {td} = {d};"));
                let h = self.expr(hasta);
                let th = self.tmp();
                self.linea(&format!("int64_t {th} = {h};"));
                self.cerrar();
                let i = self.tmp();
                let cmp = if *incluye { "<=" } else { "<" };
                self.linea(&format!("for (int64_t {i} = {td}; {i} {cmp} {th}; {i}++) {{"));
                self.sangria += 1;
                let n = self.local(*var);
                self.linea(&format!("{n} = {i};"));
                self.bloque(cuerpo);
                self.sangria -= 1;
                self.linea("}");
            }
            TS::ParaLista {
                idx,
                var,
                lista,
                guarda,
                cuerpo,
            } => {
                self.abrir();
                let l = self.propio(lista);
                self.asignar_local(*guarda, &l);
                self.cerrar();
                let g = self.local(*guarda);
                let k = self.tmp();
                self.linea(&format!("for (int64_t {k} = 0; {k} < {g}->len; {k}++) {{"));
                self.sangria += 1;
                if let Some(i) = idx {
                    let n = self.local(*i);
                    self.linea(&format!("{n} = {k};"));
                }
                let ty = self.locales[*var].ty.clone();
                let elem = elem_lista(&ty, &g, &k);
                if ty.es_objeto() {
                    self.linea(&format!("vx_retain({elem});"));
                }
                self.asignar_local(*var, &elem);
                self.bloque(cuerpo);
                self.sangria -= 1;
                self.linea("}");
            }
            TS::ParaMapa {
                k,
                v,
                mapa,
                guarda,
                cuerpo,
            } => {
                self.abrir();
                let m = self.propio(mapa);
                self.asignar_local(*guarda, &m);
                self.cerrar();
                let g = self.local(*guarda);
                let i = self.tmp();
                self.linea(&format!("for (int64_t {i} = 0; {i} < {g}->ne; {i}++) {{"));
                self.sangria += 1;
                self.linea(&format!("if (!{g}->e[{i}].vivo) continue;"));
                for (id, campo) in [(Some(*k), "k"), (*v, "v")] {
                    let Some(id) = id else { continue };
                    let ty = self.locales[id].ty.clone();
                    let x = de_val(&ty, &format!("{g}->e[{i}].{campo}"));
                    if ty.es_objeto() {
                        self.linea(&format!("vx_retain({x});"));
                    }
                    self.asignar_local(id, &x);
                }
                self.bloque(cuerpo);
                self.sangria -= 1;
                self.linea("}");
            }
            TS::ParaCanal {
                var,
                canal,
                guarda,
                cuerpo,
            } => {
                self.abrir();
                let c = self.propio(canal);
                self.asignar_local(*guarda, &c);
                self.cerrar();
                let g = self.local(*guarda);
                let tv = self.tmp();
                let linea = canal.linea;
                self.linea(&format!("vx_val {tv};"));
                self.linea(&format!("while (vx_chan_recibe_opt({g}, &{tv}, {linea})) {{"));
                self.sangria += 1;
                let ty = self.locales[*var].ty.clone();
                let x = de_val(&ty, &tv);
                self.asignar_local(*var, &x);
                self.bloque(cuerpo);
                self.sangria -= 1;
                self.linea("}");
            }
            TS::Devuelve(v) => {
                if let Some(v) = v {
                    self.abrir();
                    let c = self.propio(v);
                    self.linea(&format!("vx_ret = {c};"));
                    self.cerrar();
                }
                self.linea("goto vx_fin;");
            }
            TS::Rompe => self.linea("break;"),
            TS::Sigue => self.linea("continue;"),
            TS::Lanza(inst, args) => self.lanza(*inst, args),
        }
    }

    fn si(&mut self, ramas: &[(TExpr, Vec<TS>)], sino: Option<&[TS]>) {
        let Some(((c, cuerpo), resto)) = ramas.split_first() else {
            if let Some(b) = sino {
                self.bloque(b);
            }
            return;
        };
        self.abrir();
        let cc = self.expr(c);
        let t = self.tmp();
        self.linea(&format!("bool {t} = {cc};"));
        self.cerrar();
        self.linea(&format!("if ({t}) {{"));
        self.sangria += 1;
        self.bloque(cuerpo);
        self.sangria -= 1;
        if resto.is_empty() && sino.is_none() {
            self.linea("}");
            return;
        }
        self.linea("} else {");
        self.sangria += 1;
        self.si(resto, sino);
        self.sangria -= 1;
        self.linea("}");
    }

    fn asignacion(&mut self, lugar: &Lugar, op: Option<BinOp>, v: &TExpr, linea: u32) {
        match lugar {
            Lugar::Local(id) => {
                let n = self.local(*id);
                let ty = self.locales[*id].ty.clone();
                match op {
                    None => {
                        let c = self.propio(v);
                        self.asignar_local(*id, &c);
                    }
                    Some(op) => {
                        let b = self.expr(v);
                        let (nuevo, es_nuevo) = self.bin_codigo(op, &ty, &n, &b, linea);
                        if es_nuevo {
                            let t = self.tmp();
                            self.linea(&format!("{} {t} = {nuevo};", ctipo(&ty)));
                            self.asignar_local(*id, &t);
                        } else {
                            self.linea(&format!("{n} = {nuevo};"));
                        }
                    }
                }
            }
            Lugar::Indice(base, k) => {
                let bc = self.expr(base);
                let kc = self.expr(k);
                let kt = self.tmp();
                self.linea(&format!("{} {kt} = {kc};", ctipo(&k.ty)));
                let ty = v.ty.clone();
                let (leer, escribir): (String, Escritor) = match &base.ty {
                    Ty::Lista(_) => (
                        de_val(&ty, &format!("vx_list_get8({bc}, {kt}, {linea})")),
                        Box::new({
                            let (bc, kt, ty) = (bc.clone(), kt.clone(), ty.clone());
                            move |x: &str| {
                                if ty == Ty::Logico {
                                    format!("vx_list_set1({bc}, {kt}, {x}, {linea});")
                                } else {
                                    format!("vx_list_set8({bc}, {kt}, {}, {linea});", a_val(&ty, x))
                                }
                            }
                        }),
                    ),
                    Ty::Mapa(kty, _) => {
                        let kv = a_val(kty, &kt);
                        // Con += y compañía, una llave que no existe empieza en cero (o en "").
                        let cero = match &ty {
                            Ty::Entero => "0".to_string(),
                            Ty::Decimal => "0.0".into(),
                            Ty::Texto => "vx_text_vacio".into(),
                            _ => "0".into(),
                        };
                        let leer = if matches!(ty, Ty::Entero | Ty::Decimal | Ty::Texto) {
                            format!(
                                "(vx_map_tiene({bc}, {kv}) ? {} : {cero})",
                                de_val(&ty, &format!("vx_map_get({bc}, {kv}, {linea})"))
                            )
                        } else {
                            de_val(&ty, &format!("vx_map_get({bc}, {kv}, {linea})"))
                        };
                        (
                            leer,
                            Box::new({
                                let (bc, ty) = (bc.clone(), ty.clone());
                                move |x: &str| format!("vx_map_set({bc}, {kv}, {});", a_val(&ty, x))
                            }),
                        )
                    }
                    _ => unreachable!("el revisor solo deja listas y mapas"),
                };
                match op {
                    None => {
                        let c = self.expr(v);
                        let w = escribir(&c);
                        self.linea(&w);
                    }
                    Some(op) => {
                        let b = self.expr(v);
                        let actual = self.tmp();
                        self.linea(&format!("{} {actual} = {leer};", ctipo(&ty)));
                        let (nuevo, es_nuevo) = self.bin_codigo(op, &ty, &actual, &b, linea);
                        let x = if es_nuevo {
                            self.guardar(&ty, &nuevo)
                        } else {
                            nuevo
                        };
                        let w = escribir(&x);
                        self.linea(&w);
                    }
                }
            }
            Lugar::Campo(base, k) => {
                let bc = self.expr(base);
                let campo = format!("{bc}->c{k}");
                let ty = v.ty.clone();
                match op {
                    None => {
                        let c = self.propio(v);
                        if ty.es_objeto() {
                            self.linea(&format!("vx_release({campo});"));
                        }
                        self.linea(&format!("{campo} = {c};"));
                    }
                    Some(op) => {
                        let b = self.expr(v);
                        let (nuevo, es_nuevo) = self.bin_codigo(op, &ty, &campo, &b, linea);
                        if es_nuevo {
                            let t = self.tmp();
                            self.linea(&format!("{} {t} = {nuevo};", ctipo(&ty)));
                            self.linea(&format!("vx_release({campo});"));
                            self.linea(&format!("{campo} = {t};"));
                        } else {
                            self.linea(&format!("{campo} = {nuevo};"));
                        }
                    }
                }
            }
        }
    }

    /// El código de `a op b` para valores de tipo `ty`. El booleano dice si da un objeto nuevo (que
    /// alguien tiene que soltar).
    fn bin_codigo(&mut self, op: BinOp, ty: &Ty, a: &str, b: &str, linea: u32) -> (String, bool) {
        match (ty, op) {
            (Ty::Texto, BinOp::Suma) => (format!("vx_text_concat({a}, {b})"), true),
            (Ty::Lista(_), BinOp::Suma) => (format!("vx_list_concat({a}, {b})"), true),
            (Ty::Entero, BinOp::Div) => (format!("vx_div({a}, {b}, {linea})"), false),
            (Ty::Entero, BinOp::Mod) => (format!("vx_mod({a}, {b}, {linea})"), false),
            (Ty::Decimal, BinOp::Mod) => (format!("fmod({a}, {b})"), false),
            (_, op) => (format!("({a} {} {b})", op.simbolo()), false),
        }
    }

    // ── Expresiones ──────────────────────────────────────────────────────────────────────────

    fn expr(&mut self, e: &TExpr) -> String {
        let l = e.linea;
        match &e.kind {
            TK::Entero(n) => {
                if *n == i64::MIN {
                    "(-9223372036854775807LL - 1)".into()
                } else {
                    format!("{n}LL")
                }
            }
            TK::Decimal(d) => {
                if d.is_finite() {
                    let s = format!("{d:?}");
                    if s.contains('.') || s.contains('e') {
                        s
                    } else {
                        format!("{s}.0")
                    }
                } else if d.is_nan() {
                    "NAN".into()
                } else if *d > 0.0 {
                    "INFINITY".into()
                } else {
                    "(-INFINITY)".into()
                }
            }
            TK::Logico(b) => (if *b { "true" } else { "false" }).into(),
            TK::Texto(s) => self.literal(s),
            TK::Interp(partes) => {
                let mut codigos = Vec::new();
                for p in partes {
                    let c = self.expr(p);
                    codigos.push((p.ty.clone(), c));
                }
                let b = self.tmp();
                self.linea(&format!("vx_sb {b};"));
                self.linea(&format!("vx_sb_init(&{b});"));
                for (ty, c) in codigos {
                    let f = self.formatear(&ty, &format!("&{b}"), &c, false);
                    self.linea(&f);
                }
                self.guardar(&Ty::Texto, &format!("vx_sb_fin(&{b})"))
            }
            TK::Local(id) => self.local(*id),
            TK::Bin(op @ (BinOp::Y | BinOp::O), a, b) => {
                let ca = self.expr(a);
                let t = self.tmp();
                self.linea(&format!("bool {t} = {ca};"));
                self.linea(&format!("if ({}{t}) {{", if *op == BinOp::Y { "" } else { "!" }));
                self.sangria += 1;
                self.abrir();
                let cb = self.expr(b);
                self.linea(&format!("{t} = {cb};"));
                self.cerrar();
                self.sangria -= 1;
                self.linea("}");
                t
            }
            TK::Bin(op, a, b) => {
                let ca = self.expr(a);
                let cb = self.expr(b);
                match (&a.ty, op) {
                    (Ty::Texto, BinOp::Igual) => format!("vx_text_eq({ca}, {cb})"),
                    (Ty::Texto, BinOp::Distinto) => format!("(!vx_text_eq({ca}, {cb}))"),
                    (Ty::Texto, op) if op.es_comparacion() => {
                        format!("(vx_text_cmp({ca}, {cb}) {} 0)", op.simbolo())
                    }
                    (ty, op) => {
                        let (c, nuevo) = self.bin_codigo(*op, ty, &ca, &cb, l);
                        if nuevo { self.guardar(&e.ty, &c) } else { c }
                    }
                }
            }
            TK::Neg(a) => {
                let c = self.expr(a);
                if a.ty == Ty::Entero {
                    format!("((int64_t)(0 - (uint64_t)({c})))")
                } else {
                    format!("(-{c})")
                }
            }
            TK::No(a) => {
                let c = self.expr(a);
                format!("(!{c})")
            }
            TK::ADecimal(a) => {
                let c = self.expr(a);
                format!("((double)({c}))")
            }
            TK::Llamada(inst, args) => {
                let cs: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
                self.guardar(&e.ty, &format!("vf_{inst}({})", cs.join(", ")))
            }
            TK::Builtin(b, args) => self.builtin(*b, args, &e.ty, l),
            TK::Lista(elems) => {
                let ety = match &e.ty {
                    Ty::Lista(x) => (**x).clone(),
                    _ => unreachable!(),
                };
                let t = self.guardar(
                    &e.ty,
                    &format!("vx_list_new({}, {}, {})", ety.es_objeto(), esz(&ety), elems.len()),
                );
                for x in elems {
                    let c = self.expr(x);
                    self.linea(&format!("vx_list_push({t}, {});", a_val(&ety, &c)));
                }
                t
            }
            TK::Mapa(pares) => {
                let (kty, vty) = match &e.ty {
                    Ty::Mapa(k, v) => ((**k).clone(), (**v).clone()),
                    _ => unreachable!(),
                };
                let t = self.guardar(
                    &e.ty,
                    &format!("vx_map_new({}, {})", kty == Ty::Texto, vty.es_objeto()),
                );
                for (k, v) in pares {
                    let ck = self.expr(k);
                    let cv = self.expr(v);
                    self.linea(&format!(
                        "vx_map_set({t}, {}, {});",
                        a_val(&kty, &ck),
                        a_val(&vty, &cv)
                    ));
                }
                t
            }
            TK::Indice(base, i) => {
                let cb = self.expr(base);
                let ci = self.expr(i);
                match &base.ty {
                    Ty::Lista(_) if e.ty == Ty::Logico => {
                        self.guardar(&e.ty, &format!("vx_list_get1({cb}, {ci}, {l})"))
                    }
                    Ty::Lista(_) => self
                        .guardar_prestado(&e.ty, &de_val(&e.ty, &format!("vx_list_get8({cb}, {ci}, {l})"))),
                    Ty::Texto => self.guardar(&Ty::Texto, &format!("vx_text_letra({cb}, {ci}, {l})")),
                    Ty::Mapa(k, _) => {
                        let kv = a_val(k, &ci);
                        self.guardar_prestado(&e.ty, &de_val(&e.ty, &format!("vx_map_get({cb}, {kv}, {l})")))
                    }
                    _ => unreachable!(),
                }
            }
            TK::Campo(base, k) => {
                let cb = self.expr(base);
                self.guardar_prestado(&e.ty, &format!("{cb}->c{k}"))
            }
            TK::Estructura(i, vals) => {
                let cs: Vec<String> = vals.iter().map(|v| self.expr(v)).collect();
                self.guardar(&e.ty, &format!("vs_{i}_nuevo({})", cs.join(", ")))
            }
        }
    }

    /// Una instrucción de C que escribe el valor `c` (de tipo `ty`) en el constructor de texto `b`.
    fn formatear(&mut self, ty: &Ty, b: &str, c: &str, comillas: bool) -> String {
        match ty {
            Ty::Entero => format!("vx_sb_int({b}, {c});"),
            Ty::Decimal => format!("vx_sb_float({b}, {c});"),
            Ty::Logico => format!("vx_sb_bool({b}, {c});"),
            Ty::Texto if comillas => format!("vx_sb_quoted({b}, {c});"),
            Ty::Texto => format!("vx_sb_text({b}, {c});"),
            otro => {
                let f = self.ayuda_mostrar(otro);
                format!("{f}({b}, {c});")
            }
        }
    }

    fn ayuda_mostrar(&mut self, ty: &Ty) -> String {
        let nombre = format!("vxf_{}", mangle(ty));
        if !self.hechas.insert(nombre.clone()) {
            return nombre;
        }
        let _ = writeln!(self.protos, "static void {nombre}(vx_sb *b, {} x);", ctipo(ty));
        let mut s = format!("static void {nombre}(vx_sb *b, {} x) {{\n", ctipo(ty));
        match ty {
            Ty::Lista(e) => {
                let f = self.formatear(e, "b", &de_val(e, "vx_list_lee(x, i)"), true);
                let _ = write!(
                    s,
                    "    vx_sb_char(b, '[');\n    for (int64_t i = 0; i < x->len; i++) {{\n        if (i) vx_sb_n(b, \", \", 2);\n        {f}\n    }}\n    vx_sb_char(b, ']');\n"
                );
            }
            Ty::Mapa(k, v) => {
                let fk = self.formatear(k, "b", &de_val(k, "x->e[i].k"), true);
                let fv = self.formatear(v, "b", &de_val(v, "x->e[i].v"), true);
                let _ = write!(
                    s,
                    "    vx_sb_char(b, '{{');\n    bool primero = true;\n    for (int64_t i = 0; i < x->ne; i++) {{\n        if (!x->e[i].vivo) continue;\n        if (!primero) vx_sb_n(b, \", \", 2);\n        primero = false;\n        {fk}\n        vx_sb_n(b, \": \", 2);\n        {fv}\n    }}\n    vx_sb_char(b, '}}');\n"
                );
            }
            Ty::Canal(_) => s.push_str("    (void)x;\n    vx_sb_n(b, \"<canal>\", 7);\n"),
            Ty::Est(i) => {
                let info = &self.p.tipos[*i];
                let titulo = format!("{} {{ ", info.nombre);
                let campos = info.campos.clone();
                let _ = writeln!(
                    s,
                    "    vx_sb_n(b, {}, {});",
                    cadena_c(titulo.as_bytes()),
                    titulo.len()
                );
                for (k, (n, cty)) in campos.iter().enumerate() {
                    let pre = if k == 0 {
                        format!("{n}: ")
                    } else {
                        format!(", {n}: ")
                    };
                    let _ = writeln!(s, "    vx_sb_n(b, {}, {});", cadena_c(pre.as_bytes()), pre.len());
                    let f = self.formatear(cty, "b", &format!("x->c{k}"), true);
                    let _ = writeln!(s, "    {f}");
                }
                s.push_str("    vx_sb_n(b, \" }\", 2);\n");
            }
            _ => s.push_str("    (void)x;\n"),
        }
        s.push_str("}\n\n");
        self.ayudas.push_str(&s);
        nombre
    }

    /// Código de C que da una copia propia de `c` (para pasarla a otra tarea).
    fn copia_propia(&mut self, ty: &Ty, c: &str) -> String {
        match ty {
            Ty::Texto | Ty::Canal(_) => format!("(({})vx_retener({c}))", ctipo(ty)),
            Ty::Lista(_) | Ty::Mapa(..) | Ty::Est(_) => {
                let f = self.ayuda_copiar(ty);
                format!("{f}({c})")
            }
            _ => c.to_string(),
        }
    }

    fn ayuda_copiar(&mut self, ty: &Ty) -> String {
        let nombre = format!("vxc_{}", mangle(ty));
        if !self.hechas.insert(nombre.clone()) {
            return nombre;
        }
        let ct = ctipo(ty);
        let _ = writeln!(self.protos, "static {ct} {nombre}({ct} x);");
        let mut s = format!("static {ct} {nombre}({ct} x) {{\n");
        match ty {
            Ty::Lista(e) => {
                let c = self.copia_propia(e, &de_val(e, "vx_list_lee(x, i)"));
                let _ = write!(
                    s,
                    "    vx_list *r = vx_list_new(x->obj, x->esz, x->len);\n    for (int64_t i = 0; i < x->len; i++) vx_list_pon(r, r->len++, {});\n    return r;\n",
                    a_val(e, &c)
                );
            }
            Ty::Mapa(k, v) => {
                let c = self.copia_propia(v, &de_val(v, "x->e[i].v"));
                let suelta = if v.es_objeto() {
                    "        vx_release(nv.p);\n"
                } else {
                    ""
                };
                let _ = write!(
                    s,
                    "    vx_map *r = vx_map_new(x->ktext, x->vobj);\n    for (int64_t i = 0; i < x->ne; i++) {{\n        if (!x->e[i].vivo) continue;\n        vx_val nv = {};\n        vx_map_set(r, x->e[i].k, nv);\n{suelta}    }}\n    return r;\n",
                    a_val(v, &c)
                );
                let _ = k;
            }
            Ty::Est(i) => {
                let campos = self.p.tipos[*i].campos.clone();
                let _ = write!(
                    s,
                    "    vs_{i} *r = (vs_{i} *)vx_alloc(sizeof(vs_{i}));\n    r->h.rc = 1;\n    r->h.drop = vs_{i}_drop;\n"
                );
                for (k, (_, cty)) in campos.iter().enumerate() {
                    let c = self.copia_propia(cty, &format!("x->c{k}"));
                    let _ = writeln!(s, "    r->c{k} = {c};");
                }
                s.push_str("    return r;\n");
            }
            _ => s.push_str("    return x;\n"),
        }
        s.push_str("}\n\n");
        self.ayudas.push_str(&s);
        nombre
    }

    fn lanza(&mut self, inst: usize, args: &[TExpr]) {
        self.n_lanza += 1;
        let n = self.n_lanza;
        let f = &self.p.funcs[inst];
        let tys: Vec<Ty> = f.params.iter().map(|&id| f.locales[id].ty.clone()).collect();
        let ret = f.ret.clone();
        // La caja con los argumentos y la función que corre en el hilo nuevo.
        let mut s = "typedef struct { int _; ".to_string();
        for (k, t) in tys.iter().enumerate() {
            let _ = write!(s, "{} a{k}; ", ctipo(t));
        }
        let _ = writeln!(s, "}} vx_lz{n};");
        let _ = writeln!(
            s,
            "static void *vx_lz{n}_corre(void *p) {{\n    vx_lz{n} *a = (vx_lz{n} *)p;"
        );
        let llamada = format!(
            "vf_{inst}({})",
            (0..tys.len())
                .map(|k| format!("a->a{k}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        if ret.es_objeto() {
            let _ = writeln!(s, "    vx_release({llamada});");
        } else {
            let _ = writeln!(s, "    {llamada};");
        }
        for (k, t) in tys.iter().enumerate() {
            if t.es_objeto() {
                let _ = writeln!(s, "    vx_release(a->a{k});");
            }
        }
        s.push_str("    free(a);\n    vx_tarea_fin();\n    return 0;\n}\n\n");
        self.ayudas.push_str(&s);

        self.abrir();
        let cs: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
        let a = self.tmp();
        self.linea(&format!(
            "vx_lz{n} *{a} = (vx_lz{n} *)vx_alloc(sizeof(vx_lz{n}));"
        ));
        for (k, (t, c)) in tys.iter().zip(&cs).enumerate() {
            let copia = self.copia_propia(t, c);
            self.linea(&format!("{a}->a{k} = {copia};"));
        }
        self.linea(&format!("vx_lanzar(vx_lz{n}_corre, {a});"));
        self.cerrar();
    }

    fn builtin(&mut self, b: B, args: &[TExpr], ret: &Ty, l: u32) -> String {
        let cs: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
        let t0 = args.first().map(|a| a.ty.clone()).unwrap_or(Ty::Nada);
        let elem0 = match &t0 {
            Ty::Lista(e) | Ty::Canal(e) => (**e).clone(),
            _ => Ty::Nada,
        };
        let c = |i: usize| cs[i].clone();
        let opc = |i: usize| cs.get(i).cloned().unwrap_or_else(|| "0".into());
        use B::*;
        let codigo: String = match b {
            Muestra | Escribe => {
                let sb = self.tmp();
                self.linea(&format!("vx_sb {sb};"));
                self.linea(&format!("vx_sb_init(&{sb});"));
                for (i, (a, cc)) in args.iter().zip(&cs).enumerate() {
                    if i > 0 {
                        self.linea(&format!("vx_sb_char(&{sb}, ' ');"));
                    }
                    let f = self.formatear(&a.ty, &format!("&{sb}"), cc, false);
                    self.linea(&f);
                }
                if b == Muestra {
                    self.linea(&format!("vx_sb_char(&{sb}, '\\n');"));
                }
                self.linea(&format!("vx_sb_imprime(&{sb}, stdout);"));
                return String::new();
            }
            LeeLinea => format!("vx_lee_linea({})", opc(0)),
            ATexto => match &t0 {
                Ty::Entero => format!("vx_text_int({})", c(0)),
                Ty::Decimal => format!("vx_text_float({})", c(0)),
                Ty::Logico => format!("vx_text_bool({})", c(0)),
                Ty::Texto => format!("((vx_text *)vx_retener({}))", c(0)),
                otro => {
                    let sb = self.tmp();
                    self.linea(&format!("vx_sb {sb};"));
                    self.linea(&format!("vx_sb_init(&{sb});"));
                    let f = self.formatear(otro, &format!("&{sb}"), &c(0), false);
                    self.linea(&f);
                    format!("vx_sb_fin(&{sb})")
                }
            },
            AEntero => match &t0 {
                Ty::Texto => format!("vx_text_a_entero({}, {l})", c(0)),
                Ty::Decimal => format!("((int64_t)({}))", c(0)),
                _ => format!("((int64_t)({}))", c(0)),
            },
            ADecimal => match &t0 {
                Ty::Texto => format!("vx_text_a_decimal({}, {l})", c(0)),
                _ => format!("((double)({}))", c(0)),
            },
            Abs => {
                if t0 == Ty::Decimal {
                    format!("fabs({})", c(0))
                } else {
                    let x = self.guardar(&Ty::Entero, &c(0));
                    format!("({x} < 0 ? -{x} : {x})")
                }
            }
            Raiz => format!("sqrt({})", c(0)),
            Potencia => format!("pow({}, {})", c(0), c(1)),
            Redondea => format!("((int64_t)llround({}))", c(0)),
            Piso => format!("((int64_t)floor({}))", c(0)),
            Min | Max => {
                let es_max = b == Max;
                if args.len() == 1 {
                    if elem0 == Ty::Decimal {
                        format!("vx_list_extremo_float({}, {es_max}, {l})", c(0))
                    } else {
                        format!("vx_list_extremo_int({}, {es_max}, {l})", c(0))
                    }
                } else {
                    let x = self.guardar(ret, &c(0));
                    let y = self.guardar(ret, &c(1));
                    format!("({x} {} {y} ? {x} : {y})", if es_max { ">" } else { "<" })
                }
            }
            Azar => format!("vx_azar({}, {}, {l})", c(0), c(1)),
            Largo => match &t0 {
                Ty::Texto => format!("vx_text_largo({})", c(0)),
                Ty::Lista(_) => format!("({})->len", c(0)),
                _ => format!("({})->vivos", c(0)),
            },
            Mayusculas => format!("vx_text_mayus({}, true)", c(0)),
            Minusculas => format!("vx_text_mayus({}, false)", c(0)),
            Recorta => format!("vx_text_recorta({})", c(0)),
            Contiene | Busca => {
                let buscar = match (&t0, &elem0) {
                    (Ty::Texto, _) => {
                        if b == Contiene {
                            format!("vx_text_contiene({}, {})", c(0), c(1))
                        } else {
                            format!("vx_text_busca({}, {})", c(0), c(1))
                        }
                    }
                    (_, Ty::Decimal) => format!("vx_list_busca_float({}, {})", c(0), c(1)),
                    (_, Ty::Texto) => format!("vx_list_busca_text({}, {})", c(0), c(1)),
                    _ => format!("vx_list_busca_int({}, (int64_t)({}))", c(0), c(1)),
                };
                if b == Contiene && t0 != Ty::Texto {
                    format!("({buscar} >= 0)")
                } else {
                    buscar
                }
            }
            Divide => format!("vx_text_divide({}, {})", c(0), opc(1)),
            Une => format!("vx_list_une({}, {})", c(0), opc(1)),
            Reemplaza => format!("vx_text_reemplaza({}, {}, {})", c(0), c(1), c(2)),
            EmpiezaCon => format!("vx_text_empieza({}, {})", c(0), c(1)),
            TerminaCon => format!("vx_text_termina({}, {})", c(0), c(1)),
            Lineas => format!("vx_text_lineas({})", c(0)),
            Caracteres => format!("vx_text_divide({}, vx_text_vacio)", c(0)),
            Parte => {
                let f = if t0 == Ty::Texto {
                    "vx_text_parte"
                } else {
                    "vx_list_parte"
                };
                format!("{f}({}, {}, {}, {})", c(0), c(1), opc(2), args.len() == 3)
            }
            Repite => format!("vx_text_repite({}, {})", c(0), c(1)),
            Agrega => format!("vx_list_push({}, {})", c(0), a_val(&elem0, &c(1))),
            Saca => de_val(ret, &format!("vx_list_saca({}, {l})", c(0))),
            Quita => {
                if matches!(t0, Ty::Lista(_)) {
                    de_val(ret, &format!("vx_list_quita({}, {}, {l})", c(0), c(1)))
                } else {
                    let k = match &t0 {
                        Ty::Mapa(k, _) => (**k).clone(),
                        _ => unreachable!(),
                    };
                    format!("vx_map_quita({}, {})", c(0), a_val(&k, &c(1)))
                }
            }
            Inserta => format!(
                "vx_list_inserta({}, {}, {}, {l})",
                c(0),
                c(1),
                a_val(&elem0, &c(2))
            ),
            Ordena => {
                let cmp = match elem0 {
                    Ty::Decimal => "vx_cmp_float",
                    Ty::Texto => "vx_cmp_text",
                    _ => "vx_cmp_int",
                };
                format!(
                    "qsort(({0})->it, (size_t)({0})->len, sizeof(vx_val), {cmp})",
                    c(0)
                )
            }
            Invierte => {
                if t0 == Ty::Texto {
                    format!("vx_text_invierte({})", c(0))
                } else {
                    format!("vx_list_invierte({})", c(0))
                }
            }
            Suma => {
                if elem0 == Ty::Decimal {
                    format!("vx_list_suma_float({})", c(0))
                } else {
                    format!("vx_list_suma_int({})", c(0))
                }
            }
            Copia => {
                if matches!(t0, Ty::Lista(_)) {
                    format!("vx_list_copia({})", c(0))
                } else {
                    format!("vx_map_copia({})", c(0))
                }
            }
            Tiene => {
                let k = match &t0 {
                    Ty::Mapa(k, _) => (**k).clone(),
                    _ => unreachable!(),
                };
                format!("vx_map_tiene({}, {})", c(0), a_val(&k, &c(1)))
            }
            Llaves | Valores => {
                let ety = match ret {
                    Ty::Lista(e) => (**e).clone(),
                    _ => Ty::Nada,
                };
                format!("vx_map_llaves({}, {}, {})", c(0), b == Valores, esz(&ety))
            }
            Canal => {
                let e = match ret {
                    Ty::Canal(e) => e.es_objeto(),
                    _ => false,
                };
                format!("vx_chan_new({e})")
            }
            Envia => format!("vx_chan_envia({}, {}, {l})", c(0), a_val(&elem0, &c(1))),
            Recibe => de_val(ret, &format!("vx_chan_recibe({}, {l})", c(0))),
            Cierra => format!("vx_chan_cierra({})", c(0)),
            EsperaTodas => "vx_espera_todas()".into(),
            LeeArchivo => format!("vx_lee_archivo({}, {l})", c(0)),
            EscribeArchivo => format!("vx_escribe_archivo({}, {}, false, {l})", c(0), c(1)),
            AgregaArchivo => format!("vx_escribe_archivo({}, {}, true, {l})", c(0), c(1)),
            Existe => format!("vx_existe({})", c(0)),
            ListaCarpeta => format!("vx_lista_carpeta({}, {l})", c(0)),
            BorraArchivo => format!("vx_borra_archivo({}, {l})", c(0)),
            CreaCarpeta => format!("vx_crea_carpeta({}, {l})", c(0)),
            Ejecuta => format!("vx_ejecuta({})", c(0)),
            Sistema => format!("vx_sistema({})", c(0)),
            Argumentos => "vx_argumentos()".into(),
            Entorno => format!("vx_entorno({})", c(0)),
            Sal => format!("vx_sal({})", opc(0)),
            AhoraMs => "vx_ahora_ms()".into(),
            Duerme => format!("vx_duerme({})", c(0)),
            Fecha => "vx_fecha()".into(),
            Notifica => format!("vx_notifica({}, {})", c(0), opc(1)),
            Hyprctl => format!("vx_hyprctl({})", c(0)),
            VentanaActiva => "vx_ventana_activa()".into(),
            EspacioActual => "vx_espacio_actual()".into(),
        };
        self.guardar(ret, &codigo)
    }
}

#[cfg(test)]
mod pruebas {
    use super::cadena_c;

    #[test]
    fn cadenas() {
        assert_eq!(cadena_c(b"hola \"mundo\"\n"), "\"hola \\\"mundo\\\"\\n\"");
        assert_eq!(cadena_c("ñ".as_bytes()), "\"\\303\\261\"");
    }
}

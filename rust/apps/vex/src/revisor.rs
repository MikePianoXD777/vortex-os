//! El revisor: comprueba que el programa tenga sentido y adivina los tipos.
//!
//! - Las variables toman el tipo de su primer valor (`x = 5` es Entero).
//! - Los parámetros sin tipo hacen que la función sirva para cualquier tipo: cada vez que se llama
//!   con tipos nuevos se revisa (y luego se compila) una versión especial para esos tipos.
//! - Lo que devuelve una función se adivina del primer `devuelve`.
//! - Una lista vacía `[]` o un `canal()` esperan a ver qué se les mete para saber su tipo.

use std::collections::HashMap;

use crate::ast::*;
use crate::builtins::{self, B};
use crate::diag::{Diag, Res, Span, parecido};
use crate::tipos::*;

pub fn revisar(prog: &Programa, fuente: &str) -> Res<ProgTipado> {
    let mut lineas = vec![0];
    for (i, c) in fuente.bytes().enumerate() {
        if c == b'\n' {
            lineas.push(i + 1);
        }
    }
    let mut r = Revisor {
        prog,
        lineas,
        tipos: Vec::new(),
        tipo_idx: HashMap::new(),
        func_idx: HashMap::new(),
        consts: HashMap::new(),
        insts: Vec::new(),
        meta: Vec::new(),
        inst_idx: HashMap::new(),
        subst: Vec::new(),
        var_span: Vec::new(),
        nombres_principal: HashMap::new(),
    };
    r.todo()
}

struct Meta {
    decl: Option<usize>,
    ret: Option<Ty>,
    en_proceso: bool,
}

struct Revisor<'a> {
    prog: &'a Programa,
    lineas: Vec<usize>,
    tipos: Vec<InfoTipo>,
    tipo_idx: HashMap<String, usize>,
    func_idx: HashMap<String, usize>,
    consts: HashMap<String, TExpr>,
    insts: Vec<Option<FnInst>>,
    meta: Vec<Meta>,
    inst_idx: HashMap<(usize, Vec<Ty>), usize>,
    subst: Vec<Option<Ty>>,
    var_span: Vec<(Span, &'static str)>,
    /// Las variables del programa principal (para explicar que las funciones no las ven).
    nombres_principal: HashMap<String, Span>,
}

/// Lo que se va sabiendo de la función que se revisa.
struct Ctx {
    inst: usize,
    nombre: String,
    locales: Vec<Local>,
    constantes: Vec<bool>,
    scopes: Vec<HashMap<String, usize>>,
    /// Variables que se crearon dentro de un bloque que ya terminó.
    muertos: HashMap<String, Span>,
    decl_span: HashMap<usize, Span>,
    ret: Option<Ty>,
    ret_declarado: bool,
    en_bucle: u32,
    es_principal: bool,
}

impl Ctx {
    fn buscar(&self, n: &str) -> Option<usize> {
        self.scopes.iter().rev().find_map(|s| s.get(n).copied())
    }

    fn nueva(&mut self, nombre: &str, ty: Ty, span: Span, constante: bool) -> usize {
        let id = self.locales.len();
        self.locales.push(Local {
            nombre: nombre.to_string(),
            ty,
            param: false,
            reasignado: false,
        });
        self.constantes.push(constante);
        self.decl_span.insert(id, span);
        self.scopes.last_mut().unwrap().insert(nombre.to_string(), id);
        self.muertos.remove(nombre);
        id
    }

    /// Una variable escondida (para sostener lo que recorre un `para`).
    fn escondida(&mut self, ty: Ty) -> usize {
        let id = self.locales.len();
        self.locales.push(Local {
            nombre: "guarda".into(),
            ty,
            param: false,
            reasignado: false,
        });
        self.constantes.push(true);
        id
    }

    fn abrir(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn cerrar(&mut self) {
        if let Some(s) = self.scopes.pop() {
            for (n, id) in s {
                if self.buscar(&n).is_none() {
                    self.muertos
                        .insert(n, self.decl_span.get(&id).copied().unwrap_or_default());
                }
            }
        }
    }
}

fn traducir_tipo_ajeno(n: &str) -> Option<&'static str> {
    Some(match n {
        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "usize" | "isize" | "int" | "int64"
        | "long" | "Integer" | "Number" | "number" => "Entero",
        "f32" | "f64" | "float" | "float64" | "double" | "Double" => "Decimal",
        "String" | "str" | "&str" | "string" | "char" => "Texto",
        "bool" | "boolean" | "Boolean" => "Logico",
        "Vec" | "list" | "Array" | "array" | "slice" => "Lista",
        "HashMap" | "dict" | "map" | "Dict" | "BTreeMap" => "Mapa",
        _ => return None,
    })
}

impl<'a> Revisor<'a> {
    fn linea(&self, s: Span) -> u32 {
        (self.lineas.partition_point(|&i| i <= s.inicio)) as u32
    }

    // ── Tipos ────────────────────────────────────────────────────────────────────────────────

    fn nueva_var(&mut self, span: Span, que: &'static str) -> Ty {
        self.subst.push(None);
        self.var_span.push((span, que));
        Ty::Var((self.subst.len() - 1) as u32)
    }

    fn resolver(&self, t: &Ty) -> Ty {
        match t {
            Ty::Var(v) => match &self.subst[*v as usize] {
                Some(t) => self.resolver(t),
                None => t.clone(),
            },
            Ty::Lista(e) => Ty::Lista(Box::new(self.resolver(e))),
            Ty::Canal(e) => Ty::Canal(Box::new(self.resolver(e))),
            Ty::Mapa(k, v) => Ty::Mapa(Box::new(self.resolver(k)), Box::new(self.resolver(v))),
            otro => otro.clone(),
        }
    }

    fn tiene_var(&self, t: &Ty) -> bool {
        match self.resolver(t) {
            Ty::Var(_) => true,
            Ty::Lista(e) | Ty::Canal(e) => self.tiene_var(&e),
            Ty::Mapa(k, v) => self.tiene_var(&k) || self.tiene_var(&v),
            _ => false,
        }
    }

    fn unificar(&mut self, a: &Ty, b: &Ty) -> bool {
        let (a, b) = (self.resolver(a), self.resolver(b));
        match (&a, &b) {
            (Ty::Var(x), Ty::Var(y)) if x == y => true,
            (Ty::Var(x), otro) | (otro, Ty::Var(x)) => {
                self.subst[*x as usize] = Some(otro.clone());
                true
            }
            (Ty::Lista(x), Ty::Lista(y)) | (Ty::Canal(x), Ty::Canal(y)) => self.unificar(x, y),
            (Ty::Mapa(k1, v1), Ty::Mapa(k2, v2)) => self.unificar(k1, k2) && self.unificar(v1, v2),
            _ => a == b,
        }
    }

    pub fn nombre_tipo(&self, t: &Ty) -> String {
        match self.resolver(t) {
            Ty::Entero => "Entero".into(),
            Ty::Decimal => "Decimal".into(),
            Ty::Logico => "Lógico".into(),
            Ty::Texto => "Texto".into(),
            Ty::Nada => "nada".into(),
            Ty::Lista(e) => format!("Lista[{}]", self.nombre_tipo(&e)),
            Ty::Canal(e) => format!("Canal[{}]", self.nombre_tipo(&e)),
            Ty::Mapa(k, v) => format!("Mapa[{}, {}]", self.nombre_tipo(&k), self.nombre_tipo(&v)),
            Ty::Est(i) => self.tipos[i].nombre.clone(),
            Ty::Var(_) => "?".into(),
        }
    }

    fn tipo_de(&mut self, t: &TipoExpr) -> Res<Ty> {
        let n_args = |n: usize| -> Res<()> {
            if t.args.len() != n {
                let ejemplo = match t.nombre.as_str() {
                    "Mapa" | "Map" => "Mapa[Texto, Entero]",
                    "Lista" | "List" => "Lista[Entero]",
                    "Canal" | "Chan" | "Channel" => "Canal[Texto]",
                    _ => "Entero",
                };
                return Err(Diag::new(
                    "tipo incompleto",
                    t.span,
                    format!("«{}» lleva {n} tipo(s) entre corchetes.", t.nombre),
                )
                .pista(format!("Por ejemplo: {ejemplo}")));
            }
            Ok(())
        };
        Ok(match t.nombre.as_str() {
            "Entero" | "Int" => {
                n_args(0)?;
                Ty::Entero
            }
            "Decimal" | "Float" => {
                n_args(0)?;
                Ty::Decimal
            }
            "Logico" | "Lógico" | "Bool" => {
                n_args(0)?;
                Ty::Logico
            }
            "Texto" | "Text" => {
                n_args(0)?;
                Ty::Texto
            }
            "Lista" | "List" => {
                n_args(1)?;
                Ty::Lista(Box::new(self.tipo_de(&t.args[0])?))
            }
            "Canal" | "Chan" | "Channel" => {
                n_args(1)?;
                Ty::Canal(Box::new(self.tipo_de(&t.args[0])?))
            }
            "Mapa" | "Map" => {
                n_args(2)?;
                let k = self.tipo_de(&t.args[0])?;
                if !matches!(k, Ty::Entero | Ty::Texto) {
                    return Err(Diag::new(
                        "llave de mapa",
                        t.args[0].span,
                        "Las llaves de un mapa pueden ser Texto o Entero.",
                    ));
                }
                Ty::Mapa(Box::new(k), Box::new(self.tipo_de(&t.args[1])?))
            }
            n => match self.tipo_idx.get(n) {
                Some(i) => {
                    n_args(0)?;
                    Ty::Est(*i)
                }
                None => {
                    let mut d = Diag::new(
                        "tipo que no conozco",
                        t.span,
                        format!("No conozco el tipo «{n}»."),
                    );
                    if let Some(vex) = traducir_tipo_ajeno(n) {
                        d = d.pista(format!("En Vex ese tipo se llama {vex}."));
                    } else {
                        let base = ["Entero", "Decimal", "Logico", "Texto", "Lista", "Mapa", "Canal"];
                        let opciones: Vec<&str> = base
                            .iter()
                            .copied()
                            .chain(self.tipo_idx.keys().map(String::as_str))
                            .collect();
                        if let Some(p) = parecido(n, opciones) {
                            d = d.pista(format!("¿Quisiste decir «{p}»?"));
                        } else {
                            d = d.pista("Los tipos son Entero, Decimal, Logico, Texto, Lista[…], Mapa[…, …], Canal[…] y los que declares con «tipo».");
                        }
                    }
                    return Err(d);
                }
            },
        })
    }

    fn error_tipos(&self, span: Span, esperado: &Ty, real: &Ty, que: &str) -> Diag {
        let (e, r) = (self.nombre_tipo(esperado), self.nombre_tipo(real));
        let mut d = Diag::new(
            "tipos que no cuadran",
            span,
            format!("{que} debería ser {e}, pero es {r}."),
        );
        let (er, rr) = (self.resolver(esperado), self.resolver(real));
        if rr == Ty::Decimal && er == Ty::Entero {
            d = d.pista("Para pasar un Decimal a Entero usa redondea(x) o piso(x).");
        } else if er == Ty::Texto && rr != Ty::Texto {
            d = d.pista("Para convertirlo en texto usa texto(x) o \"{x}\".");
        } else if rr == Ty::Texto && er.es_numero() {
            d = d.pista("Para leer un número de un texto usa entero(t) o decimal(t).");
        }
        d
    }

    /// Ajusta `e` al tipo `t`: unifica y convierte un Entero en Decimal si hace falta.
    fn ajustar(&mut self, e: TExpr, t: &Ty, span: Span, que: &str) -> Res<TExpr> {
        if self.resolver(&e.ty) == Ty::Entero && self.resolver(t) == Ty::Decimal {
            let linea = e.linea;
            return Ok(TExpr {
                ty: Ty::Decimal,
                kind: TK::ADecimal(Box::new(e)),
                linea,
            });
        }
        if self.unificar(&e.ty, t) {
            Ok(e)
        } else {
            Err(self.error_tipos(span, t, &e.ty, que))
        }
    }

    // ── El programa ──────────────────────────────────────────────────────────────────────────

    fn todo(&mut self) -> Res<ProgTipado> {
        let prog = self.prog;
        // Los tipos primero (pueden mencionarse entre ellos).
        for (i, t) in prog.tipos.iter().enumerate() {
            if self.tipo_idx.insert(t.nombre.clone(), i).is_some() {
                return Err(Diag::new(
                    "tipo repetido",
                    t.span,
                    format!("Ya hay otro tipo llamado «{}».", t.nombre),
                ));
            }
            self.tipos.push(InfoTipo {
                nombre: t.nombre.clone(),
                campos: vec![],
            });
        }
        for (i, t) in prog.tipos.iter().enumerate() {
            let mut campos: Vec<(String, Ty)> = Vec::new();
            for (c, te, cs) in &t.campos {
                if campos.iter().any(|(n, _)| n == c) {
                    return Err(Diag::new(
                        "campo repetido",
                        *cs,
                        format!("El campo «{c}» está dos veces."),
                    ));
                }
                campos.push((c.clone(), self.tipo_de(te)?));
            }
            self.tipos[i].campos = campos;
        }
        for (i, f) in prog.funciones.iter().enumerate() {
            if self.func_idx.insert(f.nombre.clone(), i).is_some() {
                return Err(Diag::new(
                    "función repetida",
                    f.span,
                    format!("Ya hay otra función llamada «{}».", f.nombre),
                )
                .pista("Cámbiale el nombre a una de las dos."));
            }
            let mut vistos: Vec<&str> = Vec::new();
            for p in &f.params {
                if vistos.contains(&p.nombre.as_str()) {
                    return Err(Diag::new(
                        "parámetro repetido",
                        p.span,
                        format!("«{}» está dos veces.", p.nombre),
                    ));
                }
                vistos.push(&p.nombre);
            }
        }
        for c in &prog.constantes {
            let valor = match &c.valor.kind {
                ExprKind::Entero(n) => TK::Entero(*n),
                ExprKind::Decimal(n) => TK::Decimal(*n),
                ExprKind::Logico(b) => TK::Logico(*b),
                ExprKind::Texto(p) if p.iter().all(|x| matches!(x, ParteTexto::Letras(_))) => TK::Texto(
                    p.iter()
                        .map(|x| match x {
                            ParteTexto::Letras(s) => s.as_str(),
                            ParteTexto::Valor(_) => "",
                        })
                        .collect(),
                ),
                _ => {
                    return Err(Diag::new(
                        "constante complicada",
                        c.valor.span,
                        "El valor de una constante de afuera tiene que ser un número, un texto o verdadero/falso, escrito tal cual.",
                    )
                    .pista("Si necesitas calcularlo, usa una variable dentro del programa."));
                }
            };
            let ty = match valor {
                TK::Entero(_) => Ty::Entero,
                TK::Decimal(_) => Ty::Decimal,
                TK::Logico(_) => Ty::Logico,
                _ => Ty::Texto,
            };
            let linea = self.linea(c.span);
            if self
                .consts
                .insert(
                    c.nombre.clone(),
                    TExpr {
                        ty,
                        kind: valor,
                        linea,
                    },
                )
                .is_some()
            {
                return Err(Diag::new(
                    "constante repetida",
                    c.span,
                    format!("«{}» ya existe.", c.nombre),
                ));
            }
        }
        for s in &prog.principal {
            match s {
                Stmt::Var { nombre, span, .. } => {
                    self.nombres_principal.entry(nombre.clone()).or_insert(*span);
                }
                Stmt::Asignar {
                    destino:
                        Expr {
                            kind: ExprKind::Nombre(n),
                            span,
                        },
                    op: None,
                    ..
                } => {
                    self.nombres_principal.entry(n.clone()).or_insert(*span);
                }
                _ => {}
            }
        }

        // El programa principal: lo de afuera de las funciones, o `func principal()` / `func main()`.
        let func_principal = ["principal", "main"]
            .iter()
            .find_map(|n| self.func_idx.get(*n).copied());
        let principal = match func_principal {
            Some(i) if prog.principal.is_empty() => {
                let f = &prog.funciones[i];
                if !f.params.is_empty() {
                    return Err(Diag::new(
                        "principal con parámetros",
                        f.span,
                        "La función principal no recibe nada.",
                    )
                    .pista("Para leer lo que se escribe después del programa usa argumentos()."));
                }
                self.instanciar(i, vec![], f.span)?
            }
            Some(i) => {
                return Err(Diag::new(
                    "dos programas principales",
                    prog.funciones[i].span,
                    "Hay instrucciones fuera de las funciones y además una función principal: no sé con cuál empezar.",
                )
                .pista("Usa una de las dos formas: mete todo en la función, o quítala y deja las instrucciones afuera."));
            }
            None => self.revisar_principal()?,
        };

        // Las funciones con todos sus tipos escritos se revisan aunque nadie las llame.
        for (i, f) in prog.funciones.iter().enumerate() {
            if f.params.iter().all(|p| p.tipo.is_some()) {
                let tys = f
                    .params
                    .iter()
                    .map(|p| self.tipo_de(p.tipo.as_ref().unwrap()))
                    .collect::<Res<Vec<_>>>()?;
                self.instanciar(i, tys, f.span)?;
            }
        }

        let funcs = std::mem::take(&mut self.insts)
            .into_iter()
            .map(|f| f.expect("función revisada"))
            .collect();
        Ok(ProgTipado {
            tipos: std::mem::take(&mut self.tipos),
            funcs,
            principal,
        })
    }

    fn ctx_nuevo(&self, inst: usize, nombre: &str) -> Ctx {
        Ctx {
            inst,
            nombre: nombre.to_string(),
            locales: vec![],
            constantes: vec![],
            scopes: vec![HashMap::new()],
            muertos: HashMap::new(),
            decl_span: HashMap::new(),
            ret: None,
            ret_declarado: false,
            en_bucle: 0,
            es_principal: false,
        }
    }

    fn revisar_principal(&mut self) -> Res<usize> {
        let inst = self.insts.len();
        self.insts.push(None);
        self.meta.push(Meta {
            decl: None,
            ret: Some(Ty::Nada),
            en_proceso: true,
        });
        let mut cx = self.ctx_nuevo(inst, "principal");
        cx.es_principal = true;
        cx.ret = Some(Ty::Nada);
        cx.ret_declarado = true;
        let cuerpo = self.bloque(&mut cx, &self.prog.principal, false)?;
        self.terminar(cx, inst, vec![], cuerpo, "principal".into())?;
        Ok(inst)
    }

    /// La versión de la función `decl` para estos tipos de parámetros (la revisa si es nueva).
    fn instanciar(&mut self, decl: usize, tys: Vec<Ty>, span_llamada: Span) -> Res<usize> {
        if let Some(i) = self.inst_idx.get(&(decl, tys.clone())) {
            return Ok(*i);
        }
        let f = &self.prog.funciones[decl];
        let inst = self.insts.len();
        self.insts.push(None);
        self.inst_idx.insert((decl, tys.clone()), inst);
        let ret = match &f.ret {
            Some(t) => Some(self.tipo_de(t)?),
            None => None,
        };
        self.meta.push(Meta {
            decl: Some(decl),
            ret: ret.clone(),
            en_proceso: true,
        });
        let mut cx = self.ctx_nuevo(inst, &f.nombre);
        cx.ret_declarado = ret.is_some();
        cx.ret = ret;
        let mut params = Vec::new();
        for (p, t) in f.params.iter().zip(&tys) {
            let id = cx.nueva(&p.nombre, t.clone(), p.span, false);
            cx.locales[id].param = true;
            params.push(id);
        }
        let _ = span_llamada;
        let cuerpo = self.bloque(&mut cx, &f.cuerpo, false)?;
        let ret_final = cx.ret.clone().unwrap_or(Ty::Nada);
        if ret_final != Ty::Nada && !siempre_devuelve(&cuerpo) {
            return Err(Diag::new(
                "falta un devuelve",
                f.span,
                format!(
                    "La función «{}» devuelve {} en algunos casos, pero hay caminos en los que llega al final sin devolver nada.",
                    f.nombre,
                    self.nombre_tipo(&ret_final)
                ),
            )
            .pista("Agrega un «devuelve …» al final de la función."));
        }
        let nombre = f.nombre.clone();
        self.terminar(cx, inst, params, cuerpo, nombre)?;
        Ok(inst)
    }

    /// Resuelve los tipos pendientes y guarda la función ya revisada.
    fn terminar(
        &mut self,
        mut cx: Ctx,
        inst: usize,
        params: Vec<usize>,
        mut cuerpo: Vec<TS>,
        nombre: String,
    ) -> Res<()> {
        let mut pendiente: Option<u32> = None;
        let mut ver = |t: &mut Ty, linea: u32, r: &Self| {
            let resuelto = r.resolver(t);
            if r.tiene_var(&resuelto) && pendiente.is_none() {
                pendiente = Some(linea);
            }
            *t = resuelto;
        };
        for l in cx.locales.iter_mut() {
            ver(&mut l.ty, 0, self);
        }
        cada_tipo_stmts(&mut cuerpo, &mut |t, linea| ver(t, linea, self));
        if pendiente.is_some() {
            // Busca la lista vacía o el canal que se quedó sin tipo, para señalarlo.
            let (span, que) = self
                .var_span
                .iter()
                .enumerate()
                .find(|(i, _)| self.subst[*i].is_none())
                .map(|(_, s)| *s)
                .unwrap_or((Span::default(), "valor"));
            return Err(Diag::new(
                "no sé qué guarda",
                span,
                format!("No sé qué tipo de valores va a guardar {que}: nunca le metes nada."),
            )
            .pista(match que {
                "este canal" => "Dile el tipo al crearlo: var c: Canal[Entero] = canal()",
                "este mapa vacío" => "Dile el tipo al crearlo: var m: Mapa[Texto, Entero] = {}",
                _ => "Dile el tipo al crearla: var lista: Lista[Entero] = []",
            }));
        }
        let ret = cx.ret.take().map(|t| self.resolver(&t)).unwrap_or(Ty::Nada);
        self.meta[inst].ret = Some(ret.clone());
        self.meta[inst].en_proceso = false;
        self.insts[inst] = Some(FnInst {
            nombre,
            params,
            ret,
            locales: cx.locales,
            cuerpo,
        });
        Ok(())
    }

    // ── Instrucciones ────────────────────────────────────────────────────────────────────────

    fn bloque(&mut self, cx: &mut Ctx, stmts: &[Stmt], nuevo_scope: bool) -> Res<Vec<TS>> {
        if nuevo_scope {
            cx.abrir();
        }
        let mut out = Vec::new();
        for s in stmts {
            self.stmt(cx, s, &mut out)?;
        }
        if nuevo_scope {
            cx.cerrar();
        }
        Ok(out)
    }

    fn stmt(&mut self, cx: &mut Ctx, s: &Stmt, out: &mut Vec<TS>) -> Res<()> {
        match s {
            Stmt::Var {
                nombre,
                span,
                tipo,
                valor,
                constante,
            } => {
                if let Some(id) = cx.scopes.last().unwrap().get(nombre) {
                    let previa = cx.decl_span.get(id).copied().unwrap_or(*span);
                    let linea = self.linea(previa);
                    return Err(Diag::new(
                        "variable repetida",
                        *span,
                        format!("Ya creaste «{nombre}» en la línea {linea}."),
                    )
                    .pista(format!("Para cambiarle el valor, escribe sin var: {nombre} = …")));
                }
                self.nombre_libre(nombre, *span)?;
                let declarado = match tipo {
                    Some(t) => Some(self.tipo_de(t)?),
                    None => None,
                };
                let mut v = self.expr(cx, valor, declarado.as_ref())?;
                if let Some(t) = &declarado {
                    v = self.ajustar(v, t, valor.span, &format!("El valor de «{nombre}»"))?;
                }
                self.no_nada(&v, valor.span)?;
                let id = cx.nueva(nombre, v.ty.clone(), *span, *constante);
                let linea = self.linea(*span);
                out.push(TS::Asignar(Lugar::Local(id), None, v, linea));
            }
            Stmt::Asignar {
                destino,
                op,
                valor,
                span,
            } => self.asignar(cx, destino, *op, valor, *span, out)?,
            Stmt::Expr(e) => {
                if !matches!(e.kind, ExprKind::Llamada { .. } | ExprKind::Metodo { .. }) {
                    let mut d = Diag::new(
                        "valor que no se usa",
                        e.span,
                        "Aquí calculas un valor, pero no haces nada con él.",
                    );
                    if let ExprKind::Binario(BinOp::Igual, a, _) = &e.kind {
                        if let ExprKind::Nombre(n) = &a.kind {
                            d = d.pista(format!(
                                "Para darle un valor a «{n}» se usa un solo igual: {n} = …"
                            ));
                        }
                    } else {
                        d = d.pista("Guárdalo en una variable (x = …) o muéstralo con muestra(…).");
                    }
                    return Err(d);
                }
                let te = self.expr(cx, e, None)?;
                out.push(TS::Expr(te));
            }
            Stmt::Si { ramas, sino, .. } => {
                let mut tr = Vec::new();
                for (c, b) in ramas {
                    let tc = self.condicion(cx, c, "del si")?;
                    let tb = self.bloque(cx, b, true)?;
                    tr.push((tc, tb));
                }
                let ts = match sino {
                    Some(b) => Some(self.bloque(cx, b, true)?),
                    None => None,
                };
                out.push(TS::Si(tr, ts));
            }
            Stmt::Mientras { cond, cuerpo, .. } => {
                let tc = self.condicion(cx, cond, "del mientras")?;
                cx.en_bucle += 1;
                let tb = self.bloque(cx, cuerpo, true)?;
                cx.en_bucle -= 1;
                out.push(TS::Mientras(tc, tb));
            }
            Stmt::Para {
                var,
                var2,
                iter,
                cuerpo,
                span,
            } => self.para(cx, var, var2.as_ref(), iter, cuerpo, *span, out)?,
            Stmt::Devuelve { valor, span } => {
                if cx.es_principal {
                    return Err(Diag::new(
                        "devuelve fuera de una función",
                        *span,
                        "«devuelve» sirve para que una función regrese un valor, y aquí estás en el programa principal.",
                    )
                    .pista("Para terminar el programa usa sal(0)."));
                }
                let tv = match valor {
                    None => {
                        match &cx.ret {
                            Some(t) if self.resolver(t) != Ty::Nada => {
                                return Err(Diag::new(
                                    "devuelve sin valor",
                                    *span,
                                    format!(
                                        "La función «{}» devuelve {}, así que aquí también tiene que devolver algo.",
                                        cx.nombre,
                                        self.nombre_tipo(t)
                                    ),
                                ));
                            }
                            Some(_) => {}
                            None => self.fijar_ret(cx, Ty::Nada),
                        }
                        None
                    }
                    Some(v) => {
                        let esperado = cx.ret.clone();
                        let te = self.expr(cx, v, esperado.as_ref())?;
                        self.no_nada(&te, v.span)?;
                        let te = match esperado {
                            Some(t) if self.resolver(&t) == Ty::Nada => {
                                return Err(Diag::new(
                                    "devuelve de más",
                                    v.span,
                                    format!(
                                        "La función «{}» no devuelve nada, pero aquí devuelve un valor.",
                                        cx.nombre
                                    ),
                                )
                                .pista(format!(
                                    "Si quieres que devuelva algo, escribe su tipo: func {}(…) -> {}",
                                    cx.nombre,
                                    self.nombre_tipo(&te.ty)
                                )));
                            }
                            Some(t) => self.ajustar(te, &t, v.span, "Lo que devuelve la función")?,
                            None => {
                                self.fijar_ret(cx, te.ty.clone());
                                te
                            }
                        };
                        Some(te)
                    }
                };
                out.push(TS::Devuelve(tv));
            }
            Stmt::Rompe(sp) | Stmt::Sigue(sp) => {
                if cx.en_bucle == 0 {
                    return Err(Diag::new(
                        "fuera de un bucle",
                        *sp,
                        "«rompe» y «sigue» solo sirven dentro de un para o un mientras.",
                    ));
                }
                out.push(if matches!(s, Stmt::Rompe(_)) {
                    TS::Rompe
                } else {
                    TS::Sigue
                });
            }
            Stmt::Lanza { llamada, span } => {
                let (nombre, nspan, args) = match &llamada.kind {
                    ExprKind::Llamada {
                        nombre,
                        nombre_span,
                        args,
                    } => (nombre, *nombre_span, args.clone()),
                    ExprKind::Metodo {
                        recv,
                        nombre,
                        nombre_span,
                        args,
                    } => {
                        let mut a = vec![(**recv).clone()];
                        a.extend(args.iter().cloned());
                        (nombre, *nombre_span, a)
                    }
                    _ => unreachable!(),
                };
                let Some(&decl) = self.func_idx.get(nombre) else {
                    return Err(Diag::new(
                        "lanza necesita una función tuya",
                        nspan,
                        format!("«lanza» corre al mismo tiempo una función que tú escribiste, y «{nombre}» no lo es."),
                    )
                    .pista(format!("Envuélvela en una función: func tarea() {{ {nombre}(…) }} y luego: lanza tarea()")));
                };
                let (inst, targs) = self.llamar_usuario(cx, decl, &args, nspan)?;
                let _ = span;
                out.push(TS::Lanza(inst, targs));
            }
        }
        Ok(())
    }

    fn fijar_ret(&mut self, cx: &mut Ctx, t: Ty) {
        cx.ret = Some(t.clone());
        self.meta[cx.inst].ret = Some(t);
    }

    fn no_nada(&self, e: &TExpr, span: Span) -> Res<()> {
        if e.ty == Ty::Nada {
            return Err(Diag::new(
                "esto no da un valor",
                span,
                "Esta función no devuelve nada, así que no hay valor que guardar o usar.",
            ));
        }
        Ok(())
    }

    fn nombre_libre(&self, nombre: &str, span: Span) -> Res<()> {
        if self.consts.contains_key(nombre) {
            return Err(Diag::new(
                "nombre ocupado",
                span,
                format!("«{nombre}» ya es una constante del programa."),
            )
            .pista("Usa otro nombre para la variable."));
        }
        Ok(())
    }

    fn condicion(&mut self, cx: &mut Ctx, c: &Expr, de: &str) -> Res<TExpr> {
        let tc = self.expr(cx, c, None)?;
        if self.resolver(&tc.ty) != Ty::Logico {
            let mut d = Diag::new(
                "condición que no es sí o no",
                c.span,
                format!(
                    "La condición {de} tiene que ser verdadera o falsa (Lógico), pero esto es {}.",
                    self.nombre_tipo(&tc.ty)
                ),
            );
            d = match self.resolver(&tc.ty) {
                Ty::Entero | Ty::Decimal => d.pista("Compara con algo: x != 0, x > 5…"),
                Ty::Texto => d.pista("Compara con algo: t != \"\", o usa t.contiene(\"…\")"),
                Ty::Lista(_) => d.pista("Para ver si tiene algo: lista.largo() > 0"),
                _ => d,
            };
            return Err(d);
        }
        Ok(tc)
    }

    fn asignar(
        &mut self,
        cx: &mut Ctx,
        destino: &Expr,
        op: Option<BinOp>,
        valor: &Expr,
        span: Span,
        out: &mut Vec<TS>,
    ) -> Res<()> {
        let linea = self.linea(span);
        match &destino.kind {
            ExprKind::Nombre(n) => {
                let Some(id) = cx.buscar(n) else {
                    if op.is_some() {
                        return Err(Diag::new(
                            "variable que no existe",
                            destino.span,
                            format!("«{n}» todavía no existe, así que no puedo cambiarle el valor."),
                        )
                        .pista(format!("Créala primero: {n} = 0")));
                    }
                    if self.func_idx.contains_key(n) {
                        return Err(Diag::new(
                            "nombre ocupado",
                            destino.span,
                            format!("«{n}» ya es el nombre de una función."),
                        )
                        .pista("Usa otro nombre para la variable."));
                    }
                    // Como en Python: `x = 5` crea la variable si no existe.
                    self.nombre_libre(n, destino.span)?;
                    let v = self.expr(cx, valor, None)?;
                    self.no_nada(&v, valor.span)?;
                    let id = cx.nueva(n, v.ty.clone(), destino.span, false);
                    out.push(TS::Asignar(Lugar::Local(id), None, v, linea));
                    return Ok(());
                };
                if cx.constantes[id] {
                    return Err(Diag::new(
                        "constante",
                        destino.span,
                        format!("«{n}» es una constante: su valor no se puede cambiar."),
                    )
                    .pista(format!(
                        "Si necesitas cambiarla, créala con var en vez de const: var {n} = …"
                    )));
                }
                let ty = cx.locales[id].ty.clone();
                let v = self.valor_asignado(cx, &ty, op, valor, n)?;
                if cx.locales[id].param {
                    cx.locales[id].reasignado = true;
                }
                out.push(TS::Asignar(Lugar::Local(id), op, v, linea));
            }
            ExprKind::Indice(base, i) => {
                let tb = self.expr(cx, base, None)?;
                match self.resolver(&tb.ty) {
                    Ty::Lista(elem) => {
                        let ti = self.expr(cx, i, Some(&Ty::Entero))?;
                        let ti = self.ajustar(ti, &Ty::Entero, i.span, "La posición en la lista")?;
                        let v = self.valor_asignado(cx, &elem, op, valor, "el elemento")?;
                        out.push(TS::Asignar(Lugar::Indice(tb, ti), op, v, linea));
                    }
                    Ty::Mapa(k, val) => {
                        let ti = self.expr(cx, i, Some(&k))?;
                        let ti = self.ajustar(ti, &k, i.span, "La llave del mapa")?;
                        let v = self.valor_asignado(cx, &val, op, valor, "el valor")?;
                        out.push(TS::Asignar(Lugar::Indice(tb, ti), op, v, linea));
                    }
                    Ty::Texto => {
                        return Err(Diag::new(
                            "los textos no se cambian",
                            destino.span,
                            "Un texto no se puede cambiar letra por letra.",
                        )
                        .pista("Crea uno nuevo, por ejemplo con t.reemplaza(\"a\", \"b\")."));
                    }
                    otro => {
                        return Err(Diag::new(
                            "esto no tiene posiciones",
                            base.span,
                            format!(
                                "Solo las listas y los mapas se usan con [ ], y esto es {}.",
                                self.nombre_tipo(&otro)
                            ),
                        ));
                    }
                }
            }
            ExprKind::Campo(base, campo, cspan) => {
                let tb = self.expr(cx, base, None)?;
                let (idx, ty) = self.campo(&tb, campo, *cspan)?;
                let v = self.valor_asignado(cx, &ty, op, valor, campo)?;
                out.push(TS::Asignar(Lugar::Campo(tb, idx), op, v, linea));
            }
            _ => {
                return Err(Diag::new(
                    "aquí no se puede asignar",
                    destino.span,
                    "A la izquierda del = va una variable, un elemento de lista (l[0]) o un campo (p.x).",
                )
                .pista("Si querías comparar, usa == dentro de un si."));
            }
        }
        Ok(())
    }

    /// Revisa el valor que se asigna a algo de tipo `ty` (con `op` para `+=`, `-=`…).
    fn valor_asignado(
        &mut self,
        cx: &mut Ctx,
        ty: &Ty,
        op: Option<BinOp>,
        valor: &Expr,
        que: &str,
    ) -> Res<TExpr> {
        let v = self.expr(cx, valor, Some(ty))?;
        self.no_nada(&v, valor.span)?;
        let ty = self.resolver(ty);
        match op {
            None => self.ajustar(v, &ty, valor.span, &format!("El nuevo valor de «{que}»")),
            Some(op) => {
                let rv = self.resolver(&v.ty);
                // `cuenta[p] += 1` en un mapa vacío: ahí se sabe qué guarda.
                let ty = if matches!(ty, Ty::Var(_)) {
                    self.unificar(&ty, &rv);
                    self.resolver(&ty)
                } else {
                    ty
                };
                let ok = match (&ty, op, &rv) {
                    (Ty::Entero, _, Ty::Entero) => true,
                    (Ty::Decimal, _, Ty::Entero | Ty::Decimal) => true,
                    (Ty::Texto, BinOp::Suma, Ty::Texto) => true,
                    (Ty::Lista(_), BinOp::Suma, Ty::Lista(_)) => self.unificar(&ty, &rv),
                    _ => false,
                };
                if !ok {
                    let mut d = Diag::new(
                        "operación que no cuadra",
                        valor.span,
                        format!(
                            "«{que}» es {} y no le puedo aplicar {}= con un {}.",
                            self.nombre_tipo(&ty),
                            op.simbolo(),
                            self.nombre_tipo(&rv)
                        ),
                    );
                    if ty == Ty::Entero && rv == Ty::Decimal {
                        d = d.pista(
                            "La variable es Entero. Si necesitas decimales, créala con un punto: x = 0.0",
                        );
                    } else if ty == Ty::Texto {
                        d = d.pista("Para pegarle un número a un texto: t += texto(n), o t += \"{n}\"");
                    }
                    return Err(d);
                }
                if ty == Ty::Decimal {
                    self.ajustar(v, &Ty::Decimal, valor.span, que)
                } else {
                    Ok(v)
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn para(
        &mut self,
        cx: &mut Ctx,
        var: &(String, Span),
        var2: Option<&(String, Span)>,
        iter: &ParaIter,
        cuerpo: &[Stmt],
        span: Span,
        out: &mut Vec<TS>,
    ) -> Res<()> {
        let _ = span;
        match iter {
            ParaIter::Rango {
                desde,
                hasta,
                incluye,
            } => {
                if let Some((_, s2)) = var2 {
                    return Err(Diag::new(
                        "una variable de más",
                        *s2,
                        "Para contar en un rango basta una variable: para i en 0..10",
                    ));
                }
                let td = self.expr(cx, desde, Some(&Ty::Entero))?;
                let td = self.ajustar(td, &Ty::Entero, desde.span, "El inicio del rango")?;
                let th = self.expr(cx, hasta, Some(&Ty::Entero))?;
                let th = self.ajustar(th, &Ty::Entero, hasta.span, "El final del rango")?;
                cx.abrir();
                let v = cx.nueva(&var.0, Ty::Entero, var.1, false);
                cx.en_bucle += 1;
                let tb = self.bloque(cx, cuerpo, true)?;
                cx.en_bucle -= 1;
                cx.cerrar();
                out.push(TS::ParaRango {
                    var: v,
                    desde: td,
                    hasta: th,
                    incluye: *incluye,
                    cuerpo: tb,
                });
            }
            ParaIter::Expr(e) => {
                let mut te = self.expr(cx, e, None)?;
                if self.resolver(&te.ty) == Ty::Texto {
                    let linea = te.linea;
                    te = TExpr {
                        ty: Ty::Lista(Box::new(Ty::Texto)),
                        kind: TK::Builtin(B::Caracteres, vec![te]),
                        linea,
                    };
                }
                let ty = self.resolver(&te.ty);
                cx.abrir();
                let stmt = match ty.clone() {
                    Ty::Lista(elem) => {
                        let guarda = cx.escondida(ty.clone());
                        let (idx, v) = match var2 {
                            Some(v2) => {
                                let i = cx.nueva(&var.0, Ty::Entero, var.1, false);
                                (Some(i), cx.nueva(&v2.0, *elem, v2.1, false))
                            }
                            None => (None, cx.nueva(&var.0, *elem, var.1, false)),
                        };
                        cx.en_bucle += 1;
                        let tb = self.bloque(cx, cuerpo, true)?;
                        cx.en_bucle -= 1;
                        TS::ParaLista {
                            idx,
                            var: v,
                            lista: te,
                            guarda,
                            cuerpo: tb,
                        }
                    }
                    Ty::Mapa(k, val) => {
                        let guarda = cx.escondida(ty.clone());
                        let kid = cx.nueva(&var.0, *k, var.1, false);
                        let vid = var2.map(|v2| cx.nueva(&v2.0, (*val).clone(), v2.1, false));
                        cx.en_bucle += 1;
                        let tb = self.bloque(cx, cuerpo, true)?;
                        cx.en_bucle -= 1;
                        TS::ParaMapa {
                            k: kid,
                            v: vid,
                            mapa: te,
                            guarda,
                            cuerpo: tb,
                        }
                    }
                    Ty::Canal(elem) => {
                        if let Some((_, s2)) = var2 {
                            return Err(Diag::new(
                                "una variable de más",
                                *s2,
                                "Al recorrer un canal se usa una sola variable.",
                            ));
                        }
                        let guarda = cx.escondida(ty.clone());
                        let v = cx.nueva(&var.0, *elem, var.1, false);
                        cx.en_bucle += 1;
                        let tb = self.bloque(cx, cuerpo, true)?;
                        cx.en_bucle -= 1;
                        TS::ParaCanal {
                            var: v,
                            canal: te,
                            guarda,
                            cuerpo: tb,
                        }
                    }
                    Ty::Entero => {
                        return Err(Diag::new(
                            "no se puede recorrer un número",
                            e.span,
                            "Un para recorre una lista, un mapa, un texto, un canal o un rango.",
                        )
                        .pista("Para contar hasta ese número usa un rango: para i en 0..n"));
                    }
                    otro => {
                        return Err(Diag::new(
                            "no se puede recorrer",
                            e.span,
                            format!(
                                "Un para recorre una lista, un mapa, un texto, un canal o un rango, y esto es {}.",
                                self.nombre_tipo(&otro)
                            ),
                        ));
                    }
                };
                cx.cerrar();
                out.push(stmt);
            }
        }
        Ok(())
    }

    // ── Expresiones ──────────────────────────────────────────────────────────────────────────

    fn te(&self, ty: Ty, kind: TK, span: Span) -> TExpr {
        TExpr {
            ty,
            kind,
            linea: self.linea(span),
        }
    }

    fn expr(&mut self, cx: &mut Ctx, e: &Expr, esperado: Option<&Ty>) -> Res<TExpr> {
        let s = e.span;
        Ok(match &e.kind {
            ExprKind::Entero(n) => self.te(Ty::Entero, TK::Entero(*n), s),
            ExprKind::Decimal(n) => self.te(Ty::Decimal, TK::Decimal(*n), s),
            ExprKind::Logico(b) => self.te(Ty::Logico, TK::Logico(*b), s),
            ExprKind::Texto(partes) => {
                if let [ParteTexto::Letras(l)] = partes.as_slice() {
                    return Ok(self.te(Ty::Texto, TK::Texto(l.clone()), s));
                }
                let mut tp = Vec::new();
                for p in partes {
                    match p {
                        ParteTexto::Letras(l) => tp.push(self.te(Ty::Texto, TK::Texto(l.clone()), s)),
                        ParteTexto::Valor(v) => {
                            let tv = self.expr(cx, v, None)?;
                            self.no_nada(&tv, v.span)?;
                            tp.push(tv);
                        }
                    }
                }
                self.te(Ty::Texto, TK::Interp(tp), s)
            }
            ExprKind::Nombre(n) => {
                if let Some(id) = cx.buscar(n) {
                    return Ok(self.te(cx.locales[id].ty.clone(), TK::Local(id), s));
                }
                if let Some(c) = self.consts.get(n) {
                    let mut c = c.clone();
                    c.linea = self.linea(s);
                    return Ok(c);
                }
                return Err(self.nombre_desconocido(cx, n, s));
            }
            ExprKind::Binario(op, a, b) => self.binario(cx, *op, a, b, s)?,
            ExprKind::Unario(op, a) => {
                let ta = self.expr(cx, a, None)?;
                let t = self.resolver(&ta.ty);
                match op {
                    UnOp::Neg if t.es_numero() => self.te(t, TK::Neg(Box::new(ta)), s),
                    UnOp::No if t == Ty::Logico => self.te(t, TK::No(Box::new(ta)), s),
                    UnOp::Neg => {
                        return Err(Diag::new(
                            "signo menos",
                            s,
                            format!("El signo - va con números, y esto es {}.", self.nombre_tipo(&t)),
                        ));
                    }
                    UnOp::No => {
                        return Err(Diag::new(
                            "«no» con algo que no es lógico",
                            s,
                            format!(
                                "«no» voltea un verdadero o falso, y esto es {}.",
                                self.nombre_tipo(&t)
                            ),
                        ));
                    }
                }
            }
            ExprKind::Llamada {
                nombre,
                nombre_span,
                args,
            } => self.llamada(cx, nombre, *nombre_span, args, s, esperado, false)?,
            ExprKind::Metodo {
                recv,
                nombre,
                nombre_span,
                args,
            } => {
                let mut todos = vec![(**recv).clone()];
                todos.extend(args.iter().cloned());
                self.llamada(cx, nombre, *nombre_span, &todos, s, esperado, true)?
            }
            ExprKind::Lista(elems) => {
                if elems.is_empty() {
                    let elem = match esperado.map(|t| self.resolver(t)) {
                        Some(Ty::Lista(e)) => *e,
                        _ => self.nueva_var(s, "esta lista vacía"),
                    };
                    return Ok(self.te(Ty::Lista(Box::new(elem)), TK::Lista(vec![]), s));
                }
                let esperado_elem = match esperado.map(|t| self.resolver(t)) {
                    Some(Ty::Lista(e)) => Some(*e),
                    _ => None,
                };
                let mut te = Vec::new();
                for x in elems {
                    let t = self.expr(cx, x, esperado_elem.as_ref())?;
                    self.no_nada(&t, x.span)?;
                    te.push(t);
                }
                // Si hay algún Decimal, los Enteros se vuelven Decimal.
                let hay_decimal = te.iter().any(|t| self.resolver(&t.ty) == Ty::Decimal)
                    || esperado_elem.as_ref().map(|t| self.resolver(t)) == Some(Ty::Decimal);
                let elem_ty = if hay_decimal {
                    Ty::Decimal
                } else {
                    te[0].ty.clone()
                };
                let mut ajustados = Vec::new();
                for (t, x) in te.into_iter().zip(elems) {
                    ajustados.push(self.ajustar(t, &elem_ty, x.span, "Este elemento de la lista")?);
                }
                self.te(Ty::Lista(Box::new(elem_ty)), TK::Lista(ajustados), s)
            }
            ExprKind::Mapa(pares) => {
                let (mut kt, mut vt) = match esperado.map(|t| self.resolver(t)) {
                    Some(Ty::Mapa(k, v)) => (*k, *v),
                    _ if pares.is_empty() => (
                        self.nueva_var(s, "este mapa vacío"),
                        self.nueva_var(s, "este mapa vacío"),
                    ),
                    // Con elementos, el primero dice los tipos.
                    _ => (Ty::Var(u32::MAX), Ty::Var(u32::MAX)),
                };
                let mut tp = Vec::new();
                for (i, (k, v)) in pares.iter().enumerate() {
                    let tk = self.expr(cx, k, (kt != Ty::Var(u32::MAX)).then_some(&kt))?;
                    let tv = self.expr(cx, v, (vt != Ty::Var(u32::MAX)).then_some(&vt))?;
                    if i == 0 && kt == Ty::Var(u32::MAX) {
                        kt = tk.ty.clone();
                        vt = if self.resolver(&tv.ty) == Ty::Entero
                            && pares.iter().any(|(_, v)| matches!(v.kind, ExprKind::Decimal(_)))
                        {
                            Ty::Decimal
                        } else {
                            tv.ty.clone()
                        };
                    }
                    let tk = self.ajustar(tk, &kt, k.span, "Esta llave del mapa")?;
                    let tv = self.ajustar(tv, &vt, v.span, "Este valor del mapa")?;
                    tp.push((tk, tv));
                }
                if !self.tiene_var(&kt) && !matches!(self.resolver(&kt), Ty::Entero | Ty::Texto) {
                    return Err(Diag::new(
                        "llave de mapa",
                        s,
                        format!(
                            "Las llaves de un mapa pueden ser Texto o Entero, no {}.",
                            self.nombre_tipo(&kt)
                        ),
                    ));
                }
                self.te(Ty::Mapa(Box::new(kt), Box::new(vt)), TK::Mapa(tp), s)
            }
            ExprKind::Indice(base, i) => {
                let tb = self.expr(cx, base, None)?;
                match self.resolver(&tb.ty) {
                    Ty::Lista(elem) => {
                        let ti = self.expr(cx, i, Some(&Ty::Entero))?;
                        let ti = self.ajustar(ti, &Ty::Entero, i.span, "La posición en la lista")?;
                        self.te(*elem, TK::Indice(Box::new(tb), Box::new(ti)), s)
                    }
                    Ty::Texto => {
                        let ti = self.expr(cx, i, Some(&Ty::Entero))?;
                        let ti = self.ajustar(ti, &Ty::Entero, i.span, "La posición en el texto")?;
                        self.te(Ty::Texto, TK::Indice(Box::new(tb), Box::new(ti)), s)
                    }
                    Ty::Mapa(k, v) => {
                        let ti = self.expr(cx, i, Some(&k))?;
                        let ti = self.ajustar(ti, &k, i.span, "La llave del mapa")?;
                        self.te(*v, TK::Indice(Box::new(tb), Box::new(ti)), s)
                    }
                    otro => {
                        return Err(Diag::new(
                            "esto no tiene posiciones",
                            base.span,
                            format!(
                                "Los [ ] van con listas, textos y mapas, y esto es {}.",
                                self.nombre_tipo(&otro)
                            ),
                        ));
                    }
                }
            }
            ExprKind::Campo(base, campo, cspan) => {
                let tb = self.expr(cx, base, None)?;
                let (idx, ty) = self.campo(&tb, campo, *cspan)?;
                self.te(ty, TK::Campo(Box::new(tb), idx), s)
            }
            ExprKind::Estructura { nombre, campos } => {
                let Some(&ti) = self.tipo_idx.get(nombre) else {
                    let mut d = Diag::new(
                        "tipo que no conozco",
                        s,
                        format!("No hay ningún tipo llamado «{nombre}»."),
                    );
                    if let Some(p) = parecido(nombre, self.tipo_idx.keys().map(String::as_str)) {
                        d = d.pista(format!("¿Quisiste decir «{p}»?"));
                    } else {
                        d = d.pista(format!(
                            "Decláralo afuera de las funciones: tipo {nombre} {{ campo: Entero }}"
                        ));
                    }
                    return Err(d);
                };
                let decl: Vec<(String, Ty)> = self.tipos[ti].campos.clone();
                let mut valores: Vec<Option<TExpr>> = vec![None; decl.len()];
                for (c, cs, v) in campos {
                    let Some(pos) = decl.iter().position(|(n, _)| n == c) else {
                        let mut d = Diag::new(
                            "campo que no existe",
                            *cs,
                            format!("El tipo «{nombre}» no tiene un campo «{c}»."),
                        );
                        if let Some(p) = parecido(c, decl.iter().map(|(n, _)| n.as_str())) {
                            d = d.pista(format!("¿Quisiste decir «{p}»?"));
                        }
                        return Err(d);
                    };
                    if valores[pos].is_some() {
                        return Err(Diag::new("campo repetido", *cs, format!("«{c}» está dos veces.")));
                    }
                    let tv = self.expr(cx, v, Some(&decl[pos].1))?;
                    valores[pos] =
                        Some(self.ajustar(tv, &decl[pos].1, v.span, &format!("El campo «{c}»"))?);
                }
                let faltan: Vec<&str> = decl
                    .iter()
                    .zip(&valores)
                    .filter(|(_, v)| v.is_none())
                    .map(|((n, _), _)| n.as_str())
                    .collect();
                if !faltan.is_empty() {
                    return Err(Diag::new(
                        "faltan campos",
                        s,
                        format!(
                            "Para crear un «{nombre}» faltan estos campos: {}.",
                            faltan.join(", ")
                        ),
                    ));
                }
                self.te(
                    Ty::Est(ti),
                    TK::Estructura(ti, valores.into_iter().map(Option::unwrap).collect()),
                    s,
                )
            }
        })
    }

    fn campo(&self, tb: &TExpr, campo: &str, cspan: Span) -> Res<(usize, Ty)> {
        match self.resolver(&tb.ty) {
            Ty::Est(i) => {
                let info = &self.tipos[i];
                match info.campos.iter().position(|(n, _)| n == campo) {
                    Some(p) => Ok((p, info.campos[p].1.clone())),
                    None => {
                        let mut d = Diag::new(
                            "campo que no existe",
                            cspan,
                            format!("El tipo «{}» no tiene un campo «{campo}».", info.nombre),
                        );
                        if let Some(p) = parecido(campo, info.campos.iter().map(|(n, _)| n.as_str())) {
                            d = d.pista(format!("¿Quisiste decir «{p}»?"));
                        } else if builtins::buscar(campo).is_some() || self.func_idx.contains_key(campo) {
                            d = d.pista(format!(
                                "Si querías llamar la función, faltan paréntesis: .{campo}()"
                            ));
                        }
                        Err(d)
                    }
                }
            }
            otro => {
                let mut d = Diag::new(
                    "esto no tiene campos",
                    cspan,
                    format!(
                        "Busqué el campo «{campo}», pero esto es {} y no tiene campos.",
                        self.nombre_tipo(&otro)
                    ),
                );
                if builtins::buscar(campo).is_some() || self.func_idx.contains_key(campo) {
                    d = d.pista(format!(
                        "Si querías llamar la función, faltan paréntesis: .{campo}()"
                    ));
                }
                Err(d)
            }
        }
    }

    fn nombre_desconocido(&self, cx: &Ctx, n: &str, s: Span) -> Diag {
        if let Some(sp) = cx.muertos.get(n) {
            return Diag::new(
                "variable fuera de su bloque",
                s,
                format!(
                    "«{n}» se creó dentro de un bloque (en la línea {}) y solo existe ahí adentro.",
                    self.linea(*sp)
                ),
            )
            .pista(format!(
                "Créala antes del bloque, por ejemplo: {n} = 0, y adentro solo cámbiale el valor."
            ));
        }
        if !cx.es_principal
            && let Some(sp) = self.nombres_principal.get(n)
        {
            return Diag::new(
                "variable de afuera",
                s,
                format!(
                    "«{n}» es una variable del programa principal (línea {}), y las funciones no ven esas variables.",
                    self.linea(*sp)
                ),
            )
            .pista(format!("Pásala como parámetro: func {}(…, {n}) y al llamarla pon el valor.", cx.nombre));
        }
        if self.func_idx.contains_key(n) || builtins::buscar(n).is_some() {
            return Diag::new(
                "función sin llamar",
                s,
                format!("«{n}» es una función: para usarla hay que llamarla."),
            )
            .pista(format!("Ponle paréntesis: {n}(…)"));
        }
        let mut opciones: Vec<&str> = cx
            .scopes
            .iter()
            .flat_map(|m| m.keys().map(String::as_str))
            .collect();
        opciones.extend(self.consts.keys().map(String::as_str));
        let mut d = Diag::new("nombre que no conozco", s, format!("No conozco «{n}»."));
        if let Some(p) = parecido(n, opciones) {
            d = d.pista(format!("¿Quisiste decir «{p}»?"));
        } else {
            d = d.pista(format!(
                "Si es una variable nueva, créala antes de usarla: {n} = …"
            ));
        }
        d
    }

    fn binario(&mut self, cx: &mut Ctx, op: BinOp, a: &Expr, b: &Expr, s: Span) -> Res<TExpr> {
        let ta = self.expr(cx, a, None)?;
        let tb = self.expr(cx, b, None)?;
        let (ra, rb) = (self.resolver(&ta.ty), self.resolver(&tb.ty));
        let mal = |r: &Self, por_que: String, pista: Option<String>| {
            let mut d = Diag::new("operación que no cuadra", s, por_que);
            if let Some(p) = pista {
                d = d.pista(p);
            }
            let _ = r;
            d
        };
        match op {
            BinOp::Y | BinOp::O => {
                if ra != Ty::Logico || rb != Ty::Logico {
                    let nom = if op == BinOp::Y { "y" } else { "o" };
                    return Err(mal(
                        self,
                        format!(
                            "«{nom}» junta dos condiciones (verdadero o falso), pero aquí hay {} y {}.",
                            self.nombre_tipo(&ra),
                            self.nombre_tipo(&rb)
                        ),
                        Some("Cada lado tiene que ser una comparación, como x > 0 y x < 10".into()),
                    ));
                }
                Ok(self.te(Ty::Logico, TK::Bin(op, Box::new(ta), Box::new(tb)), s))
            }
            _ if ra.es_numero() && rb.es_numero() => {
                let ty = if ra == Ty::Decimal || rb == Ty::Decimal {
                    Ty::Decimal
                } else {
                    Ty::Entero
                };
                let ta = self.ajustar(ta, &ty, a.span, "")?;
                let tb = self.ajustar(tb, &ty, b.span, "")?;
                let res = if op.es_comparacion() { Ty::Logico } else { ty };
                Ok(self.te(res, TK::Bin(op, Box::new(ta), Box::new(tb)), s))
            }
            _ if ra == Ty::Texto && rb == Ty::Texto && (op == BinOp::Suma || op.es_comparacion()) => {
                let res = if op == BinOp::Suma { Ty::Texto } else { Ty::Logico };
                Ok(self.te(res, TK::Bin(op, Box::new(ta), Box::new(tb)), s))
            }
            _ if ra == Ty::Logico && rb == Ty::Logico && matches!(op, BinOp::Igual | BinOp::Distinto) => {
                Ok(self.te(Ty::Logico, TK::Bin(op, Box::new(ta), Box::new(tb)), s))
            }
            BinOp::Suma if matches!(ra, Ty::Lista(_)) && matches!(rb, Ty::Lista(_)) => {
                if !self.unificar(&ra, &rb) {
                    return Err(mal(
                        self,
                        format!(
                            "Solo se pueden juntar listas del mismo tipo, y aquí hay {} y {}.",
                            self.nombre_tipo(&ra),
                            self.nombre_tipo(&rb)
                        ),
                        None,
                    ));
                }
                Ok(self.te(ra, TK::Bin(op, Box::new(ta), Box::new(tb)), s))
            }
            _ => {
                let pista = if (ra == Ty::Texto || rb == Ty::Texto) && op == BinOp::Suma {
                    let (n, otro) = if ra == Ty::Texto { (b, &rb) } else { (a, &ra) };
                    let nombre = match &n.kind {
                        ExprKind::Nombre(x) => x.clone(),
                        _ => "x".into(),
                    };
                    let _ = otro;
                    Some(format!(
                        "Para meter un valor en un texto usa llaves: \"… {{{nombre}}} …\", o convierte con texto({nombre})."
                    ))
                } else if op.es_comparacion() && (matches!(ra, Ty::Lista(_) | Ty::Mapa(..) | Ty::Est(_))) {
                    Some("Las listas, los mapas y los tipos propios no se comparan con == todavía: compara sus partes.".into())
                } else if (ra == Ty::Texto) != (rb == Ty::Texto) && op.es_comparacion() {
                    Some("Para comparar un texto con un número, convierte uno: entero(t) o texto(n).".into())
                } else {
                    None
                };
                Err(mal(
                    self,
                    format!(
                        "No se puede hacer {} {} {}.",
                        self.nombre_tipo(&ra),
                        op.simbolo(),
                        self.nombre_tipo(&rb)
                    ),
                    pista,
                ))
            }
        }
    }

    /// Revisa los argumentos y obtiene la versión de la función para sus tipos.
    fn llamar_usuario(
        &mut self,
        cx: &mut Ctx,
        decl: usize,
        args: &[Expr],
        nspan: Span,
    ) -> Res<(usize, Vec<TExpr>)> {
        let f = &self.prog.funciones[decl];
        if f.params.len() != args.len() {
            let nombres: Vec<&str> = f.params.iter().map(|p| p.nombre.as_str()).collect();
            return Err(Diag::new(
                "cuántos valores",
                nspan,
                format!(
                    "«{}» recibe {} valor(es) y le pasaste {}.",
                    f.nombre,
                    f.params.len(),
                    args.len()
                ),
            )
            .pista(format!("Se usa así: {}({})", f.nombre, nombres.join(", "))));
        }
        let mut targs = Vec::new();
        let mut tys = Vec::new();
        for (p, a) in f.params.iter().zip(args) {
            match &p.tipo {
                Some(t) => {
                    let t = self.tipo_de(t)?;
                    let ta = self.expr(cx, a, Some(&t))?;
                    let ta = self.ajustar(ta, &t, a.span, &format!("El valor para «{}»", p.nombre))?;
                    tys.push(t);
                    targs.push(ta);
                }
                None => {
                    let ta = self.expr(cx, a, None)?;
                    self.no_nada(&ta, a.span)?;
                    let t = self.resolver(&ta.ty);
                    if self.tiene_var(&t) {
                        return Err(Diag::new(
                            "no sé qué tipo es",
                            a.span,
                            "Todavía no sé qué guarda esto, así que no sé con qué tipo llamar la función.",
                        )
                        .pista(format!(
                            "Escribe el tipo del parámetro: func {}(…, {}: Lista[Entero])",
                            f.nombre, p.nombre
                        )));
                    }
                    tys.push(t);
                    targs.push(ta);
                }
            }
        }
        let inst = self.instanciar(decl, tys, nspan)?;
        Ok((inst, targs))
    }

    #[allow(clippy::too_many_arguments)]
    fn llamada(
        &mut self,
        cx: &mut Ctx,
        nombre: &str,
        nspan: Span,
        args: &[Expr],
        s: Span,
        esperado: Option<&Ty>,
        metodo: bool,
    ) -> Res<TExpr> {
        if let Some(&decl) = self.func_idx.get(nombre) {
            let (inst, targs) = self.llamar_usuario(cx, decl, args, nspan)?;
            let ret = match &self.meta[inst].ret {
                Some(t) => t.clone(),
                None => {
                    return Err(Diag::new(
                        "no sé qué devuelve",
                        nspan,
                        format!(
                            "La función «{nombre}» se usa a sí misma antes de llegar a un «devuelve», así que no pude adivinar qué tipo devuelve."
                        ),
                    )
                    .pista(format!("Escribe el tipo con una flecha: func {nombre}(…) -> Entero {{")));
                }
            };
            let _ = self.meta[inst].decl;
            return Ok(self.te(ret, TK::Llamada(inst, targs), s));
        }
        if let Some(b) = builtins::buscar(nombre) {
            return self.builtin(cx, b, nombre, nspan, args, s, esperado, metodo);
        }
        if self.tipo_idx.contains_key(nombre) {
            return Err(Diag::new(
                "así no se crea",
                nspan,
                format!("«{nombre}» es un tipo. Se crea con llaves y el nombre de cada campo."),
            )
            .pista(format!("{nombre} {{ campo: valor, … }}")));
        }
        if let Some(id) = cx.buscar(nombre) {
            let _ = id;
            return Err(Diag::new(
                "variable que no es función",
                nspan,
                format!("«{nombre}» es una variable, no una función: no se puede llamar."),
            ));
        }
        let mut d = Diag::new(
            "función que no conozco",
            nspan,
            format!("No conozco ninguna función «{nombre}»."),
        );
        let mut opciones: Vec<&str> = self.func_idx.keys().map(String::as_str).collect();
        opciones.extend(builtins::todos_los_nombres());
        if let Some(p) = parecido(nombre, opciones) {
            d = d.pista(format!("¿Quisiste decir «{p}»?"));
        } else if matches!(nombre, "println" | "printf" | "console" | "echo" | "puts" | "log") {
            d = d.pista("Para mostrar algo usa muestra(…) o print(…).");
        } else {
            d = d.pista(format!("Si es tuya, créala: func {nombre}(…) {{ … }}"));
        }
        Err(d)
    }

    #[allow(clippy::too_many_arguments, clippy::needless_range_loop)]
    fn builtin(
        &mut self,
        cx: &mut Ctx,
        b: B,
        nombre: &str,
        nspan: Span,
        args: &[Expr],
        s: Span,
        esperado: Option<&Ty>,
        metodo: bool,
    ) -> Res<TExpr> {
        let _ = metodo;
        let mut ta = Vec::new();
        for a in args {
            let t = self.expr(cx, a, None)?;
            self.no_nada(&t, a.span)?;
            ta.push(t);
        }
        let tys: Vec<Ty> = ta.iter().map(|t| self.resolver(&t.ty)).collect();
        let span_arg = |i: usize| args.get(i).map_or(nspan, |a| a.span);
        let uso = builtins::uso(b);
        let cuantos = |n: std::ops::RangeInclusive<usize>| -> Res<()> {
            if !n.contains(&args.len()) {
                let n_txt = if n.start() == n.end() {
                    n.start().to_string()
                } else {
                    format!("de {} a {}", n.start(), n.end())
                };
                return Err(Diag::new(
                    "cuántos valores",
                    nspan,
                    format!("«{nombre}» recibe {n_txt} valor(es) y le pasaste {}.", args.len()),
                )
                .pista(format!("Se usa así: {uso}")));
            }
            Ok(())
        };
        let no_sirve = |r: &Self, i: usize| -> Diag {
            Diag::new(
                "valor que no sirve aquí",
                span_arg(i),
                format!(
                    "«{nombre}» no funciona con {}.",
                    tys.get(i).map_or("eso".to_string(), |t| r.nombre_tipo(t))
                ),
            )
            .pista(format!("Se usa así: {uso}"))
        };
        use B::*;
        let texto = Ty::Texto;
        let lista_texto = Ty::Lista(Box::new(Ty::Texto));
        // Comprueba que el argumento i sea del tipo t (convirtiendo enteros a decimales).
        macro_rules! exige {
            ($i:expr, $t:expr) => {{
                let t: Ty = $t;
                let a = std::mem::replace(
                    &mut ta[$i],
                    TExpr {
                        ty: Ty::Nada,
                        kind: TK::Logico(false),
                        linea: 0,
                    },
                );
                ta[$i] = self.ajustar(
                    a,
                    &t,
                    span_arg($i),
                    &format!("El valor {} de «{nombre}»", $i + 1),
                )?;
            }};
        }
        let ret: Ty = match b {
            Muestra | Escribe => Ty::Nada,
            LeeLinea => {
                cuantos(0..=1)?;
                if !ta.is_empty() {
                    exige!(0, texto.clone());
                }
                Ty::Texto
            }
            ATexto => {
                cuantos(1..=1)?;
                Ty::Texto
            }
            AEntero => {
                cuantos(1..=1)?;
                if !matches!(tys[0], Ty::Texto | Ty::Decimal | Ty::Entero | Ty::Logico) {
                    return Err(no_sirve(self, 0));
                }
                Ty::Entero
            }
            ADecimal => {
                cuantos(1..=1)?;
                if !matches!(tys[0], Ty::Texto | Ty::Decimal | Ty::Entero) {
                    return Err(no_sirve(self, 0));
                }
                Ty::Decimal
            }
            Abs => {
                cuantos(1..=1)?;
                if !tys[0].es_numero() {
                    return Err(no_sirve(self, 0));
                }
                tys[0].clone()
            }
            Raiz => {
                cuantos(1..=1)?;
                exige!(0, Ty::Decimal);
                Ty::Decimal
            }
            Potencia => {
                cuantos(2..=2)?;
                exige!(0, Ty::Decimal);
                exige!(1, Ty::Decimal);
                Ty::Decimal
            }
            Redondea | Piso => {
                cuantos(1..=1)?;
                exige!(0, Ty::Decimal);
                Ty::Entero
            }
            Min | Max => {
                cuantos(1..=2)?;
                if args.len() == 1 {
                    match &tys[0] {
                        Ty::Lista(e) if e.es_numero() => (**e).clone(),
                        _ => return Err(no_sirve(self, 0)),
                    }
                } else {
                    if !tys[0].es_numero() {
                        return Err(no_sirve(self, 0));
                    }
                    if !tys[1].es_numero() {
                        return Err(no_sirve(self, 1));
                    }
                    let t = if tys[0] == Ty::Decimal || tys[1] == Ty::Decimal {
                        Ty::Decimal
                    } else {
                        Ty::Entero
                    };
                    exige!(0, t.clone());
                    exige!(1, t.clone());
                    t
                }
            }
            Azar => {
                cuantos(2..=2)?;
                exige!(0, Ty::Entero);
                exige!(1, Ty::Entero);
                Ty::Entero
            }
            Largo => {
                cuantos(1..=1)?;
                if !matches!(tys[0], Ty::Texto | Ty::Lista(_) | Ty::Mapa(..)) {
                    return Err(no_sirve(self, 0));
                }
                Ty::Entero
            }
            Mayusculas | Minusculas | Recorta => {
                cuantos(1..=1)?;
                exige!(0, texto.clone());
                Ty::Texto
            }
            Contiene => {
                cuantos(2..=2)?;
                match tys[0].clone() {
                    Ty::Texto => exige!(1, texto.clone()),
                    Ty::Lista(e) => {
                        if !matches!(*e, Ty::Entero | Ty::Decimal | Ty::Texto | Ty::Logico) {
                            return Err(no_sirve(self, 0));
                        }
                        exige!(1, *e)
                    }
                    _ => return Err(no_sirve(self, 0)),
                }
                Ty::Logico
            }
            Busca => {
                cuantos(2..=2)?;
                match tys[0].clone() {
                    Ty::Texto => exige!(1, texto.clone()),
                    Ty::Lista(e) if matches!(*e, Ty::Entero | Ty::Decimal | Ty::Texto | Ty::Logico) => {
                        exige!(1, *e)
                    }
                    _ => return Err(no_sirve(self, 0)),
                }
                Ty::Entero
            }
            Divide => {
                cuantos(1..=2)?;
                exige!(0, texto.clone());
                if args.len() == 2 {
                    exige!(1, texto.clone());
                }
                lista_texto.clone()
            }
            Une => {
                cuantos(1..=2)?;
                exige!(0, lista_texto.clone());
                if args.len() == 2 {
                    exige!(1, texto.clone());
                }
                Ty::Texto
            }
            Reemplaza => {
                cuantos(3..=3)?;
                for i in 0..3 {
                    exige!(i, texto.clone());
                }
                Ty::Texto
            }
            EmpiezaCon | TerminaCon => {
                cuantos(2..=2)?;
                exige!(0, texto.clone());
                exige!(1, texto.clone());
                Ty::Logico
            }
            Lineas | Caracteres => {
                cuantos(1..=1)?;
                exige!(0, texto.clone());
                lista_texto.clone()
            }
            Parte => {
                cuantos(2..=3)?;
                if !matches!(tys[0], Ty::Texto | Ty::Lista(_)) {
                    return Err(no_sirve(self, 0));
                }
                for i in 1..args.len() {
                    exige!(i, Ty::Entero);
                }
                tys[0].clone()
            }
            Repite => {
                cuantos(2..=2)?;
                exige!(0, texto.clone());
                exige!(1, Ty::Entero);
                Ty::Texto
            }
            Agrega => {
                cuantos(2..=2)?;
                match tys[0].clone() {
                    Ty::Lista(e) => exige!(1, *e),
                    _ => return Err(no_sirve(self, 0)),
                }
                Ty::Nada
            }
            Saca => {
                cuantos(1..=1)?;
                match tys[0].clone() {
                    Ty::Lista(e) => *e,
                    _ => return Err(no_sirve(self, 0)),
                }
            }
            Quita => {
                cuantos(2..=2)?;
                match tys[0].clone() {
                    Ty::Lista(e) => {
                        exige!(1, Ty::Entero);
                        *e
                    }
                    Ty::Mapa(k, _) => {
                        exige!(1, *k);
                        Ty::Nada
                    }
                    _ => return Err(no_sirve(self, 0)),
                }
            }
            Inserta => {
                cuantos(3..=3)?;
                match tys[0].clone() {
                    Ty::Lista(e) => {
                        exige!(1, Ty::Entero);
                        exige!(2, *e);
                    }
                    _ => return Err(no_sirve(self, 0)),
                }
                Ty::Nada
            }
            Ordena => {
                cuantos(1..=1)?;
                match &tys[0] {
                    Ty::Lista(e) if matches!(**e, Ty::Entero | Ty::Decimal | Ty::Texto) => {}
                    _ => {
                        return Err(no_sirve(self, 0)
                            .pista("ordena() funciona con listas de Entero, Decimal o Texto."));
                    }
                }
                Ty::Nada
            }
            Invierte => {
                cuantos(1..=1)?;
                match &tys[0] {
                    Ty::Lista(_) => Ty::Nada,
                    Ty::Texto => Ty::Texto,
                    _ => return Err(no_sirve(self, 0)),
                }
            }
            Suma => {
                cuantos(1..=1)?;
                match &tys[0] {
                    Ty::Lista(e) if e.es_numero() => (**e).clone(),
                    _ => return Err(no_sirve(self, 0)),
                }
            }
            Copia => {
                cuantos(1..=1)?;
                if !matches!(tys[0], Ty::Lista(_) | Ty::Mapa(..)) {
                    return Err(no_sirve(self, 0));
                }
                tys[0].clone()
            }
            Tiene => {
                cuantos(2..=2)?;
                match tys[0].clone() {
                    Ty::Mapa(k, _) => exige!(1, *k),
                    _ => return Err(no_sirve(self, 0)),
                }
                Ty::Logico
            }
            Llaves | Valores => {
                cuantos(1..=1)?;
                match tys[0].clone() {
                    Ty::Mapa(k, v) => Ty::Lista(if b == Llaves { k } else { v }),
                    _ => return Err(no_sirve(self, 0)),
                }
            }
            Canal => {
                cuantos(0..=0)?;
                match esperado.map(|t| self.resolver(t)) {
                    Some(Ty::Canal(e)) => Ty::Canal(e),
                    _ => Ty::Canal(Box::new(self.nueva_var(s, "este canal"))),
                }
            }
            Envia => {
                cuantos(2..=2)?;
                match tys[0].clone() {
                    Ty::Canal(e) => exige!(1, *e),
                    _ => return Err(no_sirve(self, 0)),
                }
                Ty::Nada
            }
            Recibe => {
                cuantos(1..=1)?;
                match tys[0].clone() {
                    Ty::Canal(e) => *e,
                    _ => return Err(no_sirve(self, 0)),
                }
            }
            Cierra => {
                cuantos(1..=1)?;
                if !matches!(tys[0], Ty::Canal(_)) {
                    return Err(no_sirve(self, 0));
                }
                Ty::Nada
            }
            EsperaTodas | Argumentos | AhoraMs | Fecha | VentanaActiva | EspacioActual => {
                cuantos(0..=0)?;
                match b {
                    Argumentos => lista_texto.clone(),
                    AhoraMs | EspacioActual => Ty::Entero,
                    Fecha | VentanaActiva => Ty::Texto,
                    _ => Ty::Nada,
                }
            }
            LeeArchivo | Existe | ListaCarpeta | BorraArchivo | CreaCarpeta | Ejecuta | Sistema | Entorno
            | Hyprctl => {
                cuantos(1..=1)?;
                exige!(0, texto.clone());
                match b {
                    LeeArchivo | Ejecuta | Entorno | Hyprctl => Ty::Texto,
                    Existe => Ty::Logico,
                    ListaCarpeta => lista_texto.clone(),
                    Sistema => Ty::Entero,
                    _ => Ty::Nada,
                }
            }
            EscribeArchivo | AgregaArchivo => {
                cuantos(2..=2)?;
                exige!(0, texto.clone());
                exige!(1, texto.clone());
                Ty::Nada
            }
            Notifica => {
                cuantos(1..=2)?;
                for i in 0..args.len() {
                    exige!(i, texto.clone());
                }
                Ty::Nada
            }
            Sal => {
                cuantos(0..=1)?;
                if !ta.is_empty() {
                    exige!(0, Ty::Entero);
                }
                Ty::Nada
            }
            Duerme => {
                cuantos(1..=1)?;
                exige!(0, Ty::Entero);
                Ty::Nada
            }
        };
        Ok(self.te(ret, TK::Builtin(b, ta), s))
    }
}

fn siempre_devuelve(stmts: &[TS]) -> bool {
    match stmts.last() {
        Some(TS::Devuelve(_)) => true,
        Some(TS::Si(ramas, Some(sino))) => {
            ramas.iter().all(|(_, b)| siempre_devuelve(b)) && siempre_devuelve(sino)
        }
        Some(TS::Mientras(
            TExpr {
                kind: TK::Logico(true),
                ..
            },
            cuerpo,
        )) => !tiene_rompe(cuerpo),
        Some(TS::Expr(TExpr {
            kind: TK::Builtin(B::Sal, _),
            ..
        })) => true,
        _ => false,
    }
}

fn tiene_rompe(stmts: &[TS]) -> bool {
    stmts.iter().any(|s| match s {
        TS::Rompe => true,
        TS::Si(ramas, sino) => {
            ramas.iter().any(|(_, b)| tiene_rompe(b)) || sino.as_ref().is_some_and(|b| tiene_rompe(b))
        }
        _ => false,
    })
}

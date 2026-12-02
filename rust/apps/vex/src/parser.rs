//! El parser: de las fichas al árbol del programa.
//!
//! Las líneas terminan las instrucciones (no hace falta `;`). Dentro de `( )`, `[ ]` y de los mapas y
//! estructuras, los saltos de línea no cuentan; después de un operador (`+`, `y`…) tampoco.

use crate::ast::*;
use crate::diag::{Diag, Res, Span};
use crate::lexer::{Kw, Parte, Tok, lexear};

pub fn parsear(fuente: &str) -> Res<Programa> {
    let fichas = lexear(fuente, 0)?;
    let mut p = Parser {
        fichas,
        pos: 0,
        sin_estructura: false,
    };
    p.programa()
}

struct Parser {
    fichas: Vec<(Tok, Span)>,
    pos: usize,
    /// En la condición de `si`/`mientras` y en lo que recorre un `para`, una `{` abre el bloque y no
    /// una estructura ni un mapa.
    sin_estructura: bool,
}

fn es_nombre(t: &Tok, opciones: &[&str]) -> bool {
    matches!(t, Tok::Nombre(n) if opciones.contains(&n.as_str()))
}

impl Parser {
    fn ver(&self) -> &Tok {
        &self.fichas[self.pos].0
    }

    fn ver_n(&self, n: usize) -> &Tok {
        &self.fichas[(self.pos + n).min(self.fichas.len() - 1)].0
    }

    fn span(&self) -> Span {
        self.fichas[self.pos].1
    }

    fn span_previo(&self) -> Span {
        self.fichas[self.pos.saturating_sub(1)].1
    }

    fn avanzar(&mut self) -> (Tok, Span) {
        let f = self.fichas[self.pos].clone();
        if self.pos < self.fichas.len() - 1 {
            self.pos += 1;
        }
        f
    }

    fn comer(&mut self, t: &Tok) -> bool {
        if self.ver() == t {
            self.avanzar();
            true
        } else {
            false
        }
    }

    fn saltar_lineas(&mut self) {
        while *self.ver() == Tok::FinLinea {
            self.avanzar();
        }
    }

    fn esperar(&mut self, t: &Tok, que: &str) -> Res<Span> {
        if self.ver() == t {
            Ok(self.avanzar().1)
        } else {
            Err(self.inesperado(que))
        }
    }

    fn inesperado(&self, que: &str) -> Diag {
        let encontrado = self.ver().describir();
        let mut d = Diag::new(
            "algo no cuadra aquí",
            self.span(),
            format!("Aquí esperaba {que}, pero encontré {encontrado}."),
        );
        if *self.ver() == Tok::DosPuntosIgual {
            d = d.pista("En Vex las variables se crean con var: var x = 5");
        }
        d
    }

    fn nombre(&mut self, que: &str) -> Res<(String, Span)> {
        match self.ver().clone() {
            Tok::Nombre(n) => {
                let s = self.avanzar().1;
                Ok((n, s))
            }
            Tok::Kw(_) => {
                let palabra = self.ver().describir();
                Err(Diag::new(
                    "palabra reservada",
                    self.span(),
                    format!("Aquí esperaba {que}, pero {palabra} es una palabra del lenguaje y no se puede usar como nombre."),
                )
                .pista("Usa otro nombre, por ejemplo agregándole algo: «mi_si», «valor_no»."))
            }
            _ => Err(self.inesperado(que)),
        }
    }

    // ── El programa y sus partes ─────────────────────────────────────────────────────────────

    fn programa(&mut self) -> Res<Programa> {
        let mut prog = Programa {
            funciones: vec![],
            tipos: vec![],
            constantes: vec![],
            principal: vec![],
        };
        loop {
            self.saltar_lineas();
            match self.ver() {
                Tok::Fin => break,
                Tok::Kw(Kw::Func) => {
                    let f = self.funcion()?;
                    prog.funciones.push(f);
                }
                Tok::Kw(Kw::Const) => {
                    let inicio = self.avanzar().1;
                    let (nombre, span) = self.nombre("el nombre de la constante")?;
                    if *self.ver() == Tok::DosPuntos {
                        return Err(Diag::new(
                            "constante con tipo",
                            self.span(),
                            "Las constantes de afuera de las funciones toman el tipo de su valor solas.",
                        )
                        .pista(format!("Quita el tipo: const {nombre} = …")));
                    }
                    self.esperar(&Tok::Igual, "un = con el valor de la constante")?;
                    let valor = self.expr()?;
                    let _ = inicio;
                    prog.constantes.push(Constante { nombre, span, valor });
                }
                t if es_nombre(t, &["tipo", "type", "struct"])
                    && matches!(self.ver_n(1), Tok::Nombre(_))
                    && *self.ver_n(2) == Tok::LlaveA =>
                {
                    let t = self.tipo_decl()?;
                    prog.tipos.push(t);
                }
                _ => {
                    let s = self.stmt()?;
                    prog.principal.push(s);
                }
            }
            self.fin_instruccion()?;
        }
        Ok(prog)
    }

    fn fin_instruccion(&mut self) -> Res<()> {
        match self.ver() {
            Tok::FinLinea => {
                self.avanzar();
                Ok(())
            }
            Tok::Fin | Tok::LlaveC => Ok(()),
            Tok::Texto(_) | Tok::Entero(_) | Tok::Decimal(_) | Tok::Nombre(_)
                if matches!(self.fichas[self.pos - 1].0, Tok::Nombre(_)) =>
            {
                let (Tok::Nombre(previo), _) = &self.fichas[self.pos - 1] else {
                    unreachable!()
                };
                Err(Diag::new(
                    "faltan paréntesis",
                    self.span(),
                    format!(
                        "Después de «{previo}» esperaba el final de la línea, pero encontré {}.",
                        self.ver().describir()
                    ),
                )
                .pista(format!(
                    "Para llamar una función, pon lo que le pasas entre paréntesis: {previo}(…)"
                )))
            }
            _ => Err(self.inesperado("el final de la línea")),
        }
    }

    fn funcion(&mut self) -> Res<Funcion> {
        let inicio = self.avanzar().1;
        let (nombre, nspan) = self.nombre("el nombre de la función")?;
        self.esperar(&Tok::ParenA, "un ( con los parámetros de la función")?;
        let mut params = Vec::new();
        loop {
            self.saltar_lineas();
            if self.comer(&Tok::ParenC) {
                break;
            }
            let (pnombre, pspan) = self.nombre("el nombre de un parámetro")?;
            let tipo = if self.comer(&Tok::DosPuntos) {
                Some(self.tipo()?)
            } else {
                None
            };
            params.push(Param {
                nombre: pnombre,
                span: pspan,
                tipo,
            });
            self.saltar_lineas();
            if !self.comer(&Tok::Coma) {
                self.saltar_lineas();
                self.esperar(&Tok::ParenC, "una coma o un )")?;
                break;
            }
        }
        let ret = if self.comer(&Tok::Flecha) {
            Some(self.tipo()?)
        } else {
            None
        };
        if *self.ver() == Tok::DosPuntos {
            return Err(Diag::new(
                "tipo de regreso",
                self.span(),
                "El tipo de lo que devuelve una función se escribe con una flecha, no con dos puntos.",
            )
            .pista(format!("func {nombre}(…) -> Entero {{")));
        }
        let cuerpo = self.bloque("el cuerpo de la función, entre { }")?;
        Ok(Funcion {
            nombre,
            span: inicio.hasta(nspan),
            params,
            ret,
            cuerpo,
        })
    }

    fn tipo_decl(&mut self) -> Res<TipoDecl> {
        self.avanzar();
        let (nombre, span) = self.nombre("el nombre del tipo")?;
        self.esperar(&Tok::LlaveA, "un { con los campos del tipo")?;
        let mut campos = Vec::new();
        loop {
            self.saltar_lineas();
            if self.comer(&Tok::LlaveC) {
                break;
            }
            let (c, cspan) = self.nombre("el nombre de un campo")?;
            self.esperar(&Tok::DosPuntos, &format!("un : y el tipo del campo «{c}»"))?;
            let t = self.tipo()?;
            campos.push((c, t, cspan));
            self.comer(&Tok::Coma);
        }
        Ok(TipoDecl { nombre, span, campos })
    }

    fn tipo(&mut self) -> Res<TipoExpr> {
        let (nombre, span) = self.nombre("un tipo (como Entero, Texto o Lista[Entero])")?;
        let mut args = Vec::new();
        let mut fin = span;
        if self.comer(&Tok::CorA) {
            loop {
                args.push(self.tipo()?);
                if !self.comer(&Tok::Coma) {
                    break;
                }
            }
            fin = self.esperar(&Tok::CorC, "un ] para cerrar el tipo")?;
        }
        Ok(TipoExpr {
            nombre,
            args,
            span: span.hasta(fin),
        })
    }

    fn bloque(&mut self, que: &str) -> Res<Vec<Stmt>> {
        let abre = self.span();
        if *self.ver() != Tok::LlaveA {
            let mut d = self.inesperado(&format!("un {{ para empezar {que}"));
            if *self.ver() == Tok::Igual {
                d = d.pista("Para comparar se usan dos iguales: ==");
            } else if *self.ver() == Tok::DosPuntos {
                d = d.pista("En Vex los bloques van entre llaves { }, no con dos puntos como en Python.");
            }
            return Err(d);
        }
        self.avanzar();
        let antes = self.sin_estructura;
        self.sin_estructura = false;
        let mut cuerpo = Vec::new();
        loop {
            self.saltar_lineas();
            match self.ver() {
                Tok::LlaveC => {
                    self.avanzar();
                    break;
                }
                Tok::Fin => {
                    return Err(Diag::new(
                        "falta cerrar una llave",
                        abre,
                        "Esta llave { nunca se cierra: llegué al final del archivo buscando su }.",
                    )
                    .pista("Agrega } donde termine el bloque."));
                }
                _ => {}
            }
            cuerpo.push(self.stmt()?);
            self.fin_instruccion()?;
        }
        self.sin_estructura = antes;
        Ok(cuerpo)
    }

    // ── Instrucciones ────────────────────────────────────────────────────────────────────────

    fn stmt(&mut self) -> Res<Stmt> {
        let inicio = self.span();
        match self.ver().clone() {
            Tok::Kw(Kw::Var) | Tok::Kw(Kw::Const) => {
                let constante = *self.ver() == Tok::Kw(Kw::Const);
                self.avanzar();
                let (nombre, span) = self.nombre("el nombre de la variable")?;
                let tipo = if self.comer(&Tok::DosPuntos) {
                    Some(self.tipo()?)
                } else {
                    None
                };
                if *self.ver() != Tok::Igual {
                    return Err(Diag::new(
                        "variable sin valor",
                        self.span(),
                        format!("La variable «{nombre}» necesita un valor para empezar."),
                    )
                    .pista(format!("Dale un valor inicial: var {nombre} = 0")));
                }
                self.avanzar();
                self.saltar_lineas();
                let valor = self.expr()?;
                Ok(Stmt::Var {
                    nombre,
                    span,
                    tipo,
                    valor,
                    constante,
                })
            }
            Tok::Kw(Kw::Si) => self.si(),
            Tok::Kw(Kw::Mientras) => {
                self.avanzar();
                let cond = self.condicion()?;
                let cuerpo = self.bloque("lo que se repite")?;
                Ok(Stmt::Mientras {
                    cond,
                    cuerpo,
                    span: inicio,
                })
            }
            Tok::Kw(Kw::Para) => self.para(),
            Tok::Kw(Kw::Devuelve) => {
                self.avanzar();
                let valor = if matches!(self.ver(), Tok::FinLinea | Tok::LlaveC | Tok::Fin) {
                    None
                } else {
                    Some(self.expr()?)
                };
                Ok(Stmt::Devuelve { valor, span: inicio })
            }
            Tok::Kw(Kw::Rompe) => {
                self.avanzar();
                Ok(Stmt::Rompe(inicio))
            }
            Tok::Kw(Kw::Sigue) => {
                self.avanzar();
                Ok(Stmt::Sigue(inicio))
            }
            Tok::Kw(Kw::Lanza) => {
                self.avanzar();
                let llamada = self.expr()?;
                if !matches!(llamada.kind, ExprKind::Llamada { .. } | ExprKind::Metodo { .. }) {
                    return Err(Diag::new(
                        "lanza necesita una función",
                        llamada.span,
                        "Después de «lanza» va la llamada a una función, que correrá al mismo tiempo que el resto.",
                    )
                    .pista("Por ejemplo: lanza descargar(url)"));
                }
                Ok(Stmt::Lanza {
                    llamada,
                    span: inicio,
                })
            }
            Tok::Kw(Kw::Func) => Err(Diag::new(
                "función dentro de otra",
                inicio,
                "Las funciones se escriben afuera, no dentro de otra función ni de un bloque.",
            )
            .pista("Mueve esta función al nivel de afuera del archivo.")),
            t if es_nombre(&t, &["tipo", "type"])
                && matches!(self.ver_n(1), Tok::Nombre(_))
                && *self.ver_n(2) == Tok::LlaveA =>
            {
                Err(Diag::new(
                    "tipo dentro de una función",
                    inicio,
                    "Los tipos se declaran afuera, no dentro de una función ni de un bloque.",
                ))
            }
            _ => {
                let e = self.expr()?;
                // `lista: Lista[Texto] = []`, como en Python: crea la variable con ese tipo.
                if let (ExprKind::Nombre(nombre), Tok::DosPuntos) = (&e.kind, self.ver()) {
                    let nombre = nombre.clone();
                    self.avanzar();
                    let tipo = Some(self.tipo()?);
                    if *self.ver() != Tok::Igual {
                        return Err(Diag::new(
                            "variable sin valor",
                            self.span(),
                            format!("La variable «{nombre}» necesita un valor para empezar."),
                        )
                        .pista(format!("Dale un valor inicial: {nombre}: … = …")));
                    }
                    self.avanzar();
                    self.saltar_lineas();
                    let valor = self.expr()?;
                    return Ok(Stmt::Var {
                        nombre,
                        span: e.span,
                        tipo,
                        valor,
                        constante: false,
                    });
                }
                let op = match self.ver() {
                    Tok::Igual => Some(None),
                    Tok::MasIgual => Some(Some(BinOp::Suma)),
                    Tok::MenosIgual => Some(Some(BinOp::Resta)),
                    Tok::PorIgual => Some(Some(BinOp::Mult)),
                    Tok::EntreIgual => Some(Some(BinOp::Div)),
                    Tok::ModuloIgual => Some(Some(BinOp::Mod)),
                    Tok::DosPuntosIgual => {
                        let n = match &e.kind {
                            ExprKind::Nombre(n) => n.clone(),
                            _ => "nombre".into(),
                        };
                        return Err(Diag::new(
                            "esto es de go",
                            self.span(),
                            "En Vex no se usa := para crear variables.",
                        )
                        .pista(format!("Basta un igual: {n} = …")));
                    }
                    _ => None,
                };
                match op {
                    Some(op) => {
                        let span = self.avanzar().1;
                        self.saltar_lineas();
                        let valor = self.expr()?;
                        Ok(Stmt::Asignar {
                            destino: e,
                            op,
                            valor,
                            span,
                        })
                    }
                    None => Ok(Stmt::Expr(e)),
                }
            }
        }
    }

    fn condicion(&mut self) -> Res<Expr> {
        let antes = self.sin_estructura;
        self.sin_estructura = true;
        let e = self.expr();
        self.sin_estructura = antes;
        e
    }

    fn si(&mut self) -> Res<Stmt> {
        let span = self.avanzar().1;
        let cond = self.condicion()?;
        let cuerpo = self.bloque("lo que se hace si se cumple")?;
        let mut ramas = vec![(cond, cuerpo)];
        let mut sino = None;
        loop {
            let guardado = self.pos;
            self.saltar_lineas();
            if *self.ver() != Tok::Kw(Kw::Sino) {
                self.pos = guardado;
                break;
            }
            self.avanzar();
            if self.comer(&Tok::Kw(Kw::Si)) {
                let c = self.condicion()?;
                let b = self.bloque("lo que se hace si se cumple")?;
                ramas.push((c, b));
            } else {
                sino = Some(self.bloque("lo que se hace si no")?);
                break;
            }
        }
        Ok(Stmt::Si { ramas, sino, span })
    }

    fn para(&mut self) -> Res<Stmt> {
        let span = self.avanzar().1;
        let var = self.nombre("el nombre de la variable del para (para x en …)")?;
        let var2 = if self.comer(&Tok::Coma) {
            Some(self.nombre("el nombre de la segunda variable")?)
        } else {
            None
        };
        if !es_nombre(self.ver(), &["en", "in"]) {
            return Err(self
                .inesperado("la palabra «en»")
                .pista("Se escribe así: para x en 1..10 { … }"));
        }
        self.avanzar();
        let antes = self.sin_estructura;
        self.sin_estructura = true;
        let desde = self.expr()?;
        let iter = match self.ver() {
            Tok::PuntoPunto | Tok::PuntoPuntoIgual => {
                let incluye = *self.ver() == Tok::PuntoPuntoIgual;
                self.avanzar();
                let hasta = self.expr()?;
                ParaIter::Rango {
                    desde,
                    hasta,
                    incluye,
                }
            }
            _ => ParaIter::Expr(desde),
        };
        self.sin_estructura = antes;
        let cuerpo = self.bloque("lo que se repite")?;
        Ok(Stmt::Para {
            var,
            var2,
            iter,
            cuerpo,
            span,
        })
    }

    // ── Expresiones ──────────────────────────────────────────────────────────────────────────

    pub fn expr(&mut self) -> Res<Expr> {
        self.o()
    }

    fn binario(&mut self, op: BinOp, a: Expr, b: Expr) -> Expr {
        let span = a.span.hasta(b.span);
        Expr {
            kind: ExprKind::Binario(op, Box::new(a), Box::new(b)),
            span,
        }
    }

    fn o(&mut self) -> Res<Expr> {
        let mut a = self.y()?;
        while *self.ver() == Tok::OO || es_nombre(self.ver(), &["o", "or"]) {
            self.avanzar();
            self.saltar_lineas();
            let b = self.y()?;
            a = self.binario(BinOp::O, a, b);
        }
        Ok(a)
    }

    fn y(&mut self) -> Res<Expr> {
        let mut a = self.no()?;
        while *self.ver() == Tok::YY || es_nombre(self.ver(), &["y", "and"]) {
            self.avanzar();
            self.saltar_lineas();
            let b = self.no()?;
            a = self.binario(BinOp::Y, a, b);
        }
        Ok(a)
    }

    fn no(&mut self) -> Res<Expr> {
        if *self.ver() == Tok::Kw(Kw::No) {
            let s = self.avanzar().1;
            let e = self.no()?;
            let span = s.hasta(e.span);
            return Ok(Expr {
                kind: ExprKind::Unario(UnOp::No, Box::new(e)),
                span,
            });
        }
        self.comparacion()
    }

    fn op_comparacion(&self) -> Option<BinOp> {
        Some(match self.ver() {
            Tok::IgualIgual => BinOp::Igual,
            Tok::Distinto => BinOp::Distinto,
            Tok::Menor => BinOp::Menor,
            Tok::MenorIgual => BinOp::MenorIgual,
            Tok::Mayor => BinOp::Mayor,
            Tok::MayorIgual => BinOp::MayorIgual,
            _ => return None,
        })
    }

    fn comparacion(&mut self) -> Res<Expr> {
        let a = self.suma()?;
        if let Some(op) = self.op_comparacion() {
            self.avanzar();
            self.saltar_lineas();
            let b = self.suma()?;
            if self.op_comparacion().is_some() {
                return Err(Diag::new(
                    "comparaciones encadenadas",
                    self.span(),
                    "No se pueden encadenar comparaciones así.",
                )
                .pista("Júntalas con «y»: 0 < x y x < 10"));
            }
            return Ok(self.binario(op, a, b));
        }
        Ok(a)
    }

    fn suma(&mut self) -> Res<Expr> {
        let mut a = self.mult()?;
        loop {
            let op = match self.ver() {
                Tok::Mas => BinOp::Suma,
                Tok::Menos => BinOp::Resta,
                _ => break,
            };
            self.avanzar();
            self.saltar_lineas();
            let b = self.mult()?;
            a = self.binario(op, a, b);
        }
        Ok(a)
    }

    fn mult(&mut self) -> Res<Expr> {
        let mut a = self.unario()?;
        loop {
            let op = match self.ver() {
                Tok::Por => BinOp::Mult,
                Tok::Entre => BinOp::Div,
                Tok::Modulo => BinOp::Mod,
                _ => break,
            };
            self.avanzar();
            self.saltar_lineas();
            let b = self.unario()?;
            a = self.binario(op, a, b);
        }
        Ok(a)
    }

    fn unario(&mut self) -> Res<Expr> {
        let op = match self.ver() {
            Tok::Menos => UnOp::Neg,
            Tok::Admiracion => UnOp::No,
            _ => return self.postfijo(),
        };
        let s = self.avanzar().1;
        let e = self.unario()?;
        // -5 es un número, no una operación.
        let span = s.hasta(e.span);
        match (&e.kind, op) {
            (ExprKind::Entero(n), UnOp::Neg) => Ok(Expr {
                kind: ExprKind::Entero(n.wrapping_neg()),
                span,
            }),
            (ExprKind::Decimal(n), UnOp::Neg) => Ok(Expr {
                kind: ExprKind::Decimal(-n),
                span,
            }),
            _ => Ok(Expr {
                kind: ExprKind::Unario(op, Box::new(e)),
                span,
            }),
        }
    }

    fn args(&mut self) -> Res<(Vec<Expr>, Span)> {
        let antes = self.sin_estructura;
        self.sin_estructura = false;
        let mut args = Vec::new();
        let fin;
        loop {
            self.saltar_lineas();
            if *self.ver() == Tok::ParenC {
                fin = self.avanzar().1;
                break;
            }
            args.push(self.expr()?);
            self.saltar_lineas();
            if !self.comer(&Tok::Coma) {
                self.saltar_lineas();
                fin = self.esperar(&Tok::ParenC, "una coma o un ) para cerrar")?;
                break;
            }
        }
        self.sin_estructura = antes;
        Ok((args, fin))
    }

    fn postfijo(&mut self) -> Res<Expr> {
        let mut e = self.primario()?;
        loop {
            // Una cadena de métodos puede seguir en la línea de abajo si empieza con punto.
            if *self.ver() == Tok::FinLinea {
                let mut n = 0;
                while *self.ver_n(n) == Tok::FinLinea {
                    n += 1;
                }
                if *self.ver_n(n) == Tok::Punto {
                    self.saltar_lineas();
                } else {
                    break;
                }
            }
            match self.ver() {
                Tok::Punto => {
                    self.avanzar();
                    let (nombre, nspan) =
                        self.nombre("el nombre de un campo o de una función después del punto")?;
                    if *self.ver() == Tok::ParenA {
                        self.avanzar();
                        let (args, fin) = self.args()?;
                        let span = e.span.hasta(fin);
                        e = Expr {
                            kind: ExprKind::Metodo {
                                recv: Box::new(e),
                                nombre,
                                nombre_span: nspan,
                                args,
                            },
                            span,
                        };
                    } else {
                        let span = e.span.hasta(nspan);
                        e = Expr {
                            kind: ExprKind::Campo(Box::new(e), nombre, nspan),
                            span,
                        };
                    }
                }
                Tok::CorA => {
                    self.avanzar();
                    let antes = self.sin_estructura;
                    self.sin_estructura = false;
                    self.saltar_lineas();
                    let i = self.expr()?;
                    self.saltar_lineas();
                    self.sin_estructura = antes;
                    let fin = self.esperar(&Tok::CorC, "un ] para cerrar")?;
                    let span = e.span.hasta(fin);
                    e = Expr {
                        kind: ExprKind::Indice(Box::new(e), Box::new(i)),
                        span,
                    };
                }
                _ => break,
            }
        }
        Ok(e)
    }

    fn primario(&mut self) -> Res<Expr> {
        let (t, span) = (self.ver().clone(), self.span());
        let kind = match t {
            Tok::Entero(n) => {
                self.avanzar();
                ExprKind::Entero(n)
            }
            Tok::Decimal(n) => {
                self.avanzar();
                ExprKind::Decimal(n)
            }
            Tok::Kw(Kw::Verdadero) => {
                self.avanzar();
                ExprKind::Logico(true)
            }
            Tok::Kw(Kw::Falso) => {
                self.avanzar();
                ExprKind::Logico(false)
            }
            Tok::Texto(partes) => {
                self.avanzar();
                let mut out = Vec::new();
                for p in partes {
                    match p {
                        Parte::Letras(s) => out.push(ParteTexto::Letras(s)),
                        Parte::Codigo(codigo, base) => {
                            let fichas = lexear(&codigo, base)?;
                            let mut sub = Parser {
                                fichas,
                                pos: 0,
                                sin_estructura: false,
                            };
                            let e = sub.expr()?;
                            sub.saltar_lineas();
                            if *sub.ver() != Tok::Fin {
                                return Err(sub.inesperado("el final del valor, antes de la }"));
                            }
                            out.push(ParteTexto::Valor(e));
                        }
                    }
                }
                ExprKind::Texto(out)
            }
            Tok::Nombre(nombre) => {
                self.avanzar();
                if *self.ver() == Tok::ParenA {
                    self.avanzar();
                    let (args, fin) = self.args()?;
                    return Ok(Expr {
                        kind: ExprKind::Llamada {
                            nombre,
                            nombre_span: span,
                            args,
                        },
                        span: span.hasta(fin),
                    });
                }
                if *self.ver() == Tok::Admiracion && *self.ver_n(1) == Tok::ParenA {
                    return Err(Diag::new(
                        "esto es de rust",
                        span.hasta(self.span()),
                        format!("En Vex no hay macros con «!»: «{nombre}!» no existe."),
                    )
                    .pista("Para mostrar algo usa muestra(…) o print(…), sin el signo."));
                }
                let mayuscula = nombre.chars().next().is_some_and(char::is_uppercase);
                if mayuscula && !self.sin_estructura && *self.ver() == Tok::LlaveA {
                    return self.estructura(nombre, span);
                }
                ExprKind::Nombre(nombre)
            }
            Tok::ParenA => {
                self.avanzar();
                let antes = self.sin_estructura;
                self.sin_estructura = false;
                self.saltar_lineas();
                let mut e = self.expr()?;
                self.saltar_lineas();
                self.sin_estructura = antes;
                let fin = self.esperar(&Tok::ParenC, "un ) para cerrar")?;
                e.span = span.hasta(fin);
                return Ok(e);
            }
            Tok::CorA => {
                self.avanzar();
                let antes = self.sin_estructura;
                self.sin_estructura = false;
                let mut elems = Vec::new();
                let fin;
                loop {
                    self.saltar_lineas();
                    if *self.ver() == Tok::CorC {
                        fin = self.avanzar().1;
                        break;
                    }
                    elems.push(self.expr()?);
                    self.saltar_lineas();
                    if !self.comer(&Tok::Coma) {
                        self.saltar_lineas();
                        fin = self.esperar(&Tok::CorC, "una coma o un ] para cerrar la lista")?;
                        break;
                    }
                }
                self.sin_estructura = antes;
                return Ok(Expr {
                    kind: ExprKind::Lista(elems),
                    span: span.hasta(fin),
                });
            }
            Tok::LlaveA if !self.sin_estructura => {
                self.avanzar();
                let mut pares = Vec::new();
                let fin;
                loop {
                    self.saltar_lineas();
                    if *self.ver() == Tok::LlaveC {
                        fin = self.avanzar().1;
                        break;
                    }
                    let k = self.expr()?;
                    self.esperar(&Tok::DosPuntos, "un : entre la llave y el valor del mapa")?;
                    self.saltar_lineas();
                    let v = self.expr()?;
                    pares.push((k, v));
                    self.saltar_lineas();
                    if !self.comer(&Tok::Coma) {
                        self.saltar_lineas();
                        fin = self.esperar(&Tok::LlaveC, "una coma o una } para cerrar el mapa")?;
                        break;
                    }
                }
                return Ok(Expr {
                    kind: ExprKind::Mapa(pares),
                    span: span.hasta(fin),
                });
            }
            _ => return Err(self.inesperado("un valor (un número, un texto, un nombre…)")),
        };
        Ok(Expr { kind, span })
    }

    fn estructura(&mut self, nombre: String, span: Span) -> Res<Expr> {
        self.avanzar();
        let mut campos = Vec::new();
        let fin;
        loop {
            self.saltar_lineas();
            if *self.ver() == Tok::LlaveC {
                fin = self.avanzar().1;
                break;
            }
            let (c, cspan) = self.nombre("el nombre de un campo")?;
            let valor = if self.comer(&Tok::DosPuntos) {
                self.saltar_lineas();
                self.expr()?
            } else {
                // `Punto { x, y }` es lo mismo que `Punto { x: x, y: y }`.
                Expr {
                    kind: ExprKind::Nombre(c.clone()),
                    span: cspan,
                }
            };
            campos.push((c, cspan, valor));
            self.saltar_lineas();
            if !self.comer(&Tok::Coma) {
                self.saltar_lineas();
                fin = self.esperar(&Tok::LlaveC, "una coma o una } para cerrar")?;
                break;
            }
        }
        let _ = self.span_previo();
        Ok(Expr {
            kind: ExprKind::Estructura { nombre, campos },
            span: span.hasta(fin),
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn programa_chico() {
        let p = parsear(
            "func doble(x) { devuelve x * 2 }\nvar total = 0\npara i en 1..=10 { total += doble(i) }\nsi total > 3 y no falso { muestra(\"{total}\") } sino { muestra(0) }\n",
        )
        .unwrap();
        assert_eq!(p.funciones.len(), 1);
        assert_eq!(p.principal.len(), 3);
    }

    #[test]
    fn ingles() {
        let p = parsear(
            "fn main() {\n  let x = 1\n  if x == 1 and true { print(x) } else if x > 2 { print(2) }\n}\n",
        )
        .unwrap();
        assert_eq!(p.funciones[0].nombre, "main");
    }

    #[test]
    fn y_como_variable() {
        parsear("var x = 1\nvar y = 2\nmuestra(x + y)\nsi x < y y y > 0 { muestra(y) }\n").unwrap();
    }

    #[test]
    fn estructuras_y_mapas() {
        let p = parsear(
            "tipo Punto { x: Decimal, y: Decimal }\nvar p = Punto { x: 1.0, y: 2.0 }\nvar m = {\"a\": 1,\n \"b\": 2}\nsi p.x < 3.0 { muestra(m[\"a\"]) }\n",
        )
        .unwrap();
        assert_eq!(p.tipos.len(), 1);
    }

    #[test]
    fn error_de_igual_en_si() {
        let e = parsear("var x = 1\nsi x = 1 { }\n").unwrap_err();
        assert!(e.pista.unwrap().contains("=="));
    }

    #[test]
    fn error_print_sin_parentesis() {
        let e = parsear("muestra \"hola\"\n").unwrap_err();
        assert_eq!(e.titulo, "FALTAN PARÉNTESIS");
    }

    #[test]
    fn llave_sin_cerrar() {
        let e = parsear("si verdadero {\n muestra(1)\n").unwrap_err();
        assert_eq!(e.titulo, "FALTA CERRAR UNA LLAVE");
    }
}

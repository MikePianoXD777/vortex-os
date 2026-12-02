//! Los tipos de Vex y el programa ya revisado (con cada valor anotado con su tipo), que es lo que
//! traduce el generador de C.

use crate::ast::BinOp;
use crate::builtins::B;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    Entero,
    Decimal,
    Logico,
    Texto,
    /// Lo que «devuelve» una función que no devuelve nada.
    Nada,
    Lista(Box<Ty>),
    Mapa(Box<Ty>, Box<Ty>),
    Canal(Box<Ty>),
    /// Un tipo de la persona (`tipo Punto { … }`), por su número.
    Est(usize),
    /// Un tipo que todavía no se sabe (lo que guarda una lista vacía), por su número.
    Var(u32),
}

impl Ty {
    /// ¿Vive en el montón y lleva conteo de referencias?
    pub fn es_objeto(&self) -> bool {
        matches!(
            self,
            Ty::Texto | Ty::Lista(_) | Ty::Mapa(..) | Ty::Canal(_) | Ty::Est(_)
        )
    }

    pub fn es_numero(&self) -> bool {
        matches!(self, Ty::Entero | Ty::Decimal)
    }
}

pub struct InfoTipo {
    pub nombre: String,
    pub campos: Vec<(String, Ty)>,
}

/// Una variable local (o un parámetro) de una función.
#[derive(Clone, Debug)]
pub struct Local {
    pub nombre: String,
    pub ty: Ty,
    pub param: bool,
    /// Un parámetro al que se le asigna otro valor dentro de la función necesita su propia copia.
    pub reasignado: bool,
}

/// Una función ya revisada, para unos tipos concretos de sus parámetros.
pub struct FnInst {
    pub nombre: String,
    pub params: Vec<usize>,
    pub ret: Ty,
    pub locales: Vec<Local>,
    pub cuerpo: Vec<TS>,
}

pub struct ProgTipado {
    pub tipos: Vec<InfoTipo>,
    pub funcs: Vec<FnInst>,
    pub principal: usize,
}

#[derive(Clone, Debug)]
pub struct TExpr {
    pub ty: Ty,
    pub kind: TK,
    pub linea: u32,
}

#[derive(Clone, Debug)]
pub enum TK {
    Entero(i64),
    Decimal(f64),
    Logico(bool),
    Texto(String),
    /// Un texto con valores adentro: cada parte se convierte en texto y se juntan.
    Interp(Vec<TExpr>),
    Local(usize),
    /// Los dos lados ya tienen el mismo tipo (los enteros que se mezclan con decimales ya se convirtieron).
    Bin(BinOp, Box<TExpr>, Box<TExpr>),
    Neg(Box<TExpr>),
    No(Box<TExpr>),
    ADecimal(Box<TExpr>),
    Llamada(usize, Vec<TExpr>),
    Builtin(B, Vec<TExpr>),
    Lista(Vec<TExpr>),
    Mapa(Vec<(TExpr, TExpr)>),
    /// Lista, mapa o texto, según el tipo de la base.
    Indice(Box<TExpr>, Box<TExpr>),
    Campo(Box<TExpr>, usize),
    Estructura(usize, Vec<TExpr>),
}

#[derive(Clone, Debug)]
pub enum Lugar {
    Local(usize),
    Indice(TExpr, TExpr),
    Campo(TExpr, usize),
}

#[derive(Clone, Debug)]
pub enum TS {
    /// `lugar = valor`, o `lugar op= valor` con `Some(op)`.
    Asignar(Lugar, Option<BinOp>, TExpr, u32),
    Expr(TExpr),
    Si(Vec<(TExpr, Vec<TS>)>, Option<Vec<TS>>),
    Mientras(TExpr, Vec<TS>),
    ParaRango {
        var: usize,
        desde: TExpr,
        hasta: TExpr,
        incluye: bool,
        cuerpo: Vec<TS>,
    },
    /// `guarda` es una variable escondida que sostiene la colección mientras se recorre.
    ParaLista {
        idx: Option<usize>,
        var: usize,
        lista: TExpr,
        guarda: usize,
        cuerpo: Vec<TS>,
    },
    ParaMapa {
        k: usize,
        v: Option<usize>,
        mapa: TExpr,
        guarda: usize,
        cuerpo: Vec<TS>,
    },
    ParaCanal {
        var: usize,
        canal: TExpr,
        guarda: usize,
        cuerpo: Vec<TS>,
    },
    Devuelve(Option<TExpr>),
    Rompe,
    Sigue,
    Lanza(usize, Vec<TExpr>),
}

/// Recorre todos los tipos de una función (para resolver los que estaban pendientes).
pub fn cada_tipo_stmts(stmts: &mut [TS], f: &mut dyn FnMut(&mut Ty, u32)) {
    for s in stmts {
        cada_tipo_stmt(s, f);
    }
}

fn cada_tipo_stmt(s: &mut TS, f: &mut dyn FnMut(&mut Ty, u32)) {
    match s {
        TS::Asignar(l, _, e, _) => {
            match l {
                Lugar::Local(_) => {}
                Lugar::Indice(a, b) => {
                    cada_tipo_expr(a, f);
                    cada_tipo_expr(b, f);
                }
                Lugar::Campo(a, _) => cada_tipo_expr(a, f),
            }
            cada_tipo_expr(e, f);
        }
        TS::Expr(e) => cada_tipo_expr(e, f),
        TS::Si(ramas, sino) => {
            for (c, b) in ramas {
                cada_tipo_expr(c, f);
                cada_tipo_stmts(b, f);
            }
            if let Some(b) = sino {
                cada_tipo_stmts(b, f);
            }
        }
        TS::Mientras(c, b) => {
            cada_tipo_expr(c, f);
            cada_tipo_stmts(b, f);
        }
        TS::ParaRango {
            desde, hasta, cuerpo, ..
        } => {
            cada_tipo_expr(desde, f);
            cada_tipo_expr(hasta, f);
            cada_tipo_stmts(cuerpo, f);
        }
        TS::ParaLista { lista: e, cuerpo, .. }
        | TS::ParaMapa { mapa: e, cuerpo, .. }
        | TS::ParaCanal { canal: e, cuerpo, .. } => {
            cada_tipo_expr(e, f);
            cada_tipo_stmts(cuerpo, f);
        }
        TS::Devuelve(Some(e)) => cada_tipo_expr(e, f),
        TS::Lanza(_, args) => {
            for a in args {
                cada_tipo_expr(a, f);
            }
        }
        TS::Devuelve(None) | TS::Rompe | TS::Sigue => {}
    }
}

fn cada_tipo_expr(e: &mut TExpr, f: &mut dyn FnMut(&mut Ty, u32)) {
    f(&mut e.ty, e.linea);
    match &mut e.kind {
        TK::Interp(v) | TK::Llamada(_, v) | TK::Builtin(_, v) | TK::Lista(v) | TK::Estructura(_, v) => {
            for x in v {
                cada_tipo_expr(x, f);
            }
        }
        TK::Mapa(v) => {
            for (a, b) in v {
                cada_tipo_expr(a, f);
                cada_tipo_expr(b, f);
            }
        }
        TK::Bin(_, a, b) | TK::Indice(a, b) => {
            cada_tipo_expr(a, f);
            cada_tipo_expr(b, f);
        }
        TK::Neg(a) | TK::No(a) | TK::ADecimal(a) | TK::Campo(a, _) => cada_tipo_expr(a, f),
        TK::Entero(_) | TK::Decimal(_) | TK::Logico(_) | TK::Texto(_) | TK::Local(_) => {}
    }
}

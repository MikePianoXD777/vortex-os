//! El árbol del programa tal como lo escribió la persona (antes de revisar los tipos).

use crate::diag::Span;

#[derive(Debug, Clone)]
pub struct Programa {
    pub funciones: Vec<Funcion>,
    pub tipos: Vec<TipoDecl>,
    pub constantes: Vec<Constante>,
    /// Lo que está fuera de las funciones: el programa principal.
    pub principal: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct Funcion {
    pub nombre: String,
    pub span: Span,
    pub params: Vec<Param>,
    pub ret: Option<TipoExpr>,
    pub cuerpo: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub nombre: String,
    pub span: Span,
    pub tipo: Option<TipoExpr>,
}

#[derive(Debug, Clone)]
pub struct TipoDecl {
    pub nombre: String,
    pub span: Span,
    pub campos: Vec<(String, TipoExpr, Span)>,
}

#[derive(Debug, Clone)]
pub struct Constante {
    pub nombre: String,
    pub span: Span,
    pub valor: Expr,
}

/// Un tipo escrito a mano: `Entero`, `Lista[Texto]`, `Mapa[Texto, Entero]`.
#[derive(Debug, Clone)]
pub struct TipoExpr {
    pub nombre: String,
    pub args: Vec<TipoExpr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Var {
        nombre: String,
        span: Span,
        tipo: Option<TipoExpr>,
        valor: Expr,
        constante: bool,
    },
    Asignar {
        destino: Expr,
        op: Option<BinOp>,
        valor: Expr,
        span: Span,
    },
    Expr(Expr),
    Si {
        ramas: Vec<(Expr, Vec<Stmt>)>,
        sino: Option<Vec<Stmt>>,
        span: Span,
    },
    Mientras {
        cond: Expr,
        cuerpo: Vec<Stmt>,
        span: Span,
    },
    Para {
        var: (String, Span),
        var2: Option<(String, Span)>,
        iter: ParaIter,
        cuerpo: Vec<Stmt>,
        span: Span,
    },
    Devuelve {
        valor: Option<Expr>,
        span: Span,
    },
    Rompe(Span),
    Sigue(Span),
    Lanza {
        llamada: Expr,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub enum ParaIter {
    Rango { desde: Expr, hasta: Expr, incluye: bool },
    Expr(Expr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Suma,
    Resta,
    Mult,
    Div,
    Mod,
    Igual,
    Distinto,
    Menor,
    MenorIgual,
    Mayor,
    MayorIgual,
    Y,
    O,
}

impl BinOp {
    pub fn simbolo(self) -> &'static str {
        match self {
            BinOp::Suma => "+",
            BinOp::Resta => "-",
            BinOp::Mult => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
            BinOp::Igual => "==",
            BinOp::Distinto => "!=",
            BinOp::Menor => "<",
            BinOp::MenorIgual => "<=",
            BinOp::Mayor => ">",
            BinOp::MayorIgual => ">=",
            BinOp::Y => "y",
            BinOp::O => "o",
        }
    }

    pub fn es_comparacion(self) -> bool {
        matches!(
            self,
            BinOp::Igual
                | BinOp::Distinto
                | BinOp::Menor
                | BinOp::MenorIgual
                | BinOp::Mayor
                | BinOp::MayorIgual
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    No,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ParteTexto {
    Letras(String),
    Valor(Expr),
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Entero(i64),
    Decimal(f64),
    Logico(bool),
    Texto(Vec<ParteTexto>),
    Nombre(String),
    Binario(BinOp, Box<Expr>, Box<Expr>),
    Unario(UnOp, Box<Expr>),
    Llamada {
        nombre: String,
        nombre_span: Span,
        args: Vec<Expr>,
    },
    Metodo {
        recv: Box<Expr>,
        nombre: String,
        nombre_span: Span,
        args: Vec<Expr>,
    },
    Lista(Vec<Expr>),
    Mapa(Vec<(Expr, Expr)>),
    Indice(Box<Expr>, Box<Expr>),
    Campo(Box<Expr>, String, Span),
    Estructura {
        nombre: String,
        campos: Vec<(String, Span, Expr)>,
    },
}

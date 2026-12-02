//! Vex, el lenguaje de programación de Vortexine's.
//!
//! Fácil como Python (sin tipos obligatorios, sin `;`, palabras en español o en inglés) y rápido
//! como C: el programa se traduce a C y gcc lo convierte en un ejecutable nativo.
//!
//! Las etapas: [`parser`] (texto → árbol) → [`revisor`] (tipos y errores) → [`generador`] (C) →
//! [`compilador`] (gcc → ejecutable).

pub mod ast;
pub mod builtins;
pub mod compilador;
pub mod diag;
pub mod generador;
pub mod lexer;
pub mod parser;
pub mod revisor;
pub mod tipos;

pub use diag::Diag;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Revisa el programa sin compilarlo.
pub fn revisar(fuente: &str) -> Result<tipos::ProgTipado, Diag> {
    let prog = parser::parsear(fuente)?;
    revisor::revisar(&prog, fuente)
}

/// Traduce un programa de Vex a C. `archivo` es el nombre que sale en los errores al correr.
pub fn compilar_a_c(archivo: &str, fuente: &str) -> Result<String, Diag> {
    let tipado = revisar(fuente)?;
    Ok(generador::generar(&tipado, archivo, fuente))
}

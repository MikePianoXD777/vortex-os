//! El servidor del conteo anónimo de Vortexine's: un Worker de Cloudflare escrito en Rust.
//!
//! - `POST /contar`: una PC avisa «una más esta semana» con `{"semana", "version", "edicion"}`. Se suma uno a
//!   esa fila y ya. No se guarda la IP ni nada que permita juntar dos avisos de la misma PC.
//! - `GET /resumen`: los números, solo con el token de Mike (`authorization: Bearer …`).
//!
//! La lógica vive en [`logica`] y no toca nada de Cloudflare: se prueba con `cargo test` normal. Lo que habla
//! con Cloudflare (D1, el limitador y el secreto) está en `trabajador`, que solo se compila para wasm.

#[path = "../../../rust/apps/vortex-utiles/src/semana.rs"]
pub mod semana;

pub mod logica;

#[cfg(target_arch = "wasm32")]
mod trabajador;

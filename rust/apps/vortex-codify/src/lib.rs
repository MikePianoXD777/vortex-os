//! Vortex Codify: el editor de código de Vortexine's. Este crate es el motor (sin ventana), para poder
//! probarlo todo: los lenguajes que conoce y cómo correrlos, la carpeta abierta, los errores de Vex en
//! vivo, las sugerencias, los bloques y las guías. La ventana vive en `qt/`.

pub mod asistente;
pub mod bloques;
pub mod correr;
pub mod guias;
pub mod lenguajes;
pub mod proyecto;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

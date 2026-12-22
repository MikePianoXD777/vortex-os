//! vortex-mcp: el servidor MCP que deja a Claude ver lo que haces en Vortexine's OS (la versión de Rust de
//! `bin/vortex-mcp`, con las mismas herramientas, nombres, parámetros y textos).
//!
//! Claude Code lo arranca solo («claude mcp add --scope user vortex -- vortex-mcp»). Habla JSON-RPC por
//! stdin/stdout. Privacidad: Claude solo mira cuando usa una herramienta; cada vez que ve tu pantalla, ventanas,
//! portapapeles o historial sale una notificación; «vortex claude pausa» le corta todo. El navegador es uno aparte
//! (Firefox por WebDriver BiDi; Brave, Chromium o Chrome por CDP) que abre la persona, y los archivos van a
//! ~/Descargas/Claude.
//!
//! ```text
//! vortex-mcp navegador [abrir] [firefox|brave|chromium|chrome] [--headless] [URL] | cerrar | estado
//! ```

pub mod archivos;
pub mod base64;
pub mod cli;
pub mod comprimidos;
pub mod herramientas_nav;
pub use vortex_core::json;
pub mod mcp;
pub mod navegador;
pub mod sha1;
pub mod sistema;
pub mod textos;
pub mod url;
pub mod util;
pub mod ws;

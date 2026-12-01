//! Vortex Web: el navegador ligero de Vortexine's OS. Este crate es el núcleo, sin interfaz ni motor web,
//! para poder probarlo solo: la ventana (GTK4 + WebKitGTK) está en `gtk/`.
//!
//! - [`omnibox`]: qué hacer con lo que escribes en la barra (ir a una dirección o buscar).
//! - [`almacen`]: historial y marcadores en SQLite, uno por cuenta.
//! - [`perfiles`]: las cuentas (cada una con sus cookies, historial y marcadores aparte).
//! - [`importar`]: marcadores e historial de Firefox, Brave, Chrome, Chromium, Vivaldi y Edge.
//! - [`bloqueo`]: las listas de anuncios (EasyList…) convertidas al formato de WebKit.
//! - [`sueno`]: cuándo se duerme una pestaña y cuántos procesos web usar según la RAM.
//! - [`descargas`]: nombres sin pisar archivos, la carpeta de Descargas y los textos de tamaño y tiempo.
//! - [`sesion`]: las pestañas abiertas al cerrar, para volver a ellas (dormidas) al abrir.

pub mod almacen;
pub mod bloqueo;
pub mod claves_firefox;
pub mod codigo;
pub mod contrasenas;
mod des;
pub mod descargas;
pub mod escaner;
pub mod galletas;
pub mod graficos;
pub mod importar;
pub mod omnibox;
pub mod perfiles;
pub mod sesion;
pub mod sueno;

use std::path::PathBuf;

/// La carpeta de datos de Vortex Web (`~/.local/share/vortex/web`). `VORTEX_WEB_DATOS` la cambia (pruebas).
pub fn carpeta_datos() -> PathBuf {
    std::env::var_os("VORTEX_WEB_DATOS")
        .map(PathBuf::from)
        .unwrap_or_else(|| vortex_core::rutas::datos().join("web"))
}

/// La carpeta de caché (`~/.cache/vortex/web`). `VORTEX_WEB_CACHE` la cambia (pruebas).
pub fn carpeta_cache() -> PathBuf {
    std::env::var_os("VORTEX_WEB_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| vortex_core::rutas::cache().join("web"))
}

/// Los idiomas que se piden a las páginas, del idioma del sistema (`es_MX.UTF-8` → es-MX, es, en): así
/// YouTube y Google salen en español aunque la VPN o la IP digan otra cosa.
pub fn idiomas(lang: &str) -> Vec<String> {
    let base = lang.split(['.', '@']).next().unwrap_or("").replace('_', "-");
    let mut v = Vec::new();
    if !base.is_empty() && base != "C" && base != "POSIX" {
        v.push(base.clone());
        let corto = base.split('-').next().unwrap_or("").to_string();
        if corto != base {
            v.push(corto);
        }
    }
    if !v.iter().any(|x| x.starts_with("es")) {
        v.push("es".into());
    }
    if !v.iter().any(|x| x == "en") {
        v.push("en".into());
    }
    v
}

/// El idioma del sistema (`LC_ALL`, `LC_MESSAGES` o `LANG`).
pub fn idioma_sistema() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default()
}

/// Segundos desde 1970 (0 si el reloj está antes).
pub fn ahora() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod pruebas_idiomas {
    #[test]
    fn idiomas() {
        assert_eq!(super::idiomas("es_MX.UTF-8"), ["es-MX", "es", "en"]);
        assert_eq!(super::idiomas("en_US.UTF-8"), ["en-US", "en", "es"]);
        assert_eq!(super::idiomas("C"), ["es", "en"]);
    }
}

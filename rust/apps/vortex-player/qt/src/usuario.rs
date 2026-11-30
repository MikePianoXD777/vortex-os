//! Quién es la persona que usa la PC: su nombre de pila (para el saludo de Inicio y el nombre del equipo en
//! «Conectar»). Sale del campo de nombre real de la cuenta (GECOS de `getpwuid`); si no lo hay, no hay nombre.
#![allow(unsafe_code)] // getpwuid de libc

use std::ffi::CStr;

/// El nombre real completo de la cuenta («Mike Pérez,,,» → «Mike Pérez»); vacío si no tiene.
pub fn nombre_real() -> String {
    // SAFETY: getpwuid devuelve un puntero a memoria estática de libc (o nulo); solo se lee de inmediato.
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if pw.is_null() || (*pw).pw_gecos.is_null() {
            return String::new();
        }
        let gecos = CStr::from_ptr((*pw).pw_gecos).to_string_lossy().into_owned();
        gecos.split(',').next().unwrap_or("").trim().to_string()
    }
}

/// La primera palabra del nombre real («Mike»); vacío si no hay. `VORTEX_PLAYER_NOMBRE` la cambia (pruebas).
pub fn nombre_de_pila() -> String {
    if let Some(n) = std::env::var_os("VORTEX_PLAYER_NOMBRE") {
        return primera_palabra(&n.to_string_lossy());
    }
    primera_palabra(&nombre_real())
}

pub fn primera_palabra(texto: &str) -> String {
    texto.split_whitespace().next().unwrap_or("").to_string()
}

/// El nombre del equipo para el cel: el nombre «bonito» de la máquina (`PRETTY_HOSTNAME` de
/// `/etc/machine-info`); si no hay, «PC de <nombre>»; y si tampoco hay nombre, el hostname.
pub fn nombre_del_equipo(nombre: &str) -> String {
    if let Ok(t) = std::fs::read_to_string("/etc/machine-info") {
        for l in t.lines() {
            if let Some(v) = l.strip_prefix("PRETTY_HOSTNAME=") {
                let v = v.trim().trim_matches('"').trim_matches('\'').trim();
                if !v.is_empty() {
                    return v.to_string();
                }
            }
        }
    }
    if !nombre.is_empty() {
        return format!("PC de {nombre}");
    }
    vortex_player::remoto::nombre_del_equipo()
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn primera_palabra_del_nombre() {
        assert_eq!(super::primera_palabra("Mike Pérez Soto"), "Mike");
        assert_eq!(super::primera_palabra("  "), "");
        assert_eq!(super::primera_palabra(""), "");
    }
}

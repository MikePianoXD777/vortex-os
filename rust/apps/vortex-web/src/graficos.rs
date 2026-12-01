//! Con qué dibuja GTK la ventana.
//!
//! Con el driver de NVIDIA, el renderizador Vulkan de GTK no acepta los búferes de la GPU en que WebKit
//! entrega cada cuadro (formato XR24 con modificador de bloques de NVIDIA): los baja al procesador y los
//! vuelve a subir en cada cuadro. Todo se siente lento y el video no se ve. El de GL (ngl) los importa
//! directo. Medido en una RTX 3080: 308 copias en 10 s de video con Vulkan, ninguna con GL.

use std::path::Path;

/// Está el driver de NVIDIA (el propietario o sus módulos abiertos).
pub fn hay_nvidia() -> bool {
    Path::new("/proc/driver/nvidia/version").exists()
}

/// El `GSK_RENDERER` que hay que poner, o nada si se deja el de GTK o ya lo eligió la persona.
pub fn renderizador(hay_nvidia: bool, elegido: Option<&str>) -> Option<&'static str> {
    match elegido {
        Some(e) if !e.trim().is_empty() => None,
        _ if hay_nvidia => Some("ngl"),
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn gl_solo_con_nvidia_y_sin_eleccion() {
        assert_eq!(renderizador(true, None), Some("ngl"));
        assert_eq!(renderizador(true, Some("")), Some("ngl"));
        assert_eq!(renderizador(true, Some("vulkan")), None);
        assert_eq!(renderizador(false, None), None);
        assert_eq!(renderizador(false, Some("cairo")), None);
    }
}

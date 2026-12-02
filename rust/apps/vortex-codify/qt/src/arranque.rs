//! El arranque en C++ (`cpp/arranque.cpp`): crea la app (estilo Basic, letra Inter, ícono), pone `codify`
//! en el contexto raíz (cxx-qt-lib no trae `setContextProperty`) y carga `Main.qml`.
#![allow(unsafe_code)] // el código que genera cxx

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("arranque.h");
        /// Corre la app hasta que se cierra; devuelve el código de salida. `abrir` = carpeta o archivo a
        /// abrir («» = ninguno). `datos` = carpeta extra con el resaltado de Vex (al correr desde el repo).
        /// `prueba` = modo de pruebas (recorre la ventana, guarda capturas si se pide, imprime
        /// «DATOS{json}» y sale). `bloques` = empezar en la pestaña de bloques (`--bloques`).
        fn vortex_codify_correr(qml: &str, abrir: &str, datos: &str, prueba: bool, bloques: bool) -> i32;
    }
}

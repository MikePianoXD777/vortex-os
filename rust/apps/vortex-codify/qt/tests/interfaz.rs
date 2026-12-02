//! Abre la ventana de Codify sin pantalla (QT_QPA_PLATFORM=offscreen) y la recorre como una persona: la
//! bienvenida, un archivo de Vex, correrlo, un error, las sugerencias, los bloques con una receta, una
//! guía y un archivo de Python. El arranque en modo prueba (cpp/arranque.cpp) imprime «DATOS{json}» al
//! final con lo que vio y los avisos de QML.
//!
//! Para guardar capturas: VORTEX_CODIFY_CAPTURAS=/carpeta cargo test -p vortex-codify-qt

// El build.rs de cxx-qt enlaza sus objetos en todo lo del paquete (también esta prueba): sin estas dos
// líneas faltan sus símbolos de arranque al enlazar.
extern crate cxx_qt;
extern crate cxx_qt_lib;

use std::process::Command;

fn carpeta_temporal(nombre: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("codify-prueba-{nombre}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn recorre_la_ventana_sin_errores() {
    let casa = carpeta_temporal("casa");
    let proyecto = casa.join("mi-proyecto");
    std::fs::create_dir_all(&proyecto).unwrap();
    std::fs::write(
        proyecto.join("principal.vx"),
        "nombre = \"Codify\"\npara i en 1..=3 {\n    muestra(\"Hola desde {nombre} #{i}\")\n}\n",
    )
    .unwrap();
    std::fs::write(proyecto.join("hola.py"), "print('hola')\n").unwrap();

    // `timeout`: si algo se traba, la prueba no se queda colgada.
    let mut c = Command::new("timeout");
    c.arg("90")
        .arg(env!("CARGO_BIN_EXE_vortex-codify"))
        .arg(&proyecto)
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("VORTEX_CODIFY_PRUEBA", "1")
        .env("HOME", &casa)
        .env("XDG_CONFIG_HOME", casa.join(".config"))
        .env("XDG_CACHE_HOME", casa.join(".cache"));
    let hijo = c
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let salida = hijo.wait_with_output().unwrap();
    let texto = String::from_utf8_lossy(&salida.stdout);
    let errores = String::from_utf8_lossy(&salida.stderr);
    let linea = texto
        .lines()
        .find_map(|l| l.strip_prefix("DATOS"))
        .unwrap_or_else(|| {
            panic!("la ventana no terminó su recorrido.\nstdout:\n{texto}\nstderr:\n{errores}")
        });
    let d: serde_json::Value = serde_json::from_str(linea).unwrap();
    eprintln!("{d:#}");

    let avisos = d["errores"].as_array().unwrap();
    assert!(avisos.is_empty(), "QML avisó de errores: {avisos:#?}");
    assert!(d["bloques_catalogo"].as_i64().unwrap() >= 200);
    assert!(
        d["archivos_arbol"].as_i64().unwrap() >= 2,
        "el explorador no vio el proyecto"
    );
    assert_eq!(d["lenguaje"], "vex");
    let salida_vex = d["salida"].as_str().unwrap();
    assert!(
        salida_vex.contains("Hola desde Codify #3"),
        "Vex no corrió: {salida_vex}"
    );
    assert!(
        d["problemas"].as_i64().unwrap() >= 1,
        "no marcó el error de «nombr»"
    );
    assert!(
        d["sugerencias"].as_i64().unwrap() >= 1,
        "no sugirió nada para «mu»"
    );
    assert!(
        d["bloques_lienzo"].as_i64().unwrap() >= 5,
        "la receta no llegó al lienzo"
    );
    assert!(d["codigo_bloques"].as_str().unwrap().contains("lee_linea"));
    let a_mano = d["bloques_a_mano"].as_str().unwrap();
    assert!(a_mano.starts_with("si "), "el «si» no quedó primero: {a_mano}");
    assert_eq!(
        a_mano.matches("muestra(").count(),
        2,
        "deshacer o duplicar fallaron: {a_mano}"
    );
    assert!(
        a_mano.contains("muestra(\"adentro\")\nmuestra(\"¡Hola!\")"),
        "mover falló: {a_mano}"
    );
    assert_eq!(d["guia"], "Decidir con «si»");
    assert_eq!(d["lenguaje_py"], "python");

    let _ = std::fs::remove_dir_all(&casa);
}

//! La llave de una API por `https://` no puede salir en los argumentos de `openssl` (se ven en `ps`): va por
//! su entrada. Aquí `VORTEX_OPENSSL` es un script que apunta sus argumentos y su entrada y se sale.
#![allow(unsafe_code)] // set_var es unsafe desde la edición 2024

use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use vortex_local_ai::nube::{self, Destinatario, Formato, Proveedor};

#[test]
fn la_llave_no_va_en_los_argumentos_de_openssl() {
    let llave = "sk-https-secreta-1234567890";
    let t = tempfile::tempdir().unwrap();
    let args = t.path().join("args");
    let entrada = t.path().join("entrada");
    let falso = t.path().join("openssl");
    std::fs::write(
        &falso,
        format!(
            "#!/bin/sh\necho \"$@\" > {}\ntimeout 1 cat > {}\n",
            args.display(),
            entrada.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&falso, std::fs::Permissions::from_mode(0o755)).unwrap();
    // Esta es la única prueba de este archivo: nadie más lee VORTEX_OPENSSL al mismo tiempo.
    unsafe { std::env::set_var("VORTEX_OPENSSL", &falso) };
    let d = Destinatario {
        proveedor: Proveedor {
            nombre: "Nube".into(),
            formato: Formato::OpenAI,
            url: "https://api.ejemplo.mx/v1".into(),
            modelos: vec![],
        },
        llave: Some(llave.into()),
        modelo: "m".into(),
    };
    // openssl falso cierra sin contestar: la conexión falla, y el error tampoco trae la llave.
    let e = nube::chat(
        &d,
        &[json!({"role": "user", "content": "hola"})],
        None,
        None,
        None,
    )
    .unwrap_err();
    assert!(!e.contains(llave), "{e}");
    let argumentos = std::fs::read_to_string(&args).unwrap();
    assert!(argumentos.contains("api.ejemplo.mx"), "{argumentos}");
    assert!(
        !argumentos.contains(llave),
        "la llave salió en los argumentos: {argumentos}"
    );
    // En cambio sí viaja por la entrada (dentro del pedido cifrado).
    assert!(std::fs::read_to_string(&entrada).unwrap().contains(llave));
}

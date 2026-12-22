//! vortex-qr (Vortex 2.7): pasar un archivo al cel con un QR. Ver USO.

mod pase;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};
use std::ffi::OsString;
use std::process::Command;
use std::sync::Arc;
use vortex_core::procesos::cual;
use vortex_qr::{
    abrir_cortafuegos, aviso, carpeta_de_trabajo, clave, existentes, ip_local, servidor, tam_legible, thunar,
    zip,
};

const USO: &str =
    "vortex-qr (Vortex 2.7): pasar un archivo al cel con un QR. Seleccionas archivos o carpetas en Thunar →
clic derecho → «Pasar al cel», y lo escaneas con la cámara: el cel lo baja por tu wifi, sin instalar nada
y sin que pase por internet. Varios archivos o una carpeta se bajan juntos en un .zip.

  vortex-qr ARCHIVO...   abre la ventana con el QR; se cierra sola al terminar de bajarse
  vortex-qr accion       pone «Pasar al cel» en el clic derecho de Thunar (si no está); lo corren
                         Hyprland al entrar y vortex actualizar

El enlace lleva una clave al azar, solo funciona mientras la ventana está abierta (15 min como máximo)
y solo da ese archivo. Si el cortafuegos (ufw) está prendido, la primera vez pide tu contraseña para
dejar pasar los puertos PUERTOS.
";

fn ventana() -> i32 {
    let mut app = QGuiApplication::new();
    let mut motor = QQmlApplicationEngine::new();
    let (Some(mut app), Some(motor)) = (app.as_mut(), motor.as_mut()) else {
        return 1;
    };
    app.as_mut().set_application_name(&QString::from("Pasar al cel"));
    QGuiApplication::set_desktop_file_name(&QString::from("vortex-qr"));
    motor.load(&QUrl::from("qrc:/qt/qml/Vortex/Qr/qml/Main.qml"));
    app.exec()
}

fn pasar(args: &[OsString]) -> Result<i32, String> {
    let rutas = existentes(args);
    if rutas.is_empty() {
        return Err("ese archivo no existe".into());
    }
    if cual("qrencode").is_none() {
        aviso(
            "No se pudo hacer el QR",
            "Falta qrencode: corre «vortex actualizar».",
        );
        return Ok(1);
    }
    let Some(ip) = ip_local() else {
        aviso(
            "No se puede pasar al cel",
            "Este equipo no está conectado a ninguna red.",
        );
        return Ok(1);
    };
    abrir_cortafuegos();
    let texto = |e: std::io::Error| e.to_string();
    let tmp = tempfile::Builder::new()
        .prefix("vortex-qr-")
        .tempdir_in(carpeta_de_trabajo().map_err(texto)?)
        .map_err(texto)?;
    let archivo = match &rutas[..] {
        [uno] if uno.is_file() => uno.clone(),
        varios => {
            let d = tmp.path().join("zip");
            std::fs::create_dir(&d).map_err(texto)?;
            zip::empaquetar(varios, &d).map_err(texto)?
        }
    };
    let nombre = archivo.file_name().unwrap_or_default().to_string_lossy();
    let tam = archivo.metadata().map_err(texto)?.len();
    let archivo_y_tam = format!("{nombre} · {}", tam_legible(tam));
    let clave = clave().map_err(texto)?;
    let estado = Arc::new(servidor::Estado::default());
    let Ok(puerto) = servidor::abrir(archivo, &clave, &ip, estado.clone()) else {
        aviso("No se puede pasar al cel", "Los puertos que usa están ocupados.");
        return Ok(1);
    };
    let url = format!("http://{ip}:{puerto}/{clave}");
    // Las pruebas leen el enlace de aquí.
    if let Some(r) = std::env::var_os("VORTEX_QR_SALIDA").filter(|r| !r.is_empty()) {
        std::fs::write(r, format!("{url}\n")).map_err(texto)?;
    }
    let qr = tmp.path().join("qr.png");
    let hecho = Command::new("qrencode")
        .args(["-t", "PNG", "-s", "9", "-m", "3", "-o"])
        .arg(&qr)
        .arg(&url)
        .status();
    if !hecho.is_ok_and(|s| s.success()) {
        return Err("qrencode no pudo hacer el QR".into());
    }
    let _ = pase::DATOS.set(pase::Datos {
        qr,
        archivo: archivo_y_tam,
        estado,
    });
    Ok(ventana())
}

fn main() {
    cxx_qt::init_crate!(cxx_qt_lib);
    cxx_qt::init_crate!(vortex_qr_qt);
    cxx_qt::init_qml_module!("Vortex.Qr");
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let codigo = match args.first().and_then(|a| a.to_str()) {
        Some("accion") if args.len() == 1 => {
            thunar::accion(&vortex_qr::configuracion().join("Thunar/uca.xml"))
                .map(|()| 0)
                .map_err(|e| e.to_string())
        }
        Some("-h" | "--help") => {
            eprintln!("{USO}");
            Ok(1)
        }
        None if args.is_empty() => {
            eprintln!("{USO}");
            Ok(1)
        }
        // Se abre desde Thunar, sin terminal: un error que solo se imprime es como si no hiciera nada.
        _ => pasar(&args).inspect_err(|e| aviso("No se pudo pasar al cel", e)),
    };
    std::process::exit(codigo.unwrap_or_else(|e| {
        eprintln!("vortex-qr: {e}");
        1
    }));
}

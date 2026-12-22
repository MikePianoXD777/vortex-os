//! Las pruebas de `pruebas/panel.py` y `pruebas/pagina.py`, contra la ventana de Rust: sin pantalla
//! (offscreen) y con un asistente de mentira (la interfaz anota lo que le pediría, y las señales se simulan).
//! HOME, XDG y las carpetas de Miku son temporales: no tocan nada de la persona ni a una Miku suya abierta.

// El build.rs de cxx-qt enlaza sus objetos en todo lo del paquete (también esta prueba): sin estas dos
// líneas faltan sus símbolos de arranque al enlazar.
extern crate cxx_qt;
extern crate cxx_qt_lib;

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn raiz_repo() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.."))
}

fn ventana(d: &Path, extra: &[(&str, &str)], limite: u64) -> Value {
    std::fs::create_dir_all(d.join("config")).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_miku-rs"));
    c.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", d)
        .env("XDG_CONFIG_HOME", d.join("config"))
        .env("XDG_RUNTIME_DIR", d.join("run"))
        .env("XDG_STATE_HOME", d.join("estado"))
        .env("XDG_DATA_HOME", d.join("datos"))
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("VORTEX_MIKU_PRUEBA", "1")
        .env("VORTEX_MIKU_COLORES", d.join("no-hay.json"))
        .env("VORTEX_MIKU_RAIZ", raiz_repo().join("apps/miku"))
        .env("VORTEX_MIKU_CAPTURA_DIR", d)
        .env("TMPDIR", d)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    std::fs::create_dir_all(d.join("run")).unwrap();
    for (k, v) in extra {
        c.env(k, v);
    }
    let mut h = c.spawn().unwrap();
    let fin = Instant::now() + Duration::from_secs(limite);
    while matches!(h.try_wait(), Ok(None)) && Instant::now() < fin {
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = h.kill();
    let salida = h.wait_with_output().unwrap();
    let (out, err) = (
        String::from_utf8_lossy(&salida.stdout),
        String::from_utf8_lossy(&salida.stderr),
    );
    let Some(datos) = out.lines().find_map(|l| l.strip_prefix("DATOS")) else {
        panic!("sin DATOS\n{out}\n{}", &err[err.len().saturating_sub(3000)..]);
    };
    serde_json::from_str(datos).unwrap()
}

#[test]
fn el_panel_de_voz() {
    let d = tempfile::tempdir().unwrap();
    let r = ventana(d.path(), &[], 120);
    eprintln!(
        "memoria: VmHWM {} VmRSS {} RssAnon {}",
        r["vmhwm"], r["vmrss"], r["rssanon"]
    );
    assert_eq!(r["errores"], Value::Array(vec![]), "{r}");
    assert_eq!(r["app_id"], "vortex-miku", "lo que casan las reglas de Hyprland");
    assert_eq!(r["titulo"], "Asistente de Vortex");
    assert_eq!((r["ancho"].as_i64(), r["alto"].as_i64()), (Some(420), Some(240)));
    assert_eq!(
        r["fondo"], "#0b0d1a",
        "paleta de respaldo de Vortexine's sin paleta del fondo"
    );
    assert_eq!(
        r["web_engine_proceso"], false,
        "sin QtWebEngineProcess (no hay 3D): el panel no lo arranca"
    );

    assert_eq!(r["progreso_visible"], true);
    assert!(r["progreso_titulo"].as_str().unwrap().contains("~560 MB"));
    assert!((r["progreso_fraccion"].as_f64().unwrap() - 0.15).abs() < 1e-6);
    assert_eq!(r["progreso_oculto"], true, "al terminar la descarga se esconde");

    assert_eq!(
        (r["boton_texto"].as_str(), r["boton_visible"].as_bool()),
        (Some("Activar Claude"), Some(true))
    );
    assert_eq!(r["boton2_texto"], "Iniciar sesión");
    assert_eq!(r["sin_botones"], true);

    assert_eq!(r["escuchando_texto"], "Escuchando...");
    assert_eq!(
        (r["mic_activo"].as_bool(), r["punto_activo"].as_bool()),
        (Some(true), Some(true))
    );
    assert_eq!(r["pensando_puntos"], "...");
    assert!(
        r["respuesta"].as_str().unwrap().contains("Tokio") && r["tu"].as_str().unwrap().starts_with("Tú:")
    );
    assert!(r["aviso"].as_str().unwrap().contains("internet"));
    // Un aviso largo se queda arriba; las respuestas largas siguen por el final.
    let y = |k: &str| (r[k]["y"].as_f64().unwrap(), r[k]["fondo"].as_f64().unwrap());
    for k in ["respuesta_larga", "respuesta_tras_aviso"] {
        let (y, fondo) = y(k);
        assert!(fondo > 100.0 && (y - fondo).abs() < 1.0, "{k}: {}", r[k]);
    }
    // Con botones también: es lo que Miku pide permiso de hacer, y se lee antes de decidir.
    for k in ["aviso_largo", "aviso_largo_con_botones"] {
        let (y, fondo) = y(k);
        assert!(fondo > 100.0 && y == 0.0, "{k}: {}", r[k]);
    }
    assert_eq!(
        (r["camara_visible"].as_bool(), r["camara_oculta"].as_bool()),
        (Some(true), Some(true))
    );
    assert_eq!(r["entrada_vacia"], true);
    let reg = r["registro"].as_str().unwrap();
    for esperado in [
        "accion:activar",
        "enviar:abre la terminal",
        "tocada",
        "escuchar",
        "cortar",
        "cerrar",
    ] {
        assert!(
            reg.lines().any(|l| l == esperado),
            "falta «{esperado}» en el registro:\n{reg}"
        );
    }
    assert!(d.path().join("panel-respuesta.png").is_file());
}

/// Con la letra del sistema y con la escala que sea, los tres botones se ven completos (el cuerpo del panel recorta
/// lo que se sale, y no se desplaza a los lados).
#[test]
fn los_tres_botones_de_la_bienvenida_caben() {
    for escala in ["1.0", "0.85", "1.5"] {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("config/serpantinum")).unwrap();
        std::fs::write(
            d.path().join("config/serpantinum/settings.json"),
            format!(r#"{{"general": {{"uiScale": {escala}}}}}"#),
        )
        .unwrap();
        let r = ventana(d.path(), &[], 120);
        let b = &r["bienvenida"];
        eprintln!("escala {escala}: {b}");
        let (ancho, alto) = (b["ancho"].as_f64().unwrap(), b["alto"].as_f64().unwrap());
        let botones = b["botones"].as_array().unwrap();
        assert_eq!(botones.len(), 3, "{b}");
        for x in botones {
            let n = |k: &str| x[k].as_f64().unwrap();
            assert!(
                n("x") >= -0.5 && n("x") + n("ancho") <= ancho + 0.5,
                "escala {escala}: se sale a lo ancho ({ancho}): {x}"
            );
            assert!(
                n("y") >= -0.5 && n("y") + n("alto") <= alto + 0.5,
                "escala {escala}: no queda a la vista ({alto}): {x}"
            );
            assert_eq!(x["recortado"], false, "escala {escala}: {x}");
        }
        // Ninguno encima de otro (sin acomodar, todos caen en 0,0 y «caben»).
        for par in botones.windows(2) {
            let n = |i: usize, k: &str| par[i][k].as_f64().unwrap();
            assert!(
                n(1, "x") >= n(0, "x") + n(0, "ancho") || n(1, "y") >= n(0, "y") + n(0, "alto"),
                "escala {escala}: {par:?}"
            );
        }
    }
}

#[test]
fn con_ui_scale_085_el_panel_mide_357x204() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("config/serpantinum")).unwrap();
    std::fs::write(
        d.path().join("config/serpantinum/settings.json"),
        r#"{"general": {"uiScale": 0.85}}"#,
    )
    .unwrap();
    let r = ventana(d.path(), &[], 120);
    assert_eq!(
        (r["ancho"].as_i64(), r["alto"].as_i64()),
        (Some(357), Some(204)),
        "{r}"
    );
}

#[test]
fn la_paleta_sigue_al_archivo_del_fondo() {
    let d = tempfile::tempdir().unwrap();
    let paleta = d.path().join("matugen.json");
    // El archivo existe pero no es una paleta de matugen: se usa la de respaldo.
    std::fs::write(&paleta, "{}").unwrap();
    let r = ventana(
        d.path(),
        &[("VORTEX_MIKU_COLORES", paleta.to_str().unwrap())],
        120,
    );
    assert_eq!(r["fondo"], "#0b0d1a");
}

/// El avatar: la página de verdad (three.js) en QtWebEngine, sin el modelo VRM (la página avisa sola). Necesita las
/// bibliotecas 3D (`web/vendor`, que no van en git: las baja el paquete): `VORTEX_MIKU_VENDOR` apunta a donde
/// estén; si no hay, no se prueba.
#[test]
fn el_avatar_en_qtwebengine() {
    let vendor = std::env::var_os("VORTEX_MIKU_VENDOR")
        .map(PathBuf::from)
        .unwrap_or_else(|| raiz_repo().join("apps/miku/web/vendor"));
    if !vendor.join("three.module.min.js").is_file() {
        eprintln!("sin web/vendor (VORTEX_MIKU_VENDOR): no se prueba el avatar");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("config/vortex")).unwrap();
    std::fs::write(d.path().join("config/vortex/miku.json"), r#"{"avatar": true}"#).unwrap();
    let r = ventana(
        d.path(),
        &[
            ("QTWEBENGINE_CHROMIUM_FLAGS", "--no-sandbox --disable-gpu"),
            ("VORTEX_MIKU_VENDOR", vendor.to_str().unwrap()),
            ("VORTEX_MIKU_WEB_PRUEBA", "1"),
        ],
        240,
    );
    eprintln!(
        "memoria del avatar: VmHWM {} VmRSS {} RssAnon {}",
        r["vmhwm"], r["vmrss"], r["rssanon"]
    );
    assert_eq!(r["errores"], Value::Array(vec![]), "{r}");
    assert_ne!(r["sin_ventana"], true, "no abrió la ventana del avatar: {r}");
    assert_eq!(r["app_id"], "vortex-miku");
    assert_eq!(r["titulo"], "Miku");
    assert_eq!((r["ancho"].as_i64(), r["alto"].as_i64()), (Some(460), Some(760)));
    assert_eq!(r["pagina_lista"], true, "la página conectó el canal: {r}");
    assert_eq!(
        r["puente_ok"], true,
        "la página le habló al asistente por el puente: {r}"
    );
}

#[test]
fn la_version_es_la_del_paquete() {
    let o = Command::new(env!("CARGO_BIN_EXE_miku-rs"))
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        format!("Miku {} (Rust)\n", env!("CARGO_PKG_VERSION"))
    );
}

/// Lo que el comando le dice a la ventana por el entorno (la visita, la pregunta, la compañera, la voz, el chat) es
/// solo para ella: sus hijos (la voz, Claude y lo que Claude corra, las apps que abre) no lo heredan. Aquí sí hay
/// asistente (no es el modo de pruebas), con los modelos y la voz de mentira.
#[test]
fn los_hijos_no_heredan_los_encargos_del_comando() {
    let d = tempfile::tempdir().unwrap();
    let b = d.path();
    let raiz = b.join("raiz");
    std::fs::create_dir_all(raiz.join("web")).unwrap();
    std::fs::create_dir_all(b.join("run")).unwrap();
    std::fs::create_dir_all(b.join("config/vortex")).unwrap();
    std::fs::write(
        b.join("config/vortex/miku.json"),
        r#"{"avatar": false, "ia": "otra", "ia_url": "http://127.0.0.1:9", "ia_modelo": "x"}"#,
    )
    .unwrap();
    std::fs::write(raiz.join("voces.json"), r#"{"base_url": "", "paquetes": {}, "voces": [{"id": "supertonic-f1", "nombre": "F1", "motor": "supertonic", "estilo_voz": "F1"}]}"#).unwrap();
    let manifiesto = b.join("manifiesto.json");
    std::fs::write(
        &manifiesto,
        r#"{"paquetes": {"oido": {"archivos": []}, "voz": {"archivos": []}}}"#,
    )
    .unwrap(); // nada que bajar
    let estilos = b.join("datos/vortex/miku/voz/voice_styles");
    std::fs::create_dir_all(&estilos).unwrap();
    std::fs::write(estilos.join("F1.json"), "{}").unwrap();
    let voz = b.join("miku-voz");
    let anota = b.join("entorno");
    std::fs::write(
        &voz,
        format!(
            "#!/bin/sh\nenv > '{0}.tmp'\nmv '{0}.tmp' '{0}'\nsleep 5\n",
            anota.display()
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&voz, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_miku-rs"));
    c.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", b)
        .env("XDG_CONFIG_HOME", b.join("config"))
        .env("XDG_RUNTIME_DIR", b.join("run"))
        .env("XDG_STATE_HOME", b.join("estado"))
        .env("XDG_DATA_HOME", b.join("datos"))
        .env("TMPDIR", b)
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("VORTEX_MIKU_COLORES", b.join("no-hay.json"))
        .env("VORTEX_MIKU_RAIZ", &raiz)
        .env("VORTEX_MIKU_MANIFIESTO", &manifiesto)
        .env("VORTEX_MIKU_CORAZON", b.join("Miku"))
        .env("VORTEX_MIKU_SALIDA", b.join("sonidos"))
        .env("VORTEX_MIKU_VOZ_BIN", &voz)
        .env("VORTEX_MIKU_VISITA", "Llevas 2 horas.")
        .env("VORTEX_MIKU_PREGUNTA", "")
        .env("VORTEX_MIKU_COMPANERA", "")
        .env("VORTEX_MIKU_CHAT", "0")
        .env("VORTEX_MIKU_VOZ", "supertonic-f1")
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut h = c.spawn().unwrap();
    let fin = Instant::now() + Duration::from_secs(20);
    while !anota.exists() && Instant::now() < fin && matches!(h.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = Command::new("kill").arg(h.id().to_string()).status();
    let fin = Instant::now() + Duration::from_secs(15);
    while matches!(h.try_wait(), Ok(None)) && Instant::now() < fin {
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = h.kill();
    let o = h.wait_with_output().unwrap();
    let entorno = std::fs::read_to_string(&anota)
        .unwrap_or_else(|_| panic!("la voz no arrancó: {}", String::from_utf8_lossy(&o.stderr)));
    for k in ["VISITA", "PREGUNTA", "COMPANERA", "CHAT", "VOZ"] {
        let k = format!("VORTEX_MIKU_{k}=");
        assert!(
            !entorno.lines().any(|l| l.starts_with(&k)),
            "la voz heredó {k}\n{entorno}"
        );
    }
    assert!(
        entorno.contains("VORTEX_MIKU_VOZ_BIN="),
        "lo demás sí pasa:\n{entorno}"
    );
}

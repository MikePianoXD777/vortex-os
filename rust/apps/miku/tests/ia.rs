//! Las pruebas de `apps/miku/pruebas/ia.py`: el cerebro con cualquier IA (`cerebro_abierto` e `ia`), sin
//! internet ni GPU. Una IA falsa compatible con OpenAI (contesta en flujo y, la primera vez, pide una
//! herramienta), un MCP falso y un Ollama falso.

mod comun;

use comun::*;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use vortex_miku::cerebro_abierto::CerebroAbierto;
use vortex_miku::config::Config;
use vortex_miku::eventos::{Cerebro, Evento, Recolector};
use vortex_miku::ia::{self, Ia};
use vortex_miku::rutas::Rutas;

struct Mundo {
    _d: tempfile::TempDir,
    rutas: Rutas,
    srv: Servidor,
    estado: Arc<Mutex<(bool, u16)>>, // (modelo bajado, código de error)
    cargas: Arc<Mutex<Vec<Value>>>,
}

fn mundo() -> Mundo {
    let d = tempfile::tempdir().unwrap();
    let rutas = Rutas::en(d.path());
    std::fs::create_dir_all(&rutas.config_dir).unwrap();
    let estado = Arc::new(Mutex::new((false, 200u16)));
    let cargas = Arc::new(Mutex::new(vec![]));
    let (e2, c2) = (estado.clone(), cargas.clone());
    let srv = servidor(move |p| {
        let (bajado, codigo) = *e2.lock().unwrap();
        match (p.metodo.as_str(), p.ruta.as_str()) {
            ("GET", "/api/version") => json(json!({"version": "0.0.0"})),
            (_, "/api/show") if bajado => json(json!({})),
            (_, "/api/show") => (404, "application/json", b"{}".to_vec()),
            (_, "/api/generate") => {
                c2.lock().unwrap().push(p.json());
                json(json!({"done": true}))
            }
            (_, "/api/pull") => {
                e2.lock().unwrap().0 = true;
                let mut c = String::new();
                for hecho in [0, 500, 1000] {
                    c += &format!(
                        "{}\n",
                        json!({"status": "pulling", "digest": "sha256:a", "total": 1000, "completed": hecho})
                    );
                }
                c += "{\"status\": \"success\"}\n";
                (200, "application/x-ndjson", c.into_bytes())
            }
            _ => {
                if codigo != 200 {
                    return (
                        codigo,
                        "application/json",
                        json!({"error": {"message": "no"}}).to_string().into_bytes(),
                    );
                }
                let d = p.json();
                if d["stream"] != json!(true) {
                    // mejores momentos: una respuesta entera
                    let t =
                        r#"{"momentos": [{"candidato": 2, "titulo": "La remontada", "por_que": "gritos"}]}"#;
                    return json(json!({"choices": [{"message": {"role": "assistant", "content": t}}]}));
                }
                let ultimo = d["messages"].as_array().unwrap().last().unwrap().clone();
                if ultimo["role"] == "user" && ultimo["content"] == "mira mi pantalla" {
                    sse(&[
                        json!({"content": "Déjame ver. "}),
                        json!({"tool_calls": [{"index": 0, "id": "c1", "function": {"name": "prueba__eco", "arguments": "{\"texto\":"}}]}),
                        json!({"tool_calls": [{"index": 0, "function": {"arguments": " \"hola\"}"}}]}),
                    ])
                } else {
                    sse(&[json!({"content": "Ya vi. "}), json!({"content": "Todo bien."})])
                }
            }
        }
    });
    Mundo {
        _d: d,
        rutas,
        srv,
        estado,
        cargas,
    }
}

fn nueva_ia(m: &Mundo) -> Arc<Ia> {
    let mut ia = Ia::nueva(m.rutas.clone());
    ia.ollama = m.srv.url.clone();
    ia.llavero = false; // sin tocar el llavero de nadie
    Arc::new(ia)
}

fn cfg(m: &Mundo, ia_id: &str, modelo: &str) -> Config {
    Config {
        ia: ia_id.into(),
        ia_url: format!("{}/v1", m.srv.url),
        ia_modelo: modelo.into(),
        ..Config::default()
    }
}

fn cerebro(m: &Mundo, c: &Config) -> (CerebroAbierto, Recolector) {
    let r = Recolector::default();
    let mcp = m.rutas.config_dir.join("mcp_falso.py");
    std::fs::write(&mcp, MCP_FALSO).unwrap();
    let srvs = vec![(
        "prueba".to_string(),
        vec![
            "python3".to_string(),
            "-I".into(),
            mcp.to_string_lossy().into_owned(),
        ],
        vec![],
    )];
    (
        CerebroAbierto::nuevo(&m.rutas, nueva_ia(m), false, r.al_evento(), c, Some(srvs)),
        r,
    )
}

#[test]
fn configuracion_y_proveedores() {
    let m = mundo();
    let ia = nueva_ia(&m);
    let c = Config {
        ia: "gemini".into(),
        ia_modelo: "otro-modelo".into(),
        ..Config::default()
    };
    assert_eq!(ia.elegido(&c).modelo, "otro-modelo");
    let c = Config {
        ia: "inventada".into(),
        ..Config::default()
    };
    assert_eq!(ia.elegido(&c).id, "claude");
    let local = ia.elegido(&Config {
        ia: "local".into(),
        ..Config::default()
    });
    assert_eq!(local.extra["reasoning_effort"], "none");
    assert_eq!(
        (local.extra["temperature"].as_f64(), local.extra["top_p"].as_f64()),
        (Some(0.7), Some(0.8))
    );
    assert_eq!(local.url, format!("{}/v1", m.srv.url));
    assert_eq!(local.modelo, ia::MODELO_LOCAL);
    assert!(vortex_miku::cerebro_abierto::hoy().starts_with("\n\nHoy es "));
}

#[test]
fn clave_en_archivo_0600() {
    use std::os::unix::fs::PermissionsExt;
    let m = mundo();
    let ia = nueva_ia(&m);
    let donde = ia.guardar_clave("gemini", "clave-secreta").unwrap();
    assert!(donde.ends_with("ia-gemini.clave"));
    assert_eq!(
        std::fs::metadata(ia.archivo_clave("gemini"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_eq!(ia.leer_clave("gemini"), "clave-secreta");
    ia.guardar_clave("gemini", "\x1b[200~AIza-clave_1\x1b[201~\n")
        .unwrap();
    assert_eq!(
        ia.leer_clave("gemini"),
        "AIza-clave_1",
        "se quita el pegado entre corchetes"
    );
    std::fs::write(ia.archivo_clave("gemini"), "[200~AIza-vieja [201~\n").unwrap();
    assert_eq!(ia.leer_clave("gemini"), "AIza-vieja");
    ia.guardar_clave("gemini", "clave-secreta").unwrap();
    assert!(
        !std::fs::read_to_string(&m.rutas.config)
            .unwrap_or_default()
            .contains("clave-secreta"),
        "no va en miku.json"
    );
    ia.borrar_clave("gemini");
    assert_eq!(ia.leer_clave("gemini"), "");
}

#[test]
fn conversacion_con_herramienta_e_imagen() {
    let m = mundo();
    let (c, r) = cerebro(&m, &cfg(&m, "otra", "falso"));
    c.preguntar("mira mi pantalla", 1);
    let ev = r.eventos();
    assert_eq!(ev.first().unwrap().1, Evento::Inicio);
    assert!(matches!(ev.last().unwrap().1, Evento::Listo(_)), "{ev:?}");
    assert!(ev.contains(&(1, Evento::Herramienta("mcp__prueba__eco".into()))));
    assert_eq!(r.texto(), "Déjame ver. Ya vi. Todo bien.");
    let pedidos = m.srv.pedidos.lock().unwrap();
    let ultimo = pedidos
        .iter()
        .rev()
        .find(|p| p.ruta == "/v1/chat/completions")
        .unwrap()
        .json();
    let msgs = ultimo["messages"].as_array().unwrap();
    let tool = msgs.iter().find(|x| x["role"] == "tool").unwrap();
    assert_eq!(
        (tool["content"].as_str(), tool["tool_call_id"].as_str()),
        (Some("eco: hola"), Some("c1"))
    );
    let imagen = &msgs.last().unwrap()["content"];
    assert_eq!(imagen[1]["image_url"]["url"], "data:image/jpeg;base64,aGVsbG8=");
    assert_eq!(ultimo["model"], "falso");
    assert_eq!(ultimo["tools"][0]["function"]["name"], "prueba__eco");
    let auth = pedidos
        .iter()
        .rev()
        .find(|p| p.ruta == "/v1/chat/completions")
        .unwrap()
        .cabecera("authorization");
    assert!(auth.is_none(), "sin clave guardada no manda Authorization");
    drop(pedidos);

    // Memoria: recuerda la pregunta, pero guarda la captura como texto.
    c.preguntar("¿y ahora?", 2);
    let pedidos = m.srv.pedidos.lock().unwrap();
    let msgs = pedidos
        .iter()
        .rev()
        .find(|p| p.ruta == "/v1/chat/completions")
        .unwrap()
        .json()["messages"]
        .clone();
    let msgs = msgs.as_array().unwrap();
    assert!(msgs.iter().any(|x| x["content"] == "mira mi pantalla"));
    assert!(
        !msgs.iter().any(|x| x["content"].is_array()),
        "el historial no guarda la imagen"
    );
    drop(pedidos);
    c.olvidar();
    assert!(c.historial.lock().unwrap().is_empty());
}

#[test]
fn errores_en_espanol() {
    let m = mundo();
    for (codigo, clave) in [(401u16, "clave"), (429, "cuota"), (503, "saturado")] {
        m.estado.lock().unwrap().1 = codigo;
        let (c, r) = cerebro(&m, &cfg(&m, "otra", "falso"));
        c.preguntar("hola", 3);
        let err = r.eventos().into_iter().find_map(|(_, e)| {
            if let Evento::Error { clave, mensaje } = e {
                Some((clave, mensaje))
            } else {
                None
            }
        });
        assert_eq!(
            err.as_ref().map(|e| e.0.as_str()),
            Some(clave),
            "{codigo}: {err:?}"
        );
    }
    m.estado.lock().unwrap().1 = 200;
    // Gemini sin clave pide la clave antes de preguntar (VORTEX_MIKU_IA_CLAVE no está puesta).
    let (c, _) = cerebro(
        &m,
        &Config {
            ia: "gemini".into(),
            ..Config::default()
        },
    );
    assert_eq!(c.comprobar().0, "clave");
    let e = ia::explicar(
        &ia::proveedor_base("gemini", ""),
        400,
        r#"[{"error": {"code": 400, "message": "API key not valid. Please pass a valid API key."}}]"#,
    );
    assert!(e.clave == "clave" && e.mensaje.contains("vortex-miku ia clave"));
    // Sin conexión → «internet».
    let (c, r) = cerebro(
        &m,
        &Config {
            ia: "otra".into(),
            ia_url: "http://127.0.0.1:9/v1".into(),
            ia_modelo: "x".into(),
            ..Config::default()
        },
    );
    c.preguntar("hola", 4);
    assert!(
        r.eventos()
            .iter()
            .any(|(_, e)| matches!(e, Evento::Error { clave, .. } if clave == "internet")),
        "{:?}",
        r.eventos()
    );
}

#[test]
fn ia_local_con_ollama_falso() {
    let m = mundo();
    let ia = nueva_ia(&m);
    // Un «ollama» de mentira en un PATH solo nuestro: `ollama_instalado` lo ve; no arranca nada porque el
    // servidor falso ya contesta.
    let local = ia.elegido(&Config {
        ia: "local".into(),
        ..Config::default()
    });
    if ia.ollama_instalado() {
        assert_eq!(ia.comprobar(&local).0, "modelo", "sin el modelo pide bajarlo");
    }
    let avance = Mutex::new(vec![]);
    ia.bajar_modelo(
        &local.modelo,
        &|_, f| avance.lock().unwrap().push(f),
        &AtomicBool::new(false),
    )
    .unwrap();
    let a = avance.lock().unwrap().clone();
    assert_eq!(a.last(), Some(&1.0), "{a:?}");
    assert!(a.contains(&0.5));
    assert!(ia.modelo_local_listo(&local.modelo));
    if ia.ollama_instalado() {
        assert_eq!(ia.comprobar(&local), ("ok".to_string(), String::new()));
    }
    assert!(
        m.cargas.lock().unwrap().is_empty(),
        "comprobar no sube el modelo a la GPU"
    );
    ia.precargar(&local.modelo);
    for _ in 0..60 {
        if !m.cargas.lock().unwrap().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if ia.ollama_instalado() {
        assert_eq!(
            m.cargas.lock().unwrap()[0],
            json!({"model": ia::MODELO_LOCAL, "keep_alive": "10m"})
        );
        ia.precargar(&local.modelo);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(
            m.cargas.lock().unwrap().len(),
            1,
            "precargar otra vez enseguida no repite"
        );
    }
    ia.soltar(&local.modelo);
    assert_eq!(
        *m.cargas.lock().unwrap().last().unwrap(),
        json!({"model": ia::MODELO_LOCAL, "keep_alive": 0})
    );
    // Cancelar la descarga.
    m.estado.lock().unwrap().0 = false;
    let e = ia
        .bajar_modelo(&local.modelo, &|_, _| {}, &AtomicBool::new(true))
        .unwrap_err();
    assert_eq!(e.clave, "cancelado");
}

#[test]
fn respuesta_entera_para_momentos() {
    let m = mundo();
    let ia = nueva_ia(&m);
    let p = ia.elegido(&cfg(&m, "otra", "falso"));
    let t = ia
        .completar(&p, &json!([{"role": "user", "content": "elige"}]), 30)
        .unwrap();
    assert!(t.contains("La remontada"));
}

/// Cómo se corta (o no) la respuesta después de que ya llegó «La capital de ».
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fin {
    /// La conexión se cae a la mitad de una respuesta en trozos (chunked).
    TrozoAMedias,
    /// Se cierra sin el trozo final.
    SinTrozoFinal,
    /// Promete más bytes de los que manda.
    FaltanBytes,
    /// Cierre limpio, sin «[DONE]» ni `finish_reason`: para HTTP está entera.
    CierreLimpio,
    /// Se corta cuando la IA estaba pidiendo una herramienta.
    HerramientaAMedias,
    ConDone,
    ConFinishReason,
}

/// Un servidor que habla HTTP a mano (el de `comun` siempre cierra limpio) y contesta también lo de Ollama.
fn servidor_que_corta(fin: Fin) -> String {
    use std::io::{BufRead, BufReader, Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut primera, mut largo) = (String::new(), 0usize);
            r.read_line(&mut primera).unwrap();
            loop {
                let mut c = String::new();
                if r.read_line(&mut c).unwrap_or(0) == 0 || c.trim().is_empty() {
                    break;
                }
                if let Some(n) = c.to_lowercase().strip_prefix("content-length:") {
                    largo = n.trim().parse().unwrap();
                }
            }
            r.read_exact(&mut vec![0u8; largo]).unwrap();
            let linea = |v: Value| format!("data: {}\n\n", json!({"choices": [v]}));
            let texto = linea(json!({"delta": {"content": "La capital de "}}));
            let resto = linea(json!({"delta": {"content": "Japón es Tokio."}}));
            let trozos = "Transfer-Encoding: chunked";
            let trozo = |t: &str| format!("{:x}\r\n{t}\r\n", t.len());
            let (cabecera, cuerpo) = if !primera.contains("/chat/completions") {
                ("Connection: close", "{}".to_string())
            } else {
                match fin {
                    Fin::TrozoAMedias => (trozos, trozo(&texto) + "ff\r\ndata: {\"cho"),
                    Fin::SinTrozoFinal => (trozos, trozo(&texto)),
                    Fin::FaltanBytes => ("Content-Length: 9999", texto),
                    Fin::CierreLimpio => ("Connection: close", texto),
                    Fin::HerramientaAMedias => (
                        trozos,
                        trozo(&linea(
                            json!({"delta": {"tool_calls": [{"index": 0, "id": "c1", "function": {"name": "prueba__eco", "arguments": "{}"}}]}}),
                        )),
                    ),
                    Fin::ConDone => ("Connection: close", texto + &resto + "data: [DONE]\n\n"),
                    Fin::ConFinishReason => (
                        "Connection: close",
                        texto + &resto + &linea(json!({"delta": {}, "finish_reason": "stop"})),
                    ),
                }
            };
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n{cabecera}\r\n\r\n{cuerpo}"
            );
        }
    });
    url
}

/// Una respuesta cortada se dice («Se cortó la respuesta de…») y no se guarda como si estuviera entera, con cada
/// proveedor que no es Claude. Se corre a sí misma con una clave y un `ollama` de mentira en el entorno.
#[test]
fn una_respuesta_cortada_no_pasa_por_completa() {
    if std::env::var_os("PRUEBA_CORTE_DENTRO").is_none() {
        let d = tempfile::tempdir().unwrap();
        let ollama = d.path().join("ollama");
        std::fs::write(&ollama, "#!/bin/sh\nexit 0\n").unwrap();
        vortex_miku::sistema::permisos(&ollama, 0o755).unwrap();
        let path = format!("{}:{}", d.path().display(), std::env::var("PATH").unwrap());
        let o = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "una_respuesta_cortada_no_pasa_por_completa",
                "--nocapture",
            ])
            .env("PRUEBA_CORTE_DENTRO", "1")
            .env("VORTEX_MIKU_IA_CLAVE", "de-mentira")
            .env("PATH", path)
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        return;
    }
    let mut mal = vec![];
    for (id, nombre) in [
        ("local", "IA local"),
        ("gemini", "Gemini"),
        ("openai", "ChatGPT"),
        ("otra", "tu IA"),
    ] {
        for fin in [
            Fin::TrozoAMedias,
            Fin::SinTrozoFinal,
            Fin::FaltanBytes,
            Fin::CierreLimpio,
            Fin::HerramientaAMedias,
            Fin::ConDone,
            Fin::ConFinishReason,
        ] {
            let mut m = mundo();
            m.srv.url = servidor_que_corta(fin);
            let (mut c, r) = cerebro(&m, &cfg(&m, id, "falso"));
            c.proveedor.url = format!("{}/v1", m.srv.url); // Gemini y ChatGPT traen la suya fija
            c.preguntar("¿cuál es la capital de Japón?", 1);
            let ev = r.eventos();
            let ultimo = ev.last().unwrap().1.clone();
            let entera = matches!(fin, Fin::ConDone | Fin::ConFinishReason);
            // Con «otra» no se sabe si su servidor manda «[DONE]»: un cierre limpio se da por bueno, como en Python.
            let esperado = if entera {
                Evento::Listo("La capital de Japón es Tokio.".into())
            } else if id == "otra" && fin == Fin::CierreLimpio {
                Evento::Listo("La capital de ".into())
            } else {
                Evento::Error {
                    clave: "internet".into(),
                    mensaje: format!("Se cortó la respuesta de {nombre}."),
                }
            };
            let guardada = !c.historial.lock().unwrap().is_empty();
            let corrio = ev.iter().any(|(_, e)| matches!(e, Evento::Herramienta(_)));
            if ultimo != esperado || guardada != matches!(esperado, Evento::Listo(_)) || corrio {
                mal.push(format!(
                    "{id} {fin:?}: {ultimo:?}, guardada={guardada}, herramienta={corrio}"
                ));
            }
        }
    }
    assert!(mal.is_empty(), "{}", mal.join("\n"));
}

/// Si la IA se queda callada a media respuesta, curl se rinde a los segundos pedidos y eso cuenta como corte.
#[test]
fn quedarse_callada_a_media_respuesta_es_un_corte() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let _ = std::io::Write::write_all(
            &mut s,
            b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\ndata: hola\n",
        );
        std::thread::sleep(std::time::Duration::from_secs(20));
    });
    let mut r = vortex_miku::http::pedir("GET", &url, &[], None, 1).unwrap();
    assert_eq!(r.linea().as_deref(), Some(&b"data: hola"[..]));
    assert_eq!(r.linea(), None);
    assert_eq!(r.fallo(), Some(28), "tiempo sin recibir nada");
}

/// Algo que no es Ollama en su puerto (una página, otro servicio) no cuenta como Ollama ni como modelo bajado.
#[test]
fn una_respuesta_de_ollama_que_no_es_json_no_vale() {
    let mut m = mundo();
    m.srv = servidor(|_| (200, "text/html", b"<html>hola</html>".to_vec()));
    let ia = nueva_ia(&m);
    assert!(!ia.ollama_corriendo());
    assert!(!ia.modelo_local_listo("falso"));
}

/// Se cae la conexión a media descarga: es el internet, no Ollama. Un cierre limpio sin «success» sí es «a medias».
#[test]
fn la_descarga_cortada_dice_que_fue_el_internet() {
    use std::io::{BufRead, BufReader, Read, Write};
    for (cabecera, clave, dice) in [
        (
            "Content-Length: 9999",
            "internet",
            "Se cortó la descarga de la IA local (",
        ),
        (
            "Connection: close",
            "otro",
            "La descarga de la IA local terminó a medias.",
        ),
    ] {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut largo = 0usize;
                loop {
                    let mut c = String::new();
                    if r.read_line(&mut c).unwrap_or(0) == 0 || c.trim().is_empty() {
                        break;
                    }
                    if let Some(n) = c.to_lowercase().strip_prefix("content-length:") {
                        largo = n.trim().parse().unwrap();
                    }
                }
                let mut b = vec![0u8; largo];
                r.read_exact(&mut b).unwrap();
                let _ = if largo == 0 {
                    write!(s, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{{}}")
                } else {
                    write!(
                        s,
                        "HTTP/1.1 200 OK\r\n{cabecera}\r\n\r\n{{\"status\":\"pulling\"}}\n"
                    )
                };
            }
        });
        let mut m = mundo();
        m.srv.url = url;
        let e = nueva_ia(&m)
            .bajar_modelo("falso", &|_, _| {}, &AtomicBool::new(false))
            .unwrap_err();
        assert_eq!(e.clave, clave, "{e}");
        assert!(e.mensaje.starts_with(dice), "{e}");
        if clave == "internet" {
            assert!(e.mensaje.contains("Mira tu internet"), "{e}");
        }
    }
}

#[test]
fn la_clave_pegada_pierde_lo_que_no_se_ve() {
    assert_eq!(
        ia::limpiar_clave("\u{feff}\x1b[200~sk-\u{200b}ab\u{2060}c\u{ad} 1\n\x1b[201~"),
        "sk-abc1"
    );
}

/// Con systemctl colgado, Miku levanta su propio `ollama serve`, en su sesión aparte, y al cerrar lo despide con
/// SIGTERM (así Ollama suelta la GPU); si no hace caso, a la fuerza.
#[test]
fn el_ollama_propio_se_cierra_con_calma_y_luego_a_la_fuerza() {
    const DENTRO: &str = "PRUEBA_OLLAMA_DENTRO";
    let Some(d) = std::env::var_os(DENTRO).map(std::path::PathBuf::from) else {
        for terco in [false, true] {
            let d = tempfile::tempdir().unwrap();
            let poner = |n: &str, cuerpo: String| {
                std::fs::write(d.path().join(n), format!("#!/bin/sh\n{cuerpo}\n")).unwrap();
                vortex_miku::sistema::permisos(&d.path().join(n), 0o755).unwrap();
            };
            poner("systemctl", "exec sleep 60".into());
            let al_term = if terco {
                "true".to_string()
            } else {
                format!("touch '{}/despedido'; exit 0", d.path().display())
            };
            poner(
                "ollama",
                format!(
                    "trap \"{al_term}\" TERM\necho $$ > '{}/pid'\nwhile :; do sleep 0.1; done",
                    d.path().display()
                ),
            );
            let o = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "el_ollama_propio_se_cierra_con_calma_y_luego_a_la_fuerza",
                    "--nocapture",
                ])
                .env(DENTRO, d.path())
                .env("VORTEX_MIKU_LIMITE_MAX", "1")
                .env(
                    "PATH",
                    format!("{}:{}", d.path().display(), std::env::var("PATH").unwrap()),
                )
                .output()
                .unwrap();
            assert!(
                o.status.success(),
                "terco={terco}: {}\n{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            );
            assert_eq!(d.path().join("despedido").exists(), !terco, "SIGTERM primero");
        }
        return;
    };
    let mut m = mundo();
    m.srv.url = "http://127.0.0.1:9".into();
    let ia = nueva_ia(&m);
    let t0 = std::time::Instant::now();
    assert!(
        !ia.arrancar_ollama(std::time::Duration::from_secs(2)),
        "el falso no contesta"
    );
    assert!(t0.elapsed().as_secs() < 20, "systemctl colgó a Miku");
    let pid: u32 = std::fs::read_to_string(d.join("pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let sesion = stat
        .rsplit(')')
        .next()
        .unwrap()
        .split_whitespace()
        .nth(3)
        .unwrap();
    assert_eq!(sesion, pid.to_string(), "va en su propia sesión");
    ia.parar_ollama_propio();
    assert!(!vortex_miku::sistema::existe(pid), "no queda corriendo");
}

#[test]
fn la_clave_llega_pero_no_va_en_los_argumentos_de_curl() {
    use std::io::{Read, Write};
    let m = mundo();
    // Un servidor que, antes de contestar, mira con qué argumentos corre el curl que le habla.
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}/v1", l.local_addr().unwrap().port());
    let hilo = std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        let mut pedido = Vec::new();
        let mut b = [0u8; 4096];
        while !pedido.windows(5).any(|w| w == b"hola!") {
            let n = c.read(&mut b).unwrap();
            assert!(n > 0);
            pedido.extend_from_slice(&b[..n]);
        }
        let puerto = c.local_addr().unwrap().port().to_string();
        let args: String = std::fs::read_dir("/proc")
            .unwrap()
            .flatten()
            .filter_map(|e| std::fs::read(e.path().join("cmdline")).ok())
            .map(|a| String::from_utf8_lossy(&a).into_owned())
            .filter(|a| a.starts_with("curl\0") && a.contains(&puerto))
            .collect();
        let cuerpo = "Incorrect key: sk-secreta-123456";
        let _ = write!(
            c,
            "HTTP/1.1 418 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{cuerpo}",
            cuerpo.len()
        );
        (String::from_utf8_lossy(&pedido).into_owned(), args)
    });
    let ia = Ia::nueva(m.rutas.clone());
    let mut p = ia::proveedor_base("otra", "");
    p.url = url;
    p.modelo = "x".into();
    let mut ia = ia;
    ia.llavero = false;
    ia.guardar_clave("otra", "sk-secreta-123456").unwrap();
    let e = ia
        .completar(&p, &serde_json::json!([{"role": "user", "content": "hola!"}]), 10)
        .unwrap_err();
    let (pedido, args) = hilo.join().unwrap();
    assert!(
        pedido.contains("Authorization: Bearer sk-secreta-123456"),
        "{pedido}"
    );
    assert!(args.contains("curl"), "no encontré el curl");
    assert!(!args.contains("sk-secreta"), "la clave se ve en ps: {args}");
    assert!(!e.mensaje.contains("sk-secreta"), "{e}");
}

#[test]
fn la_ia_local_que_no_cabe_lo_dice() {
    let p = ia::proveedor_base("local", "http://127.0.0.1:1");
    let e = ia::explicar(
        &p,
        500,
        r#"{"error":{"message":"model requires more system memory (9 GiB) than is available"}}"#,
    );
    assert_eq!(e.clave, "memoria");
    assert!(e.mensaje.contains("No me cabe"), "{e}");
    assert!(!ia::explicar(&p, 500, "raro").mensaje.contains("mucha gente"));
}

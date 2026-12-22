//! Los modelos en la nube con tu propia llave: guardar proveedores y llaves (permisos 600, nunca en
//! `nube.json`), los nombres del chat, y platicar en los dos formatos (OpenAI y Anthropic) contra una API de
//! mentira en 127.0.0.1. No se habla con ninguna API de verdad ni se usa ninguna llave real.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use vortex_local_ai::http::{Cancelar, Destino, ErrHttp, Respuesta};
use vortex_local_ai::nube::{self, Destinatario, Formato, Nube, Proveedor};

const LLAVE: &str = "sk-prueba-1234567890";

/// Lo que llegó al servidor: (método y ruta, encabezados en minúsculas, cuerpo).
type Pedido = (String, Vec<(String, String)>, Value);

struct ApiFalsa {
    url: String,
    pedidos: Arc<Mutex<Vec<Pedido>>>,
}

fn enviar(c: &mut TcpStream, codigo: u16, cuerpo: &str) {
    let _ = write!(
        c,
        "HTTP/1.1 {codigo} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{cuerpo}",
        cuerpo.len()
    );
}

/// Un evento SSE por trozo «chunked», como mandan las APIs de verdad.
fn sse(c: &mut TcpStream, lineas: &[String], pausa: Duration) {
    let _ = write!(
        c,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n"
    );
    for l in lineas {
        let t = format!("{l}\n\n");
        if write!(c, "{:x}\r\n{t}\r\n", t.len()).is_err() || c.flush().is_err() {
            return;
        }
        std::thread::sleep(pausa);
    }
    let _ = write!(c, "0\r\n\r\n");
}

fn atender(mut c: TcpStream, pedidos: &Mutex<Vec<Pedido>>) {
    let mut r = BufReader::new(c.try_clone().unwrap());
    let mut primera = String::new();
    if r.read_line(&mut primera).unwrap_or(0) == 0 {
        return;
    }
    let mut encabezados = Vec::new();
    let mut largo = 0;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            let (k, v) = (k.trim().to_lowercase(), v.trim().to_string());
            if k == "content-length" {
                largo = v.parse().unwrap_or(0);
            }
            encabezados.push((k, v));
        }
    }
    let mut cuerpo = vec![0; largo];
    let _ = r.read_exact(&mut cuerpo);
    let datos: Value = serde_json::from_slice(&cuerpo).unwrap_or(Value::Null);
    let mut p = primera.split_whitespace();
    let linea = format!("{} {}", p.next().unwrap_or(""), p.next().unwrap_or(""));
    pedidos
        .lock()
        .unwrap()
        .push((linea.clone(), encabezados.clone(), datos.clone()));
    let enc = |k: &str| {
        encabezados
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    };
    let autorizado = enc("authorization") == format!("Bearer {LLAVE}") || enc("x-api-key") == LLAVE;
    if !autorizado {
        // Como algunas APIs de verdad: repite la llave que le mandaste.
        let mala = enc("authorization").trim_start_matches("Bearer ").to_string() + enc("x-api-key");
        let e = json!({"error": {"message": format!("Incorrect API key provided: {mala}")}});
        return enviar(&mut c, 401, &e.to_string());
    }
    let modelo = datos["model"].as_str().unwrap_or("");
    match linea.as_str() {
        "GET /v1/models" | "GET /v1/models?limit=1000" => {
            let lista = json!({"data": [
                {"id": "modelo-b"}, {"id": "models/modelo-a"}, {"id": "text-embedding-3-small"},
                {"id": "whisper-1"},
            ]});
            enviar(&mut c, 200, &lista.to_string());
        }
        "POST /v1/chat/completions" if modelo == "no-existe" => {
            enviar(
                &mut c,
                404,
                r#"{"error": {"message": "The model does not exist"}}"#,
            );
        }
        "POST /v1/chat/completions" if modelo == "cortado" => {
            // Se cae a media respuesta: ni finish_reason ni [DONE].
            sse(
                &mut c,
                &[format!(
                    "data: {}",
                    json!({"choices": [{"delta": {"content": "Mitad"}}]})
                )],
                Duration::ZERO,
            );
        }
        "POST /v1/chat/completions" if modelo == "byte-a-byte" => {
            // Un trozo por byte: las eñes y los emojis llegan partidos. Sin [DONE], pero con finish_reason.
            let cuerpo = format!(
                "\r\ndata:\r\n\r\ndata: {}\r\n\r\n",
                json!({"choices": [{"delta": {"content": "ñandú 🙌"}, "finish_reason": "stop"}]})
            );
            let _ = write!(c, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
            for b in cuerpo.bytes() {
                let _ = c.write_all(b"1\r\n");
                let _ = c.write_all(&[b]);
                let _ = c.write_all(b"\r\n");
                let _ = c.flush();
            }
            let _ = write!(c, "0\r\n\r\n");
        }
        "POST /v1/chat/completions" if modelo == "filtrado" => {
            let l = format!(
                "data: {}",
                json!({"choices": [{"delta": {}, "finish_reason": "content_filter"}]})
            );
            sse(&mut c, &[l, "data: [DONE]".into()], Duration::ZERO);
        }
        "POST /v1/chat/completions" if modelo == "gemini-llave" => {
            enviar(
                &mut c,
                400,
                r#"[{"error": {"code": 400, "message": "API key not valid. Please pass a valid API key.", "status": "INVALID_ARGUMENT"}}]"#,
            );
        }
        "POST /v1/messages" if modelo == "saturado" => {
            let ev = |tipo: &str, d: Value| format!("event: {tipo}\ndata: {d}");
            let lineas = vec![
                ev(
                    "content_block_delta",
                    json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "Ho"}}),
                ),
                ev("ping", json!({"type": "ping"})),
                ev(
                    "error",
                    json!({"type": "error", "error": {"type": "overloaded_error", "message": "Overloaded"}}),
                ),
            ];
            sse(&mut c, &lineas, Duration::ZERO);
        }
        "POST /v1/chat/completions" if modelo == "lento" => {
            let lineas: Vec<String> = (0..200)
                .map(|i| {
                    format!(
                        "data: {}",
                        json!({"choices": [{"delta": {"content": format!("t{i} ")}}]})
                    )
                })
                .collect();
            sse(&mut c, &lineas, Duration::from_millis(30));
        }
        "POST /v1/chat/completions" => {
            let trozo = |d: Value| format!("data: {}", json!({"choices": [{"delta": d}]}));
            let lineas = vec![
                ": comentario de keep-alive".to_string(),
                trozo(json!({"role": "assistant", "reasoning_content": "pienso "})),
                trozo(json!({"content": "<think>y repienso</think>"})),
                trozo(json!({"content": "Hola, "})),
                trozo(json!({"content": "Mike."})),
                format!(
                    "data: {}",
                    json!({"choices": [], "usage": {"completion_tokens": 7}})
                ),
                "data: [DONE]".to_string(),
            ];
            sse(&mut c, &lineas, Duration::ZERO);
        }
        "POST /v1/messages" => {
            let ev = |tipo: &str, d: Value| format!("event: {tipo}\ndata: {d}");
            let lineas = vec![
                ev(
                    "message_start",
                    json!({"type": "message_start", "message": {"id": "m"}}),
                ),
                ev(
                    "content_block_delta",
                    json!({"type": "content_block_delta", "delta": {"type": "thinking_delta", "thinking": "mmm"}}),
                ),
                ev(
                    "content_block_delta",
                    json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "Qué onda"}}),
                ),
                ev(
                    "content_block_delta",
                    json!({"type": "content_block_delta", "delta": {"type": "text_delta", "text": ", wey."}}),
                ),
                ev(
                    "message_delta",
                    json!({"type": "message_delta", "usage": {"output_tokens": 4}}),
                ),
                ev("message_stop", json!({"type": "message_stop"})),
            ];
            sse(&mut c, &lineas, Duration::ZERO);
        }
        _ => enviar(&mut c, 404, r#"{"error": "no hay"}"#),
    }
}

impl ApiFalsa {
    fn new() -> ApiFalsa {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/v1", l.local_addr().unwrap().port());
        let pedidos: Arc<Mutex<Vec<Pedido>>> = Arc::default();
        let p = pedidos.clone();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let p = p.clone();
                std::thread::spawn(move || atender(c, &p));
            }
        });
        ApiFalsa { url, pedidos }
    }

    fn proveedor(&self, nombre: &str, formato: Formato) -> Proveedor {
        Proveedor {
            nombre: nombre.into(),
            formato,
            url: self.url.clone(),
            modelos: vec!["modelo-a".into()],
        }
    }

    fn destinatario(&self, formato: Formato, modelo: &str, llave: Option<&str>) -> Destinatario {
        Destinatario {
            proveedor: self.proveedor("Falsa", formato),
            llave: llave.map(str::to_string),
            modelo: modelo.into(),
        }
    }

    fn ultimo(&self) -> Pedido {
        self.pedidos.lock().unwrap().last().cloned().unwrap()
    }
}

fn encabezado<'a>(p: &'a Pedido, k: &str) -> &'a str {
    p.1.iter()
        .find(|(n, _)| n == k)
        .map(|(_, v)| v.as_str())
        .unwrap_or("")
}

#[test]
fn guarda_las_llaves_aparte_y_con_permisos_600() {
    let t = tempfile::tempdir().unwrap();
    let mut n = Nube::new(t.path());
    assert!(n.proveedores().is_empty());
    let p = Proveedor {
        nombre: "  Open·Router ".into(),
        formato: Formato::OpenAI,
        url: "https://openrouter.ai/api/v1/".into(),
        modelos: vec!["a:free".into(), " a:free ".into(), "".into(), "b".into()],
    };
    n.guardar("", p, Some(&format!("  {LLAVE}\n"))).unwrap();
    let llaves = t.path().join("llaves.json");
    assert_eq!(
        std::fs::metadata(&llaves).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let publico = std::fs::read_to_string(t.path().join("nube.json")).unwrap();
    assert!(!publico.contains(LLAVE), "la llave no va en nube.json");
    assert!(std::fs::read_to_string(&llaves).unwrap().contains(LLAVE));

    // Se vuelve a leer igual (nombre limpio, sin «/» al final, modelos sin repetir).
    let mut n = Nube::new(t.path());
    let p = n.proveedor("Open-Router").unwrap().clone();
    assert_eq!(p.url, "https://openrouter.ai/api/v1");
    assert_eq!(p.modelos, vec!["a:free", "b"]);
    assert_eq!(n.llave("Open-Router"), Some(LLAVE));
    assert_eq!(
        n.nombres_modelos(),
        vec!["Open-Router · a:free", "Open-Router · b"]
    );
    let d = n.resolver("Open-Router · b").unwrap();
    assert_eq!((d.modelo.as_str(), d.llave.as_deref()), ("b", Some(LLAVE)));
    assert!(n.resolver("llama3.2:3b").is_none());

    // Editar sin volver a pegar la llave la deja; cambiar el nombre se la lleva.
    let mut q = p.clone();
    q.nombre = "OR".into();
    n.guardar("Open-Router", q, Some("")).unwrap();
    assert_eq!(n.llave("OR"), Some(LLAVE));
    assert!(n.llave("Open-Router").is_none());
    assert_eq!(n.proveedores().len(), 1);

    // Si alguien abre los permisos, se cierran al leer.
    std::fs::set_permissions(&llaves, std::fs::Permissions::from_mode(0o644)).unwrap();
    let mut n = Nube::new(t.path());
    assert_eq!(
        std::fs::metadata(&llaves).unwrap().permissions().mode() & 0o777,
        0o600
    );

    // Cambiar de sitio sin pegar la llave no se la lleva.
    let mut otro = n.proveedor("OR").unwrap().clone();
    otro.url = "https://otro-sitio.mx/v1".into();
    assert!(n.guardar("OR", otro, Some("")).is_err());
    assert_eq!(n.llave_para("OR", "https://openrouter.ai/api/v2"), Some(LLAVE));
    assert_eq!(n.llave_para("OR", "https://otro-sitio.mx/v1"), None);

    n.borrar("OR").unwrap();
    assert!(n.proveedores().is_empty() && !n.tiene_llave("OR"));
    assert!(!std::fs::read_to_string(&llaves).unwrap().contains(LLAVE));
}

#[test]
fn rechaza_lo_que_no_sirve() {
    let t = tempfile::tempdir().unwrap();
    let mut n = Nube::new(t.path());
    let p = |nombre: &str, url: &str| Proveedor {
        nombre: nombre.into(),
        formato: Formato::OpenAI,
        url: url.into(),
        modelos: vec![],
    };
    assert!(n.guardar("", p("", "https://x"), None).is_err());
    assert!(n.guardar("", p("X", "ftp://x"), None).is_err());
    assert!(n.guardar("", p("X", "https://"), None).is_err());
    assert!(
        n.guardar("", p("X", "https://usuario:sk-secreta@sitio.mx/v1"), None)
            .is_err()
    );
    assert!(
        n.guardar("", p("X", "https://x"), Some("sk-1\nHost: otro"))
            .is_err()
    );
    n.guardar("", p("X", "http://localhost:8080/v1"), None).unwrap();
    assert!(
        n.guardar("", p("X", "https://y"), None).is_err(),
        "nombre repetido"
    );
    assert!(!n.tiene_llave("X"), "un servidor local puede no pedir llave");
    // Nada de esto dejó archivos a medias.
    assert!(!t.path().join("llaves.tmp").exists());
}

#[test]
fn una_llave_con_salto_de_linea_no_mete_encabezados() {
    let d = Destino::de_url_web("http://127.0.0.1:9/v1");
    let r = Respuesta::enviar_con(
        &d,
        "GET",
        "/",
        &[("Authorization", "a\r\nX: y")],
        None,
        Duration::from_secs(1),
        None,
    );
    assert_eq!(r.err(), Some(ErrHttp::Raro));
}

#[test]
fn una_direccion_web_sin_puerto_va_al_80_o_al_443() {
    assert_eq!(Destino::de_url_web("http://ejemplo.mx/v1").puerto, 80);
    assert_eq!(Destino::de_url_web("https://ejemplo.mx/v1").puerto, 443);
    assert_eq!(Destino::de_url("http://ejemplo.mx").puerto, 11434);
}

#[test]
fn trae_los_modelos_de_chat() {
    let api = ApiFalsa::new();
    let p = api.proveedor("Falsa", Formato::OpenAI);
    let m = nube::modelos_disponibles(&p, Some(LLAVE)).unwrap();
    assert_eq!(
        m,
        vec!["modelo-a", "modelo-b"],
        "sin embeddings ni voz, sin «models/»"
    );
    assert_eq!(
        encabezado(&api.ultimo(), "authorization"),
        format!("Bearer {LLAVE}")
    );
    // Anthropic manda su llave y su versión en otros encabezados.
    let p = api.proveedor("Falsa", Formato::Anthropic);
    nube::modelos_disponibles(&p, Some(LLAVE)).unwrap();
    let u = api.ultimo();
    assert_eq!(encabezado(&u, "x-api-key"), LLAVE);
    assert_eq!(encabezado(&u, "anthropic-version"), "2023-06-01");
    assert_eq!(encabezado(&u, "authorization"), "");
}

#[test]
fn una_llave_mala_se_explica_sin_ensenarla() {
    let api = ApiFalsa::new();
    let mala = "sk-mala-0000000000";
    let e = nube::modelos_disponibles(&api.proveedor("Falsa", Formato::OpenAI), Some(mala)).unwrap_err();
    assert!(e.contains("no aceptó tu llave"), "{e}");
    assert!(!e.contains(mala), "el error enseñó la llave: {e}");
    let d = api.destinatario(Formato::OpenAI, "modelo-a", Some(mala));
    let e = nube::chat(
        &d,
        &[json!({"role": "user", "content": "hola"})],
        None,
        None,
        None,
    )
    .unwrap_err();
    assert!(e.contains("no aceptó tu llave") && !e.contains(mala), "{e}");
}

#[test]
fn modelo_que_no_existe() {
    let api = ApiFalsa::new();
    let d = api.destinatario(Formato::OpenAI, "no-existe", Some(LLAVE));
    let e = nube::chat(
        &d,
        &[json!({"role": "user", "content": "hola"})],
        None,
        None,
        None,
    )
    .unwrap_err();
    assert!(
        e.contains("no tiene el modelo «no-existe»") && e.contains("does not exist"),
        "{e}"
    );
}

#[test]
fn sin_conexion() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let puerto = l.local_addr().unwrap().port();
    drop(l);
    let p = Proveedor {
        nombre: "Nadie".into(),
        formato: Formato::OpenAI,
        url: format!("http://127.0.0.1:{puerto}/v1"),
        modelos: vec![],
    };
    let e = nube::modelos_disponibles(&p, None).unwrap_err();
    assert!(e.starts_with("No me pude conectar con Nadie"), "{e}");
}

#[test]
fn platica_en_formato_openai() {
    let api = ApiFalsa::new();
    let d = api.destinatario(Formato::OpenAI, "modelo-a", Some(LLAVE));
    let (mut trozos, mut pensado) = (Vec::new(), String::new());
    let mut al_trozo = |t: &str| trozos.push(t.to_string());
    let mut al_pensar = |t: &str| pensado.push_str(t);
    let mensajes = [
        json!({"role": "system", "content": "contexto"}),
        json!({"role": "user", "content": "hola", "fecha": 1}),
    ];
    let (r, est) = nube::chat(&d, &mensajes, Some(&mut al_trozo), None, Some(&mut al_pensar)).unwrap();
    assert_eq!(r, "Hola, Mike.");
    assert_eq!(trozos.concat(), "Hola, Mike.");
    assert_eq!(pensado, "pienso y repienso");
    assert_eq!(est.tokens, 7, "los tokens que dice «usage»");
    let u = api.ultimo();
    assert_eq!(u.0, "POST /v1/chat/completions");
    assert_eq!(encabezado(&u, "authorization"), format!("Bearer {LLAVE}"));
    assert_eq!(u.2["model"], "modelo-a");
    assert_eq!(u.2["stream"], true);
    assert_eq!(
        u.2["messages"],
        json!([{"role": "system", "content": "contexto"}, {"role": "user", "content": "hola"}]),
        "solo rol y contenido"
    );
}

#[test]
fn platica_en_formato_anthropic() {
    let api = ApiFalsa::new();
    let d = api.destinatario(Formato::Anthropic, "claude-x", Some(LLAVE));
    let mut pensado = String::new();
    let mut al_pensar = |t: &str| pensado.push_str(t);
    let mensajes = [
        json!({"role": "system", "content": "eres Vortex"}),
        json!({"role": "user", "content": "qué onda"}),
    ];
    let (r, est) = nube::chat(&d, &mensajes, None, None, Some(&mut al_pensar)).unwrap();
    assert_eq!(r, "Qué onda, wey.");
    assert_eq!(pensado, "mmm");
    assert_eq!(est.tokens, 4);
    let u = api.ultimo();
    assert_eq!(u.0, "POST /v1/messages");
    assert_eq!(encabezado(&u, "x-api-key"), LLAVE);
    assert_eq!(u.2["system"], "eres Vortex");
    assert_eq!(u.2["messages"], json!([{"role": "user", "content": "qué onda"}]));
}

#[test]
fn cancelar_corta_y_regresa_lo_que_llevaba() {
    let api = ApiFalsa::new();
    let d = api.destinatario(Formato::OpenAI, "lento", Some(LLAVE));
    let cancelar = Cancelar::new();
    let c = cancelar.clone();
    let mut n = 0;
    let mut al_trozo = move |_: &str| {
        n += 1;
        if n == 3 {
            c.set();
        }
    };
    let inicio = std::time::Instant::now();
    let (r, _) = nube::chat(
        &d,
        &[json!({"role": "user", "content": "cuenta"})],
        Some(&mut al_trozo),
        Some(&cancelar),
        None,
    )
    .unwrap();
    assert_eq!(r, "t0 t1 t2");
    assert!(
        inicio.elapsed() < Duration::from_secs(3),
        "no esperó a que terminara"
    );
}

#[test]
fn debug_no_ensena_la_llave() {
    let d = Destinatario {
        proveedor: Proveedor {
            nombre: "X".into(),
            formato: Formato::OpenAI,
            url: "https://x.mx/v1".into(),
            modelos: vec![],
        },
        llave: Some(LLAVE.into()),
        modelo: "m".into(),
    };
    assert!(!format!("{d:?} {d:#?}").contains(LLAVE));
}

#[test]
fn respuestas_rotas_se_dicen_y_no_pasan_por_completas() {
    let api = ApiFalsa::new();
    let hola = [json!({"role": "user", "content": "hola"})];
    let pedir = |f, m: &str| nube::chat(&api.destinatario(f, m, Some(LLAVE)), &hola, None, None, None);
    let e = pedir(Formato::OpenAI, "cortado").unwrap_err();
    assert!(e.contains("Se cortó la conexión"), "{e}");
    let (r, _) = pedir(Formato::OpenAI, "byte-a-byte").unwrap();
    assert_eq!(r, "ñandú 🙌");
    let e = pedir(Formato::OpenAI, "filtrado").unwrap_err();
    assert!(e.contains("no quiso contestar"), "{e}");
    let e = pedir(Formato::OpenAI, "gemini-llave").unwrap_err();
    assert!(e.contains("no aceptó tu llave") && e.contains("not valid"), "{e}");
    let e = pedir(Formato::Anthropic, "saturado").unwrap_err();
    assert!(e.contains("Overloaded"), "{e}");
}

//! El protocolo MCP (JSON-RPC 2.0 por líneas en stdin/stdout) y las confirmaciones: lo delicado lo acepta la
//! persona, no Claude (con un cuadro del cliente, si sabe preguntar —elicitation—, o con una notificación).

use crate::json::{J, dumps};
use crate::util::{Args, Error, Resultado, VERSION, cual, runtime, texto};
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

pub const PROTOCOLOS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

static CONFIRMA: AtomicBool = AtomicBool::new(false);
static PENDIENTES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static ENTRADA: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

/// Si el cliente sabe preguntar con un cuadro (elicitation de MCP).
pub fn cliente_confirma() -> bool {
    CONFIRMA.load(Ordering::SeqCst)
}

fn leer_linea() -> Option<String> {
    let mut l = String::new();
    let _uno_a_la_vez = ENTRADA.lock().unwrap_or_else(|p| p.into_inner());
    match std::io::stdin().lock().read_line(&mut l) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(l),
    }
}

fn siguiente_mensaje() -> Option<String> {
    if let Some(l) = PENDIENTES.lock().unwrap_or_else(|p| p.into_inner()).pop_front() {
        return Some(l);
    }
    leer_linea()
}

fn escribir(v: &J) {
    let mut s = std::io::stdout().lock();
    let _ = writeln!(s, "{}", dumps(v, None));
    let _ = s.flush();
}

/// Una petición del servidor al cliente; lo que llegue mientras tanto se guarda para después.
fn pedir_al_cliente(metodo: &str, params: Value) -> Resultado<Value> {
    let id = format!("vortex-{}", crate::util::monotonic_ns());
    escribir(&crate::json::obj([
        ("jsonrpc", crate::json::v("2.0")),
        ("id", crate::json::v(id.clone())),
        ("method", crate::json::v(metodo)),
        ("params", J::V(params)),
    ]));
    loop {
        let Some(linea) = leer_linea() else {
            return Err(Error::new("Se cerró la conexión con Claude."));
        };
        let Ok(msg) = serde_json::from_str::<Value>(&linea) else {
            continue;
        };
        if msg.is_object()
            && msg.get("id").and_then(Value::as_str) == Some(id.as_str())
            && (msg.get("result").is_some() || msg.get("error").is_some())
        {
            return Ok(match msg.get("result") {
                Some(r) if crate::util::verdad(Some(r)) => r.clone(),
                _ => json!({}),
            });
        }
        PENDIENTES
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push_back(linea);
    }
}

fn preguntar_con_notificacion(pregunta: &str) -> bool {
    if cual("notify-send").is_none() {
        return false;
    }
    let Ok(hijo) = std::process::Command::new("notify-send")
        .args([
            "-a",
            "Vortexine's OS",
            "-u",
            "critical",
            "-i",
            "dialog-question",
            "-t",
            "60000",
        ])
        .args([
            "-A",
            "si=Sí, adelante",
            "-A",
            "no=No",
            "Claude pide permiso",
            pregunta,
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
    else {
        return false;
    };
    crate::util::esperar_con_limite(hijo, std::time::Duration::from_secs(65))
        .is_some_and(|s| String::from_utf8_lossy(&s.stdout).trim() == "si")
}

/// Sigue solo si la persona dijo que sí, fuera del alcance de Claude; si no, el error.
pub fn confirmar(_args: &Args, pregunta: &str) -> Resultado<()> {
    if cliente_confirma() {
        let r = pedir_al_cliente(
            "elicitation/create",
            json!({"message": pregunta, "requestedSchema": {"type": "object", "required": ["confirmar"], "properties": {
                "confirmar": {"type": "boolean", "title": "Sí, adelante", "description": pregunta}}}}),
        )?;
        if r.get("action").and_then(Value::as_str) == Some("accept")
            && r.get("content").and_then(|c| c.get("confirmar")) == Some(&Value::Bool(true))
        {
            return Ok(());
        }
        return Err(Error::new("La persona no lo confirmó: no se hizo."));
    }
    if preguntar_con_notificacion(pregunta) {
        return Ok(());
    }
    Err(Error::new(
        "La persona no lo confirmó: le pregunté con una notificación con botones y dijo que no o no contestó en un \
         minuto. No se hizo. Esto solo lo puede aceptar ella (no sirve ningún argumento); si de verdad lo quiere, que \
         vuelva a pedirlo y toque «Sí, adelante» en la notificación, o que lo haga a mano.",
    ))
}

/// Para que «vortex claude navegador» sepa cómo se van a confirmar las cosas.
fn guardar_cliente(confirma: bool) {
    let r = runtime();
    if std::fs::create_dir_all(&r).is_ok() {
        let _ = std::fs::write(
            r.join("mcp-cliente.json"),
            dumps(
                &crate::json::obj([
                    ("elicitation", crate::json::v(confirma)),
                    ("fecha", J::V(json!(crate::util::ahora()))),
                ]),
                None,
            ),
        );
    }
}

type Herramienta = fn(&Args) -> Resultado<Vec<Value>>;

fn herramienta(nombre: &str) -> Option<Herramienta> {
    use crate::archivos as a;
    use crate::herramientas_nav as n;
    use crate::sistema as s;
    Some(match nombre {
        "ver_pantalla" => s::ver_pantalla,
        "ventana_activa" => s::ventana_activa,
        "ventanas" => s::ventanas,
        "portapapeles" => s::portapapeles,
        "historial_terminal" => s::historial_terminal,
        "estado_sistema" => s::estado_sistema,
        "navegador_estado" => n::navegador_estado,
        "navegador_abrir" => n::navegador_abrir,
        "navegador_historial" => n::navegador_historial,
        "navegador_pestanas" => n::navegador_pestanas,
        "navegador_leer" => n::navegador_leer,
        "navegador_captura" => n::navegador_captura,
        "navegador_clic" => n::navegador_clic,
        "navegador_escribir" => n::navegador_escribir,
        "navegador_elegir" => n::navegador_elegir,
        "navegador_tecla" => n::navegador_tecla,
        "navegador_desplazar" => n::navegador_desplazar,
        "navegador_esperar" => n::navegador_esperar,
        "navegador_consola" => n::navegador_consola,
        "navegador_red" => n::navegador_red,
        "navegador_evaluar" => n::navegador_evaluar,
        "navegador_rendimiento" => n::navegador_rendimiento,
        "navegador_estilos" => n::navegador_estilos,
        "navegador_depurar_local" => n::navegador_depurar_local,
        "navegador_descargar" => a::navegador_descargar,
        "navegador_subir" => a::navegador_subir,
        "archivos_listar" => a::archivos_listar,
        "archivos_leer" => a::archivos_leer,
        "archivos_mover" => a::archivos_mover,
        "archivos_borrar" => a::archivos_borrar,
        "archivos_extraer" => a::archivos_extraer,
        _ => return None,
    })
}

/// La lista de herramientas para tools/list (en el orden de siempre).
pub fn lista_herramientas() -> Vec<Value> {
    let lista: Vec<Value> = serde_json::from_str(crate::textos::HERRAMIENTAS).unwrap_or_default();
    lista
        .iter()
        .map(|h| {
            json!({"name": h[0], "description": h[1], "inputSchema": {"type": "object", "properties": h[2]},
                   "annotations": {"readOnlyHint": h[3]}})
        })
        .collect()
}

fn responder(id: Value, resultado: Option<Value>, error: Option<Value>) {
    let mut m: Vec<(String, J)> = vec![("jsonrpc".into(), J::V(json!("2.0"))), ("id".into(), J::V(id))];
    match error {
        Some(e) => m.push(("error".into(), J::V(e))),
        None => m.push(("result".into(), J::V(resultado.unwrap_or(Value::Null)))),
    }
    escribir(&J::Obj(m));
}

fn error(code: i64, mensaje: impl Into<String>) -> Option<Value> {
    Some(json!({"code": code, "message": mensaje.into()}))
}

fn manejar(msg: &Value) {
    let Some(m) = msg.as_object() else {
        responder(Value::Null, None, error(-32600, "Solicitud inválida"));
        return;
    };
    if !m.contains_key("method") {
        return; // una respuesta del cliente que nadie esperaba
    }
    let id = m.get("id").cloned().unwrap_or(Value::Null);
    if id.is_null() {
        return; // notificación (p. ej. notifications/initialized): no lleva respuesta
    }
    let params: Map<String, Value> = match m.get("params") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(p)) => p.clone(),
        Some(_) => {
            responder(id, None, error(-32602, "«params» debe ser un objeto"));
            return;
        }
    };
    let metodo = m.get("method").cloned().unwrap_or(Value::Null);
    match metodo.as_str() {
        Some("initialize") => {
            let pedida = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("");
            let confirma = params
                .get("capabilities")
                .filter(|c| crate::util::verdad(Some(c)))
                .and_then(|c| c.get("elicitation"))
                .is_some_and(Value::is_object)
                && std::env::var("VORTEX_SIN_ELICITACION")
                    .map(|v| v.is_empty())
                    .unwrap_or(true);
            CONFIRMA.store(confirma, Ordering::SeqCst);
            guardar_cliente(confirma);
            let version = if PROTOCOLOS.contains(&pedida) {
                pedida
            } else {
                PROTOCOLOS[0]
            };
            responder(
                id,
                Some(json!({"protocolVersion": version, "capabilities": {"tools": {}},
                            "serverInfo": {"name": "vortex", "version": VERSION},
                            "instructions": crate::textos::INSTRUCCIONES})),
                None,
            );
        }
        Some("ping") => responder(id, Some(json!({})), None),
        Some("tools/list") => responder(id, Some(json!({"tools": lista_herramientas()})), None),
        Some("tools/call") => {
            let nombre = params.get("name").cloned().unwrap_or(Value::Null);
            let Some(f) = nombre.as_str().and_then(herramienta) else {
                let n = match &nombre {
                    Value::Null => "None".into(),
                    v => crate::util::str_python(v),
                };
                responder(id, None, error(-32602, format!("Herramienta desconocida: {n}")));
                return;
            };
            let argumentos = match params.get("arguments") {
                None | Some(Value::Null) => Map::new(),
                Some(Value::Object(a)) => a.clone(),
                Some(_) => {
                    responder(id, None, error(-32602, "«arguments» debe ser un objeto"));
                    return;
                }
            };
            // Una herramienta que falla no debe tumbar el servidor.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&argumentos)));
            match r {
                Ok(Ok(contenido)) => responder(id, Some(json!({"content": contenido})), None),
                Ok(Err(e)) => responder(id, Some(json!({"content": [texto(e.0)], "isError": true})), None),
                Err(p) => {
                    let t = p
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                        .unwrap_or_else(|| "Error".into());
                    responder(id, Some(json!({"content": [texto(t)], "isError": true})), None)
                }
            }
        }
        _ => {
            let n = match &metodo {
                Value::Null => "None".into(),
                v => crate::util::str_python(v),
            };
            responder(id, None, error(-32601, format!("Método no soportado: {n}")));
        }
    }
}

/// El servidor: lee mensajes hasta que se cierra la entrada.
pub fn servir() {
    while let Some(linea) = siguiente_mensaje() {
        let linea = linea.trim();
        if linea.is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(linea) else {
            responder(Value::Null, None, error(-32700, "JSON inválido"));
            continue;
        };
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| manejar(&msg))).is_err()
            && let Some(id) = msg.get("id").filter(|i| !i.is_null())
        {
            responder(id.clone(), None, error(-32603, "Error interno"));
        }
    }
}

//! El navegador de Claude: un navegador aparte que abre la persona («vortex claude navegador»). Firefox se maneja
//! por WebDriver BiDi y Brave, Chromium o Chrome por el Chrome DevTools Protocol (CDP), con las mismas
//! operaciones para los dos. Lo que llega de la página (consola, red, descargas) se va guardando, y los
//! secretos que se ven pasar (cookies, cabeceras, campos de contraseña) se tapan en todo lo que sale.

use crate::textos::{JS_BUSCAR, JS_SECRETOS};
use crate::url::{CAB_SENSIBLE, ocultar_url, url_permitida};
use crate::util::{Error, Resultado, str_python, verdad};
use crate::ws::WebSocket;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const MAX_EVENTOS: usize = 400;
pub const SANDBOX: &str = "vortex-claude"; // donde corren las funciones propias (la página no las ve)
pub const SANDBOX_EVAL: &str = "vortex-claude-eval"; // donde corre lo que pide Claude con navegador_evaluar

/// Los navegadores que se saben manejar: nombre → (protocolo, ejecutables posibles).
pub const NAVEGADORES: [(&str, &str, &[&str]); 4] = [
    ("firefox", "bidi", &["firefox"]),
    (
        "brave",
        "cdp",
        &["brave", "brave-browser", "brave-browser-stable", "brave-bin"],
    ),
    ("chromium", "cdp", &["chromium", "chromium-browser"]),
    ("chrome", "cdp", &["google-chrome-stable", "google-chrome"]),
];

pub fn es_navegador(nombre: &str) -> bool {
    NAVEGADORES.iter().any(|(n, _, _)| *n == nombre)
}

pub fn protocolo_de(nombre: &str) -> &'static str {
    NAVEGADORES
        .iter()
        .find(|(n, _, _)| *n == nombre)
        .map_or("bidi", |(_, p, _)| p)
}

static PATRONES_SECRETOS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (Regex::new(r"(?i)\b(bearer|basic|token)\s+[A-Za-z0-9._~+/=-]{6,}").unwrap(), "${1} [oculto]"),
        (
            Regex::new(r"\beyJ[A-Za-z0-9_-]{5,}\.[A-Za-z0-9_-]{5,}\.[A-Za-z0-9_-]{5,}").unwrap(),
            "[token oculto]",
        ),
        (
            Regex::new(
                r#"(?i)((?:password|passwd|contraseña|pwd|token|secret|api[_-]?key|access[_-]?key|session(?:id)?|auth|cookie|csrf)["']?\s*[:=]\s*["']?)([^\s"'&;,]{3,})"#,
            )
            .unwrap(),
            "${1}[oculto]",
        ),
    ]
});

// Teclas: nombre canónico → valor de WebDriver (BiDi) y (key, code, keyCode, texto) de CDP.
pub const SINONIMOS_TECLAS: [(&str, &str); 25] = [
    ("esc", "escape"),
    ("borrar", "backspace"),
    ("retroceso", "backspace"),
    ("suprimir", "delete"),
    ("supr", "delete"),
    ("del", "delete"),
    ("espacio", "space"),
    ("arriba", "arrowup"),
    ("up", "arrowup"),
    ("abajo", "arrowdown"),
    ("down", "arrowdown"),
    ("izquierda", "arrowleft"),
    ("left", "arrowleft"),
    ("derecha", "arrowright"),
    ("right", "arrowright"),
    ("inicio", "home"),
    ("fin", "end"),
    ("control", "ctrl"),
    ("mayus", "shift"),
    ("mayús", "shift"),
    ("intro", "enter"),
    ("return", "enter"),
    ("avpag", "pagedown"),
    ("repag", "pageup"),
    ("tabulador", "tab"),
];
pub const TECLAS_BIDI: [(&str, &str); 20] = [
    ("enter", "\u{e007}"),
    ("tab", "\u{e004}"),
    ("escape", "\u{e00c}"),
    ("backspace", "\u{e003}"),
    ("delete", "\u{e017}"),
    ("space", " "),
    ("arrowup", "\u{e013}"),
    ("arrowdown", "\u{e015}"),
    ("arrowleft", "\u{e012}"),
    ("arrowright", "\u{e014}"),
    ("pageup", "\u{e00e}"),
    ("pagedown", "\u{e00f}"),
    ("home", "\u{e011}"),
    ("end", "\u{e010}"),
    ("ctrl", "\u{e009}"),
    ("shift", "\u{e008}"),
    ("alt", "\u{e00a}"),
    ("meta", "\u{e03d}"),
    ("f5", "\u{e035}"),
    ("f12", "\u{e03c}"),
];
const TECLAS_CDP: [(&str, &str, &str, i64, &str); 16] = [
    ("enter", "Enter", "Enter", 13, "\r"),
    ("tab", "Tab", "Tab", 9, ""),
    ("escape", "Escape", "Escape", 27, ""),
    ("backspace", "Backspace", "Backspace", 8, ""),
    ("delete", "Delete", "Delete", 46, ""),
    ("space", " ", "Space", 32, " "),
    ("arrowup", "ArrowUp", "ArrowUp", 38, ""),
    ("arrowdown", "ArrowDown", "ArrowDown", 40, ""),
    ("arrowleft", "ArrowLeft", "ArrowLeft", 37, ""),
    ("arrowright", "ArrowRight", "ArrowRight", 39, ""),
    ("pageup", "PageUp", "PageUp", 33, ""),
    ("pagedown", "PageDown", "PageDown", 34, ""),
    ("home", "Home", "Home", 36, ""),
    ("end", "End", "End", 35, ""),
    ("f5", "F5", "F5", 116, ""),
    ("f12", "F12", "F12", 123, ""),
];
const MODIFICADORES: [(&str, i64); 4] = [("alt", 1), ("ctrl", 2), ("meta", 4), ("shift", 8)];

fn modificador(p: &str) -> Option<i64> {
    MODIFICADORES.iter().find(|(m, _)| *m == p).map(|(_, v)| *v)
}

/// Una entrada de la consola de la página.
#[derive(Debug, Clone)]
pub struct Entrada {
    pub seq: u64,
    pub tipo: String,
    pub nivel: String,
    pub metodo: Option<String>,
    pub texto: String,
    pub pila: Vec<String>,
}

/// Un diccionario ordenado con tope (el `OrderedDict` de Python con `popitem(last=False)`).
#[derive(Debug, Default)]
pub struct Ordenado {
    orden: VecDeque<String>,
    mapa: HashMap<String, Map<String, Value>>,
}

impl Ordenado {
    fn entrada(
        &mut self,
        id: &str,
        max: usize,
        nueva: impl FnOnce() -> Map<String, Value>,
    ) -> &mut Map<String, Value> {
        if !self.mapa.contains_key(id) {
            self.mapa.insert(id.to_string(), nueva());
            self.orden.push_back(id.to_string());
            while self.orden.len() > max {
                if let Some(viejo) = self.orden.pop_front() {
                    self.mapa.remove(&viejo);
                }
            }
        }
        self.mapa.get_mut(id).expect("recién puesto")
    }

    /// En el orden en que llegaron.
    pub fn valores(&self) -> Vec<(String, Map<String, Value>)> {
        self.orden
            .iter()
            .filter_map(|k| self.mapa.get(k).map(|v| (k.clone(), v.clone())))
            .collect()
    }
}

/// Lo que se va guardando de la conexión.
#[derive(Debug, Default)]
pub struct Estado {
    respuestas: HashMap<u64, Value>,
    pub vivo: bool,
    pub seq: u64,
    pub marca_nav: u64,
    pub consola: VecDeque<Entrada>,
    pub red: Ordenado,
    pub descargas: Ordenado,
    pub secretos: HashSet<String>,
    contexto: Option<String>,
    urls: HashMap<String, String>,
    // CDP
    sesiones: HashMap<String, String>,   // pestaña → sesión
    pestana_de: HashMap<String, String>, // sesión → pestaña
    mundos: HashMap<(String, String, String, String), i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocolo {
    Bidi,
    Cdp,
}

struct Conexion {
    ws: WebSocket,
    siguiente: Mutex<u64>,
    estado: Mutex<Estado>,
    cond: Condvar,
    protocolo: Protocolo,
}

pub struct Navegador {
    pub nombre: String,
    pub protocolo: Protocolo,
    c: Arc<Conexion>,
    pub puerto: u16,
}

fn s(v: Option<&Value>) -> String {
    v.map(|x| if x.is_null() { String::new() } else { str_python(x) })
        .unwrap_or_default()
}

/// `str(x or "")`.
fn so(v: Option<&Value>) -> String {
    match v {
        Some(x) if verdad(Some(x)) => str_python(x),
        _ => String::new(),
    }
}

fn opt(v: Option<&Value>) -> Option<String> {
    match v {
        None | Some(Value::Null) => None,
        Some(x) => Some(str_python(x)),
    }
}

/// La clave de un diccionario de Python que puede ser None.
fn clave(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "None".into(),
        Some(x) => str_python(x),
    }
}

/// `x.get(k) or {}`.
fn sub<'a>(v: &'a Value, k: &str) -> &'a Value {
    static VACIO: LazyLock<Value> = LazyLock::new(|| json!({}));
    match v.get(k) {
        Some(x) if verdad(Some(x)) => x,
        _ => &VACIO,
    }
}

/// `x.get(k) or y.get(k2)`.
fn o_bien<'a>(a: Option<&'a Value>, b: Option<&'a Value>) -> Option<&'a Value> {
    match a {
        Some(x) if verdad(Some(x)) => Some(x),
        _ => b,
    }
}

/// Cabeceras de CDP (dict) al formato de BiDi (lista de {name, value: {value}}).
pub fn cabeceras_lista(cabs: Option<&Value>) -> Vec<Value> {
    match cabs {
        Some(Value::Object(o)) => o
            .iter()
            .map(|(k, v)| json!({"name": k, "value": {"type": "string", "value": str_python(v)}}))
            .collect(),
        Some(Value::Array(a)) => a.clone(),
        _ => Vec::new(),
    }
}

fn pila(marcos: Option<&Value>) -> Vec<String> {
    let Some(Value::Array(m)) = marcos else {
        return Vec::new();
    };
    m.iter()
        .take(8)
        .map(|f| {
            let nombre = so(f.get("functionName"));
            let linea = f.get("lineNumber").and_then(Value::as_i64).unwrap_or(0) + 1;
            let col = f.get("columnNumber").and_then(Value::as_i64).unwrap_or(0) + 1;
            format!(
                "{} ({}:{linea}:{col})",
                if nombre.is_empty() { "(anónima)" } else { &nombre },
                ocultar_url(&s(f.get("url")))
            )
        })
        .collect()
}

impl Estado {
    fn consola(&mut self, tipo: &str, nivel: &str, metodo: Option<String>, texto: String, pila: Vec<String>) {
        self.consola.push_back(Entrada {
            seq: self.seq,
            tipo: tipo.into(),
            nivel: nivel.into(),
            metodo,
            texto,
            pila,
        });
        while self.consola.len() > MAX_EVENTOS {
            self.consola.pop_front();
        }
    }

    fn pedido(&mut self, id: &str, contexto: Option<String>) -> &mut Map<String, Value> {
        let seq = self.seq;
        self.red.entrada(id, MAX_EVENTOS, || {
            let mut m = Map::new();
            m.insert("seq".into(), json!(seq));
            m.insert("contexto".into(), json!(contexto));
            m
        })
    }

    fn descarga(&mut self, id: &str, datos: &[(&str, Value)]) {
        let seq = self.seq;
        let d = self.descargas.entrada(id, 50, || {
            let mut m = Map::new();
            m.insert("seq".into(), json!(seq));
            m.insert("estado".into(), json!("empezó"));
            m
        });
        for (k, v) in datos {
            if !v.is_null() {
                d.insert(k.to_string(), v.clone());
            }
        }
    }

    pub fn secreto(&mut self, valor: &str) {
        let v = valor.trim().trim_matches('"');
        if v.chars().count() >= 4 {
            self.secretos.insert(v.to_string());
        }
    }

    fn secretos_de_cabeceras(&mut self, cabeceras: Option<&Value>) {
        for c in cabeceras_lista(cabeceras) {
            let nombre = s(c.get("name")).to_lowercase();
            let valor = s(sub(&c, "value").get("value"));
            if nombre == "cookie" || nombre == "set-cookie" {
                let sep = if nombre == "cookie" { ";" } else { "\n" };
                for parte in valor.split(sep) {
                    let par = parte.split(';').next().unwrap_or("");
                    if let Some((_, v)) = par.split_once('=') {
                        self.secreto(v.trim());
                    }
                }
            } else if CAB_SENSIBLE.is_match(&nombre) {
                let v = valor
                    .split_once(' ')
                    .map_or(valor.as_str(), |(_, b)| b)
                    .to_string();
                self.secreto(&v);
            }
        }
    }

    /// Tapa los secretos conocidos y los que tienen pinta de secreto.
    pub fn ocultar(&self, t: &str) -> String {
        let mut t = t.to_string();
        for (patron, cambio) in PATRONES_SECRETOS.iter() {
            t = patron.replace_all(&t, *cambio).into_owned();
        }
        let mut secretos: Vec<&String> = self.secretos.iter().collect();
        secretos.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
        for s in secretos {
            if t.contains(s.as_str()) {
                t = t.replace(s.as_str(), "[oculto]");
            }
        }
        t
    }

    fn evento_bidi(&mut self, metodo: &str, p: &Value) {
        match metodo {
            "log.entryAdded" => {
                let pil = pila(sub(p, "stackTrace").get("callFrames"));
                self.consola(
                    &s(p.get("type")),
                    &s(p.get("level")),
                    opt(p.get("method")),
                    s(p.get("text")),
                    pil,
                );
            }
            "browsingContext.userPromptOpened" => {
                let tipo = s(p.get("type"));
                let t = format!(
                    "La página abrió un {} (se cerró solo): {}",
                    tipo_o_none(p.get("type")),
                    s(p.get("message"))
                );
                self.consola("aviso", "warn", Some(tipo), t, Vec::new());
            }
            "browsingContext.downloadWillBegin" => {
                let id = clave(o_bien(p.get("download"), p.get("navigation")));
                self.descarga(
                    &id,
                    &[
                        ("url", campo(p, "url")),
                        ("nombre", campo(p, "suggestedFilename")),
                    ],
                );
            }
            "browsingContext.downloadEnd" => {
                let id = clave(o_bien(p.get("download"), p.get("navigation")));
                let estado = if p.get("status").and_then(Value::as_str) == Some("complete") {
                    "completa"
                } else {
                    "cancelada"
                };
                self.descarga(
                    &id,
                    &[
                        ("url", campo(p, "url")),
                        ("ruta", campo(p, "filepath")),
                        ("estado", json!(estado)),
                    ],
                );
            }
            m if m.starts_with("network.") => {
                let pedido = sub(p, "request").clone();
                let Some(id) = pedido.get("request").filter(|v| verdad(Some(v))).map(str_python) else {
                    return;
                };
                let contexto = opt(p.get("context"));
                {
                    let r = self.pedido(&id, contexto);
                    r.entry("metodo").or_insert(campo(&pedido, "method"));
                    r.entry("url")
                        .or_insert(pedido.get("url").cloned().unwrap_or(json!("")));
                }
                self.secretos_de_cabeceras(pedido.get("headers"));
                match m {
                    "network.beforeRequestSent" => {
                        let tipo = o_bien(pedido.get("destination"), pedido.get("initiatorType"))
                            .cloned()
                            .unwrap_or(Value::Null);
                        let r = self.pedido(&id, None);
                        r.insert("cab_pedido".into(), o_lista(pedido.get("headers")));
                        r.insert("tipo".into(), tipo);
                    }
                    "network.responseCompleted" => {
                        let resp = sub(p, "response").clone();
                        self.secretos_de_cabeceras(resp.get("headers"));
                        let r = self.pedido(&id, None);
                        r.insert("estado".into(), campo(&resp, "status"));
                        r.insert("texto_estado".into(), campo(&resp, "statusText"));
                        r.insert("mime".into(), campo(&resp, "mimeType"));
                        r.insert("bytes".into(), campo(&resp, "bytesReceived"));
                        r.insert("cache".into(), campo(&resp, "fromCache"));
                        r.insert("cab_respuesta".into(), o_lista(resp.get("headers")));
                        let t = sub(&pedido, "timings");
                        let (a, b) = (num(t.get("requestTime")), num(t.get("responseEnd")));
                        if a != 0.0 && b != 0.0 {
                            r.insert("ms".into(), json!(crate::util::redondear(b - a)));
                        }
                    }
                    "network.fetchError" => {
                        let e = so(p.get("errorText"));
                        let r = self.pedido(&id, None);
                        r.insert(
                            "error".into(),
                            json!(if e.is_empty() { "falló".to_string() } else { e }),
                        );
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Devuelve si hay que contestar un cuadro de la página (CDP: se cierra solo, en otro hilo).
    fn evento_cdp(&mut self, metodo: &str, p: &Value, msg: &Value) -> Option<String> {
        let sesion = opt(msg.get("sessionId"));
        let pestana = sesion.as_ref().and_then(|s| self.pestana_de.get(s).cloned());
        match metodo {
            "Runtime.consoleAPICalled" => {
                let mut partes = Vec::new();
                if let Some(Value::Array(args)) = p.get("args") {
                    for a in args {
                        if let Some(v) = a.as_object().and_then(|o| o.get("value")) {
                            partes.push(match v {
                                Value::String(t) => t.clone(),
                                otro => crate::json::dumps(&crate::json::J::V(otro.clone()), None),
                            });
                        } else {
                            let d = o_bien(
                                o_bien(a.get("unserializableValue"), a.get("description")),
                                a.get("type"),
                            );
                            partes.push(match d {
                                Some(x) => str_python(x),
                                None => "None".into(),
                            });
                        }
                    }
                }
                let tipo = p.get("type").map(str_python).unwrap_or_else(|| "log".into());
                let nivel = match tipo.as_str() {
                    "warning" => "warn",
                    "error" | "assert" => "error",
                    "debug" => "debug",
                    _ => "info",
                };
                let metodo = if tipo == "warning" {
                    "warn".to_string()
                } else {
                    tipo.clone()
                };
                let pil = if nivel == "error" {
                    pila(sub(p, "stackTrace").get("callFrames"))
                } else {
                    Vec::new()
                };
                self.consola("console", nivel, Some(metodo), partes.join(" "), pil);
            }
            "Runtime.exceptionThrown" => {
                let d = sub(p, "exceptionDetails");
                let desc = so(o_bien(sub(d, "exception").get("description"), d.get("text")));
                let primera = desc.split("\n    at ").next().unwrap_or("").to_string();
                let pil = pila(sub(d, "stackTrace").get("callFrames"));
                self.consola("javascript", "error", None, primera, pil);
            }
            "Log.entryAdded" => {
                let e = sub(p, "entry");
                let nivel = s(e.get("level"));
                if nivel == "error" || nivel == "warning" {
                    let n = if nivel == "error" { "error" } else { "warn" };
                    self.consola("navegador", n, opt(e.get("source")), s(e.get("text")), Vec::new());
                }
            }
            "Page.javascriptDialogOpening" => {
                let t = format!(
                    "La página abrió un {} (se cerró solo): {}",
                    tipo_o_none(p.get("type")),
                    s(p.get("message"))
                );
                self.consola("aviso", "warn", opt(p.get("type")), t, Vec::new());
                let _ = pestana;
                return Some(sesion.unwrap_or_default());
            }
            "Runtime.executionContextsCleared" => {
                let s = sesion.unwrap_or_default();
                self.mundos.retain(|k, _| k.0 != s);
            }
            "Target.detachedFromTarget" => {
                if let Some(id) = opt(p.get("sessionId"))
                    && let Some(t) = self.pestana_de.remove(&id)
                {
                    self.sesiones.remove(&t);
                }
            }
            "Browser.downloadWillBegin" => {
                self.descarga(
                    &clave(p.get("guid")),
                    &[
                        ("url", campo(p, "url")),
                        ("nombre", campo(p, "suggestedFilename")),
                    ],
                );
            }
            "Browser.downloadProgress" => {
                let estado = match p.get("state").and_then(Value::as_str) {
                    Some("completed") => json!("completa"),
                    Some("canceled") => json!("cancelada"),
                    _ => Value::Null,
                };
                self.descarga(
                    &clave(p.get("guid")),
                    &[
                        ("estado", estado),
                        ("total", campo(p, "totalBytes")),
                        ("recibido", campo(p, "receivedBytes")),
                    ],
                );
            }
            m if m.starts_with("Network.") => {
                let id = p.get("requestId").filter(|v| verdad(Some(v))).map(str_python)?;
                self.pedido(&id, pestana);
                match m {
                    "Network.requestWillBeSent" => {
                        let pedido = sub(p, "request").clone();
                        let r = self.pedido(&id, None);
                        r.insert("metodo".into(), campo(&pedido, "method"));
                        r.insert("url".into(), pedido.get("url").cloned().unwrap_or(json!("")));
                        r.insert("tipo".into(), campo(p, "type"));
                        r.insert(
                            "cab_pedido".into(),
                            Value::Array(cabeceras_lista(pedido.get("headers"))),
                        );
                        r.insert("t0".into(), campo(p, "timestamp"));
                        self.secretos_de_cabeceras(pedido.get("headers"));
                    }
                    "Network.requestWillBeSentExtraInfo" | "Network.responseReceivedExtraInfo" => {
                        self.secretos_de_cabeceras(p.get("headers"));
                    }
                    "Network.responseReceived" => {
                        let resp = sub(p, "response").clone();
                        self.secretos_de_cabeceras(resp.get("headers"));
                        let r = self.pedido(&id, None);
                        r.insert("estado".into(), campo(&resp, "status"));
                        r.insert("texto_estado".into(), campo(&resp, "statusText"));
                        r.insert("mime".into(), campo(&resp, "mimeType"));
                        r.insert(
                            "cache".into(),
                            o_bien(resp.get("fromDiskCache"), resp.get("fromServiceWorker"))
                                .cloned()
                                .unwrap_or(Value::Null),
                        );
                        r.insert(
                            "cab_respuesta".into(),
                            Value::Array(cabeceras_lista(resp.get("headers"))),
                        );
                        r.entry("url")
                            .or_insert(resp.get("url").cloned().unwrap_or(json!("")));
                    }
                    "Network.loadingFinished" => {
                        let r = self.pedido(&id, None);
                        r.insert("bytes".into(), campo(p, "encodedDataLength"));
                        let t0 = num(r.get("t0"));
                        let t = num(p.get("timestamp"));
                        if t0 != 0.0 && t != 0.0 {
                            r.insert("ms".into(), json!(crate::util::redondear((t - t0) * 1000.0)));
                        }
                    }
                    "Network.loadingFailed" => {
                        let r = self.pedido(&id, None);
                        if !verdad(p.get("canceled")) || !verdad(r.get("estado")) {
                            let e = so(p.get("errorText"));
                            r.insert(
                                "error".into(),
                                json!(if e.is_empty() { "falló".to_string() } else { e }),
                            );
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        None
    }
}

/// El `{p.get('type')}` de un f-string: None si no viene.
fn tipo_o_none(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "None".into(),
        Some(x) => str_python(x),
    }
}

fn campo(v: &Value, k: &str) -> Value {
    v.get(k).cloned().unwrap_or(Value::Null)
}

fn o_lista(v: Option<&Value>) -> Value {
    match v {
        Some(x) if verdad(Some(x)) => x.clone(),
        _ => json!([]),
    }
}

fn num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

impl Conexion {
    fn estado(&self) -> MutexGuard<'_, Estado> {
        self.estado.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn enviar_y_esperar(
        &self,
        mut mensaje: Map<String, Value>,
        metodo: &str,
        timeout: f64,
    ) -> Resultado<Value> {
        if !self.estado().vivo {
            return Err(Error::new("Se perdió la conexión con el navegador de Claude."));
        }
        let id = {
            let mut s = self.siguiente.lock().unwrap_or_else(|p| p.into_inner());
            *s += 1;
            *s
        };
        mensaje.insert("id".into(), json!(id));
        let texto = serde_json::to_string(&Value::Object(mensaje)).unwrap_or_default();
        self.ws
            .enviar_texto(&texto)
            .map_err(|_| Error::new("Se perdió la conexión con el navegador de Claude (¿se cerró?)."))?;
        let limite = Instant::now() + Duration::from_secs_f64(timeout.max(0.0));
        let mut e = self.estado();
        loop {
            if let Some(r) = e.respuestas.remove(&id) {
                return Ok(r);
            }
            if !e.vivo {
                return Err(Error::new(
                    "Se perdió la conexión con el navegador de Claude (¿se cerró?).",
                ));
            }
            let falta = limite.saturating_duration_since(Instant::now());
            if falta.is_zero() {
                return Err(Error(format!("El navegador no respondió a tiempo ({metodo}).")));
            }
            e = self
                .cond
                .wait_timeout(e, falta)
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }

    fn comando_cdp(
        &self,
        metodo: &str,
        params: Value,
        sesion: Option<&str>,
        timeout: f64,
    ) -> Resultado<Value> {
        let mut msg = Map::new();
        msg.insert("method".into(), json!(metodo));
        msg.insert("params".into(), params);
        if let Some(s) = sesion.filter(|s| !s.is_empty()) {
            msg.insert("sessionId".into(), json!(s));
        }
        let r = self.enviar_y_esperar(msg, metodo, timeout)?;
        if let Some(e) = r.get("error") {
            let m = match e.get("message") {
                Some(m) => str_python(m),
                None => "error".into(),
            };
            return Err(Error(format!("{metodo}: {m}")));
        }
        Ok(o_vacio(r.get("result")))
    }

    fn comando_bidi(&self, metodo: &str, params: Value, timeout: f64) -> Resultado<Value> {
        let mut msg = Map::new();
        msg.insert("method".into(), json!(metodo));
        msg.insert("params".into(), params);
        let r = self.enviar_y_esperar(msg, metodo, timeout)?;
        if r.get("type").and_then(Value::as_str) == Some("error") {
            return Err(Error(
                format!("{}: {}", tipo_o_none(r.get("error")), s(r.get("message")))
                    .trim()
                    .to_string(),
            ));
        }
        Ok(o_vacio(r.get("result")))
    }

    fn bucle(self: Arc<Self>) {
        while let Ok(texto) = self.ws.recibir() {
            let Ok(msg) = serde_json::from_str::<Value>(&texto) else {
                break;
            };
            if let Some(id) = msg.get("id") {
                let mut e = self.estado();
                if let Some(n) = id.as_u64() {
                    e.respuestas.insert(n, msg.clone());
                }
                self.cond.notify_all();
            } else if let Some(metodo) = msg.get("method").filter(|m| verdad(Some(m))).map(str_python) {
                let params = o_vacio(msg.get("params"));
                let dialogo = {
                    let mut e = self.estado();
                    e.seq += 1;
                    match self.protocolo {
                        Protocolo::Bidi => {
                            e.evento_bidi(&metodo, &params);
                            None
                        }
                        Protocolo::Cdp => e.evento_cdp(&metodo, &params, &msg),
                    }
                };
                if let Some(sesion) = dialogo {
                    let c = Arc::clone(&self);
                    std::thread::spawn(move || {
                        let _ = c.comando_cdp(
                            "Page.handleJavaScriptDialog",
                            json!({"accept": false}),
                            Some(&sesion),
                            30.0,
                        );
                    });
                }
            }
        }
        let mut e = self.estado();
        e.vivo = false;
        self.cond.notify_all();
    }
}

/// `x or {}`.
fn o_vacio(v: Option<&Value>) -> Value {
    match v {
        Some(x) if verdad(Some(x)) => x.clone(),
        _ => json!({}),
    }
}

impl Navegador {
    fn nuevo(ws: WebSocket, nombre: &str, protocolo: Protocolo, puerto: u16) -> Navegador {
        let c = Arc::new(Conexion {
            ws,
            siguiente: Mutex::new(0),
            estado: Mutex::new(Estado {
                vivo: true,
                ..Default::default()
            }),
            cond: Condvar::new(),
            protocolo,
        });
        let hilo = Arc::clone(&c);
        std::thread::spawn(move || hilo.bucle());
        Navegador {
            nombre: nombre.into(),
            protocolo,
            c,
            puerto,
        }
    }

    /// Firefox por WebDriver BiDi.
    pub fn firefox(puerto: u16) -> Result<Navegador, Error> {
        let ws = WebSocket::conectar(puerto, "/session", Duration::from_secs(10)).map_err(|e| Error(e.0))?;
        let n = Navegador::nuevo(ws, "firefox", Protocolo::Bidi, puerto);
        if let Err(e) = n.comando(
            "session.new",
            json!({"capabilities": {"alwaysMatch": {"unhandledPromptBehavior": {"default": "dismiss"}}}}),
        ) {
            n.cerrar();
            if e.0.to_lowercase().contains("session") {
                return Err(Error::new(
                    "Otra sesión de Claude ya está usando el navegador. Ciérrala o reinicia el navegador \
                     («vortex claude navegador cerrar» y luego «vortex claude navegador»).",
                ));
            }
            return Err(e);
        }
        n.comando(
            "session.subscribe",
            json!({"events": [
                "log.entryAdded", "network.beforeRequestSent", "network.responseCompleted", "network.fetchError",
                "browsingContext.userPromptOpened", "browsingContext.downloadWillBegin", "browsingContext.downloadEnd",
            ]}),
        )?;
        n.negar_descargas();
        Ok(n)
    }

    /// Brave, Chromium o Chrome por CDP, con sesiones planas por pestaña.
    pub fn chromium(puerto: u16, nombre: &str) -> Result<Navegador, Error> {
        let version = http_get_local(puerto, "/json/version")
            .map_err(|e| Error(format!("el navegador no responde en el puerto {puerto}: {e}")))?;
        let ruta = serde_json::from_str::<Value>(&version)
            .ok()
            .and_then(|v| {
                v.get("webSocketDebuggerUrl")
                    .and_then(Value::as_str)
                    .map(String::from)
            })
            .map(|u| crate::url::partir(&u).path)
            .ok_or_else(|| {
                Error(format!(
                    "el navegador no responde en el puerto {puerto}: 'webSocketDebuggerUrl'"
                ))
            })?;
        let ws = WebSocket::conectar(puerto, &ruta, Duration::from_secs(10)).map_err(|e| Error(e.0))?;
        let n = Navegador::nuevo(ws, nombre, Protocolo::Cdp, puerto);
        n.cdp("Target.setDiscoverTargets", json!({"discover": true}), None, 30.0)?;
        n.negar_descargas();
        Ok(n)
    }

    pub fn estado(&self) -> MutexGuard<'_, Estado> {
        self.c.estado()
    }

    pub fn vivo(&self) -> bool {
        self.estado().vivo
    }

    pub fn seq(&self) -> u64 {
        self.estado().seq
    }

    pub fn cerrar(&self) {
        self.estado().vivo = false;
        self.c.ws.cerrar();
    }

    fn comando(&self, metodo: &str, params: Value) -> Resultado<Value> {
        self.comando_t(metodo, params, 30.0)
    }

    fn comando_t(&self, metodo: &str, params: Value, timeout: f64) -> Resultado<Value> {
        self.c.comando_bidi(metodo, params, timeout)
    }

    fn cdp(&self, metodo: &str, params: Value, sesion: Option<&str>, timeout: f64) -> Resultado<Value> {
        self.c.comando_cdp(metodo, params, sesion, timeout)
    }

    fn intentar(&self, metodo: &str, params: Value, sesion: Option<&str>) {
        let _ = self.cdp(metodo, params, sesion, 30.0);
    }

    // ------------------------------------------------------------------ ayudas comunes

    /// Una función que devuelve JSON.stringify(...) (con las funciones de JS_BUSCAR a mano).
    pub fn js_json(&self, cuerpo: &str, args: &[Value]) -> Resultado<Value> {
        let r = self.js(
            &format!("(...a) => {{ {JS_BUSCAR}\n return (({cuerpo}))(...a); }}"),
            args,
            SANDBOX,
            30.0,
        )?;
        let v = match r.get("value") {
            Some(Value::String(t)) if !t.is_empty() => t.clone(),
            _ => "null".into(),
        };
        serde_json::from_str(&v).map_err(|e| Error(e.to_string()))
    }

    pub fn recoger_secretos(&self) {
        if let Ok(cookies) = self.cookies() {
            let mut e = self.estado();
            for v in cookies {
                e.secreto(&v);
            }
        }
        if let Ok(r) = self.js(
            &format!("(...a) => {{ {JS_BUSCAR}\n return ({JS_SECRETOS})(); }}"),
            &[],
            SANDBOX,
            10.0,
        ) {
            let t = match r.get("value") {
                Some(Value::String(t)) if !t.is_empty() => t.clone(),
                _ => "[]".into(),
            };
            if let Ok(Value::Array(l)) = serde_json::from_str::<Value>(&t) {
                let mut e = self.estado();
                for v in l {
                    e.secreto(&str_python(&v));
                }
            }
        }
    }

    pub fn ocultar(&self, t: &str) -> String {
        self.estado().ocultar(t)
    }

    pub fn esperar_carga(&self, segundos: f64) {
        let limite = Instant::now() + Duration::from_secs_f64(segundos);
        while Instant::now() < limite {
            if let Ok(r) = self.js("() => document.readyState", &[], SANDBOX, 30.0)
                && r.get("value").and_then(Value::as_str) == Some("complete")
            {
                return;
            }
            crate::util::dormir(0.2);
        }
    }

    pub fn resumen(&self) -> Resultado<Value> {
        self.js_json(
            "() => JSON.stringify({titulo: document.title, url: location.href})",
            &[],
        )
    }

    /// La pestaña actual, si lo que muestra se puede leer: solo http, https o about:blank. Una pestaña con
    /// file://, about:config, chrome://… se vacía y no se lee.
    pub fn pagina(&self) -> Resultado<String> {
        let id = self.ctx()?;
        let url = self.estado().urls.get(&id).cloned().unwrap_or_default();
        revisar_pagina(&url, |u| {
            let _ = self.navegar(u);
        })?;
        Ok(id)
    }

    // ------------------------------------------------------------------ pestañas

    fn arbol_bidi(&self) -> Resultado<Vec<Value>> {
        Ok(self
            .comando("browsingContext.getTree", json!({"maxDepth": 0}))?
            .get("contexts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    fn paginas_cdp(&self) -> Resultado<Vec<Value>> {
        Ok(self
            .cdp("Target.getTargets", json!({}), None, 30.0)?
            .get("targetInfos")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|t| {
                let url = s(t.get("url"));
                t.get("type").and_then(Value::as_str) == Some("page")
                    && !url.starts_with("devtools://")
                    && !url.starts_with("chrome-extension://")
            })
            .collect())
    }

    pub fn ctx(&self) -> Resultado<String> {
        let (ids, urls): (Vec<String>, HashMap<String, String>) = match self.protocolo {
            Protocolo::Bidi => {
                let arbol = self.arbol_bidi()?;
                let ids = arbol.iter().map(|c| s(c.get("context"))).collect();
                let urls = arbol
                    .iter()
                    .map(|c| (s(c.get("context")), s(c.get("url"))))
                    .collect();
                (ids, urls)
            }
            Protocolo::Cdp => {
                let p = self.paginas_cdp()?;
                let ids = p.iter().map(|t| s(t.get("targetId"))).collect();
                let urls = p
                    .iter()
                    .map(|t| (s(t.get("targetId")), s(t.get("url"))))
                    .collect();
                (ids, urls)
            }
        };
        let actual = {
            let mut e = self.estado();
            e.urls = urls;
            e.contexto.clone()
        };
        let elegido = if ids.is_empty() {
            self.crear_pestana()?
        } else if actual.as_ref().is_none_or(|a| !ids.contains(a)) {
            ids[0].clone()
        } else {
            actual.unwrap_or_default()
        };
        self.estado().contexto = Some(elegido.clone());
        Ok(elegido)
    }

    fn crear_pestana(&self) -> Resultado<String> {
        Ok(match self.protocolo {
            Protocolo::Bidi => s(self
                .comando("browsingContext.create", json!({"type": "tab"}))?
                .get("context")),
            Protocolo::Cdp => s(self
                .cdp("Target.createTarget", json!({"url": "about:blank"}), None, 30.0)?
                .get("targetId")),
        })
    }

    /// [(id, url, título)]
    pub fn pestanas(&self) -> Resultado<Vec<(String, String, String)>> {
        match self.protocolo {
            Protocolo::Bidi => {
                let mut lista = Vec::new();
                for c in self.arbol_bidi()? {
                    let id = s(c.get("context"));
                    let titulo = self
                        .comando(
                            "script.evaluate",
                            json!({"expression": "document.title", "awaitPromise": false,
                                   "target": {"context": id, "sandbox": SANDBOX}}),
                        )
                        .map(|r| s(sub(&r, "result").get("value")))
                        .unwrap_or_default();
                    lista.push((id, s(c.get("url")), titulo));
                }
                Ok(lista)
            }
            Protocolo::Cdp => Ok(self
                .paginas_cdp()?
                .iter()
                .map(|t| (s(t.get("targetId")), s(t.get("url")), s(t.get("title"))))
                .collect()),
        }
    }

    pub fn nueva_pestana(&self) -> Resultado<String> {
        let id = self.crear_pestana()?;
        self.estado().contexto = Some(id.clone());
        Ok(id)
    }

    pub fn activar(&self, id: &str) -> Resultado<()> {
        match self.protocolo {
            Protocolo::Bidi => self.comando("browsingContext.activate", json!({"context": id}))?,
            Protocolo::Cdp => self.cdp("Target.activateTarget", json!({"targetId": id}), None, 30.0)?,
        };
        self.estado().contexto = Some(id.into());
        Ok(())
    }

    pub fn cerrar_pestana(&self, id: &str) -> Resultado<()> {
        match self.protocolo {
            Protocolo::Bidi => self.comando("browsingContext.close", json!({"context": id}))?,
            Protocolo::Cdp => self.cdp("Target.closeTarget", json!({"targetId": id}), None, 30.0)?,
        };
        let mut e = self.estado();
        if e.contexto.as_deref() == Some(id) {
            e.contexto = None;
        }
        Ok(())
    }

    // ------------------------------------------------------------------ CDP: sesiones y mundos

    fn sesion(&self, pestana: Option<&str>) -> Resultado<String> {
        let pestana = match pestana {
            Some(p) => p.to_string(),
            None => self.ctx()?,
        };
        if let Some(s) = self.estado().sesiones.get(&pestana) {
            return Ok(s.clone());
        }
        let ses = s(self
            .cdp(
                "Target.attachToTarget",
                json!({"targetId": pestana, "flatten": true}),
                None,
                30.0,
            )?
            .get("sessionId"));
        {
            let mut e = self.estado();
            e.sesiones.insert(pestana.clone(), ses.clone());
            e.pestana_de.insert(ses.clone(), pestana);
        }
        for d in ["Page.enable", "Runtime.enable", "Network.enable", "Log.enable"] {
            self.intentar(d, json!({}), Some(&ses));
        }
        Ok(ses)
    }

    fn marco(&self, ses: &str) -> Resultado<Value> {
        let r = self.cdp("Page.getFrameTree", json!({}), Some(ses), 30.0)?;
        r.get("frameTree")
            .and_then(|f| f.get("frame"))
            .cloned()
            .ok_or_else(|| Error("'frameTree'".into()))
    }

    fn mundo(&self, sandbox: &str) -> Resultado<i64> {
        let ses = self.sesion(None)?;
        let marco = self.marco(&ses)?;
        let clave = (
            ses.clone(),
            sandbox.to_string(),
            s(marco.get("id")),
            s(marco.get("loaderId")),
        );
        if let Some(m) = self.estado().mundos.get(&clave) {
            return Ok(*m);
        }
        let id = self
            .cdp(
                "Page.createIsolatedWorld",
                json!({"frameId": marco.get("id"), "worldName": sandbox, "grantUniveralAccess": false}),
                Some(&ses),
                30.0,
            )?
            .get("executionContextId")
            .and_then(Value::as_i64)
            .ok_or_else(|| Error("'executionContextId'".into()))?;
        self.estado().mundos.insert(clave, id);
        Ok(id)
    }

    fn esperar_cargado(&self, loader: Option<&str>, segundos: f64) -> Resultado<()> {
        let ses = self.sesion(None)?;
        let limite = Instant::now() + Duration::from_secs_f64(segundos);
        while Instant::now() < limite {
            if let Ok(marco) = self.marco(&ses)
                && loader.is_none_or(|l| marco.get("loaderId").and_then(Value::as_str) == Some(l))
                && let Ok(r) = self.js("() => document.readyState", &[], SANDBOX, 30.0)
                && r.get("value").and_then(Value::as_str) == Some("complete")
            {
                return Ok(());
            }
            crate::util::dormir(0.2);
        }
        Ok(())
    }

    // ------------------------------------------------------------------ navegar

    pub fn navegar(&self, url: &str) -> Resultado<()> {
        match self.protocolo {
            Protocolo::Bidi => {
                let ctx = self.ctx()?;
                match self.comando_t(
                    "browsingContext.navigate",
                    json!({"context": ctx, "url": url, "wait": "complete"}),
                    45.0,
                ) {
                    Ok(_) => Ok(()),
                    Err(e) if e.0.contains("a tiempo") || e.0.to_lowercase().contains("timed out") => Ok(()),
                    Err(e) => Err(e),
                }
            }
            Protocolo::Cdp => {
                let ses = self.sesion(None)?;
                let r = self.cdp("Page.navigate", json!({"url": url}), Some(&ses), 45.0)?;
                let error = so(r.get("errorText"));
                if !error.is_empty() && error != "net::ERR_ABORTED" {
                    return Err(Error(format!("No cargó: {error}")));
                }
                if !verdad(r.get("isDownload")) {
                    let loader = opt(r.get("loaderId"));
                    self.esperar_cargado(loader.as_deref(), 30.0)?;
                }
                Ok(())
            }
        }
    }

    pub fn historial(&self, delta: i64) -> Resultado<()> {
        match self.protocolo {
            Protocolo::Bidi => {
                let ctx = self.ctx()?;
                self.comando(
                    "browsingContext.traverseHistory",
                    json!({"context": ctx, "delta": delta}),
                )?;
            }
            Protocolo::Cdp => {
                let ses = self.sesion(None)?;
                let h = self.cdp("Page.getNavigationHistory", json!({}), Some(&ses), 30.0)?;
                let i = h.get("currentIndex").and_then(Value::as_i64).unwrap_or(0) + delta;
                let entradas = h
                    .get("entries")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if i < 0 || i as usize >= entradas.len() {
                    return Err(Error::new("No hay más historial hacia allá."));
                }
                self.cdp(
                    "Page.navigateToHistoryEntry",
                    json!({"entryId": entradas[i as usize].get("id")}),
                    Some(&ses),
                    30.0,
                )?;
                crate::util::dormir(0.3);
            }
        }
        Ok(())
    }

    pub fn recargar(&self, sin_cache: bool) -> Resultado<()> {
        match self.protocolo {
            Protocolo::Bidi => {
                let ctx = self.ctx()?;
                let mut params = json!({"context": ctx, "wait": "complete"});
                if sin_cache {
                    params["ignoreCache"] = json!(true);
                }
                if let Err(e) = self.comando_t("browsingContext.reload", params, 45.0) {
                    if !e.0.contains("ignoreCache") {
                        // Firefox 159 todavía no lo soporta: recarga normal
                        return Err(e);
                    }
                    let ctx = self.ctx()?;
                    self.comando_t(
                        "browsingContext.reload",
                        json!({"context": ctx, "wait": "complete"}),
                        45.0,
                    )?;
                }
            }
            Protocolo::Cdp => {
                let ses = self.sesion(None)?;
                self.cdp("Page.reload", json!({"ignoreCache": sin_cache}), Some(&ses), 30.0)?;
                crate::util::dormir(0.3);
                self.esperar_cargado(None, 30.0)?;
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------ JavaScript

    fn valor(&self, v: &Value) -> Value {
        match self.protocolo {
            Protocolo::Bidi => match v {
                Value::Object(o) if o.contains_key("sharedId") => v.clone(),
                Value::Null => json!({"type": "null"}),
                Value::Bool(b) => json!({"type": "boolean", "value": b}),
                Value::Number(n) => json!({"type": "number", "value": n}),
                otro => json!({"type": "string", "value": str_python(otro)}),
            },
            Protocolo::Cdp => match v {
                Value::Object(o) if o.contains_key("objectId") => json!({"objectId": o["objectId"]}),
                otro => json!({"value": otro}),
            },
        }
    }

    /// Corre una función en la pestaña actual: {"type", "value"} o, si es un elemento, {"type": "node", "nodo"}.
    pub fn js(&self, funcion: &str, args: &[Value], sandbox: &str, timeout: f64) -> Resultado<Value> {
        let argumentos: Vec<Value> = args.iter().map(|a| self.valor(a)).collect();
        match self.protocolo {
            Protocolo::Bidi => {
                let ctx = self.pagina()?;
                let r = self.comando_t(
                    "script.callFunction",
                    json!({"functionDeclaration": funcion, "target": {"context": ctx, "sandbox": sandbox},
                           "arguments": argumentos, "awaitPromise": true, "resultOwnership": "none"}),
                    timeout,
                )?;
                if r.get("type").and_then(Value::as_str) == Some("exception") {
                    let detalle = sub(&r, "exceptionDetails");
                    let t = so(detalle.get("text"));
                    let t = if t.is_empty() {
                        "Error de JavaScript".to_string()
                    } else {
                        t
                    };
                    let t = self.ocultar(&t);
                    return Err(Error(t.strip_prefix("Error: ").unwrap_or(&t).to_string()));
                }
                let v = o_vacio(r.get("result"));
                if v.get("type").and_then(Value::as_str) == Some("node") && verdad(v.get("sharedId")) {
                    return Ok(json!({"type": "node", "nodo": {"sharedId": v["sharedId"]}}));
                }
                Ok(v)
            }
            Protocolo::Cdp => {
                let pagina = self.pagina()?;
                let ses = self.sesion(Some(&pagina))?;
                let mut r = Value::Null;
                for intento in 0..2 {
                    let mundo = self.mundo(sandbox)?;
                    match self.cdp(
                        "Runtime.callFunctionOn",
                        json!({"functionDeclaration": funcion, "executionContextId": mundo, "arguments": argumentos,
                               "awaitPromise": true, "returnByValue": false, "userGesture": true}),
                        Some(&ses),
                        timeout,
                    ) {
                        Ok(x) => {
                            r = x;
                            break;
                        }
                        Err(e) => {
                            // El contexto se fue (la página navegó): se crea otro mundo y se reintenta una vez.
                            if intento > 0 || !e.0.to_lowercase().contains("context") {
                                return Err(e);
                            }
                            self.estado().mundos.retain(|k, _| k.0 != ses);
                        }
                    }
                }
                if let Some(d) = r.get("exceptionDetails").filter(|d| verdad(Some(d))) {
                    let t = so(o_bien(sub(d, "exception").get("description"), d.get("text")));
                    let t = if t.is_empty() {
                        "Error de JavaScript".to_string()
                    } else {
                        t
                    };
                    let t = t.split("\n    at ").next().unwrap_or("").to_string();
                    let t = self.ocultar(&t);
                    return Err(Error(t.strip_prefix("Error: ").unwrap_or(&t).to_string()));
                }
                let v = o_vacio(r.get("result"));
                if v.get("subtype").and_then(Value::as_str) == Some("node") && verdad(v.get("objectId")) {
                    return Ok(json!({"type": "node", "nodo": {"objectId": v["objectId"]}}));
                }
                Ok(json!({"type": campo(&v, "type"), "value": campo(&v, "value")}))
            }
        }
    }

    /// Lo que pide Claude con navegador_evaluar, en su propio mundo: (excepción, texto, pila).
    pub fn evaluar(&self, codigo: &str) -> Resultado<(bool, String, Vec<String>)> {
        let r = match self.protocolo {
            Protocolo::Bidi => {
                let ctx = self.pagina()?;
                self.comando_t(
                    "script.evaluate",
                    json!({"expression": codigo, "awaitPromise": true,
                           "target": {"context": ctx, "sandbox": SANDBOX_EVAL}}),
                    30.0,
                )?
            }
            Protocolo::Cdp => {
                self.pagina()?;
                let mundo = self.mundo(SANDBOX_EVAL)?;
                let ses = self.sesion(None)?;
                self.cdp(
                    "Runtime.evaluate",
                    json!({"expression": codigo, "contextId": mundo, "awaitPromise": true, "returnByValue": true}),
                    Some(&ses),
                    30.0,
                )?
            }
        };
        let excepcion = match self.protocolo {
            Protocolo::Bidi => (r.get("type").and_then(Value::as_str) == Some("exception"))
                .then(|| sub(&r, "exceptionDetails").clone()),
            Protocolo::Cdp => r.get("exceptionDetails").filter(|d| verdad(Some(d))).cloned(),
        };
        if let Some(d) = excepcion {
            let t = match self.protocolo {
                Protocolo::Bidi => so(d.get("text")),
                Protocolo::Cdp => so(o_bien(sub(&d, "exception").get("description"), d.get("text")))
                    .split("\n    at ")
                    .next()
                    .unwrap_or("")
                    .to_string(),
            };
            return Ok((true, t, pila(sub(&d, "stackTrace").get("callFrames"))));
        }
        let valor = o_vacio(r.get("result"));
        let t = match valor.get("value") {
            Some(v) => str_python(v),
            None => String::new(),
        };
        Ok((false, t, Vec::new()))
    }

    // ------------------------------------------------------------------ entrada

    fn acciones_bidi(&self, acciones: Value) -> Resultado<()> {
        let ctx = self.ctx()?;
        self.comando(
            "input.performActions",
            json!({"context": ctx, "actions": acciones}),
        )?;
        let ctx = self.ctx()?;
        self.comando("input.releaseActions", json!({"context": ctx}))?;
        Ok(())
    }

    /// (x, y, ancho, alto, scrollX, scrollY) de un elemento (CDP).
    fn caja(&self, nodo: &Value) -> Resultado<[f64; 6]> {
        let ses = self.sesion(None)?;
        let r = self.cdp(
            "Runtime.callFunctionOn",
            json!({"functionDeclaration": "function () { const r = this.getBoundingClientRect(); return JSON.stringify([r.left, r.top, r.width, r.height, scrollX, scrollY]); }",
                   "objectId": nodo.get("objectId"), "returnByValue": true}),
            Some(&ses),
            30.0,
        )?;
        let t = r
            .get("result")
            .and_then(|x| x.get("value"))
            .and_then(Value::as_str)
            .unwrap_or("[]");
        let v: Vec<f64> = serde_json::from_str(t).map_err(|e| Error(e.to_string()))?;
        if v.len() != 6 {
            return Err(Error("not enough values to unpack".into()));
        }
        Ok([v[0], v[1], v[2], v[3], v[4], v[5]])
    }

    pub fn clic(&self, nodo: &Value) -> Resultado<()> {
        match self.protocolo {
            Protocolo::Bidi => self.acciones_bidi(json!([{"type": "pointer", "id": "raton", "parameters": {"pointerType": "mouse"},
                "actions": [{"type": "pointerMove", "x": 0, "y": 0, "origin": {"type": "element", "element": nodo}},
                            {"type": "pointerDown", "button": 0}, {"type": "pointerUp", "button": 0}]}])),
            Protocolo::Cdp => {
                let c = self.caja(nodo)?;
                let (x, y) = (c[0] + c[2] / 2.0, c[1] + c[3] / 2.0);
                let ses = self.sesion(None)?;
                self.cdp("Input.dispatchMouseEvent", json!({"type": "mouseMoved", "x": x, "y": y}), Some(&ses), 30.0)?;
                self.cdp(
                    "Input.dispatchMouseEvent",
                    json!({"type": "mousePressed", "x": x, "y": y, "button": "left", "clickCount": 1}),
                    Some(&ses),
                    30.0,
                )?;
                self.cdp(
                    "Input.dispatchMouseEvent",
                    json!({"type": "mouseReleased", "x": x, "y": y, "button": "left", "clickCount": 1}),
                    Some(&ses),
                    30.0,
                )?;
                Ok(())
            }
        }
    }

    pub fn escribir_texto(&self, t: &str) -> Resultado<()> {
        match self.protocolo {
            Protocolo::Bidi => {
                let mut acciones = Vec::new();
                for c in t.chars() {
                    acciones.push(json!({"type": "keyDown", "value": c.to_string()}));
                    acciones.push(json!({"type": "keyUp", "value": c.to_string()}));
                }
                if !acciones.is_empty() {
                    self.acciones_bidi(json!([{"type": "key", "id": "teclado", "actions": acciones}]))?;
                }
                Ok(())
            }
            Protocolo::Cdp => {
                if !t.is_empty() {
                    let ses = self.sesion(None)?;
                    self.cdp("Input.insertText", json!({"text": t}), Some(&ses), 30.0)?;
                }
                Ok(())
            }
        }
    }

    pub fn tecla(&self, partes: &[String]) -> Resultado<()> {
        match self.protocolo {
            Protocolo::Bidi => {
                let valores: Vec<String> = partes
                    .iter()
                    .map(|p| {
                        TECLAS_BIDI
                            .iter()
                            .find(|(k, _)| k == p)
                            .map_or(p.clone(), |(_, v)| v.to_string())
                    })
                    .collect();
                let mut acciones: Vec<Value> = valores
                    .iter()
                    .map(|v| json!({"type": "keyDown", "value": v}))
                    .collect();
                acciones.extend(valores.iter().rev().map(|v| json!({"type": "keyUp", "value": v})));
                self.acciones_bidi(json!([{"type": "key", "id": "teclado", "actions": acciones}]))
            }
            Protocolo::Cdp => {
                let ses = self.sesion(None)?;
                let mods: i64 = partes.iter().filter_map(|p| modificador(p)).sum();
                let Some(principal) = partes.iter().rev().find(|p| modificador(p).is_none()) else {
                    return Ok(());
                };
                let (key, code, vk, mut txt) = match TECLAS_CDP.iter().find(|t| t.0 == principal) {
                    Some(t) => (t.1.to_string(), t.2.to_string(), t.3, t.4.to_string()),
                    None => {
                        let alfa = !principal.is_empty() && principal.chars().all(char::is_alphabetic);
                        let digito = !principal.is_empty() && principal.chars().all(|c| c.is_ascii_digit());
                        let code = if alfa {
                            format!("Key{}", principal.to_uppercase())
                        } else if digito {
                            format!("Digit{principal}")
                        } else {
                            String::new()
                        };
                        let alnum = !principal.is_empty() && principal.chars().all(char::is_alphanumeric);
                        let vk = if alnum {
                            principal.to_uppercase().chars().next().map_or(0, |c| c as i64)
                        } else {
                            0
                        };
                        (principal.clone(), code, vk, principal.clone())
                    }
                };
                if mods & (1 | 2 | 4) != 0 {
                    txt = String::new();
                }
                let base = json!({"key": key, "code": code, "windowsVirtualKeyCode": vk, "nativeVirtualKeyCode": vk, "modifiers": mods});
                let mut abajo = base.clone();
                abajo["type"] = json!(if txt.is_empty() { "rawKeyDown" } else { "keyDown" });
                abajo["text"] = json!(txt);
                abajo["unmodifiedText"] = json!(txt);
                self.cdp("Input.dispatchKeyEvent", abajo, Some(&ses), 30.0)?;
                let mut arriba = base;
                arriba["type"] = json!("keyUp");
                self.cdp("Input.dispatchKeyEvent", arriba, Some(&ses), 30.0)?;
                Ok(())
            }
        }
    }

    pub fn captura(&self, nodo: Option<&Value>, pagina_entera: bool) -> Resultado<String> {
        let r = match self.protocolo {
            Protocolo::Bidi => {
                let ctx = self.pagina()?;
                let mut params = json!({"context": ctx, "format": {"type": "image/jpeg", "quality": 0.8}});
                if let Some(n) = nodo {
                    params["clip"] = json!({"type": "element", "element": n});
                } else if pagina_entera {
                    params["origin"] = json!("document");
                }
                self.comando_t("browsingContext.captureScreenshot", params, 30.0)?
            }
            Protocolo::Cdp => {
                self.pagina()?;
                let mut params = json!({"format": "jpeg", "quality": 80});
                if let Some(n) = nodo {
                    let c = self.caja(n)?;
                    params["clip"] = json!({"x": c[0] + c[4], "y": c[1] + c[5], "width": c[2].max(1.0), "height": c[3].max(1.0), "scale": 1});
                    params["captureBeyondViewport"] = json!(true);
                } else if pagina_entera {
                    params["captureBeyondViewport"] = json!(true);
                }
                let ses = self.sesion(None)?;
                self.cdp("Page.captureScreenshot", params, Some(&ses), 30.0)?
            }
        };
        r.get("data")
            .and_then(Value::as_str)
            .map(String::from)
            .ok_or_else(|| Error("'data'".into()))
    }

    pub fn cookies(&self) -> Resultado<Vec<String>> {
        match self.protocolo {
            Protocolo::Bidi => Ok(self
                .comando("storage.getCookies", json!({}))?
                .get("cookies")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|c| s(sub(c, "value").get("value")))
                .collect()),
            Protocolo::Cdp => {
                let lista = match self.cdp("Storage.getCookies", json!({}), None, 30.0) {
                    Ok(r) => r,
                    Err(_) => {
                        let ses = self.sesion(None)?;
                        self.cdp("Network.getAllCookies", json!({}), Some(&ses), 30.0)?
                    }
                };
                Ok(lista
                    .get("cookies")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|c| s(c.get("value")))
                    .collect())
            }
        }
    }

    pub fn subir(&self, nodo: &Value, rutas: &[String]) -> Resultado<()> {
        match self.protocolo {
            Protocolo::Bidi => {
                let ctx = self.ctx()?;
                self.comando(
                    "input.setFiles",
                    json!({"context": ctx, "element": nodo, "files": rutas}),
                )?;
            }
            Protocolo::Cdp => {
                let ses = self.sesion(None)?;
                self.cdp(
                    "DOM.setFileInputFiles",
                    json!({"files": rutas, "objectId": nodo.get("objectId")}),
                    Some(&ses),
                    30.0,
                )?;
            }
        }
        Ok(())
    }

    pub fn permitir_descargas(&self, carpeta: &Path) -> Resultado<()> {
        let c = carpeta.to_string_lossy();
        match self.protocolo {
            Protocolo::Bidi => self.comando(
                "browser.setDownloadBehavior",
                json!({"downloadBehavior": {"type": "allowed", "destinationFolder": c}}),
            )?,
            Protocolo::Cdp => self.cdp(
                "Browser.setDownloadBehavior",
                json!({"behavior": "allowAndName", "downloadPath": c, "eventsEnabled": true}),
                None,
                30.0,
            )?,
        };
        Ok(())
    }

    pub fn negar_descargas(&self) {
        match self.protocolo {
            Protocolo::Bidi => {
                let _ = self.comando(
                    "browser.setDownloadBehavior",
                    json!({"downloadBehavior": {"type": "denied"}}),
                );
            }
            Protocolo::Cdp => self.intentar(
                "Browser.setDownloadBehavior",
                json!({"behavior": "deny", "eventsEnabled": true}),
                None,
            ),
        }
    }

    pub fn cancelar_descarga(&self, id: &str) -> bool {
        match self.protocolo {
            Protocolo::Bidi => false, // BiDi todavía no tiene cómo cancelar una descarga que ya empezó
            Protocolo::Cdp => self
                .cdp("Browser.cancelDownload", json!({"guid": id}), None, 30.0)
                .is_ok(),
        }
    }
}

/// Si la pestaña muestra algo que no se lee (file://, about:config, chrome://…), la manda a about:blank (con
/// `navegar`) y da el error; si no, nada.
pub fn revisar_pagina(url: &str, navegar: impl FnOnce(&str)) -> Resultado<()> {
    if url_permitida(url) {
        return Ok(());
    }
    navegar("about:blank");
    Err(Error(format!(
        "La pestaña tenía un archivo del equipo o una página interna del navegador ({}:): eso no se lee y la \
         dejé en blanco. Los archivos de la carpeta de Claude se leen con archivos_leer.",
        crate::url::partir(url).scheme
    )))
}

/// Un GET sin cuerpo a 127.0.0.1 (para `/json/version` de CDP): el cuerpo de la respuesta.
pub fn http_get_local(puerto: u16, ruta: &str) -> Result<String, String> {
    use std::io::{Read, Write};
    let dir = std::net::SocketAddr::from(([127, 0, 0, 1], puerto));
    let mut s = std::net::TcpStream::connect_timeout(&dir, Duration::from_secs(5))
        .map_err(|e| format!("<urlopen error {}>", crate::ws::texto_os(&e)))?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    s.write_all(
        format!("GET {ruta} HTTP/1.1\r\nHost: 127.0.0.1:{puerto}\r\nConnection: close\r\n\r\n").as_bytes(),
    )
    .map_err(|e| crate::ws::texto_os(&e))?;
    // El servidor de CDP no siempre cierra la conexión: se lee hasta tener las cabeceras y el Content-Length.
    let mut b = Vec::new();
    let mut trozo = [0u8; 8192];
    loop {
        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
            let cab = String::from_utf8_lossy(&b[..i]).to_string();
            let largo = cab
                .lines()
                .find_map(|l| {
                    l.split_once(':')
                        .filter(|(k, _)| k.trim().eq_ignore_ascii_case("content-length"))
                })
                .and_then(|(_, v)| v.trim().parse::<usize>().ok());
            if largo.is_some_and(|n| b.len() >= i + 4 + n) {
                break;
            }
        }
        let n = s.read(&mut trozo).map_err(|e| crate::ws::texto_os(&e))?;
        if n == 0 {
            break;
        }
        b.extend_from_slice(&trozo[..n]);
    }
    let t = String::from_utf8_lossy(&b).into_owned();
    let (cab, cuerpo) = t.split_once("\r\n\r\n").ok_or("respuesta HTTP inválida")?;
    if !cab.split_whitespace().nth(1).is_some_and(|c| c.starts_with('2')) {
        return Err(format!(
            "HTTP Error {}",
            cab.split_whitespace().nth(1).unwrap_or("?")
        ));
    }
    Ok(cuerpo.to_string())
}

// ---------------------------------------------------------------------- el navegador que está corriendo

pub fn nav_estado() -> PathBuf {
    crate::util::runtime().join("navegador-claude.json")
}

pub fn nav_perfil() -> PathBuf {
    match std::env::var("VORTEX_NAVEGADOR_PERFIL")
        .ok()
        .filter(|v| !v.is_empty())
    {
        Some(p) => PathBuf::from(p),
        None => crate::util::datos_home().join("vortex/navegador-claude"),
    }
}

pub fn perfil_de(nombre: &str) -> PathBuf {
    let p = nav_perfil();
    if nombre == "firefox" {
        return p;
    }
    let base = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    p.with_file_name(format!("{base}-{nombre}"))
}

/// El navegador de Claude que está corriendo ({pid, puerto, nombre, protocolo}), o None.
pub fn leer_estado_navegador() -> Option<Map<String, Value>> {
    let ruta = nav_estado();
    let mut estado: Map<String, Value> = serde_json::from_str(&std::fs::read_to_string(&ruta).ok()?).ok()?;
    let pid = estado
        .get("pid")
        .and_then(|p| p.as_i64().or_else(|| p.as_str().and_then(|s| s.parse().ok())))?;
    if !pid_vivo(pid) {
        return None;
    }
    // Que ese pid siga siendo el navegador de Claude (con su perfil) y no otro programa que heredó el número.
    let linea = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let linea = String::from_utf8_lossy(&linea).replace('\0', " ");
    if let Some(perfil) = estado.get("perfil").filter(|p| verdad(Some(p))).map(str_python)
        && !linea.contains(&perfil)
    {
        let _ = std::fs::remove_file(&ruta);
        return None;
    }
    estado.entry("nombre").or_insert(json!("firefox"));
    estado.entry("protocolo").or_insert(json!("bidi"));
    estado.get("puerto")?;
    Some(estado)
}

#[allow(unsafe_code)] // kill(pid, 0): solo pregunta si existe
pub fn pid_vivo(pid: i64) -> bool {
    if pid <= 0 || pid > i64::from(i32::MAX) {
        return false;
    }
    // SAFETY: la señal 0 no hace nada; solo revisa que el proceso exista y sea nuestro.
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

static NAV: Mutex<Option<Arc<Navegador>>> = Mutex::new(None);

pub const NO_ABIERTO: &str = crate::textos::NO_ABIERTO;

/// La conexión con el navegador de Claude (la abre la primera vez).
pub fn navegador() -> Resultado<Arc<Navegador>> {
    crate::util::revisar_permiso()?;
    let estado = leer_estado_navegador();
    let mut guardado = NAV.lock().unwrap_or_else(|p| p.into_inner());
    let Some(estado) = estado else {
        if let Some(n) = guardado.take() {
            n.cerrar();
        }
        return Err(Error::new(NO_ABIERTO));
    };
    let puerto = estado
        .get("puerto")
        .and_then(|p| p.as_u64().or_else(|| p.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(0) as u16;
    if let Some(n) = guardado.as_ref()
        && n.vivo()
        && n.puerto == puerto
    {
        return Ok(Arc::clone(n));
    }
    if let Some(n) = guardado.take() {
        n.cerrar();
    }
    let nombre = estado
        .get("nombre")
        .map(str_python)
        .unwrap_or_else(|| "firefox".into());
    let r = if estado.get("protocolo").and_then(Value::as_str) == Some("cdp") {
        Navegador::chromium(puerto, &nombre)
    } else {
        Navegador::firefox(puerto)
    };
    let n = Arc::new(r.map_err(|e| Error(format!("No pude conectarme al navegador de Claude: {e}")))?);
    *guardado = Some(Arc::clone(&n));
    Ok(n)
}

/// La pestaña: navegador nuevo, un navegador falso para las pruebas de `pagina`.
#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tapa_secretos() {
        let mut e = Estado::default();
        e.secretos_de_cabeceras(Some(&json!({"Cookie": "a=valor1234; b=otro5678", "Authorization": "Bearer abcdefgh123", "X-Normal": "hola"})));
        e.secretos_de_cabeceras(Some(
            &json!([{"name": "Set-Cookie", "value": {"type": "string", "value": "sid=zzzz9999; Path=/"}}]),
        ));
        let t = e.ocultar("valor1234 y otro5678 y zzzz9999 y abcdefgh123 y hola");
        assert_eq!(t, "[oculto] y [oculto] y [oculto] y [oculto] y hola");
        assert_eq!(
            e.ocultar("Authorization: Bearer xyzxyzxyz"),
            "Authorization: Bearer [oculto]"
        );
        assert_eq!(e.ocultar("eyJabcde.fghijkl.mnopqrs"), "[token oculto]");
        assert_eq!(e.ocultar("password=hunter22&x=1"), "password=[oculto]&x=1");
        assert_eq!(
            e.ocultar("\"api_key\": \"sk-12345\""),
            "\"api_key\": \"[oculto]\""
        );
    }

    #[test]
    fn eventos_bidi() {
        let mut e = Estado {
            seq: 3,
            ..Default::default()
        };
        e.evento_bidi("log.entryAdded", &json!({"type": "javascript", "level": "error", "text": "x is not defined",
            "stackTrace": {"callFrames": [{"functionName": "", "url": "http://h/a.js?token=1", "lineNumber": 4, "columnNumber": 9}]}}));
        let c = &e.consola[0];
        assert_eq!(
            (c.tipo.as_str(), c.nivel.as_str(), c.texto.as_str()),
            ("javascript", "error", "x is not defined")
        );
        assert_eq!(c.pila, ["(anónima) (http://h/a.js?token=[oculto]:5:10)"]);
        e.evento_bidi("network.beforeRequestSent", &json!({"context": "c", "request": {"request": "7", "method": "GET", "url": "http://h/", "headers": []}}));
        e.evento_bidi(
            "network.responseCompleted",
            &json!({"request": {"request": "7", "timings": {"requestTime": 10.0, "responseEnd": 52.6}},
            "response": {"status": 404, "statusText": "Not Found", "bytesReceived": 100}}),
        );
        let (_, r) = &e.red.valores()[0];
        assert_eq!(r["estado"], 404);
        assert_eq!(r["ms"], 43);
        assert_eq!(r["metodo"], "GET");
        e.evento_bidi(
            "browsingContext.downloadWillBegin",
            &json!({"navigation": "n1", "url": "http://h/x.zip", "suggestedFilename": "x.zip"}),
        );
        e.evento_bidi(
            "browsingContext.downloadEnd",
            &json!({"navigation": "n1", "status": "complete", "filepath": "/t/x.zip"}),
        );
        let (_, d) = &e.descargas.valores()[0];
        assert_eq!(
            (d["estado"].as_str(), d["nombre"].as_str()),
            (Some("completa"), Some("x.zip"))
        );
    }

    #[test]
    fn eventos_cdp() {
        let mut e = Estado::default();
        e.pestana_de.insert("S".into(), "P".into());
        let msg = json!({"sessionId": "S"});
        e.evento_cdp("Runtime.consoleAPICalled", &json!({"type": "warning", "args": [{"type": "string", "value": "ojo"}, {"type": "number", "value": 3}, {"type": "undefined"}]}), &msg);
        let c = &e.consola[0];
        assert_eq!(
            (c.nivel.as_str(), c.metodo.as_deref(), c.texto.as_str()),
            ("warn", Some("warn"), "ojo 3 undefined")
        );
        e.evento_cdp(
            "Runtime.exceptionThrown",
            &json!({"exceptionDetails": {"exception": {"description": "Error: malo\n    at f (x.js:1:1)"}}}),
            &msg,
        );
        assert_eq!(e.consola[1].texto, "Error: malo");
        assert!(
            e.evento_cdp(
                "Page.javascriptDialogOpening",
                &json!({"type": "alert", "message": "hola"}),
                &msg
            )
            .is_some()
        );
        e.evento_cdp("Network.requestWillBeSent", &json!({"requestId": "r1", "request": {"method": "POST", "url": "http://h/api", "headers": {"Authorization": "Bearer secreto123"}}, "timestamp": 1.0}), &msg);
        e.evento_cdp(
            "Network.loadingFailed",
            &json!({"requestId": "r1", "errorText": "net::ERR_FAILED"}),
            &msg,
        );
        let (_, r) = &e.red.valores()[0];
        assert_eq!(
            (r["metodo"].as_str(), r["error"].as_str(), r["contexto"].as_str()),
            (Some("POST"), Some("net::ERR_FAILED"), Some("P"))
        );
        assert!(e.secretos.contains("secreto123"));
    }

    /// Era la parte de pruebas/mcp-navegador.py que cargaba el módulo de Python con un navegador falso: si una
    /// pestaña llega a mostrar un archivo del equipo, no se lee y se vacía.
    #[test]
    fn una_pestana_que_no_se_lee_se_vacia() {
        for (url, debe) in [
            ("file:///etc/passwd", false),
            ("view-source:http://x/", false),
            ("about:config", false),
            ("chrome://settings", false),
            ("http://127.0.0.1/", true),
            ("about:blank", true),
        ] {
            let mut ido = Vec::new();
            let r = revisar_pagina(url, |u| ido.push(u.to_string()));
            assert_eq!(r.is_ok(), debe, "{url}");
            if !debe {
                assert_eq!(ido, ["about:blank"]);
                assert!(r.unwrap_err().0.contains("eso no se lee y la dejé en blanco"));
            } else {
                assert!(ido.is_empty());
            }
        }
    }

    #[test]
    fn el_orden_y_el_tope() {
        let mut o = Ordenado::default();
        for i in 0..60 {
            o.entrada(&i.to_string(), 50, Map::new);
        }
        let v = o.valores();
        assert_eq!(v.len(), 50);
        assert_eq!(v[0].0, "10");
    }
}

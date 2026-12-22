//! Modelos en la nube con tu propia llave de API («tokens»): OpenRouter, OpenAI, Anthropic (Claude), Google
//! Gemini, Groq, DeepSeek, Mistral o cualquier servidor compatible con OpenAI (también uno local, como un
//! proxy de APIs gratis o LM Studio). Platican en el mismo chat que los modelos de Ollama.
//!
//! Solo hay dos formatos que hablar: el de OpenAI (`/chat/completions`, que copian casi todos, Gemini
//! incluido) y el de Anthropic (`/messages`). Las respuestas llegan en streaming (SSE: líneas `data: {…}`).
//!
//! **Dónde se guarda cada cosa** (en `DATOS`, nunca en el repo):
//! - `nube.json`: los proveedores (nombre, formato, dirección y modelos). Sin llaves.
//! - `llaves.json`: las llaves, con permisos 600 (solo tu usuario las lee). Si alguien le abre los permisos,
//!   se vuelven a cerrar al leerlo.
//!
//! Una llave nunca sale en un error ni en el registro: si el servidor la repite en su mensaje, se tapa.
//! Por `https://` la llave viaja por la entrada de `openssl s_client` (no en sus argumentos, que se ven en
//! `ps`).
//!
//! En el chat, un modelo de la nube se llama «Proveedor · modelo» (los nombres de Ollama nunca llevan
//! espacios, así que no se confunden).

use crate::http::{Cancelar, Destino, ErrHttp, Respuesta, pedir_con};
use crate::ollama::{Estadisticas, SeparadorPensar};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Entre el proveedor y el modelo, en el nombre que ve el chat.
pub const SEPARADOR: &str = " · ";
/// Cuánto se espera sin que llegue nada (los modelos que piensan pueden tardar en soltar el primer trozo).
const ESPERA_CHAT: Duration = Duration::from_secs(300);
const ESPERA_LISTA: Duration = Duration::from_secs(20);
/// La versión de la API de Anthropic que se pide.
const VERSION_ANTHROPIC: &str = "2023-06-01";
/// Lo más largo que puede contestar un modelo de Anthropic (su API lo pide siempre).
const MAX_TOKENS_ANTHROPIC: u32 = 8192;
/// Cuántos modelos se ponen solos al probar una llave, si la API trae muchísimos.
const MAX_SUGERIDOS: usize = 15;

/// Cómo se le habla a la API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    /// `/chat/completions` con `Authorization: Bearer`: OpenAI y todos los compatibles.
    OpenAI,
    /// `/messages` con `x-api-key`: Anthropic (Claude).
    Anthropic,
}

impl Formato {
    pub fn clave(self) -> &'static str {
        match self {
            Formato::OpenAI => "openai",
            Formato::Anthropic => "anthropic",
        }
    }

    pub fn de_clave(clave: &str) -> Formato {
        if clave == "anthropic" {
            Formato::Anthropic
        } else {
            Formato::OpenAI
        }
    }
}

/// Un proveedor conocido: lo que se llena solo al elegirlo en Ajustes.
#[derive(Debug, Clone, Copy)]
pub struct Plantilla {
    pub nombre: &'static str,
    pub formato: Formato,
    pub url: &'static str,
    /// Dónde sacas la llave.
    pub pagina: &'static str,
}

pub const PLANTILLAS: &[Plantilla] = &[
    Plantilla {
        nombre: "OpenRouter",
        formato: Formato::OpenAI,
        url: "https://openrouter.ai/api/v1",
        pagina: "https://openrouter.ai/keys",
    },
    Plantilla {
        nombre: "OpenAI",
        formato: Formato::OpenAI,
        url: "https://api.openai.com/v1",
        pagina: "https://platform.openai.com/api-keys",
    },
    Plantilla {
        nombre: "Anthropic",
        formato: Formato::Anthropic,
        url: "https://api.anthropic.com/v1",
        pagina: "https://console.anthropic.com/settings/keys",
    },
    Plantilla {
        nombre: "Gemini",
        formato: Formato::OpenAI,
        url: "https://generativelanguage.googleapis.com/v1beta/openai",
        pagina: "https://aistudio.google.com/apikey",
    },
    Plantilla {
        nombre: "Groq",
        formato: Formato::OpenAI,
        url: "https://api.groq.com/openai/v1",
        pagina: "https://console.groq.com/keys",
    },
    Plantilla {
        nombre: "DeepSeek",
        formato: Formato::OpenAI,
        url: "https://api.deepseek.com/v1",
        pagina: "https://platform.deepseek.com/api_keys",
    },
    Plantilla {
        nombre: "Mistral",
        formato: Formato::OpenAI,
        url: "https://api.mistral.ai/v1",
        pagina: "https://console.mistral.ai/api-keys",
    },
    Plantilla {
        nombre: "Otro",
        formato: Formato::OpenAI,
        url: "",
        pagina: "",
    },
];

/// Un proveedor que agregaste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proveedor {
    pub nombre: String,
    pub formato: Formato,
    /// La dirección base de la API (`https://…/v1`), sin «/» al final.
    pub url: String,
    /// Los modelos que salen en el chat.
    pub modelos: Vec<String>,
}

impl Proveedor {
    fn a_json(&self) -> Value {
        json!({
            "nombre": self.nombre, "formato": self.formato.clave(), "url": self.url, "modelos": self.modelos,
        })
    }

    fn de_json(v: &Value) -> Option<Proveedor> {
        let texto = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let nombre = texto("nombre");
        let url = texto("url");
        if nombre.is_empty() || url.is_empty() {
            return None;
        }
        Some(Proveedor {
            nombre,
            formato: Formato::de_clave(&texto("formato")),
            url,
            modelos: v
                .get("modelos")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
        })
    }

    fn destino(&self) -> Destino {
        Destino::de_url_web(&self.url)
    }

    /// Lo que sale en un error: el host, para saber a dónde se habló.
    fn host(&self) -> String {
        self.destino().host
    }
}

/// El nombre que ve el chat: «Proveedor · modelo».
pub fn id_modelo(proveedor: &str, modelo: &str) -> String {
    format!("{proveedor}{SEPARADOR}{modelo}")
}

/// `Some((proveedor, modelo))` si ese nombre del chat es de la nube.
pub fn separar(id: &str) -> Option<(&str, &str)> {
    id.split_once(SEPARADOR)
        .filter(|(p, m)| !p.is_empty() && !m.is_empty())
}

pub fn es_de_la_nube(id: &str) -> bool {
    separar(id).is_some()
}

/// Lo que regresa resolver un modelo del chat: a quién, con qué llave y qué modelo.
#[derive(Clone)]
pub struct Destinatario {
    pub proveedor: Proveedor,
    pub llave: Option<String>,
    pub modelo: String,
}

/// `{:?}` nunca enseña la llave (un `dbg!` o un registro de más no la puede sacar).
impl std::fmt::Debug for Destinatario {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Destinatario")
            .field("proveedor", &self.proveedor)
            .field("llave", &self.llave.as_ref().map(|_| "••••"))
            .field("modelo", &self.modelo)
            .finish()
    }
}

/// Los proveedores y sus llaves.
pub struct Nube {
    carpeta: PathBuf,
    proveedores: Vec<Proveedor>,
    llaves: BTreeMap<String, String>,
}

/// Escribe con permisos 600 desde el principio (nunca queda un momento legible para otros) y con
/// `rename`, para que un corte a la mitad no deje el archivo roto.
fn escribir_privado(ruta: &Path, contenido: &str) -> std::io::Result<()> {
    if let Some(p) = ruta.parent() {
        std::fs::create_dir_all(p)?;
    }
    let temporal = ruta.with_extension("tmp");
    let _ = std::fs::remove_file(&temporal);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporal)?;
    let r = f
        .write_all(contenido.as_bytes())
        .and_then(|()| f.sync_all())
        .and_then(|()| std::fs::rename(&temporal, ruta));
    if r.is_err() {
        // Que no quede una copia de las llaves a medias.
        let _ = std::fs::remove_file(&temporal);
    }
    r
}

fn escribir(ruta: &Path, contenido: &str) -> std::io::Result<()> {
    if let Some(p) = ruta.parent() {
        std::fs::create_dir_all(p)?;
    }
    let temporal = ruta.with_extension("tmp");
    std::fs::write(&temporal, contenido)?;
    std::fs::rename(temporal, ruta)
}

fn leer_json(ruta: &Path) -> Value {
    std::fs::read_to_string(ruta)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// Quita espacios y lo que no puede ir en un nombre (el separador del chat).
fn limpiar_nombre(nombre: &str) -> String {
    nombre
        .replace('·', "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl Nube {
    /// Lee los proveedores y las llaves de `datos` (la carpeta de datos de la app).
    pub fn new(datos: &Path) -> Nube {
        let proveedores = leer_json(&datos.join("nube.json"))
            .get("proveedores")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Proveedor::de_json)
            .collect();
        let ruta_llaves = datos.join("llaves.json");
        // Si alguien le abrió los permisos, se cierran otra vez.
        if let Ok(m) = std::fs::metadata(&ruta_llaves)
            && m.permissions().mode() & 0o077 != 0
        {
            let _ = std::fs::set_permissions(&ruta_llaves, std::fs::Permissions::from_mode(0o600));
        }
        let llaves = match leer_json(&ruta_llaves) {
            Value::Object(m) => m
                .into_iter()
                .filter_map(|(k, v)| v.as_str().filter(|s| !s.is_empty()).map(|s| (k, s.to_string())))
                .collect(),
            _ => BTreeMap::new(),
        };
        Nube {
            carpeta: datos.to_path_buf(),
            proveedores,
            llaves,
        }
    }

    pub fn proveedores(&self) -> &[Proveedor] {
        &self.proveedores
    }

    pub fn proveedor(&self, nombre: &str) -> Option<&Proveedor> {
        self.proveedores.iter().find(|p| p.nombre == nombre)
    }

    pub fn tiene_llave(&self, nombre: &str) -> bool {
        self.llaves.contains_key(nombre)
    }

    pub fn llave(&self, nombre: &str) -> Option<&str> {
        self.llaves.get(nombre).map(String::as_str)
    }

    /// Los modelos de todos los proveedores, como los ve el chat («Proveedor · modelo»).
    pub fn nombres_modelos(&self) -> Vec<String> {
        self.proveedores
            .iter()
            .flat_map(|p| p.modelos.iter().map(|m| id_modelo(&p.nombre, m)))
            .collect()
    }

    /// A quién le toca un modelo del chat.
    pub fn resolver(&self, id: &str) -> Option<Destinatario> {
        let (nombre, modelo) = separar(id)?;
        let proveedor = self.proveedor(nombre)?.clone();
        Some(Destinatario {
            llave: self.llave(nombre).map(str::to_string),
            proveedor,
            modelo: modelo.to_string(),
        })
    }

    /// La llave guardada de ese proveedor, solo si `url` es del mismo sitio: al cambiar la dirección no se le
    /// manda tu llave a otro servidor sin que la pegues otra vez.
    pub fn llave_para(&self, nombre: &str, url: &str) -> Option<&str> {
        let destino = Destino::de_url_web(url.trim().trim_end_matches('/'));
        let antes = self.proveedor(nombre)?.destino();
        (antes.host.eq_ignore_ascii_case(&destino.host) && antes.puerto == destino.puerto)
            .then(|| self.llave(nombre))
            .flatten()
    }

    /// Agrega o cambia un proveedor. `anterior` es su nombre de antes (vacío si es nuevo). `llave`: `None` o
    /// vacía deja la que tenía (al editar no hace falta volver a pegarla).
    pub fn guardar(&mut self, anterior: &str, p: Proveedor, llave: Option<&str>) -> Result<(), String> {
        let nombre = limpiar_nombre(&p.nombre);
        if nombre.is_empty() {
            return Err("Ponle un nombre al proveedor.".into());
        }
        if nombre != anterior && self.proveedor(&nombre).is_some() {
            return Err(format!("Ya tienes un proveedor que se llama «{nombre}»."));
        }
        let url = p.url.trim().trim_end_matches('/').to_string();
        let sin_esquema = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))
            .unwrap_or("");
        if sin_esquema.is_empty() || url.chars().any(char::is_whitespace) {
            return Err("La dirección tiene que empezar con https:// (o http:// si es en tu PC).".into());
        }
        // «https://usuario:llave@sitio»: la llave va en su campo, no en la dirección (la dirección sale en los
        // errores y en nube.json, que no es secreto).
        if sin_esquema.split('/').next().is_some_and(|a| a.contains('@')) {
            return Err(
                "La dirección no lleva usuario ni llave: la llave se pega en su propio campo.".into(),
            );
        }
        let llave = llave.map(str::trim).filter(|l| !l.is_empty());
        if llave.is_some_and(|l| l.chars().any(char::is_control) || l.contains(' ')) {
            return Err(
                "La llave tiene espacios o saltos de línea: cópiala otra vez, completa y sola.".into(),
            );
        }
        if llave.is_none() && self.llaves.contains_key(anterior) && self.llave_para(anterior, &url).is_none()
        {
            return Err(
                "Cambiaste la dirección: pega la llave otra vez (no se la mando a otro sitio sola).".into(),
            );
        }
        revisar_cifrado(&url, llave.is_some() || self.llaves.contains_key(anterior))?;
        let mut modelos: Vec<String> = Vec::new();
        for m in &p.modelos {
            let m = m.trim();
            if !m.is_empty() && !m.contains(SEPARADOR) && !modelos.iter().any(|x| x == m) {
                modelos.push(m.to_string());
            }
        }
        let nuevo = Proveedor {
            nombre: nombre.clone(),
            formato: p.formato,
            url,
            modelos,
        };
        let mut proveedores = self.proveedores.clone();
        let mut llaves = self.llaves.clone();
        match proveedores
            .iter()
            .position(|x| x.nombre == anterior && !anterior.is_empty())
        {
            Some(i) => proveedores[i] = nuevo,
            None => proveedores.push(nuevo),
        }
        if !anterior.is_empty()
            && anterior != nombre
            && let Some(vieja) = llaves.remove(anterior)
        {
            llaves.insert(nombre.clone(), vieja);
        }
        if let Some(l) = llave {
            llaves.insert(nombre, l.to_string());
        }
        self.escribir_todo(&proveedores, &llaves)
            .map_err(|e| format!("No pude guardar el proveedor: {e}"))?;
        self.proveedores = proveedores;
        self.llaves = llaves;
        Ok(())
    }

    /// Quita el proveedor y su llave.
    pub fn borrar(&mut self, nombre: &str) -> Result<(), String> {
        let mut proveedores = self.proveedores.clone();
        let mut llaves = self.llaves.clone();
        proveedores.retain(|p| p.nombre != nombre);
        llaves.remove(nombre);
        self.escribir_todo(&proveedores, &llaves)
            .map_err(|e| format!("No pude quitar el proveedor: {e}"))?;
        self.proveedores = proveedores;
        self.llaves = llaves;
        Ok(())
    }

    fn escribir_todo(
        &self,
        proveedores: &[Proveedor],
        llaves: &BTreeMap<String, String>,
    ) -> std::io::Result<()> {
        let lista: Vec<Value> = proveedores.iter().map(Proveedor::a_json).collect();
        let llaves: Map<String, Value> = llaves.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
        // Primero las llaves: si falla, nube.json no apunta a una llave que no existe.
        escribir_privado(
            &self.carpeta.join("llaves.json"),
            &serde_json::to_string_pretty(&Value::Object(llaves))?,
        )?;
        escribir(
            &self.carpeta.join("nube.json"),
            &serde_json::to_string_pretty(&json!({"proveedores": lista}))?,
        )
    }
}

// ---------------------------------------------------------------- hablar con la API

/// Los encabezados con la llave, según el formato.
fn encabezados(p: &Proveedor, llave: Option<&str>) -> Vec<(&'static str, String)> {
    // Algunas APIs (las que van detrás de Cloudflare) rechazan pedidos sin «User-Agent».
    let mut v = vec![("User-Agent", "vortex-local-ai".to_string())];
    match p.formato {
        Formato::OpenAI => {
            if let Some(l) = llave {
                v.push(("Authorization", format!("Bearer {l}")));
            }
        }
        Formato::Anthropic => {
            v.push(("anthropic-version", VERSION_ANTHROPIC.to_string()));
            if let Some(l) = llave {
                v.push(("x-api-key", l.to_string()));
            }
        }
    }
    v
}

/// Tapa la llave si un mensaje la trae (algunos servidores repiten lo que les mandaste).
fn tapar(texto: &str, llave: Option<&str>) -> String {
    match llave.filter(|l| l.len() >= 4) {
        Some(l) => texto.replace(l, "••••"),
        None => texto.to_string(),
    }
}

/// ¿La dirección es de esta PC o de la red de la casa? Ahí sí se puede mandar la llave por http://.
fn es_local(url: &str) -> bool {
    let resto = url.split_once("://").map_or(url, |(_, r)| r);
    let sitio = resto.split(['/', '?', '#']).next().unwrap_or("");
    let host = match sitio.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => sitio.split(':').next().unwrap_or(""),
    }
    .to_ascii_lowercase();
    match host.parse::<std::net::IpAddr>() {
        // 100.64.0.0/10 es la de Tailscale, que ya va cifrada.
        Ok(std::net::IpAddr::V4(ip)) => {
            let [a, b, ..] = ip.octets();
            ip.is_loopback() || ip.is_private() || ip.is_link_local() || (a == 100 && (64..128).contains(&b))
        }
        Ok(std::net::IpAddr::V6(ip)) => {
            ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
        }
        Err(_) => host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local"),
    }
}

/// Por http:// a un sitio de internet la llave viajaría sin cifrar: no se manda.
fn revisar_cifrado(url: &str, con_llave: bool) -> Result<(), String> {
    if con_llave && !url.starts_with("https://") && !es_local(url) {
        return Err(
            "Con http:// tu llave viajaría sin cifrar: usa https:// (http:// solo en tu PC o tu red).".into(),
        );
    }
    Ok(())
}

/// El mensaje de error que trae el cuerpo, en una línea y corto. La llave se tapa ANTES de recortar: si el
/// corte cayera a la mitad de ella, el pedazo ya no se reconocería.
fn detalle_de(cuerpo: &[u8], llave: Option<&str>) -> String {
    let texto = match serde_json::from_slice::<Value>(cuerpo) {
        Ok(v) => {
            // Gemini manda sus errores dentro de una lista: [{"error": {…}}].
            let v = v.get(0).unwrap_or(&v);
            let e = v.get("error").unwrap_or(&v);
            e.get("message")
                .and_then(Value::as_str)
                .or_else(|| e.as_str())
                .or_else(|| v.get("message").and_then(Value::as_str))
                .unwrap_or("")
                .to_string()
        }
        Err(_) => String::from_utf8_lossy(cuerpo).to_string(),
    };
    let linea = tapar(&texto.split_whitespace().collect::<Vec<_>>().join(" "), llave);
    if linea.chars().count() > 200 {
        linea.chars().take(200).collect::<String>() + "…"
    } else {
        linea
    }
}

/// Un error HTTP de la API, en español claro.
fn error_http(p: &Proveedor, codigo: u16, cuerpo: &[u8], modelo: &str, llave: Option<&str>) -> String {
    let n = &p.nombre;
    let detalle = detalle_de(cuerpo, llave);
    let mala_llave = format!("{n} no aceptó tu llave: revísala en Ajustes → Modelos en la nube.");
    let base = match codigo {
        401 => mala_llave,
        // Gemini contesta 400 cuando la llave está mal.
        400 if detalle.to_lowercase().contains("api key") => mala_llave,
        // 403 no siempre es la llave: también es su límite, un modelo sin permiso o el filtro de contenido.
        403 => format!(
            "{n} no permitió el pedido: tu llave no tiene permiso para esto, llegó a su límite o su filtro \
             lo bloqueó."
        ),
        413 => format!("La conversación ya es demasiado larga para {n}: empieza un chat nuevo."),
        402 => format!("Tu cuenta de {n} se quedó sin saldo."),
        404 if modelo.is_empty() => format!("No encontré la API en {} (¿la dirección está bien?).", p.url),
        404 => format!(
            "{n} no tiene el modelo «{modelo}» (o la dirección {} no es la correcta).",
            p.url
        ),
        429 => format!(
            "{n} dice que vas muy rápido o que se acabó tu cuota (la gratis también tiene límite): \
             espera un poco y vuelve a intentar."
        ),
        500..=599 => format!("{n} tiene problemas ahora mismo (error {codigo}). Inténtalo en un rato."),
        _ => format!("{n} contestó con un error ({codigo})."),
    };
    let texto = if detalle.is_empty() {
        base
    } else {
        format!("{base} Dice: «{detalle}»")
    };
    tapar(&texto, llave)
}

fn error_conexion(p: &Proveedor) -> String {
    format!(
        "No me pude conectar con {} ({}). Revisa tu internet o la dirección en Ajustes.",
        p.nombre,
        p.host()
    )
}

/// ¿Ese modelo sirve para platicar? (Las APIs también listan los de embeddings, voz, imágenes…)
fn es_de_chat(id: &str) -> bool {
    let id = id.to_lowercase();
    ![
        "embed",
        "tts",
        "whisper",
        "dall-e",
        "moderation",
        "transcribe",
        "-audio",
        "audio-",
        "image",
        "realtime",
        "rerank",
        "imagen",
        "veo-",
        "aqa",
        // De OpenAI que no van por /chat/completions.
        "babbage-",
        "davinci-",
        "turbo-instruct",
        "sora",
        "computer-use",
    ]
    .iter()
    .any(|x| id.contains(x))
}

/// Cuándo salió un modelo, como texto que se puede ordenar (vacío si la API no lo dice).
fn salio(m: &Value) -> String {
    match m.get("created").or_else(|| m.get("created_at")) {
        Some(Value::Number(n)) => format!("{:020}", n.as_u64().unwrap_or(0)),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

/// Los modelos de chat que ofrece la API (`GET /models`), los más nuevos primero (por nombre si no dice
/// cuándo salieron). Sirve también para probar la llave.
pub fn modelos_disponibles(p: &Proveedor, llave: Option<&str>) -> Result<Vec<String>, String> {
    revisar_cifrado(&p.url, llave.is_some())?;
    let enc = encabezados(p, llave);
    let enc: Vec<(&str, &str)> = enc.iter().map(|(k, v)| (*k, v.as_str())).collect();
    // Anthropic solo manda 20 si no se le pide más.
    let ruta = match p.formato {
        Formato::OpenAI => "/models",
        Formato::Anthropic => "/models?limit=1000",
    };
    let (estado, cuerpo) = match pedir_con(&p.destino(), "GET", ruta, &enc, None, ESPERA_LISTA) {
        Ok(r) => r,
        Err(ErrHttp::Raro) => return Err(format!("{} contestó algo que no entiendo.", p.nombre)),
        Err(_) => return Err(error_conexion(p)),
    };
    if estado >= 400 {
        return Err(error_http(p, estado, &cuerpo, "", llave));
    }
    let v: Value = serde_json::from_slice(&cuerpo)
        .map_err(|_| format!("{} no regresó la lista de modelos.", p.nombre))?;
    let lista = v
        .get("data")
        .or_else(|| v.get("models"))
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{} no regresó la lista de modelos.", p.nombre))?;
    let mut ids: Vec<(String, String)> = lista
        .iter()
        .filter_map(|m| {
            let id = m.get("id").or_else(|| m.get("name")).and_then(Value::as_str)?;
            Some((id.strip_prefix("models/").unwrap_or(id).to_string(), salio(m)))
        })
        .filter(|(id, _)| !id.is_empty() && !id.contains(SEPARADOR) && es_de_chat(id))
        .collect();
    ids.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut ids: Vec<String> = ids.into_iter().map(|(id, _)| id).collect();
    ids.dedup();
    Ok(ids)
}

/// Los que se ponen solos al probar una llave: todos si son pocos; si son muchísimos (OpenRouter trae cientos),
/// primero los gratis (`:free`) y si no, los primeros.
pub fn sugeridos(disponibles: &[String]) -> Vec<String> {
    if disponibles.len() <= MAX_SUGERIDOS {
        return disponibles.to_vec();
    }
    let gratis: Vec<String> = disponibles
        .iter()
        .filter(|m| m.ends_with(":free"))
        .take(MAX_SUGERIDOS)
        .cloned()
        .collect();
    if gratis.is_empty() {
        disponibles.iter().take(MAX_SUGERIDOS).cloned().collect()
    } else {
        gratis
    }
}

fn texto_de(v: &Value, clave: &str) -> String {
    match v.get(clave) {
        Some(Value::String(s)) => s.clone(),
        // Algunas APIs mandan el contenido en partes: [{"type": "text", "text": "…"}].
        Some(Value::Array(partes)) => partes
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect(),
        _ => String::new(),
    }
}

/// El cuerpo del pedido, según el formato. Para Anthropic, el «system» va aparte y los mensajes se
/// alternan usuario/asistente empezando por el usuario (si hay dos seguidos del mismo, se juntan).
fn cuerpo_chat(formato: Formato, modelo: &str, mensajes: &[Value]) -> Value {
    let limpios: Vec<(String, String)> = mensajes
        .iter()
        .map(|m| (texto_de(m, "role"), texto_de(m, "content")))
        .filter(|(r, c)| matches!(r.as_str(), "system" | "user" | "assistant") && !c.is_empty())
        .collect();
    match formato {
        Formato::OpenAI => json!({
            "model": modelo,
            "stream": true,
            "messages": limpios.iter().map(|(r, c)| json!({"role": r, "content": c})).collect::<Vec<_>>(),
        }),
        Formato::Anthropic => {
            let sistema: Vec<&str> = limpios
                .iter()
                .filter(|(r, _)| r == "system")
                .map(|(_, c)| c.as_str())
                .collect();
            let mut turnos: Vec<(String, String)> = Vec::new();
            for (r, c) in limpios.iter().filter(|(r, _)| r != "system") {
                if turnos.is_empty() && r != "user" {
                    continue;
                }
                match turnos.last_mut() {
                    Some((ultimo, texto)) if ultimo == r => {
                        texto.push_str("\n\n");
                        texto.push_str(c);
                    }
                    _ => turnos.push((r.clone(), c.clone())),
                }
            }
            let mut cuerpo = json!({
                "model": modelo,
                "max_tokens": MAX_TOKENS_ANTHROPIC,
                "stream": true,
                "messages": turnos.iter().map(|(r, c)| json!({"role": r, "content": c})).collect::<Vec<_>>(),
            });
            if !sistema.is_empty() {
                cuerpo["system"] = json!(sistema.join("\n\n"));
            }
            cuerpo
        }
    }
}

/// Si este evento dice que la respuesta ya terminó, y por qué.
fn fin_de(formato: Formato, e: &Value) -> Option<String> {
    let texto = |ruta: &str| e.pointer(ruta).and_then(Value::as_str);
    match formato {
        Formato::OpenAI => texto("/choices/0/finish_reason")
            // Sin streaming llega el mensaje entero.
            .or_else(|| e.pointer("/choices/0/message").map(|_| "stop"))
            .map(str::to_string),
        Formato::Anthropic => match texto("/type") {
            Some("message_delta") => texto("/delta/stop_reason").map(str::to_string),
            Some("message_stop") => Some(String::new()),
            _ => None,
        },
    }
}

/// Lo que va saliendo de un evento: (respuesta, pensamiento, tokens de salida si los dice).
fn leer_evento(formato: Formato, e: &Value) -> (String, String, Option<i64>) {
    let numero = |v: Option<&Value>| v.and_then(Value::as_i64);
    match formato {
        Formato::OpenAI => {
            let opcion = e.pointer("/choices/0").cloned().unwrap_or(Value::Null);
            // En streaming llega «delta»; un servidor que no hace streaming manda «message» completo.
            let d = opcion
                .get("delta")
                .or_else(|| opcion.get("message"))
                .unwrap_or(&Value::Null);
            let pensamiento = [texto_de(d, "reasoning_content"), texto_de(d, "reasoning")].concat();
            let tokens = numero(e.pointer("/usage/completion_tokens"));
            let mut texto = texto_de(d, "content");
            if texto.is_empty() {
                // Los modelos de OpenAI ponen su negativa aparte.
                texto = texto_de(d, "refusal");
            }
            (texto, pensamiento, tokens)
        }
        Formato::Anthropic => match e.get("type").and_then(Value::as_str) {
            Some("content_block_delta") => {
                let d = e.get("delta").unwrap_or(&Value::Null);
                (texto_de(d, "text"), texto_de(d, "thinking"), None)
            }
            Some("message_delta") => (
                String::new(),
                String::new(),
                numero(e.pointer("/usage/output_tokens")),
            ),
            _ => (String::new(), String::new(), None),
        },
    }
}

/// Platica con un modelo de la nube, en streaming. Regresa la respuesta (sin el pensamiento) y las
/// estadísticas. `al_trozo` recibe cada trozo de la respuesta y `al_pensar` cada trozo del pensamiento. Si se
/// cancela, regresa lo que llevaba.
pub fn chat(
    d: &Destinatario,
    mensajes: &[Value],
    mut al_trozo: Option<&mut dyn FnMut(&str)>,
    cancelar: Option<&Cancelar>,
    mut al_pensar: Option<&mut dyn FnMut(&str)>,
) -> Result<(String, Estadisticas), String> {
    let p = &d.proveedor;
    let llave = d.llave.as_deref();
    let ruta = match p.formato {
        Formato::OpenAI => "/chat/completions",
        Formato::Anthropic => "/messages",
    };
    let cuerpo = cuerpo_chat(p.formato, &d.modelo, mensajes)
        .to_string()
        .into_bytes();
    let enc = encabezados(p, llave);
    let enc: Vec<(&str, &str)> = enc.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let cancelado = || cancelar.is_some_and(Cancelar::is_set);
    let mut r = match Respuesta::enviar_con(
        &p.destino(),
        "POST",
        ruta,
        &enc,
        Some(&cuerpo),
        ESPERA_CHAT,
        cancelar,
    ) {
        Ok(r) => r,
        Err(_) if cancelado() => return Ok((String::new(), Estadisticas::default())),
        Err(ErrHttp::Raro) => return Err(format!("{} contestó algo que no entiendo.", p.nombre)),
        Err(_) => return Err(error_conexion(p)),
    };
    if r.estado >= 400 {
        let estado = r.estado;
        let cuerpo = r.todo(None).unwrap_or_default();
        return Err(error_http(p, estado, &cuerpo, &d.modelo, llave));
    }

    let mut respuesta = String::new();
    let mut separador = SeparadorPensar::default();
    let mut trozos: i64 = 0;
    let mut tokens: Option<i64> = None;
    let mut primero: Option<Instant> = None;
    // Sin esto, una conexión que se cae a media respuesta pasaría por una respuesta completa.
    let mut terminada = false;
    let mut motivo = String::new();
    let mut soltar = |partes: Vec<(bool, String)>, respuesta: &mut String| {
        for (es_pensamiento, texto) in partes.into_iter().filter(|(_, t)| !t.is_empty()) {
            if es_pensamiento {
                if let Some(f) = al_pensar.as_mut() {
                    f(&texto);
                }
            } else {
                respuesta.push_str(&texto);
                if let Some(f) = al_trozo.as_mut() {
                    f(&texto);
                }
            }
        }
    };
    loop {
        let linea = match r.linea(cancelar) {
            Ok(Some(l)) => l,
            Ok(None) => break,
            Err(_) if cancelado() => break,
            Err(ErrHttp::Cancelado) => break,
            Err(_) => {
                return Err(format!(
                    "Se cortó la conexión con {} a medias. Vuelve a intentar.",
                    p.nombre
                ));
            }
        };
        let linea = String::from_utf8_lossy(&linea);
        let linea = linea.trim();
        // SSE: «data: {…}»; «event: …» y «: comentario» no traen nada que pintar. Un servidor sin streaming
        // manda el JSON tal cual.
        let datos = linea.strip_prefix("data:").map(str::trim).unwrap_or(linea);
        if datos.is_empty() || !datos.starts_with('{') {
            if datos == "[DONE]" {
                terminada = true;
                break;
            }
            continue;
        }
        let Ok(evento) = serde_json::from_str::<Value>(datos) else {
            continue;
        };
        if let Some(e) = evento.get("error").filter(|e| !e.is_null()) {
            let detalle = detalle_de(json!({"error": e}).to_string().as_bytes(), llave);
            return Err(tapar(
                &format!("{} tuvo un error a medias: «{detalle}»", p.nombre),
                llave,
            ));
        }
        if let Some(m) = fin_de(p.formato, &evento) {
            terminada = true;
            if !m.is_empty() {
                motivo = m;
            }
        }
        let (texto, pensamiento, cuenta) = leer_evento(p.formato, &evento);
        if cuenta.is_some() {
            tokens = cuenta;
        }
        if texto.is_empty() && pensamiento.is_empty() {
            continue;
        }
        primero.get_or_insert_with(Instant::now);
        trozos += 1;
        if !pensamiento.is_empty() {
            soltar(vec![(true, pensamiento)], &mut respuesta);
        }
        if !texto.is_empty() {
            soltar(separador.meter(&texto), &mut respuesta);
        }
        if cancelado() {
            break;
        }
    }
    soltar(separador.terminar(), &mut respuesta);
    if !cancelado() {
        if !terminada {
            return Err(format!(
                "Se cortó la conexión con {} a medias. Vuelve a intentar.",
                p.nombre
            ));
        }
        if respuesta.trim().is_empty() {
            let n = &p.nombre;
            return Err(match motivo.as_str() {
                "content_filter" | "refusal" => format!("{n} no quiso contestar eso (su filtro lo bloqueó)."),
                "length" | "max_tokens" => format!(
                    "{n} gastó todo el largo de la respuesta pensando y no llegó a contestar: \
                     haz la pregunta más concreta."
                ),
                _ => format!("{n} contestó vacío. Vuelve a intentar."),
            });
        }
    }
    // Si la API no dice cuántos tokens fueron, cada trozo es más o menos uno.
    let tokens = tokens.unwrap_or(trozos);
    let segundos = primero.map_or(0.0, |t| t.elapsed().as_secs_f64());
    let estadisticas = Estadisticas {
        tokens,
        segundos: (segundos * 100.0).round() / 100.0,
        tokens_por_segundo: if segundos > 0.0 {
            (tokens as f64 / segundos * 10.0).round() / 10.0
        } else {
            0.0
        },
    };
    Ok((respuesta.trim().to_string(), estadisticas))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn separar_nombres() {
        assert_eq!(
            separar("OpenRouter · meta/llama:free"),
            Some(("OpenRouter", "meta/llama:free"))
        );
        assert_eq!(separar("llama3.2:3b"), None);
        assert_eq!(separar("hf.co/x/y:Q4"), None);
        assert_eq!(id_modelo("Groq", "llama-3.3"), "Groq · llama-3.3");
    }

    #[test]
    fn anthropic_junta_y_separa_el_sistema() {
        let m = vec![
            json!({"role": "system", "content": "Eres Vortex."}),
            json!({"role": "assistant", "content": "hola suelto"}),
            json!({"role": "user", "content": "uno"}),
            json!({"role": "user", "content": "dos"}),
            json!({"role": "assistant", "content": "tres"}),
        ];
        let c = cuerpo_chat(Formato::Anthropic, "claude", &m);
        assert_eq!(c["system"], "Eres Vortex.");
        assert_eq!(
            c["messages"],
            json!([{"role": "user", "content": "uno\n\ndos"}, {"role": "assistant", "content": "tres"}])
        );
        assert_eq!(c["max_tokens"], MAX_TOKENS_ANTHROPIC);
        let o = cuerpo_chat(Formato::OpenAI, "gpt", &m);
        assert_eq!(o["messages"].as_array().unwrap().len(), 5);
        assert!(o.get("system").is_none());
    }

    #[test]
    fn sugeridos_prefiere_los_gratis() {
        let pocos: Vec<String> = (0..3).map(|i| format!("m{i}")).collect();
        assert_eq!(sugeridos(&pocos), pocos);
        let mut muchos: Vec<String> = (0..40).map(|i| format!("m{i:02}")).collect();
        assert_eq!(sugeridos(&muchos).len(), MAX_SUGERIDOS);
        muchos.push("x/y:free".into());
        assert_eq!(sugeridos(&muchos), vec!["x/y:free".to_string()]);
    }

    #[test]
    fn tapa_la_llave() {
        assert_eq!(
            tapar("llave sk-123456 mala", Some("sk-123456")),
            "llave •••• mala"
        );
        assert_eq!(tapar("nada", None), "nada");
        // El corte a 200 cae a la mitad de la llave: ni un pedazo.
        let largo = format!("{} sk-123456789", "x".repeat(192));
        assert!(!detalle_de(largo.as_bytes(), Some("sk-123456789")).contains("sk-"));
    }

    #[test]
    fn la_llave_no_viaja_sin_cifrar() {
        for u in [
            "http://localhost:8080/v1",
            "http://127.0.0.1/v1",
            "http://[::1]:80/v1",
            "http://192.168.1.5:1234",
            "http://100.100.1.2",
            "http://nas.local/v1",
            "https://api.mx/v1",
        ] {
            assert!(revisar_cifrado(u, true).is_ok(), "{u}");
        }
        for u in [
            "http://api.mx/v1",
            "http://8.8.8.8/v1",
            "http://localhost.malo.mx/v1",
            "http://100.200.1.2",
        ] {
            assert!(revisar_cifrado(u, true).is_err(), "{u}");
            assert!(revisar_cifrado(u, false).is_ok(), "sin llave sí: {u}");
        }
    }
}

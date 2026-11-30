//! Control remoto PC ↔ cel («Conectar»), todo por la red local y solo con la biblioteca estándar (`std::net`).
//!
//! - **UDP 47821**: el cel manda por broadcast `VORTEX-PLAYER?` y la PC le contesta una línea JSON
//!   `{"t":"aqui","nombre","puerto","id","v":1}`.
//! - **TCP 47820**: una línea JSON por mensaje (UTF-8, `\n`). Primera vez: `enlazar` → la PC saca un código de
//!   4 dígitos (2 min, 5 intentos) → `codigo` → `ok` con un `token`. Las siguientes: `hola` con el token.
//!   Sin `ok` no se acepta nada más. Hasta 4 conexiones. `ping`/`pong`; 40 s de silencio = desconectado.
//!
//! El servidor corre en sus propios hilos y habla con la interfaz por canales: entrega [`Orden`]es
//! (`mpsc::Receiver`) y recibe el [`EstadoRemoto`] (u otro JSON) para mandárselo a todos los conectados.
//! Se puede prender y apagar en vivo ([`Remoto::prender`] / [`Remoto::apagar`]) y los puertos se cambian en
//! [`Config`] (las pruebas usan el 0 y 127.0.0.1).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::biblioteca::{Biblioteca, id_de};
use crate::reproductor::Reproductor;

pub const PUERTO_TCP: u16 = 47820;
pub const PUERTO_UDP: u16 = 47821;
/// Lo que pregunta el cel por broadcast.
pub const PREGUNTA: &str = "VORTEX-PLAYER?";
/// Versión del protocolo (`v` en la respuesta UDP).
pub const VERSION_PROTOCOLO: u32 = 1;
/// Una línea más larga que esto corta la conexión (una cola de cientos de canciones cabe de sobra).
pub const MAX_LINEA: usize = 4 * 1024 * 1024;
/// La clave en `ajustes.json` del interruptor «Dejar que mi cel controle la música» (prendido de fábrica).
pub const AJUSTE_INTERRUPTOR: &str = "remoto_activo";
/// El archivo de aparatos enlazados, en la carpeta de configuración del Player (permisos 0600).
pub const ARCHIVO_APARATOS: &str = "remoto.json";

/// Todo lo que se puede cambiar (en las pruebas: puertos 0, 127.0.0.1 y tiempos cortos).
#[derive(Debug, Clone)]
pub struct Config {
    /// De dónde se escucha (`0.0.0.0`: todas las interfaces).
    pub direccion: IpAddr,
    pub puerto_tcp: u16,
    pub puerto_udp: u16,
    /// Dónde se guardan los aparatos enlazados (la carpeta de configuración del Player).
    pub carpeta: PathBuf,
    /// El nombre que ve el cel («PC de Mike»).
    pub nombre: String,
    /// Cuánto vale un código.
    pub vigencia_codigo: Duration,
    pub intentos_codigo: u32,
    /// Sin recibir nada en este tiempo, se desconecta.
    pub silencio: Duration,
    pub max_conexiones: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            direccion: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            puerto_tcp: PUERTO_TCP,
            puerto_udp: PUERTO_UDP,
            carpeta: crate::rutas::config(),
            nombre: nombre_del_equipo(),
            vigencia_codigo: Duration::from_secs(120),
            intentos_codigo: 5,
            silencio: Duration::from_secs(40),
            max_conexiones: 4,
        }
    }
}

/// El nombre del equipo (`/etc/hostname` o `HOSTNAME`; «PC» si no hay).
pub fn nombre_del_equipo() -> String {
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok().filter(|t| !t.is_empty()))
        .or_else(|| std::env::var("COMPUTERNAME").ok().filter(|t| !t.is_empty()))
        .unwrap_or_else(|| "PC".into())
}

// --- lo que entra y lo que sale ----------------------------------------------------------------------------

/// Las órdenes simples del cel (`{"t":"cmd","c":…}`).
#[derive(Debug, Clone, PartialEq)]
pub enum Comando {
    Alternar,
    Tocar,
    Pausa,
    Siguiente,
    Anterior,
    /// Pasa al siguiente estado del aleatorio (no → sí → inteligente).
    Aleatorio,
    /// Pasa al siguiente repetir (no → todo → una).
    Repetir,
    /// Segundos.
    Posicion(f64),
    /// 0–100.
    Volumen(i64),
    /// El índice dentro de la `cola` del último estado enviado.
    Saltar(i64),
}

impl Comando {
    /// De `{"t":"cmd","c":"…","v":…}`; `None` si no se entiende.
    pub fn desde_json(m: &Value) -> Option<Self> {
        let v = m.get("v").and_then(Value::as_f64);
        Some(match m.get("c")?.as_str()? {
            "alternar" => Self::Alternar,
            "tocar" => Self::Tocar,
            "pausa" => Self::Pausa,
            "siguiente" => Self::Siguiente,
            "anterior" => Self::Anterior,
            "aleatorio" => Self::Aleatorio,
            "repetir" => Self::Repetir,
            "posicion" => Self::Posicion(v?.max(0.0)),
            "volumen" => Self::Volumen((v?.round() as i64).clamp(0, 100)),
            "saltar" => Self::Saltar(v?.round() as i64),
            _ => return None,
        })
    }
}

/// Lo que el servidor le entrega a la interfaz. `conexion` identifica al cel (para contestarle).
#[derive(Debug, Clone, PartialEq)]
pub enum Orden {
    /// Un cel pide enlazarse: hay que mostrar `codigo` (vale `vence_en` segundos).
    PedirEnlazar {
        conexion: u64,
        id: String,
        nombre: String,
        codigo: String,
        vence_en: u64,
    },
    /// Se cerró la hoja del código: venció, falló 5 veces o el cel se fue.
    EnlaceCancelado {
        conexion: u64,
        nombre: String,
        motivo: String,
    },
    /// Se enlazó (ya está guardado su token).
    Enlazado {
        conexion: u64,
        id: String,
        nombre: String,
    },
    /// Un cel enlazado se conectó (tras `ok`): manda el estado actual con [`Remoto::enviar_estado`].
    Conectado {
        conexion: u64,
        id: String,
        nombre: String,
    },
    Desconectado {
        conexion: u64,
        id: String,
        nombre: String,
    },
    Cmd {
        conexion: u64,
        nombre: String,
        comando: Comando,
    },
    /// «Escuchar en la PC»: la cola del cel (`{titulo, artista, videoId}`), el índice y el segundo.
    Pasar {
        conexion: u64,
        nombre: String,
        cola: Vec<Value>,
        indice: i64,
        posicion: f64,
        de: String,
    },
    /// «Escuchar en este cel»: hay que contestar con [`Remoto::enviar_a`] y [`mensaje_traido`] y pausar.
    Traer { conexion: u64, nombre: String },
}

/// Una canción de la cola que se manda al cel.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ItemCola {
    pub titulo: String,
    pub artista: String,
    #[serde(rename = "videoId")]
    pub video_id: String,
    pub portada: String,
}

/// El `estado` que la PC le manda al cel (§8.3).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EstadoRemoto {
    pub titulo: String,
    pub artista: String,
    pub album: String,
    #[serde(rename = "videoId")]
    pub video_id: String,
    /// `https://i.ytimg.com/vi/<videoId>/mqdefault.jpg`, o vacía si no hay `videoId`.
    pub portada: String,
    pub duracion: f64,
    pub posicion: f64,
    pub sonando: bool,
    pub volumen: i64,
    /// «no», «si» o «inteligente».
    pub aleatorio: String,
    /// «no», «todo» o «una».
    pub repetir: String,
    /// Las siguientes 20.
    pub cola: Vec<ItemCola>,
    /// De dónde se toca («Tu biblioteca», una playlist…).
    pub de: String,
}

/// La portada de YouTube de un video (vacía si no hay `videoId`).
pub fn portada_de(video_id: &str) -> String {
    if video_id.is_empty() {
        String::new()
    } else {
        format!("https://i.ytimg.com/vi/{video_id}/mqdefault.jpg")
    }
}

fn texto(c: &Value, k: &str) -> String {
    c.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

/// El `videoId` de una canción de la cola: su `id` o el que lleva su ruta (`[id].ext`, `?v=id`).
pub fn video_id_de(c: &Value) -> String {
    let id = texto(c, "id");
    if id.is_empty() {
        id_de(&texto(c, "ruta"))
    } else {
        id
    }
}

fn item_de(c: &Value) -> ItemCola {
    let video_id = video_id_de(c);
    ItemCola {
        titulo: texto(c, "titulo"),
        artista: texto(c, "artista"),
        portada: portada_de(&video_id),
        video_id,
    }
}

impl EstadoRemoto {
    /// El estado del reproductor tal como lo ve el cel.
    pub fn desde_reproductor(r: &Reproductor) -> Self {
        let c = r.cancion();
        let video_id = video_id_de(&c);
        Self {
            titulo: texto(&c, "titulo"),
            artista: texto(&c, "artista"),
            album: texto(&c, "album"),
            portada: portada_de(&video_id),
            video_id,
            duracion: r
                .duracion()
                .max(c.get("duracion").and_then(Value::as_f64).unwrap_or(0.0)),
            posicion: r.posicion(),
            sonando: r.hay_cancion_sonando(),
            volumen: r.volumen(),
            aleatorio: r.modo_aleatorio().como_str().to_string(),
            repetir: r.repetir().to_string(),
            cola: r.cola_siguientes().iter().take(20).map(item_de).collect(),
            de: r.origen().to_string(),
        }
    }

    /// El mensaje, con `"t":"estado"`.
    pub fn a_json(&self) -> Value {
        let mut v = serde_json::to_value(self).unwrap_or_else(|_| json!({}));
        v["t"] = json!("estado");
        v
    }
}

/// La respuesta a `traer`: toda la cola, el índice y el segundo (§8.5). Después hay que pausar la PC.
pub fn mensaje_traido(r: &Reproductor) -> Value {
    json!({"t": "traido", "cola": r.cola().iter().map(item_de).collect::<Vec<_>>(),
           "indice": r.indice().max(0), "posicion": r.posicion(), "de": r.origen()})
}

/// De la cola del cel (`pasar`) a canciones que la PC puede tocar: con su archivo si ya tiene ese `videoId`
/// (`rutas_por_id` de la biblioteca) y, si no, por streaming de YouTube Music (como la radio). Las que no
/// traen `videoId` se saltan. Da la cola y el índice ya corregido por lo que se saltó (-1 si no queda nada).
pub fn preparar_pasar(
    cola: &[Value],
    indice: i64,
    rutas_por_id: &HashMap<String, String>,
) -> (Vec<Value>, i64) {
    let mut salida = Vec::new();
    let mut nuevo_indice = -1;
    for (k, c) in cola.iter().enumerate() {
        let vid = {
            let v = texto(c, "videoId");
            if v.is_empty() { texto(c, "id") } else { v }
        };
        if vid.is_empty() {
            continue;
        }
        let (ruta, radio) = match rutas_por_id.get(&vid) {
            Some(r) => (r.clone(), false),
            None => (format!("https://music.youtube.com/watch?v={vid}"), true),
        };
        if k as i64 >= indice && nuevo_indice < 0 {
            nuevo_indice = salida.len() as i64; // la primera que queda desde donde iba
        }
        salida.push(json!({"ruta": ruta, "id": vid, "titulo": texto(c, "titulo"), "artista": texto(c, "artista"),
            "duracion": c.get("duracion").and_then(Value::as_f64).unwrap_or(0.0), "portada": texto(c, "portada"),
            "radio": radio}));
    }
    (salida, nuevo_indice)
}

/// Pasa la cola del cel al reproductor (para el `Orden::Pasar`): la toca desde `indice` y `posicion`.
/// Devuelve `false` si no había nada que tocar.
pub fn aplicar_pasar(
    r: &mut Reproductor,
    bib: &Biblioteca,
    cola: &[Value],
    indice: i64,
    posicion: f64,
    de: &str,
) -> bool {
    let (lista, i) = preparar_pasar(cola, indice, &bib.rutas_por_id().unwrap_or_default());
    if lista.is_empty() || i < 0 {
        return false;
    }
    r.tocar_desde(&lista, i, posicion);
    r.poner_origen(de);
    true
}

/// Hace lo que pidió el cel con el reproductor.
pub fn aplicar_comando(r: &mut Reproductor, c: &Comando) {
    match c {
        Comando::Alternar => r.alternar(),
        Comando::Tocar => r.seguir(),
        Comando::Pausa => r.pausar(),
        Comando::Siguiente => r.siguiente(),
        Comando::Anterior => r.anterior(),
        Comando::Aleatorio => r.ciclar_aleatorio(),
        Comando::Repetir => r.alternar_repetir(),
        Comando::Posicion(s) => r.buscar(*s),
        Comando::Volumen(v) => r.poner_volumen(*v),
        Comando::Saltar(i) => {
            if *i >= 0 {
                r.saltar_a(r.indice() + 1 + i);
            }
        }
    }
}

// --- aparatos enlazados -----------------------------------------------------------------------------------

/// Un cel enlazado (se guarda su token).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Aparato {
    pub id: String,
    pub nombre: String,
    pub token: String,
    /// Cuándo se enlazó (segundos desde 1970).
    #[serde(default)]
    pub desde: f64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Archivo {
    #[serde(default)]
    id: String,
    #[serde(default)]
    aparatos: Vec<Aparato>,
}

fn leer_archivo(carpeta: &Path) -> Archivo {
    std::fs::read_to_string(carpeta.join(ARCHIVO_APARATOS))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn guardar_archivo(carpeta: &Path, a: &Archivo) -> std::io::Result<()> {
    // escribir_atomico deja el archivo en 0600
    vortex_core::config::escribir_atomico(
        &carpeta.join(ARCHIVO_APARATOS),
        &serde_json::to_string_pretty(a).unwrap_or_default(),
    )
}

/// El id de esta PC (un uuid que se crea la primera vez y se guarda).
pub fn id_del_equipo(carpeta: &Path) -> String {
    let mut a = leer_archivo(carpeta);
    if a.id.is_empty() {
        a.id = uuid::Uuid::new_v4().to_string();
        let _ = guardar_archivo(carpeta, &a);
    }
    a.id
}

/// Los celulares enlazados (para Ajustes → Conectar).
pub fn aparatos_en(carpeta: &Path) -> Vec<Aparato> {
    leer_archivo(carpeta).aparatos
}

/// Guarda o actualiza un aparato (el mismo `id` reemplaza al anterior).
fn guardar_aparato(carpeta: &Path, ap: Aparato) -> std::io::Result<()> {
    let mut a = leer_archivo(carpeta);
    if a.id.is_empty() {
        a.id = uuid::Uuid::new_v4().to_string();
    }
    a.aparatos.retain(|x| x.id != ap.id);
    a.aparatos.push(ap);
    guardar_archivo(carpeta, &a)
}

/// Desenlaza un aparato (borra su token). `true` si estaba.
pub fn quitar_aparato_en(carpeta: &Path, id: &str) -> std::io::Result<bool> {
    let mut a = leer_archivo(carpeta);
    let antes = a.aparatos.len();
    a.aparatos.retain(|x| x.id != id);
    let estaba = a.aparatos.len() != antes;
    if estaba {
        guardar_archivo(carpeta, &a)?;
    }
    Ok(estaba)
}

/// El interruptor «Dejar que mi cel controle la música» (prendido de fábrica).
pub fn interruptor_en(carpeta: &Path) -> bool {
    Biblioteca::ajustes_en(carpeta).booleano(AJUSTE_INTERRUPTOR, true)
}

pub fn guardar_interruptor_en(
    carpeta: &Path,
    activo: bool,
) -> Result<(), crate::biblioteca::ErrorBiblioteca> {
    Biblioteca::guardar_ajuste_en(carpeta, AJUSTE_INTERRUPTOR, json!(activo))
}

// --- el servidor ------------------------------------------------------------------------------------------

struct Conexion {
    id_conexion: u64,
    /// Para escribirle (varios hilos: el lector y quien manda estados).
    escritor: Arc<Mutex<TcpStream>>,
    /// Para cortarla desde fuera.
    socket: TcpStream,
    /// Vacío hasta que se autentica.
    id: String,
    nombre: String,
    autenticada: bool,
}

struct Compartido {
    config: Config,
    ordenes: Sender<Orden>,
    conexiones: Mutex<Vec<Conexion>>,
    ultimo_estado: Mutex<Option<Value>>,
    siguiente_id: AtomicU64,
    parar: AtomicBool,
}

fn cerrojo<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Corriendo {
    comp: Arc<Compartido>,
    puerto_tcp: u16,
    puerto_udp: u16,
    hilos: Vec<thread::JoinHandle<()>>,
}

/// El control remoto: se prende y se apaga en vivo; las órdenes salen por el canal que da [`Remoto::nuevo`].
#[derive(Clone)]
pub struct Remoto {
    interior: Arc<Mutex<Interior>>,
}

struct Interior {
    config: Config,
    ordenes: Sender<Orden>,
    corriendo: Option<Corriendo>,
}

impl Remoto {
    /// Crea el control (apagado) y el canal por donde llegan las órdenes. El canal sigue siendo el mismo
    /// aunque se apague y se prenda.
    pub fn nuevo(config: Config) -> (Self, Receiver<Orden>) {
        let (tx, rx) = mpsc::channel();
        (
            Self {
                interior: Arc::new(Mutex::new(Interior {
                    config,
                    ordenes: tx,
                    corriendo: None,
                })),
            },
            rx,
        )
    }

    /// Cambia la configuración (vale la próxima vez que se prenda).
    pub fn poner_config(&self, config: Config) {
        cerrojo(&self.interior).config = config;
    }

    /// Si el servidor está escuchando.
    pub fn esta_prendido(&self) -> bool {
        cerrojo(&self.interior).corriendo.is_some()
    }

    /// El puerto TCP en el que de verdad escucha (útil con el 0 de las pruebas); 0 si está apagado.
    pub fn puerto_tcp(&self) -> u16 {
        cerrojo(&self.interior)
            .corriendo
            .as_ref()
            .map_or(0, |c| c.puerto_tcp)
    }

    pub fn puerto_udp(&self) -> u16 {
        cerrojo(&self.interior)
            .corriendo
            .as_ref()
            .map_or(0, |c| c.puerto_udp)
    }

    /// Prende el servidor (TCP y UDP). `Err` si el puerto está ocupado. Si ya estaba prendido, no hace nada.
    pub fn prender(&self) -> std::io::Result<()> {
        let mut i = cerrojo(&self.interior);
        if i.corriendo.is_some() {
            return Ok(());
        }
        let config = i.config.clone();
        let tcp = TcpListener::bind(SocketAddr::new(config.direccion, config.puerto_tcp))?;
        let puerto_tcp = tcp.local_addr()?.port();
        tcp.set_nonblocking(true)?;
        let udp = UdpSocket::bind(SocketAddr::new(config.direccion, config.puerto_udp))?;
        let puerto_udp = udp.local_addr()?.port();
        udp.set_read_timeout(Some(Duration::from_millis(100)))?;
        let _ = std::fs::create_dir_all(&config.carpeta);
        let id_equipo = id_del_equipo(&config.carpeta);
        let comp = Arc::new(Compartido {
            config,
            ordenes: i.ordenes.clone(),
            conexiones: Mutex::new(Vec::new()),
            ultimo_estado: Mutex::new(None),
            siguiente_id: AtomicU64::new(1),
            parar: AtomicBool::new(false),
        });
        let mut hilos = Vec::new();
        {
            let comp = comp.clone();
            let id = id_equipo.clone();
            hilos.push(thread::spawn(move || bucle_tcp(&comp, &tcp, &id)));
        }
        {
            let comp = comp.clone();
            hilos.push(thread::spawn(move || {
                bucle_udp(&comp, &udp, &id_equipo, puerto_tcp);
            }));
        }
        i.corriendo = Some(Corriendo {
            comp,
            puerto_tcp,
            puerto_udp,
            hilos,
        });
        Ok(())
    }

    /// Apaga: corta a todos los conectados y suelta los puertos. Los aparatos enlazados se quedan enlazados.
    pub fn apagar(&self) {
        let c = cerrojo(&self.interior).corriendo.take();
        if let Some(c) = c {
            c.comp.parar.store(true, Ordering::SeqCst);
            for x in cerrojo(&c.comp.conexiones).iter() {
                let _ = x.socket.shutdown(std::net::Shutdown::Both);
            }
            for h in c.hilos {
                let _ = h.join();
            }
        }
    }

    fn comp(&self) -> Option<Arc<Compartido>> {
        cerrojo(&self.interior).corriendo.as_ref().map(|c| c.comp.clone())
    }

    /// Manda el estado (de [`EstadoRemoto::a_json`] u otro `{"t":"estado",…}`) a todos los cel conectados, y lo
    /// guarda para el que se conecte después. Sin nadie conectado solo lo guarda.
    pub fn enviar_estado(&self, estado: &Value) {
        let Some(c) = self.comp() else { return };
        *cerrojo(&c.ultimo_estado) = Some(estado.clone());
        let linea = linea_de(estado);
        let destinos: Vec<Arc<Mutex<TcpStream>>> = cerrojo(&c.conexiones)
            .iter()
            .filter(|x| x.autenticada)
            .map(|x| x.escritor.clone())
            .collect();
        for d in destinos {
            escribir(&d, &linea);
        }
    }

    /// Manda un mensaje a un cel (el `conexion` de la [`Orden`]): por ejemplo [`mensaje_traido`].
    pub fn enviar_a(&self, conexion: u64, mensaje: &Value) -> bool {
        let Some(c) = self.comp() else { return false };
        let destino = cerrojo(&c.conexiones)
            .iter()
            .find(|x| x.id_conexion == conexion)
            .map(|x| x.escritor.clone());
        destino.is_some_and(|d| escribir(&d, &linea_de(mensaje)))
    }

    /// Los cel conectados ahora: `(conexion, id, nombre)`.
    pub fn conectados(&self) -> Vec<(u64, String, String)> {
        self.comp().map_or_else(Vec::new, |c| {
            cerrojo(&c.conexiones)
                .iter()
                .filter(|x| x.autenticada)
                .map(|x| (x.id_conexion, x.id.clone(), x.nombre.clone()))
                .collect()
        })
    }

    /// Desenlaza un cel: borra su token y, si está conectado, lo desconecta.
    pub fn quitar_aparato(&self, id: &str) -> std::io::Result<bool> {
        let carpeta = cerrojo(&self.interior).config.carpeta.clone();
        let estaba = quitar_aparato_en(&carpeta, id)?;
        if let Some(c) = self.comp() {
            for x in cerrojo(&c.conexiones).iter().filter(|x| x.id == id) {
                let _ = x.socket.shutdown(std::net::Shutdown::Both);
            }
        }
        Ok(estaba)
    }

    /// Los celulares enlazados.
    pub fn aparatos(&self) -> Vec<Aparato> {
        aparatos_en(&cerrojo(&self.interior).config.carpeta)
    }
}

impl Drop for Interior {
    fn drop(&mut self) {
        if let Some(c) = self.corriendo.take() {
            c.comp.parar.store(true, Ordering::SeqCst);
            for x in cerrojo(&c.comp.conexiones).iter() {
                let _ = x.socket.shutdown(std::net::Shutdown::Both);
            }
        }
    }
}

fn linea_de(v: &Value) -> Vec<u8> {
    let mut b = v.to_string().into_bytes();
    b.push(b'\n');
    b
}

fn escribir(destino: &Arc<Mutex<TcpStream>>, linea: &[u8]) -> bool {
    let mut s = cerrojo(destino);
    s.write_all(linea).and_then(|()| s.flush()).is_ok()
}

fn bucle_udp(comp: &Compartido, udp: &UdpSocket, id_equipo: &str, puerto_tcp: u16) {
    let mut buf = [0u8; 512];
    while !comp.parar.load(Ordering::SeqCst) {
        match udp.recv_from(&mut buf) {
            Ok((n, quien)) => {
                if String::from_utf8_lossy(&buf[..n]).trim() == PREGUNTA {
                    let r = json!({"t": "aqui", "nombre": comp.config.nombre, "puerto": puerto_tcp,
                                   "id": id_equipo, "v": VERSION_PROTOCOLO});
                    let _ = udp.send_to(&linea_de(&r), quien);
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn bucle_tcp(comp: &Arc<Compartido>, tcp: &TcpListener, id_equipo: &str) {
    while !comp.parar.load(Ordering::SeqCst) {
        match tcp.accept() {
            Ok((flujo, _)) => {
                let comp = comp.clone();
                let id_equipo = id_equipo.to_string();
                thread::spawn(move || atender(&comp, flujo, &id_equipo));
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(30)),
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// Lee una línea (sin pasarse de `MAX_LINEA`). `Ok(None)`: se cerró o se pasó de largo.
fn leer_linea<R: BufRead>(r: &mut R) -> std::io::Result<Option<String>> {
    let mut buf = Vec::new();
    let n = r
        .by_ref()
        .take(MAX_LINEA as u64 + 1)
        .read_until(b'\n', &mut buf)?;
    if n == 0 || (buf.len() > MAX_LINEA && !buf.ends_with(b"\n")) {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&buf).trim().to_string()))
}

fn error(motivo: &str) -> Value {
    json!({"t": "error", "motivo": motivo})
}

/// Una conexión, de principio a fin (en su propio hilo).
fn atender(comp: &Arc<Compartido>, flujo: TcpStream, id_equipo: &str) {
    let _ = flujo.set_nonblocking(false);
    let _ = flujo.set_nodelay(true);
    let _ = flujo.set_read_timeout(Some(comp.config.silencio));
    let (Ok(escritor), Ok(socket), Ok(lector)) = (flujo.try_clone(), flujo.try_clone(), flujo.try_clone())
    else {
        return;
    };
    let escritor = Arc::new(Mutex::new(escritor));
    let id_conexion = comp.siguiente_id.fetch_add(1, Ordering::SeqCst);
    {
        let mut v = cerrojo(&comp.conexiones);
        if v.len() >= comp.config.max_conexiones {
            drop(v);
            escribir(&escritor, &linea_de(&error("Hay demasiados aparatos conectados")));
            let _ = flujo.shutdown(std::net::Shutdown::Both);
            return;
        }
        v.push(Conexion {
            id_conexion,
            escritor: escritor.clone(),
            socket,
            id: String::new(),
            nombre: String::new(),
            autenticada: false,
        });
    }
    let mut sesion = Sesion {
        comp,
        id_conexion,
        escritor: &escritor,
        id_equipo,
        pendiente: None,
        id: String::new(),
        nombre: String::new(),
        autenticada: false,
    };
    sesion.correr(&mut BufReader::new(lector));
    // salir
    cerrojo(&comp.conexiones).retain(|x| x.id_conexion != id_conexion);
    let _ = flujo.shutdown(std::net::Shutdown::Both);
    if sesion.autenticada {
        let _ = comp.ordenes.send(Orden::Desconectado {
            conexion: id_conexion,
            id: sesion.id.clone(),
            nombre: sesion.nombre.clone(),
        });
    } else if sesion.pendiente.is_some() {
        let _ = comp.ordenes.send(Orden::EnlaceCancelado {
            conexion: id_conexion,
            nombre: sesion.nombre.clone(),
            motivo: "El cel se desconectó".into(),
        });
    }
}

struct Pendiente {
    codigo: String,
    vence: Instant,
    intentos: u32,
}

struct Sesion<'a> {
    comp: &'a Arc<Compartido>,
    id_conexion: u64,
    escritor: &'a Arc<Mutex<TcpStream>>,
    id_equipo: &'a str,
    pendiente: Option<Pendiente>,
    id: String,
    nombre: String,
    autenticada: bool,
}

impl Sesion<'_> {
    fn decir(&self, v: &Value) {
        escribir(self.escritor, &linea_de(v));
    }

    fn orden(&self, o: Orden) {
        let _ = self.comp.ordenes.send(o);
    }

    fn correr<R: BufRead>(&mut self, lector: &mut R) {
        loop {
            let linea = match leer_linea(lector) {
                Ok(Some(l)) => l,
                _ => return, // se cerró, se calló 40 s o mandó basura enorme
            };
            if self.comp.parar.load(Ordering::SeqCst) {
                return;
            }
            let Ok(m) = serde_json::from_str::<Value>(&linea) else {
                continue;
            };
            if !self.mensaje(&m) {
                return;
            }
        }
    }

    /// `false`: hay que cortar la conexión.
    fn mensaje(&mut self, m: &Value) -> bool {
        let tipo = m.get("t").and_then(Value::as_str).unwrap_or("");
        if !self.autenticada {
            return match tipo {
                "enlazar" => self.enlazar(m),
                "codigo" => self.codigo(m),
                "hola" => self.hola(m),
                _ => {
                    self.decir(&error("Primero hay que enlazarse"));
                    true
                }
            };
        }
        match tipo {
            "ping" => self.decir(&json!({"t": "pong"})),
            "cmd" => {
                if let Some(c) = Comando::desde_json(m) {
                    self.orden(Orden::Cmd {
                        conexion: self.id_conexion,
                        nombre: self.nombre.clone(),
                        comando: c,
                    });
                }
            }
            "pasar" => {
                let cola: Vec<Value> = m
                    .get("cola")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                self.orden(Orden::Pasar {
                    conexion: self.id_conexion,
                    nombre: self.nombre.clone(),
                    cola,
                    indice: m.get("indice").and_then(Value::as_i64).unwrap_or(0),
                    posicion: m.get("posicion").and_then(Value::as_f64).unwrap_or(0.0).max(0.0),
                    de: texto(m, "de"),
                });
            }
            "traer" => self.orden(Orden::Traer {
                conexion: self.id_conexion,
                nombre: self.nombre.clone(),
            }),
            _ => {}
        }
        true
    }

    fn enlazar(&mut self, m: &Value) -> bool {
        let nombre = texto(m, "nombre");
        let id = texto(m, "id");
        if id.is_empty() {
            self.decir(&error("Falta el id del aparato"));
            return true;
        }
        let codigo = format!("{:04}", rand::rng().random_range(0..10_000u32));
        self.nombre = if nombre.is_empty() {
            "Celular".into()
        } else {
            nombre
        };
        self.id = id.clone();
        self.pendiente = Some(Pendiente {
            codigo: codigo.clone(),
            vence: Instant::now() + self.comp.config.vigencia_codigo,
            intentos: 0,
        });
        self.orden(Orden::PedirEnlazar {
            conexion: self.id_conexion,
            id,
            nombre: self.nombre.clone(),
            codigo,
            vence_en: self.comp.config.vigencia_codigo.as_secs(),
        });
        self.decir(&json!({"t": "codigo"}));
        true
    }

    fn codigo(&mut self, m: &Value) -> bool {
        let Some(p) = self.pendiente.as_mut() else {
            self.decir(&error("Primero pide enlazarte"));
            return true;
        };
        if Instant::now() >= p.vence {
            self.pendiente = None;
            self.orden(Orden::EnlaceCancelado {
                conexion: self.id_conexion,
                nombre: self.nombre.clone(),
                motivo: "El código venció".into(),
            });
            self.decir(&error("El código venció"));
            return true;
        }
        let dicho = texto(m, "codigo");
        if dicho.trim() != p.codigo {
            p.intentos += 1;
            if p.intentos >= self.comp.config.intentos_codigo {
                self.pendiente = None;
                self.orden(Orden::EnlaceCancelado {
                    conexion: self.id_conexion,
                    nombre: self.nombre.clone(),
                    motivo: "Demasiados intentos".into(),
                });
                self.decir(&error("Demasiados intentos"));
                return false;
            }
            self.decir(&error("Código incorrecto"));
            return true;
        }
        self.pendiente = None;
        let mut token = [0u8; 16];
        rand::rng().fill(&mut token);
        let token = crate::cripto::hex(&token);
        let desde = crate::fecha::ahora();
        let carpeta = &self.comp.config.carpeta;
        if guardar_aparato(
            carpeta,
            Aparato {
                id: self.id.clone(),
                nombre: self.nombre.clone(),
                token: token.clone(),
                desde,
            },
        )
        .is_err()
        {
            self.decir(&error("No pude guardar el enlace"));
            return false;
        }
        self.orden(Orden::Enlazado {
            conexion: self.id_conexion,
            id: self.id.clone(),
            nombre: self.nombre.clone(),
        });
        self.entrar(Some(&token));
        true
    }

    fn hola(&mut self, m: &Value) -> bool {
        let (id, token) = (texto(m, "id"), texto(m, "token"));
        let conocido = aparatos_en(&self.comp.config.carpeta)
            .into_iter()
            .find(|a| a.id == id && !token.is_empty() && a.token == token);
        let Some(a) = conocido else {
            self.decir(&error("Ya no estás enlazado"));
            return false;
        };
        self.id = a.id;
        self.nombre = a.nombre;
        self.entrar(None);
        true
    }

    /// Ya pasó la prueba: `ok`, el estado de ahora y el aviso a la interfaz.
    fn entrar(&mut self, token: Option<&str>) {
        self.autenticada = true;
        {
            let mut v = cerrojo(&self.comp.conexiones);
            if let Some(x) = v.iter_mut().find(|x| x.id_conexion == self.id_conexion) {
                x.autenticada = true;
                x.id = self.id.clone();
                x.nombre = self.nombre.clone();
            }
        }
        let mut ok = json!({"t": "ok", "nombre": self.comp.config.nombre, "id": self.id_equipo});
        if let Some(t) = token {
            ok["token"] = json!(t);
        }
        self.decir(&ok);
        if let Some(e) = cerrojo(&self.comp.ultimo_estado).clone() {
            self.decir(&e);
        }
        self.orden(Orden::Conectado {
            conexion: self.id_conexion,
            id: self.id.clone(),
            nombre: self.nombre.clone(),
        });
    }
}

/// Lee un puerto de la variable de entorno (para probar a mano con otros puertos); el de fábrica si no hay.
pub fn puerto_de_entorno(variable: &str, defecto: u16) -> u16 {
    std::env::var(variable)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(defecto)
}

//! El control remoto desde el cel («Conectar»): arranca el servidor de `vortex_player::remoto` con la app (si el
//! interruptor está prendido), lee sus órdenes en el hilo de la interfaz y las aplica al reproductor. Manda el
//! `estado` en cada cambio y cada 5 s mientras suena. Todo por la red local; el cortafuegos debe dejar pasar el
//! puerto TCP 47820 y el UDP 47821.

use crate::motor::{con_rep, leer};
use crate::puente::qobject::Puente;
use crate::puente::{cada, variante};
use core::pin::Pin;
use cxx_qt::Threading;
use cxx_qt_lib::QString;
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::mpsc::Receiver;
use vortex_player::remoto::{self, Config, EstadoRemoto, Orden, Remoto};
use vortex_player::{fecha, rutas};

/// Cuánto sigue diciendo «Controlado desde…» después de la última orden.
const SEGUNDOS_CONTROLADO: f64 = 25.0;

fn env_activa(nombre: &str) -> bool {
    std::env::var_os(nombre).is_some_and(|v| !v.is_empty())
}

/// En las pruebas del remoto: 127.0.0.1 y puertos que elige el sistema (así no chocan con la app de verdad).
fn remoto_de_prueba() -> bool {
    env_activa("VORTEX_PLAYER_PRUEBA") && env_activa("VORTEX_PLAYER_REMOTO_PRUEBA")
}

/// El control remoto (apagado) y el canal de sus órdenes, con el nombre del equipo.
pub fn crear_remoto() -> (Remoto, Receiver<Orden>) {
    let nombre = crate::usuario::nombre_del_equipo(&crate::usuario::nombre_de_pila());
    let mut c = Config {
        nombre,
        puerto_tcp: remoto::puerto_de_entorno("VORTEX_PLAYER_REMOTO_TCP", remoto::PUERTO_TCP),
        puerto_udp: remoto::puerto_de_entorno("VORTEX_PLAYER_REMOTO_UDP", remoto::PUERTO_UDP),
        ..Config::default()
    };
    if remoto_de_prueba() {
        c.direccion = IpAddr::V4(Ipv4Addr::LOCALHOST);
        c.puerto_tcp = 0;
        c.puerto_udp = 0;
    }
    Remoto::nuevo(c)
}

impl Puente {
    /// Lo de `vp.remoto` para la hoja «Conectar» y el aviso del código.
    pub fn poner_remoto(mut self: Pin<&mut Self>) {
        let ahora = fecha::ahora();
        let (r, pide, error, (quien, hasta)) = {
            let e = self.es();
            (
                e.remoto.clone(),
                e.remoto_pide.clone(),
                e.remoto_error.clone(),
                e.remoto_controlador.clone(),
            )
        };
        let conectados = r.conectados();
        let aparatos: Vec<Value> = r
            .aparatos()
            .iter()
            .map(|a| {
                json!({"id": a.id, "nombre": a.nombre, "desde": a.desde,
                       "conectado": conectados.iter().any(|(_, id, _)| *id == a.id)})
            })
            .collect();
        let pide = pide.filter(|p| p["hasta"].as_f64().unwrap_or(0.0) > ahora);
        let v = json!({
            "prendido": r.esta_prendido(),
            "nombre": self.es().remoto_nombre(),
            "puerto": r.puerto_tcp(),
            "puertoUdp": r.puerto_udp(),
            "aparatos": aparatos,
            "conectados": conectados.iter().map(|(_, id, nombre)| json!({"id": id, "nombre": nombre})).collect::<Vec<_>>(),
            "pide": pide,
            "controlador": if hasta > ahora { quien } else { String::new() },
            "error": error,
        });
        self.as_mut().set_remoto(variante(&v));
    }

    /// Prende el servidor (si el interruptor está prendido) y empieza a leer sus órdenes.
    pub fn arrancar_remoto(mut self: Pin<&mut Self>) {
        let prueba = self.es().prueba;
        if prueba && !remoto_de_prueba() {
            self.poner_remoto();
            return;
        }
        if let Some(rx) = self.as_mut().em().remoto_rx.take() {
            let hilo = self.qt_thread();
            std::thread::spawn(move || {
                for orden in rx {
                    if hilo.queue(move |o| o.al_remoto(orden)).is_err() {
                        break;
                    }
                }
            });
        }
        let activo = remoto::interruptor_en(&rutas::config());
        if activo {
            self.as_mut().prender_remoto();
        }
        let (h, v) = (self.qt_thread(), self.es().vivo.clone());
        // mientras suena, el cel recibe la posición cada 5 s; y «Controlado desde…» se apaga solo
        cada(h, v, 5000, |mut o| {
            if !leer(|r| r.pausado()) {
                o.as_mut().enviar_estado_remoto();
            }
            o.as_mut().quitar_de_prueba();
            o.poner_remoto();
        });
        self.poner_remoto();
    }

    /// Solo para probar de punta a punta sin tocar la pantalla: con `VORTEX_PLAYER_REMOTO_PRUEBA`, si existe el
    /// archivo `remoto-quitar` en la carpeta de configuración, quita de ahí los aparatos (un id por línea), como el
    /// botón «Quitar» de la hoja Conectar.
    fn quitar_de_prueba(self: Pin<&mut Self>) {
        if !env_activa("VORTEX_PLAYER_REMOTO_PRUEBA") {
            return;
        }
        let archivo = rutas::config().join("remoto-quitar");
        let Ok(texto) = std::fs::read_to_string(&archivo) else {
            return;
        };
        let _ = std::fs::remove_file(&archivo);
        for id in texto.lines().map(str::trim).filter(|l| !l.is_empty()) {
            eprintln!("REMOTO-QUITADO {id}");
            let _ = self.es().remoto.quitar_aparato(id);
        }
    }

    fn prender_remoto(mut self: Pin<&mut Self>) {
        let r = self.es().remoto.clone();
        let error = match r.prender() {
            Ok(()) => String::new(),
            Err(e) => {
                eprintln!("Vortex Player: no pude abrir el control remoto: {e}");
                "No pude abrir el puerto del control remoto (¿hay otro Vortex Player abierto?)".to_string()
            }
        };
        self.as_mut().em().remoto_error = error;
    }

    pub fn remoto_prender(mut self: Pin<&mut Self>, activar: bool) {
        let _ = remoto::guardar_interruptor_en(&rutas::config(), activar);
        if activar {
            self.as_mut().prender_remoto();
        } else {
            self.es().remoto.apagar();
            let e = self.as_mut().em();
            e.remoto_pide = None;
            e.remoto_error.clear();
        }
        self.as_mut().poner_ajustes();
        self.poner_remoto();
    }

    pub fn remoto_quitar(self: Pin<&mut Self>, id: &QString) {
        let _ = self.es().remoto.quitar_aparato(&id.to_string());
        self.poner_remoto();
    }

    pub fn remoto_ocultar_codigo(mut self: Pin<&mut Self>) {
        self.as_mut().em().remoto_pide = None;
        self.poner_remoto();
    }

    /// El estado de lo que suena, a todos los cels conectados.
    pub fn enviar_estado_remoto(self: Pin<&mut Self>) {
        let r = &self.es().remoto;
        if !r.esta_prendido() {
            return;
        }
        let estado = leer(|rep| EstadoRemoto::desde_reproductor(rep).a_json());
        r.enviar_estado(&estado);
    }

    /// Cambió algo (canción, pausa, cola, volumen…): manda el estado dentro de un momento (varios cambios juntos
    /// van en uno solo).
    pub fn estado_remoto_pronto(mut self: Pin<&mut Self>) {
        if self.es().remoto.esta_prendido() {
            self.as_mut()
                .esperar("remoto_estado", 120, |o| o.enviar_estado_remoto());
        }
    }

    /// Lo que llegó del cel.
    pub fn al_remoto(mut self: Pin<&mut Self>, orden: Orden) {
        match orden {
            Orden::PedirEnlazar {
                nombre,
                codigo,
                vence_en,
                ..
            } => {
                let hasta = fecha::ahora() + vence_en as f64;
                // Para probar de punta a punta sin ver la pantalla: con esta variable el código sale por stderr.
                if env_activa("VORTEX_PLAYER_REMOTO_PRUEBA") {
                    eprintln!("REMOTO-CODIGO {codigo} ({nombre})");
                }
                self.as_mut().em().remoto_pide =
                    Some(json!({"nombre": nombre, "codigo": codigo, "hasta": hasta}));
                self.as_mut()
                    .avisar(&format!("{nombre} quiere enlazarse: el código está en pantalla"));
                if !self.es().prueba && crate::puente::hay_programa("notify-send") {
                    let _ = std::process::Command::new("notify-send")
                        .args(["-a", "Vortex Player", "-i", "vortex-player", "Enlazar un cel"])
                        .arg(format!("{nombre} quiere controlar tu música. Código: {codigo}"))
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn();
                }
            }
            Orden::EnlaceCancelado { .. } => self.as_mut().em().remoto_pide = None,
            Orden::Enlazado { nombre, .. } => {
                self.as_mut().em().remoto_pide = None;
                self.as_mut().avisar(&format!("{nombre} quedó enlazado"));
            }
            Orden::Conectado { .. } => self.as_mut().enviar_estado_remoto(),
            Orden::Desconectado { .. } => {}
            Orden::Cmd { nombre, comando, .. } => {
                con_rep(|r| remoto::aplicar_comando(r, &comando));
                self.as_mut().em().remoto_controlador = (nombre, fecha::ahora() + SEGUNDOS_CONTROLADO);
                self.as_mut().estado_remoto_pronto();
            }
            Orden::Pasar {
                nombre,
                cola,
                indice,
                posicion,
                de,
                ..
            } => {
                let ok = {
                    let b = self.bib();
                    con_rep(|r| remoto::aplicar_pasar(r, &b, &cola, indice, posicion, &de))
                };
                if ok {
                    self.as_mut().em().remoto_controlador =
                        (nombre.clone(), fecha::ahora() + SEGUNDOS_CONTROLADO);
                    self.as_mut().avisar(&format!("Suena lo que tenías en {nombre}"));
                } else {
                    self.as_mut()
                        .avisar("No pude tocar eso aquí: no tiene enlace de YouTube Music");
                }
                self.as_mut().estado_remoto_pronto();
            }
            Orden::Traer { conexion, .. } => {
                let m = leer(remoto::mensaje_traido);
                self.es().remoto.enviar_a(conexion, &m);
                con_rep(|r| r.pausar());
                self.as_mut().estado_remoto_pronto();
            }
        }
        self.poner_remoto();
    }
}

impl crate::puente::Estado {
    /// El nombre con el que el cel ve esta PC.
    pub fn remoto_nombre(&self) -> String {
        crate::usuario::nombre_del_equipo(&self.nombre_usuario)
    }
}

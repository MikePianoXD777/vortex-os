//! `codify`: lo que la ventana (QML) le pide al motor. Casi todo devuelve JSON en un QString (QML lo lee
//! con `JSON.parse`): así el puente queda chico y el motor se prueba sin ventana.
//!
//! La salida de los programas llega de hilos aparte; se junta en un buzón y se pasa a la ventana cada
//! 40 ms (un programa que escribe un millón de líneas no puede mandar un millón de señales).
#![allow(unsafe_code)] // el código que genera cxx-qt

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qproperty(QString, carpeta)]
        #[qproperty(bool, corriendo)]
        #[qproperty(QString, version)]
        #[qproperty(QString, inicio)]
        type Codify = super::CodifyRust;

        /// canal («correr» o «terminal»), texto, tipo («salida», «error» o «info»)
        #[qsignal]
        fn salida(self: Pin<&mut Codify>, canal: &QString, texto: &QString, tipo: &QString);
        /// canal, código de salida (-1 = lo detuvieron), milisegundos
        #[qsignal]
        fn termino(self: Pin<&mut Codify>, canal: &QString, codigo: i32, ms: i32);
        /// el resultado de `comprobarGuia` (JSON)
        #[qsignal]
        #[cxx_name = "guiaComprobada"]
        fn guia_comprobada(self: Pin<&mut Codify>, json: &QString);

        #[qinvokable]
        #[cxx_name = "abrirCarpeta"]
        fn abrir_carpeta(self: Pin<&mut Codify>, ruta: &QString) -> QString;
        #[qinvokable]
        fn arbol(self: &Codify) -> QString;
        #[qinvokable]
        fn recuerdos(self: &Codify) -> QString;
        #[qinvokable]
        #[cxx_name = "guardarRecuerdos"]
        fn guardar_recuerdos(self: Pin<&mut Codify>, json: &QString);
        #[qinvokable]
        fn leer(self: &Codify, ruta: &QString) -> QString;
        #[qinvokable]
        fn guardar(self: &Codify, ruta: &QString, texto: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "crearArchivo"]
        fn crear_archivo(self: &Codify, ruta: &QString, contenido: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "crearCarpeta"]
        fn crear_carpeta(self: &Codify, ruta: &QString) -> QString;
        #[qinvokable]
        fn renombrar(self: &Codify, de: &QString, a: &QString) -> QString;
        #[qinvokable]
        fn papelera(self: &Codify, ruta: &QString) -> QString;
        #[qinvokable]
        fn lenguaje(self: &Codify, ruta: &QString) -> QString;
        #[qinvokable]
        fn lenguajes(self: &Codify) -> QString;
        #[qinvokable]
        fn correr(self: Pin<&mut Codify>, ruta: &QString, texto: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "correrVex"]
        fn correr_vex(self: Pin<&mut Codify>, texto: &QString) -> QString;
        #[qinvokable]
        fn entrada(self: &Codify, linea: &QString) -> bool;
        #[qinvokable]
        fn detener(self: Pin<&mut Codify>);
        #[qinvokable]
        fn terminal(self: Pin<&mut Codify>, linea: &QString);
        #[qinvokable]
        #[cxx_name = "detenerTerminal"]
        fn detener_terminal(self: Pin<&mut Codify>);
        #[qinvokable]
        #[cxx_name = "carpetaTerminal"]
        fn carpeta_terminal(self: &Codify) -> QString;
        #[qinvokable]
        #[cxx_name = "revisarVex"]
        fn revisar_vex(self: &Codify, texto: &QString) -> QString;
        #[qinvokable]
        fn completar(self: &Codify, prefijo: &QString, texto: &QString, lenguaje: &QString) -> QString;
        #[qinvokable]
        fn catalogo(self: &Codify) -> QString;
        #[qinvokable]
        fn generar(self: &Codify, arbol: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "aBloques"]
        fn a_bloques(self: &Codify, codigo: &QString) -> QString;
        #[qinvokable]
        fn receta(self: &Codify, id: &QString) -> QString;
        #[qinvokable]
        fn guias(self: &Codify) -> QString;
        #[qinvokable]
        #[cxx_name = "comprobarGuia"]
        fn comprobar_guia(self: Pin<&mut Codify>, id: &QString, codigo: &QString);
    }

    impl cxx_qt::Initialize for Codify {}
    impl cxx_qt::Threading for Codify {}
}

use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vortex_codify::correr::{self, Evento, Proceso};
use vortex_codify::proyecto::{self, Recuerdos};
use vortex_codify::{asistente, bloques, guias, lenguajes};

/// Lo que llega de los hilos y espera a pasar a la ventana.
type Buzon = Arc<Mutex<Vec<(Origen, Evento)>>>;
/// El canal («correr» o «terminal») y a cuál de sus programas pertenece.
type Origen = (&'static str, u64);

pub struct CodifyRust {
    carpeta: QString,
    corriendo: bool,
    version: QString,
    /// Una carpeta o archivo que se pidió abrir al arrancar (`vortex-codify RUTA`).
    inicio: QString,
    proceso: Option<Proceso>,
    terminal: Option<Proceso>,
    /// Suben con cada programa nuevo: lo que todavía mande el anterior se ignora.
    turno_correr: u64,
    turno_terminal: u64,
    carpeta_terminal: PathBuf,
    recuerdos: Recuerdos,
    archivo_recuerdos: PathBuf,
    buzon: Buzon,
    catalogo: String,
}

impl Default for CodifyRust {
    fn default() -> Self {
        let archivo_recuerdos = proyecto::archivo_recuerdos();
        let casa = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
        CodifyRust {
            carpeta: QString::default(),
            corriendo: false,
            version: q(vortex_codify::VERSION),
            inicio: q(&std::env::var("VORTEX_CODIFY_ABRIR").unwrap_or_default()),
            proceso: None,
            terminal: None,
            turno_correr: 0,
            turno_terminal: 0,
            carpeta_terminal: casa,
            recuerdos: Recuerdos::cargar(&archivo_recuerdos),
            archivo_recuerdos,
            buzon: Arc::default(),
            catalogo: bloques::catalogo_json(),
        }
    }
}

/// Al cerrar Codify, lo que estaba corriendo se termina (si no, un ciclo sin fin seguía gastando procesador).
impl Drop for CodifyRust {
    fn drop(&mut self) {
        for p in [&self.proceso, &self.terminal].into_iter().flatten() {
            p.matar();
        }
    }
}

fn q(s: &str) -> QString {
    QString::from(s)
}

fn error_o_vacio(r: Result<(), String>) -> QString {
    q(&r.err().unwrap_or_default())
}

impl cxx_qt::Initialize for qobject::Codify {
    fn initialize(self: Pin<&mut Self>) {
        // El cartero: cada 40 ms pasa lo que juntó el buzón, con los pedazos seguidos ya unidos.
        let buzon = self.rust().buzon.clone();
        let hilo = self.qt_thread();
        // La ventana todavía no pinta el lote anterior: no se le apilan más (se siguen juntando en el buzón).
        let pintando = Arc::new(AtomicBool::new(false));
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(40));
                if pintando.load(Ordering::SeqCst) {
                    continue;
                }
                let juntos: Vec<_> = std::mem::take(&mut *buzon.lock().unwrap_or_else(|p| p.into_inner()));
                if juntos.is_empty() {
                    continue;
                }
                pintando.store(true, Ordering::SeqCst);
                let listo = pintando.clone();
                let enviado = hilo.queue(move |mut obj| {
                    for (origen, ev) in juntos {
                        obj.as_mut().entregar(origen, ev);
                    }
                    listo.store(false, Ordering::SeqCst);
                });
                if enviado.is_err() {
                    break; // la ventana ya se cerró
                }
            }
        });
    }
}

impl qobject::Codify {
    fn entregar(mut self: Pin<&mut Self>, (canal, turno): Origen, ev: Evento) {
        let actual = if canal == "correr" {
            self.rust().turno_correr
        } else {
            self.rust().turno_terminal
        };
        // Lo de un programa que ya se cambió por otro (F5 dos veces) no toca al nuevo.
        if turno != actual {
            return;
        }
        match ev {
            Evento::Inicio(c) => self
                .as_mut()
                .salida(&q(canal), &q(&format!("▶ {c}\n")), &q("info")),
            Evento::Salida { texto, error } => {
                self.as_mut()
                    .salida(&q(canal), &q(&texto), &q(if error { "error" } else { "salida" }));
            }
            Evento::Termino { codigo, ms } => {
                if canal == "correr" {
                    self.as_mut().rust_mut().proceso = None;
                    self.as_mut().set_corriendo(false);
                } else {
                    self.as_mut().rust_mut().terminal = None;
                }
                self.as_mut().termino(
                    &q(canal),
                    codigo.unwrap_or(-1),
                    i32::try_from(ms).unwrap_or(i32::MAX),
                );
            }
        }
    }

    fn cartero(&self, canal: &'static str) -> correr::Enviar {
        let buzon = self.rust().buzon.clone();
        let turno = if canal == "correr" {
            self.rust().turno_correr
        } else {
            self.rust().turno_terminal
        };
        Arc::new(move |ev| {
            correr::juntar(
                &mut buzon.lock().unwrap_or_else(|p| p.into_inner()),
                (canal, turno),
                ev,
            );
        })
    }

    fn abrir_carpeta(mut self: Pin<&mut Self>, ruta: &QString) -> QString {
        let ruta = ruta.to_string();
        let carpeta = std::fs::canonicalize(&ruta).unwrap_or_else(|_| PathBuf::from(&ruta));
        if !carpeta.is_dir() {
            return q(&json!({"error": format!("No encuentro la carpeta {ruta}.")}).to_string());
        }
        let texto = carpeta.to_string_lossy().into_owned();
        {
            let mut r = self.as_mut().rust_mut();
            r.recuerdos.abrir_carpeta(&texto);
            r.recuerdos.guardar(&r.archivo_recuerdos.clone());
            r.carpeta_terminal = carpeta.clone();
        }
        self.as_mut().set_carpeta(q(&texto));
        self.arbol()
    }

    fn arbol(&self) -> QString {
        let carpeta = self.rust().carpeta.to_string();
        if carpeta.is_empty() {
            return q("[]");
        }
        q(&serde_json::to_string(&proyecto::arbol(Path::new(&carpeta))).unwrap_or_else(|_| "[]".into()))
    }

    fn recuerdos(&self) -> QString {
        q(&serde_json::to_string(&self.rust().recuerdos).unwrap_or_else(|_| "{}".into()))
    }

    fn guardar_recuerdos(mut self: Pin<&mut Self>, json: &QString) {
        if let Ok(r) = serde_json::from_str::<Recuerdos>(&json.to_string()) {
            let mut s = self.as_mut().rust_mut();
            s.recuerdos = r;
            s.recuerdos.guardar(&s.archivo_recuerdos.clone());
        }
    }

    fn leer(&self, ruta: &QString) -> QString {
        let r = match proyecto::leer(Path::new(&ruta.to_string())) {
            Ok(t) => json!({"texto": t}),
            Err(e) => json!({"error": e}),
        };
        q(&r.to_string())
    }

    fn guardar(&self, ruta: &QString, texto: &QString) -> QString {
        error_o_vacio(proyecto::guardar(
            Path::new(&ruta.to_string()),
            &texto.to_string(),
        ))
    }

    fn crear_archivo(&self, ruta: &QString, contenido: &QString) -> QString {
        error_o_vacio(proyecto::crear_archivo(
            Path::new(&ruta.to_string()),
            &contenido.to_string(),
        ))
    }

    fn crear_carpeta(&self, ruta: &QString) -> QString {
        error_o_vacio(proyecto::crear_carpeta(Path::new(&ruta.to_string())))
    }

    fn renombrar(&self, de: &QString, a: &QString) -> QString {
        error_o_vacio(proyecto::renombrar(
            Path::new(&de.to_string()),
            Path::new(&a.to_string()),
        ))
    }

    fn papelera(&self, ruta: &QString) -> QString {
        error_o_vacio(proyecto::a_la_papelera(Path::new(&ruta.to_string())))
    }

    fn lenguaje(&self, ruta: &QString) -> QString {
        let ruta = ruta.to_string();
        let v = match lenguajes::de_ruta(Path::new(&ruta)) {
            Some(l) => {
                let (corre, falta) = match l.como_correr() {
                    lenguajes::ComoCorrer::Vex | lenguajes::ComoCorrer::Receta(_) => (true, String::new()),
                    lenguajes::ComoCorrer::Falta(p) => (false, correr::paquete_de(p).to_string()),
                    lenguajes::ComoCorrer::No => (false, String::new()),
                };
                json!({"id": l.id, "nombre": l.nombre, "resaltado": l.resaltado, "corre": corre,
                       "falta": falta, "comentario": l.comentario})
            }
            // KSyntaxHighlighting lo adivina por el nombre del archivo.
            None => {
                json!({"id": "", "nombre": "", "resaltado": "", "corre": false, "falta": "", "comentario": ""})
            }
        };
        q(&v.to_string())
    }

    fn lenguajes(&self) -> QString {
        let v: Vec<_> = lenguajes::LENGUAJES
            .iter()
            .map(|l| {
                json!({"id": l.id, "nombre": l.nombre, "extension": l.extensiones.first().copied().unwrap_or(""),
                       "corre": !matches!(l.como_correr(), lenguajes::ComoCorrer::No | lenguajes::ComoCorrer::Falta(_))})
            })
            .collect();
        q(&serde_json::Value::from(v).to_string())
    }

    fn correr(mut self: Pin<&mut Self>, ruta: &QString, texto: &QString) -> QString {
        if let Some(p) = self.as_mut().rust_mut().proceso.take() {
            p.detener();
        }
        self.as_mut().rust_mut().turno_correr += 1;
        let enviar = self.cartero("correr");
        match correr::correr_archivo(Path::new(&ruta.to_string()), &texto.to_string(), enviar) {
            Ok(p) => {
                self.as_mut().rust_mut().proceso = Some(p);
                self.as_mut().set_corriendo(true);
                QString::default()
            }
            Err(e) => {
                self.as_mut().set_corriendo(false);
                q(&e)
            }
        }
    }

    /// Corre Vex que no está en un archivo (los ejemplos de las guías y el código de los bloques).
    fn correr_vex(self: Pin<&mut Self>, texto: &QString) -> QString {
        let carpeta = {
            let c = self.rust().carpeta.to_string();
            if c.is_empty() {
                std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())
            } else {
                c
            }
        };
        let ruta = q(&Path::new(&carpeta).join("programa.vx").to_string_lossy());
        self.correr(&ruta, texto)
    }

    fn entrada(&self, linea: &QString) -> bool {
        self.rust()
            .proceso
            .as_ref()
            .is_some_and(|p| p.escribir(&linea.to_string()))
    }

    fn detener(self: Pin<&mut Self>) {
        if let Some(p) = &self.rust().proceso {
            p.detener();
        }
    }

    fn terminal(mut self: Pin<&mut Self>, linea: &QString) {
        let linea = linea.to_string();
        // «cd» no cambia de programa: el que esté corriendo se sigue viendo y se puede detener.
        if correr::interpretar_cd(&linea, &self.rust().carpeta_terminal).is_none() {
            self.as_mut().rust_mut().turno_terminal += 1;
        }
        let enviar = self.cartero("terminal");
        let cwd = self.rust().carpeta_terminal.clone();
        enviar(Evento::Salida {
            texto: format!("{} $ {linea}\n", cwd.display()),
            error: false,
        });
        if let Some(r) = correr::interpretar_cd(&linea, &cwd) {
            match r {
                Ok(nueva) => self.as_mut().rust_mut().carpeta_terminal = nueva,
                Err(e) => enviar(Evento::Salida {
                    texto: e,
                    error: true,
                }),
            }
            if self.rust().terminal.is_none() {
                enviar(Evento::Termino {
                    codigo: Some(0),
                    ms: 0,
                });
            }
            return;
        }
        let p = correr::correr_comando(&linea, &cwd, enviar);
        if let Some(viejo) = self.as_mut().rust_mut().terminal.replace(p) {
            viejo.detener();
        }
    }

    fn detener_terminal(self: Pin<&mut Self>) {
        if let Some(p) = &self.rust().terminal {
            p.detener();
        }
    }

    fn carpeta_terminal(&self) -> QString {
        q(&self.rust().carpeta_terminal.to_string_lossy())
    }

    fn revisar_vex(&self, texto: &QString) -> QString {
        q(
            &serde_json::to_string(&asistente::revisar_vex(&texto.to_string()))
                .unwrap_or_else(|_| "[]".into()),
        )
    }

    fn completar(&self, prefijo: &QString, texto: &QString, lenguaje: &QString) -> QString {
        let s = asistente::completar(&prefijo.to_string(), &texto.to_string(), &lenguaje.to_string());
        q(&serde_json::to_string(&s).unwrap_or_else(|_| "[]".into()))
    }

    fn catalogo(&self) -> QString {
        q(&self.rust().catalogo)
    }

    fn generar(&self, arbol: &QString) -> QString {
        let nodos: Vec<bloques::Nodo> = serde_json::from_str(&arbol.to_string()).unwrap_or_default();
        q(&serde_json::to_string(&bloques::generar(&nodos)).unwrap_or_else(|_| "{}".into()))
    }

    fn a_bloques(&self, codigo: &QString) -> QString {
        let v = match bloques::desde_codigo::convertir(&codigo.to_string()) {
            Ok(b) => json!({"bloques": b}),
            Err(e) => json!({"error": e}),
        };
        q(&v.to_string())
    }

    fn receta(&self, id: &QString) -> QString {
        q(
            &serde_json::to_string(&bloques::receta(&id.to_string()).unwrap_or_default())
                .unwrap_or_else(|_| "[]".into()),
        )
    }

    fn guias(&self) -> QString {
        q(&guias::guias_json())
    }

    fn comprobar_guia(self: Pin<&mut Self>, id: &QString, codigo: &QString) {
        let (id, codigo) = (id.to_string(), codigo.to_string());
        let hilo = self.qt_thread();
        std::thread::spawn(move || {
            let r = guias::comprobar(&id, &codigo);
            let j = json!({"id": id, "bien": r.bien, "mensaje": r.mensaje, "salida": r.salida}).to_string();
            let _ = hilo.queue(move |obj| obj.guia_comprobada(&q(&j)));
        });
    }
}

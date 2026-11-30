//! Lo que comparten todas las ventanas: un solo motor web (WebKit) con sus límites de memoria, una
//! sesión de red por cuenta, el filtro de anuncios compilado (uno solo para todas las pestañas), las
//! descargas y el reloj que duerme las pestañas olvidadas.

use crate::descargas::{self, Descarga};
use crate::ventana::Ventana;
use gtk::{gio, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use vortex_web::almacen::Almacen;
use vortex_web::contrasenas::{self, Cofre};
use vortex_web::perfiles::Perfiles;
use vortex_web::sesion::Ajustes;
use vortex_web::sueno::{self, Politica};
use vortex_web::{bloqueo, carpeta_datos};

/// Una cuenta abierta: su sesión de red (cookies y datos aparte) y su historial y marcadores.
pub struct Motor {
    pub sesion: webkit6::NetworkSession,
    pub almacen: RefCell<Almacen>,
}

pub struct App {
    pub gtk: gtk::Application,
    pub contexto: webkit6::WebContext,
    pub ajustes_web: webkit6::Settings,
    pub perfiles: RefCell<Perfiles>,
    pub ajustes: RefCell<Ajustes>,
    pub politica: Politica,
    motores: RefCell<HashMap<String, Rc<Motor>>>,
    pub filtro: RefCell<Option<webkit6::UserContentFilter>>,
    /// El filtro del modo ligero (avisos de cookies, chats, videos pegados).
    pub filtro_ligero: RefCell<Option<webkit6::UserContentFilter>>,
    /// La RAM de la PC (MB): decide la política de sueño y si el modo ligero va solo.
    pub ram_mb: u64,
    almacen_filtros: webkit6::UserContentFilterStore,
    pub reglas: Cell<usize>,
    pub ventanas: RefCell<Vec<Rc<Ventana>>>,
    pub descargas: RefCell<Vec<Rc<Descarga>>>,
    /// KB de memoria que se liberaron al dormir pestañas (medidos, no estimados).
    pub ahorrado_kb: Cell<u64>,
    /// El cofre de contraseñas de cada cuenta (`None` si no se pudo abrir).
    cofres: RefCell<HashMap<String, Option<Rc<RefCell<Cofre>>>>>,
    /// La clave maestra de las contraseñas: se pide al llavero (en otro hilo) la primera vez que hace falta.
    maestra: RefCell<Maestra>,
}

/// En qué va la clave maestra.
enum Maestra {
    SinPedir,
    /// Se está pidiendo (el llavero puede estar preguntando para desbloquearse): lo que espera.
    Pidiendo(Vec<Box<dyn FnOnce()>>),
    Lista(Option<[u8; 32]>),
}

thread_local! {
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

const FILTRO_ID: &str = "vortex-anuncios";
const FILTRO_LIGERO_ID: &str = "vortex-ligero";

impl App {
    /// La app de este proceso (se crea la primera vez).
    pub fn obtener(gtk_app: &gtk::Application) -> Rc<App> {
        if let Some(a) = APP.with(|a| a.borrow().clone()) {
            return a;
        }
        let a = Rc::new(App::nueva(gtk_app));
        APP.with(|x| *x.borrow_mut() = Some(a.clone()));
        a.iniciar();
        a
    }

    fn nueva(gtk_app: &gtk::Application) -> App {
        let ram = sueno::ram_mb();
        let mut politica = sueno::politica_para(ram);
        // Para pruebas y mediciones: dormir las pestañas a los N segundos en vez de esperar minutos.
        if let Some(seg) = std::env::var("VORTEX_WEB_DORMIR")
            .ok()
            .and_then(|s| s.parse().ok())
        {
            politica.dormir_seg = seg;
        }
        // Cada proceso web libera cachés al acercarse a su límite (y más fuerte al pasar la mitad).
        let mut mps = webkit6::MemoryPressureSettings::new();
        mps.set_memory_limit(politica.limite_proceso_mb);
        mps.set_conservative_threshold(0.33);
        mps.set_strict_threshold(0.5);
        let mut red = webkit6::MemoryPressureSettings::new();
        red.set_memory_limit(300);
        webkit6::NetworkSession::set_memory_pressure_settings(&mut red);
        let contexto = webkit6::WebContext::builder()
            .memory_pressure_settings(&mps)
            .build();
        // Con 8 GB o menos, sin caché de páginas de atrás/adelante (cada una se queda con su memoria).
        contexto.set_cache_model(if ram <= 8_600 {
            webkit6::CacheModel::DocumentBrowser
        } else {
            webkit6::CacheModel::WebBrowser
        });
        crate::codigo::registrar(&contexto);
        contexto.set_spell_checking_enabled(true);
        contexto.set_spell_checking_languages(&["es_MX", "es_ES", "en_US"]);
        let idiomas = vortex_web::idiomas(&vortex_web::idioma_sistema());
        contexto.set_preferred_languages(&idiomas.iter().map(String::as_str).collect::<Vec<_>>());

        let ajustes_web = webkit6::Settings::new();
        ajustes_web.set_enable_developer_extras(true);
        ajustes_web.set_enable_smooth_scrolling(true);
        ajustes_web.set_enable_back_forward_navigation_gestures(true);
        ajustes_web.set_javascript_can_open_windows_automatically(false);
        ajustes_web.set_enable_page_cache(ram > 8_600);
        // Procesos compartidos de verdad: WebKit abre un proceso nuevo cada vez que una pestaña cambia
        // de sitio, y así las de un grupo no comparten nada. Con poca RAM (≤ 17 GB) se apaga, como hace
        // Chrome cuando le falta memoria; con más, cada sitio sigue en su proceso (más aislado).
        if politica.procesos <= 4 {
            apagar_funcion(&ajustes_web, "ProcessSwapOnCrossSiteNavigation");
        }

        let datos = carpeta_datos();
        let filtros = bloqueo::carpeta().join("webkit");
        let _ = std::fs::create_dir_all(&filtros);
        App {
            gtk: gtk_app.clone(),
            contexto,
            ajustes_web,
            perfiles: RefCell::new(Perfiles::cargar(&datos)),
            ajustes: RefCell::new(Ajustes::cargar(&datos.join("ajustes.json"))),
            politica,
            motores: RefCell::new(HashMap::new()),
            filtro: RefCell::new(None),
            filtro_ligero: RefCell::new(None),
            ram_mb: ram,
            almacen_filtros: webkit6::UserContentFilterStore::new(&filtros.to_string_lossy()),
            reglas: Cell::new(0),
            ventanas: RefCell::new(Vec::new()),
            descargas: RefCell::new(Vec::new()),
            ahorrado_kb: Cell::new(0),
            cofres: RefCell::new(HashMap::new()),
            maestra: RefCell::new(Maestra::SinPedir),
        }
    }

    fn iniciar(self: &Rc<Self>) {
        self.cargar_filtro();
        self.cargar_filtro_ligero();
        let w = Rc::downgrade(self);
        crate::ligero::revisar_hardware(move |si| {
            if si && let Some(app) = w.upgrade() {
                for v in app.ventanas_vivas() {
                    v.poner_scripts_ligero();
                }
            }
        });
        // Cada 20 s: dormir lo olvidado, refrescar relojes; cada 60 s, guardar las sesiones.
        let w = Rc::downgrade(self);
        let vueltas = Cell::new(0u32);
        glib::timeout_add_seconds_local(20, move || {
            let Some(app) = w.upgrade() else {
                return glib::ControlFlow::Break;
            };
            app.revisar_sueno();
            vueltas.set(vueltas.get() + 1);
            if vueltas.get().is_multiple_of(3) {
                for v in app.ventanas_vivas() {
                    v.guardar_sesion();
                }
            }
            glib::ControlFlow::Continue
        });
        self.acciones();
    }

    pub fn ventanas_vivas(&self) -> Vec<Rc<Ventana>> {
        self.ventanas.borrow().clone()
    }

    /// La ventana se cerró: se suelta (con ella, sus páginas).
    pub fn soltar_ventana(&self, v: &Ventana) {
        self.ventanas
            .borrow_mut()
            .retain(|x| !std::ptr::eq(x.as_ref(), v));
    }

    /// El motor de una cuenta (`privado`: sin nada en disco, se olvida al cerrar).
    /// Llama a `f` con el cofre de contraseñas de la cuenta en cuanto esté. La primera vez la clave se le
    /// pide al llavero en otro hilo (puede preguntar para desbloquearse): la ventana nunca se traba.
    pub fn con_cofre(self: &Rc<Self>, perfil: &str, f: impl FnOnce(Option<Rc<RefCell<Cofre>>>) + 'static) {
        let w = Rc::downgrade(self);
        let p = perfil.to_string();
        let luego: Box<dyn FnOnce()> = Box::new(move || {
            if let Some(app) = w.upgrade() {
                f(app.cofre(&p));
            }
        });
        let mut m = self.maestra.borrow_mut();
        match &mut *m {
            Maestra::Lista(_) => {
                drop(m);
                luego();
            }
            Maestra::Pidiendo(cola) => cola.push(luego),
            Maestra::SinPedir => {
                *m = Maestra::Pidiendo(vec![luego]);
                drop(m);
                let w = Rc::downgrade(self);
                glib::MainContext::default().spawn_local(async move {
                    let dir = carpeta_datos();
                    let k = gio::spawn_blocking(move || contrasenas::clave_maestra(&dir))
                        .await
                        .ok()
                        .flatten();
                    let Some(app) = w.upgrade() else { return };
                    let antes = std::mem::replace(&mut *app.maestra.borrow_mut(), Maestra::Lista(k));
                    if let Maestra::Pidiendo(cola) = antes {
                        for f in cola {
                            f();
                        }
                    }
                });
            }
        }
    }

    /// Como [`App::con_cofre`], para esperarlo en una tarea.
    pub async fn cofre_cuando_este(self: &Rc<Self>, perfil: &str) -> Option<Rc<RefCell<Cofre>>> {
        let (tx, rx) = futures_channel::oneshot::channel();
        self.con_cofre(perfil, move |c| {
            let _ = tx.send(c);
        });
        rx.await.ok().flatten()
    }

    /// El cofre ya abierto (o `None` si la clave todavía no llega o no se pudo).
    pub fn cofre(&self, perfil: &str) -> Option<Rc<RefCell<Cofre>>> {
        if let Some(c) = self.cofres.borrow().get(perfil) {
            return c.clone();
        }
        let k = match &*self.maestra.borrow() {
            Maestra::Lista(k) => *k,
            _ => return None,
        };
        let c = k.as_ref().and_then(|k| {
            let ruta = self.perfiles.borrow().datos(perfil).join("contrasenas.db");
            if let Some(d) = ruta.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            match Cofre::abrir(&ruta, k) {
                Ok(c) => Some(Rc::new(RefCell::new(c))),
                Err(e) => {
                    eprintln!("Vortex Web: no se abren las contraseñas de «{perfil}»: {e}");
                    None
                }
            }
        });
        self.cofres.borrow_mut().insert(perfil.to_string(), c.clone());
        c
    }

    /// Suelta el cofre de una cuenta que se borra.
    pub fn soltar_cofre(&self, perfil: &str) {
        self.cofres.borrow_mut().remove(perfil);
    }

    pub fn motor(self: &Rc<Self>, perfil: &str, privado: bool) -> Rc<Motor> {
        let clave = if privado {
            format!("privada:{perfil}")
        } else {
            perfil.to_string()
        };
        if let Some(m) = self.motores.borrow().get(&clave) {
            return m.clone();
        }
        let (sesion, almacen) = if privado {
            (webkit6::NetworkSession::new_ephemeral(), Almacen::en_memoria())
        } else {
            let p = self.perfiles.borrow();
            let datos = p.datos(perfil);
            let cache = p.cache(perfil);
            let _ = std::fs::create_dir_all(&datos);
            let s = webkit6::NetworkSession::new(
                Some(&datos.join("web").to_string_lossy()),
                Some(&cache.to_string_lossy()),
            );
            // Sin esto WebKit guarda las cookies solo en memoria: cerrarías sesión en todo al salir.
            if let Some(cm) = s.cookie_manager() {
                cm.set_persistent_storage(
                    // Dentro de la carpeta de la sesión: el proceso de red va aislado y solo escribe ahí.
                    &datos.join("web/cookies.sqlite").to_string_lossy(),
                    webkit6::CookiePersistentStorage::Sqlite,
                );
            }
            (s, Almacen::abrir(&datos.join("almacen.db")))
        };
        if let Some(wdm) = sesion.website_data_manager() {
            wdm.set_favicons_enabled(true);
        }
        let w = Rc::downgrade(self);
        sesion.connect_download_started(move |_, d| {
            if let Some(app) = w.upgrade() {
                descargas::empezar(&app, d);
            }
        });
        let almacen = almacen.unwrap_or_else(|_| Almacen::en_memoria().expect("SQLite en memoria"));
        let m = Rc::new(Motor {
            sesion,
            almacen: RefCell::new(almacen),
        });
        self.motores.borrow_mut().insert(clave, m.clone());
        m
    }

    /// Abre una ventana de la cuenta `perfil` (o la de siempre), con `urls` en pestañas.
    pub fn abrir_ventana(
        self: &Rc<Self>,
        perfil: Option<&str>,
        privada: bool,
        urls: &[String],
    ) -> Rc<Ventana> {
        let perfil = perfil
            .map(str::to_string)
            .unwrap_or_else(|| self.perfiles.borrow().ultimo.clone());
        let v = Ventana::nueva(self, &perfil, privada, urls);
        self.ventanas.borrow_mut().push(v.clone());
        if !privada {
            let mut p = self.perfiles.borrow_mut();
            if p.ultimo != perfil {
                p.ultimo = perfil;
                let _ = p.guardar();
            }
        }
        v
    }

    /// La ventana que tiene el foco (o la última abierta).
    pub fn ventana_activa(&self) -> Option<Rc<Ventana>> {
        let vs = self.ventanas_vivas();
        vs.iter()
            .find(|v| v.win.is_active())
            .cloned()
            .or_else(|| vs.last().cloned())
    }

    pub fn guardar_ajustes(&self) {
        let _ = self
            .ajustes
            .borrow()
            .guardar(&carpeta_datos().join("ajustes.json"));
    }

    // ---- Bloqueo de anuncios -------------------------------------------------------------------------

    /// Carga el filtro ya compilado; si no hay, lo compila de las reglas; y si las listas tienen más de
    /// una semana, las baja en segundo plano y lo vuelve a compilar.
    fn cargar_filtro(self: &Rc<Self>) {
        let w = Rc::downgrade(self);
        self.almacen_filtros
            .load(FILTRO_ID, None::<&gio::Cancellable>, move |r| {
                let Some(app) = w.upgrade() else { return };
                match r {
                    Ok(f) => app.poner_filtro(f),
                    Err(_) => app.compilar_filtro(),
                }
                app.actualizar_listas();
            });
    }

    /// ¿Va el modo ligero? (lo que eligió la persona; si no eligió, con 8 GB o menos)
    pub fn ligero(&self) -> bool {
        self.ajustes.borrow().ligero_activo(self.ram_mb)
    }

    /// El filtro del modo ligero: el ya compilado o, si no hay, se arman sus reglas (las propias siempre
    /// están) y se compila.
    fn cargar_filtro_ligero(self: &Rc<Self>) {
        let w = Rc::downgrade(self);
        self.almacen_filtros
            .load(FILTRO_LIGERO_ID, None::<&gio::Cancellable>, move |r| {
                let Some(app) = w.upgrade() else { return };
                match r {
                    Ok(f) => app.poner_filtro_ligero(f),
                    Err(_) => {
                        let w = Rc::downgrade(&app);
                        glib::MainContext::default().spawn_local(async move {
                            let carpeta = bloqueo::carpeta();
                            let _ = gio::spawn_blocking(move || bloqueo::reconstruir_ligero(&carpeta)).await;
                            if let Some(app) = w.upgrade() {
                                app.compilar_filtro_ligero();
                            }
                        });
                    }
                }
            });
    }

    fn compilar_filtro_ligero(self: &Rc<Self>) {
        let Ok(json) = std::fs::read(bloqueo::reglas_ligero(&bloqueo::carpeta())) else {
            return;
        };
        let bytes = glib::Bytes::from_owned(json);
        let w = Rc::downgrade(self);
        self.almacen_filtros
            .save(FILTRO_LIGERO_ID, &bytes, None::<&gio::Cancellable>, move |r| {
                let Some(app) = w.upgrade() else { return };
                match r {
                    Ok(f) => app.poner_filtro_ligero(f),
                    Err(e) => eprintln!("vortex-web: WebKit no aceptó las reglas del modo ligero: {e}"),
                }
            });
    }

    fn poner_filtro_ligero(self: &Rc<Self>, f: webkit6::UserContentFilter) {
        *self.filtro_ligero.borrow_mut() = Some(f);
        for v in self.ventanas_vivas() {
            v.aplicar_bloqueo_a_todas();
        }
    }

    fn compilar_filtro(self: &Rc<Self>) {
        let reglas = bloqueo::reglas(&bloqueo::carpeta());
        let Ok(json) = std::fs::read(&reglas) else { return };
        let bytes = glib::Bytes::from_owned(json);
        let w = Rc::downgrade(self);
        self.almacen_filtros
            .save(FILTRO_ID, &bytes, None::<&gio::Cancellable>, move |r| {
                let Some(app) = w.upgrade() else { return };
                match r {
                    Ok(f) => app.poner_filtro(f),
                    Err(e) => eprintln!("vortex-web: WebKit no aceptó las reglas de bloqueo: {e}"),
                }
            });
    }

    fn actualizar_listas(self: &Rc<Self>) {
        let carpeta = bloqueo::carpeta();
        if !bloqueo::hay_que_actualizar(&carpeta) {
            if let Ok(t) = std::fs::read_to_string(bloqueo::reglas(&carpeta)) {
                self.reglas.set(t.matches("\"trigger\"").count());
            }
            return;
        }
        let w = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let r = gio::spawn_blocking(move || bloqueo::actualizar(&carpeta)).await;
            let Some(app) = w.upgrade() else { return };
            match r {
                Ok(Ok(n)) => {
                    app.reglas.set(n);
                    app.compilar_filtro();
                    app.compilar_filtro_ligero();
                }
                Ok(Err(e)) => eprintln!("vortex-web: no se pudieron actualizar las listas de anuncios: {e}"),
                Err(_) => {}
            }
        });
    }

    fn poner_filtro(self: &Rc<Self>, f: webkit6::UserContentFilter) {
        *self.filtro.borrow_mut() = Some(f);
        for v in self.ventanas_vivas() {
            v.aplicar_bloqueo_a_todas();
        }
    }

    // ---- Sueño de las pestañas -----------------------------------------------------------------------

    fn revisar_sueno(self: &Rc<Self>) {
        let presion = sueno::presion_actual();
        let ventanas = self.ventanas_vivas();
        let antes = sueno::memoria_procesos_web(std::process::id());
        let mut durmio = false;
        for v in &ventanas {
            durmio |= v.dormir_olvidadas(&self.politica, presion);
            v.refrescar_nuevas();
        }
        if durmio {
            // Lo que bajó la memoria de los procesos web a los 4 s es lo que se ahorró.
            let w = Rc::downgrade(self);
            glib::timeout_add_seconds_local_once(4, move || {
                if let Some(app) = w.upgrade() {
                    let despues = sueno::memoria_procesos_web(std::process::id());
                    app.ahorrado_kb
                        .set(app.ahorrado_kb.get() + antes.saturating_sub(despues));
                }
            });
        }
    }

    // ---- Acciones de la app (menú) ------------------------------------------------------------------

    fn acciones(self: &Rc<Self>) {
        let buscador = gio::SimpleAction::new_stateful(
            "buscador",
            Some(glib::VariantTy::STRING),
            &self.ajustes.borrow().buscador.to_string().to_variant(),
        );
        let w = Rc::downgrade(self);
        buscador.connect_activate(move |a, p| {
            let (Some(app), Some(p)) = (w.upgrade(), p) else {
                return;
            };
            if let Some(s) = p.get::<String>() {
                app.ajustes.borrow_mut().buscador = s.parse().unwrap_or(0);
                app.guardar_ajustes();
                a.set_state(&s.to_variant());
            }
        });
        self.gtk.add_action(&buscador);

        let bloquear =
            gio::SimpleAction::new_stateful("bloquear", None, &self.ajustes.borrow().bloquear.to_variant());
        let w = Rc::downgrade(self);
        bloquear.connect_activate(move |a, _| {
            let Some(app) = w.upgrade() else { return };
            let nuevo = !app.ajustes.borrow().bloquear;
            app.ajustes.borrow_mut().bloquear = nuevo;
            app.guardar_ajustes();
            a.set_state(&nuevo.to_variant());
            for v in app.ventanas_vivas() {
                v.aplicar_bloqueo_a_todas();
            }
        });
        self.gtk.add_action(&bloquear);

        let ligero = gio::SimpleAction::new_stateful("ligero", None, &self.ligero().to_variant());
        let w = Rc::downgrade(self);
        ligero.connect_activate(move |a, _| {
            let Some(app) = w.upgrade() else { return };
            let nuevo = !app.ligero();
            app.ajustes.borrow_mut().ligero = Some(nuevo);
            app.guardar_ajustes();
            a.set_state(&nuevo.to_variant());
            for v in app.ventanas_vivas() {
                v.aplicar_ligero_a_todas();
            }
        });
        self.gtk.add_action(&ligero);

        let acels: [(&str, &[&str]); 24] = [
            ("win.nueva-pestana", &["<Ctrl>t"]),
            ("win.cerrar-pestana", &["<Ctrl>w", "<Ctrl>F4"]),
            ("win.reabrir", &["<Ctrl><Shift>t"]),
            ("win.nueva-ventana", &["<Ctrl>n"]),
            ("win.ventana-privada", &["<Ctrl><Shift>p", "<Ctrl><Shift>n"]),
            ("win.barra", &["<Ctrl>l", "F6", "<Alt>d"]),
            ("win.recargar", &["<Ctrl>r", "F5"]),
            ("win.recargar-todo", &["<Ctrl><Shift>r", "<Shift>F5"]),
            ("win.atras", &["<Alt>Left"]),
            ("win.adelante", &["<Alt>Right"]),
            ("win.siguiente", &["<Ctrl>Tab", "<Ctrl>Page_Down"]),
            ("win.anterior", &["<Ctrl><Shift>Tab", "<Ctrl>Page_Up"]),
            ("win.marcar", &["<Ctrl>d"]),
            ("win.marcadores", &["<Ctrl><Shift>o", "<Ctrl><Shift>b"]),
            ("win.historial", &["<Ctrl>h"]),
            ("win.descargas", &["<Ctrl>j"]),
            ("win.buscar", &["<Ctrl>f"]),
            ("win.imagen-en-imagen", &["<Alt>p"]),
            ("win.zoom-mas", &["<Ctrl>plus", "<Ctrl>equal", "<Ctrl>KP_Add"]),
            ("win.zoom-menos", &["<Ctrl>minus", "<Ctrl>KP_Subtract"]),
            ("win.zoom-normal", &["<Ctrl>0", "<Ctrl>KP_0"]),
            ("win.inspector", &["F12", "<Ctrl><Shift>i"]),
            ("win.codigo", &["<Ctrl>u"]),
            ("win.escaner", &["<Ctrl><Shift>u"]),
        ];
        for (accion, teclas) in acels {
            self.gtk.set_accels_for_action(accion, teclas);
        }
        for n in 1..=9 {
            self.gtk.set_accels_for_action(
                &format!("win.ir-{n}"),
                &[&format!("<Alt>{n}"), &format!("<Ctrl>{n}")],
            );
        }
    }
}

/// Apaga una función interna de WebKit por su nombre (si esta versión la tiene).
fn apagar_funcion(ajustes: &webkit6::Settings, id: &str) {
    let Some(lista) = webkit6::Settings::all_features() else {
        return;
    };
    for i in 0..lista.length() {
        if let Some(f) = lista.get(i)
            && f.identifier().as_deref() == Some(id)
        {
            ajustes.set_feature_enabled(&f, false);
        }
    }
}

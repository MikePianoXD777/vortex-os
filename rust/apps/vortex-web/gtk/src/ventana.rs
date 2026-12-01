//! Una ventana de Vortex Web: una sola fila (apps fijadas, atrás/adelante, pestañas, cuenta y menú) y la
//! pila con las páginas. La pestaña activa es la barra de direcciones. Cada ventana es de una cuenta (o
//! privada).

use crate::app::{App, Motor};
use crate::descargas::{self, Descarga, Estado};
use crate::pestana::{self, Pestana};
use crate::{claves, codigo, escaner, nueva, paneles, pip};
use gtk::{gdk, gio, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::time::Instant;
use vortex_web::omnibox::{self, dominio};
use vortex_web::sesion::{PestanaGuardada, Sesion};
use vortex_web::sueno::{self, EstadoPestana, Politica, Presion};
use webkit6::prelude::*;

/// Lo que hace una acción `win.*`.
type AccionVentana = Rc<dyn Fn(&Rc<Ventana>)>;

pub struct Ventana {
    pub app: Weak<App>,
    pub perfil: String,
    pub privada: bool,
    pub motor: Rc<Motor>,
    pub win: gtk::ApplicationWindow,
    cabeza: gtk::WindowHandle,
    apps: gtk::Box,
    tira: gtk::Box,
    tira_scroll: gtk::ScrolledWindow,
    /// La barra de direcciones: va en la tira, en el lugar de la pestaña activa.
    barra: gtk::Box,
    tecla_l: gtk::Label,
    mas: gtk::Button,
    pila: gtk::Stack,
    pub entrada: gtk::Entry,
    atras: gtk::Button,
    adelante: gtk::Button,
    recargar: gtk::Button,
    escudo: gtk::Button,
    estrella: gtk::Button,
    pip_btn: gtk::Button,
    pub descargas_btn: gtk::MenuButton,
    descargas_mini: gtk::ProgressBar,
    pub ancla_paneles: gtk::Box,
    progreso: gtk::ProgressBar,
    enlace: gtk::Label,
    aviso: gtk::Revealer,
    aviso_texto: gtk::Label,
    aviso_pendiente: RefCell<Option<(u64, webkit6::PermissionRequest)>>,
    buscar: gtk::Revealer,
    buscar_entrada: gtk::Entry,
    buscar_cuenta: gtk::Label,
    sugerencias: gtk::Popover,
    sugerencias_lista: gtk::ListBox,
    sugerencias_urls: RefCell<Vec<String>>,
    pub pestanas: RefCell<Vec<Rc<Pestana>>>,
    activa: RefCell<Option<Rc<Pestana>>>,
    cerradas: RefCell<Vec<(String, Option<glib::Bytes>)>>,
    siguiente_id: Cell<u64>,
    editando: Cell<bool>,
    nuevas: RefCell<HashMap<u64, nueva::Pagina>>,
    panel_descargas: RefCell<Vec<descargas::Fila>>,
    firma_descargas: RefCell<Vec<(usize, Estado)>>,
    /// La ventanita de imagen en imagen, si hay.
    pub(crate) pip: RefCell<Option<pip::Pip>>,
    pub(crate) pip_pausado: Cell<bool>,
    /// Las pestañas cuya página tiene video (para el botón de la barra).
    pub(crate) con_video: RefCell<HashSet<u64>>,
    /// «¿Guardar la contraseña…?» y lo que espera respuesta.
    pub(crate) claves_barra: claves::Barra,
    pub(crate) clave_pendiente: RefCell<Option<claves::Pendiente>>,
    /// El usuario del primer paso de un inicio en dos partes: (origen, usuario, cuándo).
    pub(crate) ultimo_usuario: RefCell<Option<(String, String, Instant)>>,
}

fn icono_btn(nombre: &str, ayuda: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(nombre);
    b.add_css_class("icono");
    b.set_tooltip_text(Some(ayuda));
    b.set_valign(gtk::Align::Center);
    b
}

fn ruta_sesion(perfil: &str) -> std::path::PathBuf {
    vortex_web::carpeta_datos().join(format!("sesion-{perfil}.json"))
}

impl Ventana {
    pub fn nueva(app: &Rc<App>, perfil: &str, privada: bool, urls: &[String]) -> Rc<Ventana> {
        let motor = app.motor(perfil, privada);
        let win = gtk::ApplicationWindow::builder()
            .application(&app.gtk)
            .default_width(1280)
            .default_height(820)
            .title("Vortex Web")
            .build();
        win.add_css_class("vortex-web");
        win.set_icon_name(Some("vortex-web"));

        // ---- Una sola fila: apps fijadas, atrás/adelante, pestañas (la activa es la barra), «+»,
        // escudo, descargas, cuenta, menú y los botones de la ventana ----
        let fila = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        fila.add_css_class("tira");
        let apps = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        apps.add_css_class("apps");
        apps.set_valign(gtk::Align::Center);
        fila.append(&apps);
        let atras = icono_btn("go-previous-symbolic", "Atrás (Alt+←)");
        atras.set_action_name(Some("win.atras"));
        let adelante = icono_btn("go-next-symbolic", "Adelante (Alt+→)");
        adelante.set_action_name(Some("win.adelante"));
        let recargar = icono_btn("view-refresh-symbolic", "Volver a cargar (Ctrl+R)");
        fila.append(&atras);
        fila.append(&adelante);
        fila.append(&recargar);

        let tira = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        tira.set_margin_start(4);
        let barra = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        barra.add_css_class("barra-activa");
        barra.set_hexpand(true);
        barra.set_valign(gtk::Align::Center);
        let entrada = gtk::Entry::new();
        entrada.add_css_class("barra");
        entrada.set_hexpand(true);
        entrada.set_width_chars(26);
        entrada.set_primary_icon_name(Some("system-search-symbolic"));
        entrada.set_placeholder_text(Some(&format!(
            "Pestaña nueva — busca en {} o escribe una dirección",
            app.ajustes.borrow().buscador().nombre
        )));
        entrada.set_input_purpose(gtk::InputPurpose::Url);
        barra.append(&entrada);
        let tecla_l = gtk::Label::new(Some("Ctrl L"));
        tecla_l.add_css_class("tecla");
        tecla_l.set_valign(gtk::Align::Center);
        tecla_l.set_margin_end(6);
        tecla_l.set_can_target(false);
        barra.append(&tecla_l);
        let pip_btn = icono_btn("vortex-pip-symbolic", "Ver el video en imagen en imagen (Alt+P)");
        pip_btn.set_action_name(Some("win.imagen-en-imagen"));
        pip_btn.set_visible(false);
        barra.append(&pip_btn);
        let estrella = icono_btn("non-starred-symbolic", "Guardar en marcadores (Ctrl+D)");
        estrella.set_action_name(Some("win.marcar"));
        barra.append(&estrella);
        // La pestaña activa es la barra: su X va aquí.
        let cerrar_activa = icono_btn("window-close-symbolic", "Cerrar pestaña (Ctrl+W)");
        cerrar_activa.set_action_name(Some("win.cerrar-pestana"));
        barra.append(&cerrar_activa);
        tira.append(&barra);
        let mas = icono_btn("list-add-symbolic", "Pestaña nueva (Ctrl+T)");
        mas.set_action_name(Some("win.nueva-pestana"));
        tira.append(&mas);
        let tira_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::External)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .hexpand(true)
            .child(&tira)
            .build();
        fila.append(&tira_scroll);

        let raya = gtk::Separator::new(gtk::Orientation::Vertical);
        raya.add_css_class("raya");
        fila.append(&raya);
        let escudo = icono_btn("security-high-symbolic", "Bloqueo de anuncios");
        fila.append(&escudo);
        let descargas_btn = gtk::MenuButton::new();
        descargas_btn.add_css_class("icono");
        descargas_btn.set_tooltip_text(Some("Descargas (Ctrl+J)"));
        descargas_btn.set_valign(gtk::Align::Center);
        let desc_caja = gtk::Overlay::new();
        desc_caja.set_child(Some(&gtk::Image::from_icon_name("folder-download-symbolic")));
        let descargas_mini = gtk::ProgressBar::new();
        descargas_mini.add_css_class("mini");
        descargas_mini.set_valign(gtk::Align::End);
        descargas_mini.set_margin_bottom(1);
        descargas_mini.set_visible(false);
        desc_caja.add_overlay(&descargas_mini);
        descargas_btn.set_child(Some(&desc_caja));
        fila.append(&descargas_btn);

        let cuenta_btn = gtk::MenuButton::new();
        cuenta_btn.add_css_class("cuenta");
        cuenta_btn.set_valign(gtk::Align::Center);
        let nombre_cuenta = if privada {
            "Ventana privada".to_string()
        } else {
            app.perfiles
                .borrow()
                .buscar(perfil)
                .map(|p| p.nombre.clone())
                .unwrap_or_else(|| perfil.to_string())
        };
        let mono = gtk::Label::new(Some(&if privada {
            "P".to_string()
        } else {
            app.perfiles
                .borrow()
                .buscar(perfil)
                .map(|p| p.inicial())
                .unwrap_or_default()
        }));
        mono.add_css_class("monograma");
        if privada {
            mono.add_css_class("privada");
        }
        cuenta_btn.set_child(Some(&mono));
        cuenta_btn.set_tooltip_text(Some(&format!(
            "Cuenta: {nombre_cuenta}\nCada cuenta tiene sus sesiones, historial y marcadores"
        )));
        fila.append(&cuenta_btn);
        let menu_btn = gtk::MenuButton::new();
        menu_btn.add_css_class("icono");
        menu_btn.set_icon_name("open-menu-symbolic");
        menu_btn.set_tooltip_text(Some("Menú"));
        menu_btn.set_valign(gtk::Align::Center);
        menu_btn.set_menu_model(Some(&menu()));
        fila.append(&menu_btn);
        // Aquí se cuelgan los paneles de marcadores, historial e importar (abajo a la derecha).
        let ancla_paneles = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        ancla_paneles.set_valign(gtk::Align::End);
        // Con 0×0 el compositor no sabe dónde colgar el panel y lo manda a la orilla izquierda.
        ancla_paneles.set_size_request(1, 1);
        fila.append(&ancla_paneles);
        let controles = gtk::WindowControls::new(gtk::PackType::End);
        controles.set_margin_start(4);
        fila.append(&controles);

        let progreso = gtk::ProgressBar::new();
        progreso.add_css_class("progreso");
        progreso.set_opacity(0.0);
        let cabeza_caja = gtk::Box::new(gtk::Orientation::Vertical, 0);
        cabeza_caja.append(&fila);
        cabeza_caja.append(&progreso);
        let cabeza = gtk::WindowHandle::new();
        cabeza.set_child(Some(&cabeza_caja));
        win.set_titlebar(Some(&cabeza));

        // ---- El cuerpo: aviso de permisos, la pila de páginas y la búsqueda en la página ----
        let cuerpo = gtk::Box::new(gtk::Orientation::Vertical, 0);
        cuerpo.add_css_class("fondo");
        let aviso = gtk::Revealer::new();
        let aviso_caja = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        aviso_caja.add_css_class("aviso-permiso");
        let aviso_texto = gtk::Label::new(None);
        aviso_texto.set_hexpand(true);
        aviso_texto.set_xalign(0.0);
        aviso_texto.set_wrap(true);
        aviso_caja.append(&aviso_texto);
        let no = gtk::Button::with_label("Ahora no");
        no.add_css_class("secundario-btn");
        let si = gtk::Button::with_label("Permitir");
        si.add_css_class("primario");
        aviso_caja.append(&no);
        aviso_caja.append(&si);
        aviso.set_child(Some(&aviso_caja));
        cuerpo.append(&aviso);
        let claves_barra = claves::barra();
        cuerpo.append(&claves_barra.revelar);
        // La página va en un marco redondeado, separado de la fila.
        let encima = gtk::Overlay::new();
        encima.add_css_class("marco");
        encima.set_overflow(gtk::Overflow::Hidden);
        let pila = gtk::Stack::new();
        pila.set_vexpand(true);
        pila.set_hexpand(true);
        encima.set_child(Some(&pila));
        let enlace = gtk::Label::new(None);
        enlace.add_css_class("aviso-permiso");
        enlace.add_css_class("secundario");
        enlace.set_halign(gtk::Align::Start);
        enlace.set_valign(gtk::Align::End);
        enlace.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        enlace.set_max_width_chars(80);
        enlace.set_visible(false);
        enlace.set_can_target(false);
        encima.add_overlay(&enlace);
        cuerpo.append(&encima);
        let buscar = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideUp)
            .build();
        let bcaja = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bcaja.add_css_class("barra-buscar");
        let buscar_entrada = gtk::Entry::new();
        buscar_entrada.add_css_class("campo");
        buscar_entrada.set_placeholder_text(Some("Buscar en la página"));
        buscar_entrada.set_width_chars(32);
        bcaja.append(&buscar_entrada);
        let buscar_cuenta = gtk::Label::new(None);
        buscar_cuenta.add_css_class("secundario");
        bcaja.append(&buscar_cuenta);
        let b_ant = icono_btn("go-up-symbolic", "Anterior (Shift+Enter)");
        let b_sig = icono_btn("go-down-symbolic", "Siguiente (Enter)");
        let b_cer = icono_btn("window-close-symbolic", "Cerrar (Esc)");
        let relleno = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        relleno.set_hexpand(true);
        bcaja.append(&b_ant);
        bcaja.append(&b_sig);
        bcaja.append(&relleno);
        bcaja.append(&b_cer);
        buscar.set_child(Some(&bcaja));
        cuerpo.append(&buscar);
        win.set_child(Some(&cuerpo));

        // ---- Sugerencias de la barra ----
        let sugerencias = gtk::Popover::new();
        sugerencias.add_css_class("sugerencias");
        sugerencias.set_autohide(false);
        sugerencias.set_has_arrow(false);
        sugerencias.set_can_focus(false);
        sugerencias.set_position(gtk::PositionType::Bottom);
        sugerencias.set_halign(gtk::Align::Start);
        sugerencias.set_parent(&entrada);
        let sugerencias_lista = gtk::ListBox::new();
        sugerencias_lista.add_css_class("lista");
        sugerencias_lista.set_selection_mode(gtk::SelectionMode::Single);
        sugerencias_lista.set_can_focus(false);
        sugerencias.set_child(Some(&sugerencias_lista));

        let v = Rc::new(Ventana {
            app: Rc::downgrade(app),
            perfil: perfil.to_string(),
            privada,
            motor,
            win,
            cabeza,
            apps,
            tira,
            tira_scroll,
            barra,
            tecla_l,
            mas,
            pila,
            entrada,
            atras,
            adelante,
            recargar,
            escudo,
            estrella,
            pip_btn,
            descargas_btn,
            descargas_mini,
            ancla_paneles,
            progreso,
            enlace,
            aviso,
            aviso_texto,
            aviso_pendiente: RefCell::new(None),
            buscar,
            buscar_entrada,
            buscar_cuenta,
            sugerencias,
            sugerencias_lista,
            sugerencias_urls: RefCell::new(Vec::new()),
            pestanas: RefCell::new(Vec::new()),
            activa: RefCell::new(None),
            cerradas: RefCell::new(Vec::new()),
            siguiente_id: Cell::new(1),
            editando: Cell::new(false),
            nuevas: RefCell::new(HashMap::new()),
            panel_descargas: RefCell::new(Vec::new()),
            firma_descargas: RefCell::new(Vec::new()),
            pip: RefCell::new(None),
            pip_pausado: Cell::new(false),
            con_video: RefCell::new(HashSet::new()),
            claves_barra,
            clave_pendiente: RefCell::new(None),
            ultimo_usuario: RefCell::new(None),
        });
        claves::conectar(&v);
        v.conectar(&si, &no, &b_ant, &b_sig, &b_cer, &cuenta_btn);
        v.acciones();
        v.poner_apps();
        v.restaurar(urls);
        v.win.present();
        v
    }

    pub(crate) fn app(&self) -> Option<Rc<App>> {
        self.app.upgrade()
    }

    // ---- Señales de los controles de la ventana ------------------------------------------------------

    fn conectar(
        self: &Rc<Self>,
        si: &gtk::Button,
        no: &gtk::Button,
        b_ant: &gtk::Button,
        b_sig: &gtk::Button,
        b_cer: &gtk::Button,
        cuenta_btn: &gtk::MenuButton,
    ) {
        let w = Rc::downgrade(self);
        self.recargar.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.recargar_o_detener();
            }
        });
        let w = Rc::downgrade(self);
        self.escudo.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.alternar_bloqueo_sitio();
            }
        });
        // Barra de direcciones.
        let w = Rc::downgrade(self);
        self.entrada.connect_activate(move |e| {
            let Some(v) = w.upgrade() else { return };
            let elegida = v
                .sugerencias_lista
                .selected_row()
                .and_then(|r| v.sugerencias_urls.borrow().get(r.index() as usize).cloned());
            let texto = e.text().to_string();
            let visibles = v.sugerencias.is_visible();
            v.sugerencias.popdown();
            match elegida {
                Some(url) if visibles && !url.is_empty() => v.abrir_en_activa(&url),
                _ => v.navegar(&texto),
            }
        });
        let w = Rc::downgrade(self);
        self.entrada.connect_changed(move |e| {
            let Some(v) = w.upgrade() else { return };
            if v.editando.get() && e.has_focus() {
                v.sugerir(&e.text());
            }
        });
        let foco = gtk::EventControllerFocus::new();
        let w = Rc::downgrade(self);
        foco.connect_enter(move |_| {
            let Some(v) = w.upgrade() else { return };
            v.editando.set(true);
            let url = v.activa().map(|p| p.url.borrow().clone()).unwrap_or_default();
            v.entrada.set_attributes(&gtk::pango::AttrList::new());
            v.entrada.set_text(&url);
            let e = v.entrada.clone();
            glib::idle_add_local_once(move || e.select_region(0, -1));
        });
        let w = Rc::downgrade(self);
        foco.connect_leave(move |_| {
            let Some(v) = w.upgrade() else { return };
            v.editando.set(false);
            v.sugerencias.popdown();
            v.actualizar_barra();
        });
        self.entrada.add_controller(foco);
        let teclas = gtk::EventControllerKey::new();
        let w = Rc::downgrade(self);
        teclas.connect_key_pressed(move |_, tecla, _, _| {
            let Some(v) = w.upgrade() else {
                return glib::Propagation::Proceed;
            };
            match tecla {
                gdk::Key::Down | gdk::Key::Up if v.sugerencias.is_visible() => {
                    let n = v.sugerencias_urls.borrow().len() as i32;
                    let actual = v
                        .sugerencias_lista
                        .selected_row()
                        .map(|r| r.index())
                        .unwrap_or(-1);
                    let sig = if tecla == gdk::Key::Down {
                        (actual + 1).min(n - 1)
                    } else {
                        (actual - 1).max(-1)
                    };
                    if sig < 0 {
                        v.sugerencias_lista.unselect_all();
                    } else if let Some(r) = v.sugerencias_lista.row_at_index(sig) {
                        v.sugerencias_lista.select_row(Some(&r));
                    }
                    glib::Propagation::Stop
                }
                gdk::Key::Escape => {
                    if v.sugerencias.is_visible() {
                        v.sugerencias.popdown();
                    } else {
                        v.editando.set(false);
                        v.enfocar_pagina();
                        v.actualizar_barra();
                    }
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.entrada.add_controller(teclas);
        let w = Rc::downgrade(self);
        self.sugerencias_lista.connect_row_activated(move |_, fila| {
            let Some(v) = w.upgrade() else { return };
            let url = v.sugerencias_urls.borrow().get(fila.index() as usize).cloned();
            v.sugerencias.popdown();
            if let Some(u) = url {
                v.abrir_en_activa(&u);
            }
        });
        // Permisos.
        let w = Rc::downgrade(self);
        si.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.responder_permiso(true);
            }
        });
        let w = Rc::downgrade(self);
        no.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.responder_permiso(false);
            }
        });
        // Buscar en la página.
        let w = Rc::downgrade(self);
        self.buscar_entrada.connect_changed(move |e| {
            if let Some(v) = w.upgrade() {
                v.buscar_texto(&e.text(), 0);
            }
        });
        let w = Rc::downgrade(self);
        self.buscar_entrada.connect_activate(move |e| {
            if let Some(v) = w.upgrade() {
                v.buscar_texto(&e.text(), 1);
            }
        });
        let tb = gtk::EventControllerKey::new();
        let w = Rc::downgrade(self);
        tb.connect_key_pressed(move |_, tecla, _, mods| {
            let Some(v) = w.upgrade() else {
                return glib::Propagation::Proceed;
            };
            match tecla {
                gdk::Key::Escape => {
                    v.cerrar_busqueda();
                    glib::Propagation::Stop
                }
                gdk::Key::Return | gdk::Key::KP_Enter if mods.contains(gdk::ModifierType::SHIFT_MASK) => {
                    v.buscar_texto(&v.buscar_entrada.text(), -1);
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.buscar_entrada.add_controller(tb);
        let w = Rc::downgrade(self);
        b_ant.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.buscar_texto(&v.buscar_entrada.text(), -1);
            }
        });
        let w = Rc::downgrade(self);
        b_sig.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.buscar_texto(&v.buscar_entrada.text(), 1);
            }
        });
        let w = Rc::downgrade(self);
        b_cer.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.cerrar_busqueda();
            }
        });
        // Cuentas y descargas: el panel se arma al abrirse.
        let w = Rc::downgrade(self);
        cuenta_btn.set_create_popup_func(move |b| {
            if let Some(v) = w.upgrade() {
                b.set_popover(Some(&paneles::cuentas(&v)));
            }
        });
        let w = Rc::downgrade(self);
        self.descargas_btn.set_create_popup_func(move |b| {
            let Some(v) = w.upgrade() else { return };
            let Some(app) = v.app() else { return };
            let ds = app.descargas.borrow().clone();
            let (contenido, filas) = descargas::panel(&app, &ds);
            *v.panel_descargas.borrow_mut() = filas;
            *v.firma_descargas.borrow_mut() = firma(&ds);
            let p = gtk::Popover::new();
            p.set_child(Some(&contenido));
            b.set_popover(Some(&p));
        });
        // Al cerrar: guardar las pestañas y soltar la ventana.
        let w = Rc::downgrade(self);
        self.win.connect_close_request(move |_| {
            if let Some(v) = w.upgrade() {
                pip::soltar(&v, true, false, true);
                v.guardar_sesion();
                v.sugerencias.unparent();
                if let Some(app) = v.app() {
                    app.soltar_ventana(&v);
                }
            }
            glib::Propagation::Proceed
        });
        // Al volver a la ventana se repinta (la paleta o el bloqueo pudieron cambiar).
        let w = Rc::downgrade(self);
        self.win.connect_is_active_notify(move |win| {
            if win.is_active()
                && let Some(v) = w.upgrade()
            {
                v.actualizar_barra();
            }
        });
    }

    fn acciones(self: &Rc<Self>) {
        let mut entradas: Vec<(String, AccionVentana)> = vec![
            (
                "nueva-pestana".into(),
                Rc::new(|v: &Rc<Ventana>| {
                    v.agregar("", "", true, false, None);
                }),
            ),
            (
                "cerrar-pestana".into(),
                Rc::new(|v: &Rc<Ventana>| {
                    if let Some(p) = v.activa() {
                        v.cerrar(&p);
                    }
                }),
            ),
            ("reabrir".into(), Rc::new(|v: &Rc<Ventana>| v.reabrir())),
            (
                "nueva-ventana".into(),
                Rc::new(|v: &Rc<Ventana>| {
                    if let Some(app) = v.app() {
                        app.abrir_ventana(Some(&v.perfil), false, &[]);
                    }
                }),
            ),
            (
                "ventana-privada".into(),
                Rc::new(|v: &Rc<Ventana>| {
                    if let Some(app) = v.app() {
                        app.abrir_ventana(Some(&v.perfil), true, &[]);
                    }
                }),
            ),
            (
                "barra".into(),
                Rc::new(|v: &Rc<Ventana>| {
                    v.entrada.grab_focus();
                }),
            ),
            (
                "recargar".into(),
                Rc::new(|v: &Rc<Ventana>| {
                    if let Some(w) = v.vista_activa() {
                        w.reload();
                    }
                }),
            ),
            (
                "recargar-todo".into(),
                Rc::new(|v: &Rc<Ventana>| {
                    if let Some(w) = v.vista_activa() {
                        w.reload_bypass_cache();
                    }
                }),
            ),
            (
                "atras".into(),
                Rc::new(|v: &Rc<Ventana>| {
                    if let Some(w) = v.vista_activa() {
                        w.go_back();
                    }
                }),
            ),
            (
                "adelante".into(),
                Rc::new(|v: &Rc<Ventana>| {
                    if let Some(w) = v.vista_activa() {
                        w.go_forward();
                    }
                }),
            ),
            ("siguiente".into(), Rc::new(|v: &Rc<Ventana>| v.mover_activa(1))),
            ("anterior".into(), Rc::new(|v: &Rc<Ventana>| v.mover_activa(-1))),
            ("marcar".into(), Rc::new(|v: &Rc<Ventana>| v.alternar_marcador())),
            (
                "marcadores".into(),
                Rc::new(|v: &Rc<Ventana>| paneles::lista(v, paneles::Lista::Marcadores)),
            ),
            (
                "historial".into(),
                Rc::new(|v: &Rc<Ventana>| paneles::lista(v, paneles::Lista::Historial)),
            ),
            (
                "descargas".into(),
                Rc::new(|v: &Rc<Ventana>| v.descargas_btn.popup()),
            ),
            ("importar".into(), Rc::new(|v: &Rc<Ventana>| paneles::importar(v))),
            (
                "contrasenas".into(),
                Rc::new(|v: &Rc<Ventana>| paneles::contrasenas(v)),
            ),
            ("buscar".into(), Rc::new(|v: &Rc<Ventana>| v.abrir_busqueda())),
            (
                "imagen-en-imagen".into(),
                Rc::new(|v: &Rc<Ventana>| pip::alternar(v, false)),
            ),
            ("zoom-mas".into(), Rc::new(|v: &Rc<Ventana>| v.zoom(Some(0.1)))),
            ("zoom-menos".into(), Rc::new(|v: &Rc<Ventana>| v.zoom(Some(-0.1)))),
            ("zoom-normal".into(), Rc::new(|v: &Rc<Ventana>| v.zoom(None))),
            ("codigo".into(), Rc::new(|v: &Rc<Ventana>| codigo::ver(v))),
            ("escaner".into(), Rc::new(|v: &Rc<Ventana>| escaner::abrir(v))),
            (
                "inspector".into(),
                Rc::new(|v: &Rc<Ventana>| {
                    if let Some(i) = v.vista_activa().and_then(|w| w.inspector()) {
                        i.show();
                    }
                }),
            ),
        ];
        for n in 1..=9usize {
            entradas.push((
                format!("ir-{n}"),
                Rc::new(move |v: &Rc<Ventana>| {
                    let normales: Vec<_> = v
                        .pestanas
                        .borrow()
                        .iter()
                        .filter(|p| p.app.is_none())
                        .cloned()
                        .collect();
                    // Como en Firefox y Brave: el 9 es la última.
                    let p = if n == 9 {
                        normales.last().cloned()
                    } else {
                        normales.get(n - 1).cloned()
                    };
                    if let Some(p) = p {
                        v.activar(&p);
                    }
                }),
            ));
        }
        for (nombre, f) in entradas {
            let a = gio::SimpleAction::new(&nombre, None);
            let w = Rc::downgrade(self);
            a.connect_activate(move |_, _| {
                if let Some(v) = w.upgrade() {
                    f(&v);
                }
            });
            self.win.add_action(&a);
        }
    }

    // ---- Pestañas ------------------------------------------------------------------------------------

    pub fn activa(&self) -> Option<Rc<Pestana>> {
        self.activa.borrow().clone()
    }

    fn vista_activa(&self) -> Option<webkit6::WebView> {
        self.activa().and_then(|p| p.vista.borrow().clone())
    }

    fn nuevo_id(&self) -> u64 {
        let id = self.siguiente_id.get();
        self.siguiente_id.set(id + 1);
        id
    }

    /// Las apps fijadas (WhatsApp, Discord): su botón está siempre; la página se carga al tocarlo.
    fn poner_apps(self: &Rc<Self>) {
        let Some(app) = self.app() else { return };
        if self.privada {
            self.apps.set_visible(false);
            return;
        }
        let fijadas = app.ajustes.borrow().apps.clone();
        self.apps.set_visible(!fijadas.is_empty());
        for a in fijadas {
            let (boton, icono, letra, punto) = pestana::boton_app(&a);
            let cuerpo = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let p = Rc::new(Pestana {
                id: self.nuevo_id(),
                vista: RefCell::new(None),
                url: RefCell::new(String::new()),
                titulo: RefCell::new(String::new()),
                favicon: RefCell::new(None),
                pagina_error: RefCell::new(None),
                estado: RefCell::new(None),
                app: Some(a),
                ultimo_uso: Cell::new(Instant::now()),
                grupo: Cell::new(0),
                cargando: Cell::new(false),
                progreso: Cell::new(0.0),
                suena: Cell::new(false),
                cuerpo,
                boton: boton.clone().upcast(),
                icono,
                etiqueta: None,
                punto: Some(punto),
                letra: Some(letra),
            });
            self.pila.add_child(&p.cuerpo);
            let w = Rc::downgrade(self);
            let pw = Rc::downgrade(&p);
            boton.connect_clicked(move |_| {
                if let (Some(v), Some(p)) = (w.upgrade(), pw.upgrade()) {
                    v.activar(&p);
                }
            });
            self.apps.append(&boton);
            self.pestanas.borrow_mut().push(p);
        }
    }

    /// Una pestaña nueva. `url` vacía: la pestaña nueva de Vortex. `dormida`: solo se guarda la dirección
    /// (las de la sesión anterior). `relacionada`: la vista que la abrió (para compartir proceso y `opener`).
    pub fn agregar(
        self: &Rc<Self>,
        url: &str,
        titulo: &str,
        activar: bool,
        dormida: bool,
        relacionada: Option<&webkit6::WebView>,
    ) -> Rc<Pestana> {
        let (caja, icono, etiqueta, cerrar) = pestana::boton_pestana();
        let cuerpo = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let p = Rc::new(Pestana {
            id: self.nuevo_id(),
            vista: RefCell::new(None),
            url: RefCell::new(url.to_string()),
            titulo: RefCell::new(titulo.to_string()),
            favicon: RefCell::new(None),
            pagina_error: RefCell::new(None),
            estado: RefCell::new(None),
            app: None,
            ultimo_uso: Cell::new(Instant::now()),
            grupo: Cell::new(0),
            cargando: Cell::new(false),
            progreso: Cell::new(0.0),
            suena: Cell::new(false),
            cuerpo,
            boton: caja.clone().upcast(),
            icono,
            etiqueta: Some(etiqueta),
            punto: None,
            letra: None,
        });
        self.pila.add_child(&p.cuerpo);
        // Las que abre un enlace van junto a la que las abrió; las demás, al final.
        let despues = if relacionada.is_some() {
            self.activa().filter(|a| a.app.is_none()).map(|a| a.boton.clone())
        } else {
            None
        };
        match despues {
            Some(ancla) => {
                // Después de la activa y de las que ya se abrieron desde ella.
                let mut ancla = ancla;
                while let Some(sig) = ancla.next_sibling() {
                    let es_barra = sig == *self.barra.upcast_ref::<gtk::Widget>();
                    if sig == *self.mas.upcast_ref::<gtk::Widget>()
                        || !(es_barra || sig.has_css_class("hija"))
                    {
                        break;
                    }
                    ancla = sig;
                }
                caja.add_css_class("hija");
                self.tira.insert_child_after(&caja, Some(&ancla));
            }
            None => {
                let antes = self.mas.prev_sibling();
                self.tira.insert_child_after(&caja, antes.as_ref());
            }
        }
        let clic = gtk::GestureClick::new();
        clic.set_button(0);
        let w = Rc::downgrade(self);
        let pw = Rc::downgrade(&p);
        clic.connect_pressed(move |g, _, _, _| {
            let (Some(v), Some(p)) = (w.upgrade(), pw.upgrade()) else {
                return;
            };
            match g.current_button() {
                2 => v.cerrar(&p),
                1 => v.activar(&p),
                _ => {}
            }
        });
        caja.add_controller(clic);
        let w = Rc::downgrade(self);
        let pw = Rc::downgrade(&p);
        cerrar.connect_clicked(move |_| {
            if let (Some(v), Some(p)) = (w.upgrade(), pw.upgrade()) {
                v.cerrar(&p);
            }
        });
        self.pestanas.borrow_mut().push(p.clone());
        // En la lista, en el mismo orden que en la tira.
        self.reordenar_lista();
        if url.is_empty() {
            self.poner_nueva(&p);
        } else if !dormida {
            let vista = self.crear_vista(&p, relacionada);
            if relacionada.is_none() {
                vista.load_uri(url);
            }
        }
        p.pintar(false);
        if activar {
            self.activar(&p);
        }
        self.desplazar_a(&p);
        p
    }

    /// La lista de pestañas en el orden de la tira (las apps primero).
    fn reordenar_lista(&self) {
        let mut orden: Vec<gtk::Widget> = Vec::new();
        let mut hijo = self.tira.first_child();
        while let Some(h) = hijo {
            orden.push(h.clone());
            hijo = h.next_sibling();
        }
        let mut ps = self.pestanas.borrow_mut();
        ps.sort_by_key(|p| {
            if p.app.is_some() {
                (0, p.id as usize)
            } else {
                (1, orden.iter().position(|w| *w == p.boton).unwrap_or(usize::MAX))
            }
        });
    }

    fn desplazar_a(&self, p: &Rc<Pestana>) {
        // La activa se ve como la barra: es a ella a donde hay que llegar.
        let boton: gtk::Widget = if self.es_activa(p) && p.app.is_none() {
            self.barra.clone().upcast()
        } else {
            p.boton.clone()
        };
        let scroll = self.tira_scroll.clone();
        let tira = self.tira.clone();
        glib::idle_add_local_once(move || {
            if let Some(pt) = boton.compute_point(&tira, &gtk::graphene::Point::zero()) {
                let adj = scroll.hadjustment();
                let x = f64::from(pt.x());
                let ancho = f64::from(boton.width());
                if x < adj.value() {
                    adj.set_value(x);
                } else if x + ancho > adj.value() + adj.page_size() {
                    adj.set_value(x + ancho - adj.page_size());
                }
            }
        });
    }

    /// Pone la pestaña nueva de Vortex (reloj, buscador, accesos) en el cuerpo de `p`.
    fn poner_nueva(self: &Rc<Self>, p: &Rc<Pestana>) {
        while let Some(h) = p.cuerpo.first_child() {
            p.cuerpo.remove(&h);
        }
        let pagina = nueva::construir(self);
        p.cuerpo.append(&pagina.raiz);
        self.nuevas.borrow_mut().insert(p.id, pagina);
    }

    /// Crea la página (WebView) de `p` y la pone en su cuerpo.
    fn crear_vista(
        self: &Rc<Self>,
        p: &Rc<Pestana>,
        relacionada: Option<&webkit6::WebView>,
    ) -> webkit6::WebView {
        let app = self.app().expect("app");
        while let Some(h) = p.cuerpo.first_child() {
            p.cuerpo.remove(&h);
        }
        self.nuevas.borrow_mut().remove(&p.id);
        let url = p.url.borrow().clone();
        let d = dominio(&url);
        let ucm = webkit6::UserContentManager::new();
        pip::preparar(&ucm);
        claves::preparar(&ucm);
        codigo::preparar(&ucm);
        crate::ligero::aplicar(&ucm, app.ligero());
        let pw = Rc::downgrade(p);
        ucm.connect_script_message_received(Some(codigo::MENSAJES), move |_, valor| {
            if let Some(vw) = pw.upgrade().and_then(|p| p.vista.borrow().clone()) {
                codigo::mensaje(&vw, valor.to_str().as_str());
            }
        });
        let w = Rc::downgrade(self);
        let pw = Rc::downgrade(p);
        ucm.connect_script_message_received(Some(claves::MENSAJES), move |_, valor| {
            if let (Some(v), Some(p)) = (w.upgrade(), pw.upgrade())
                && let Some(json) = valor.to_json(0)
            {
                claves::mensaje(&v, &p, &json);
            }
        });
        let w = Rc::downgrade(self);
        let pw = Rc::downgrade(p);
        ucm.connect_script_message_received(Some(pip::MENSAJES), move |_, valor| {
            if let (Some(v), Some(p)) = (w.upgrade(), pw.upgrade()) {
                pip::mensaje(&v, &p, valor.to_str().as_str());
            }
        });
        // Mismo proceso que las pestañas de su grupo (las del mismo sitio van juntas).
        let vecina = match relacionada {
            Some(r) => Some(r.clone()),
            None => {
                let ocupados: Vec<(usize, String)> = self
                    .pestanas
                    .borrow()
                    .iter()
                    .filter(|x| x.id != p.id && x.vista.borrow().is_some())
                    .map(|x| (x.grupo.get(), dominio(&x.url.borrow())))
                    .collect();
                let g = sueno::elegir_grupo(&d, &ocupados, app.politica.procesos);
                p.grupo.set(g);
                let ps = self.pestanas.borrow();
                let mismo_grupo = ps.iter().filter(|x| x.id != p.id && x.grupo.get() == g);
                let con_vista: Vec<_> = mismo_grupo
                    .filter_map(|x| x.vista.borrow().clone().map(|v| (x.clone(), v)))
                    .collect();
                con_vista
                    .iter()
                    .find(|(x, _)| dominio(&x.url.borrow()) == d)
                    .or_else(|| con_vista.first())
                    .map(|(_, v)| v.clone())
            }
        };
        let vista = match &vecina {
            Some(r) => webkit6::WebView::builder()
                .related_view(r)
                .user_content_manager(&ucm)
                .settings(&app.ajustes_web)
                .build(),
            None => webkit6::WebView::builder()
                .web_context(&app.contexto)
                .network_session(&self.motor.sesion)
                .user_content_manager(&ucm)
                .settings(&app.ajustes_web)
                .build(),
        };
        if let Some(r) = relacionada
            && let Some(origen) = self
                .pestanas
                .borrow()
                .iter()
                .find(|x| x.vista.borrow().as_ref() == Some(r))
        {
            p.grupo.set(origen.grupo.get());
        }
        vista.set_vexpand(true);
        vista.set_hexpand(true);
        self.aplicar_bloqueo(&vista, &d);
        p.cuerpo.append(&vista);
        *p.vista.borrow_mut() = Some(vista.clone());
        self.conectar_vista(p, &vista);
        vista
    }

    fn conectar_vista(self: &Rc<Self>, p: &Rc<Pestana>, vista: &webkit6::WebView) {
        let w = Rc::downgrade(self);
        let pw = Rc::downgrade(p);
        let con = move |f: &dyn Fn(&Rc<Ventana>, &Rc<Pestana>)| {
            if let (Some(v), Some(p)) = (w.upgrade(), pw.upgrade()) {
                f(&v, &p);
            }
        };
        let c = con.clone();
        vista.connect_title_notify(move |vw| {
            c(&|v, p| {
                let t = vw.title().map(|t| t.to_string()).unwrap_or_default();
                *p.titulo.borrow_mut() = t.clone();
                p.pintar(v.es_activa(p));
                if v.es_activa(p) {
                    v.poner_titulo_ventana();
                }
                if !v.privada && p.app.is_none() {
                    let _ = v.motor.almacen.borrow().poner_titulo(&p.url.borrow(), &t);
                }
            })
        });
        let c = con.clone();
        vista.connect_uri_notify(move |vw| {
            c(&|v, p| {
                if let Some(u) = vw.uri() {
                    *p.url.borrow_mut() = u.to_string();
                }
                if v.es_activa(p) {
                    v.actualizar_barra();
                }
            })
        });
        let c = con.clone();
        vista.connect_favicon_notify(move |vw| {
            c(&|v, p| {
                *p.favicon.borrow_mut() = vw.favicon();
                p.pintar(v.es_activa(p));
            })
        });
        let c = con.clone();
        vista.connect_estimated_load_progress_notify(move |vw| {
            c(&|v, p| {
                p.progreso.set(vw.estimated_load_progress());
                if v.es_activa(p) {
                    v.pintar_progreso(p);
                }
            })
        });
        let c = con.clone();
        vista.connect_is_playing_audio_notify(move |vw| {
            c(&|v, p| {
                p.suena.set(vw.is_playing_audio());
                p.pintar(v.es_activa(p));
            })
        });
        let c = con.clone();
        crate::error::conectar(vista, move |uri| {
            let uri = uri.to_string();
            c(&|_, p| *p.pagina_error.borrow_mut() = Some(uri.clone()));
        });
        let c = con.clone();
        vista.connect_load_changed(move |vw, ev| {
            c(&|v, p| {
                match ev {
                    webkit6::LoadEvent::Started => {
                        p.cargando.set(true);
                        v.con_video.borrow_mut().remove(&p.id);
                        // Otra página: el video de la ventanita ya no existe.
                        if pip::es_de(v, p) {
                            pip::soltar(v, false, false, true);
                        }
                        // El filtro va según el sitio de la página (no el de cada marco que trae).
                        if let Some(u) = vw.uri() {
                            v.aplicar_bloqueo(vw, &dominio(&u));
                        }
                    }
                    webkit6::LoadEvent::Committed => {
                        if let Some(u) = vw.uri() {
                            *p.url.borrow_mut() = u.to_string();
                            // La página de error de una dirección que no abrió no va al historial.
                            let fallo = p
                                .pagina_error
                                .borrow_mut()
                                .take()
                                .is_some_and(|e| e == u.as_str());
                            if !fallo && !v.privada && p.app.is_none() {
                                let t = vw.title().map(|t| t.to_string()).unwrap_or_default();
                                let _ = v.motor.almacen.borrow().visitar(&u, &t, vortex_web::ahora());
                            }
                        }
                    }
                    webkit6::LoadEvent::Finished => p.cargando.set(false),
                    _ => {}
                }
                p.pintar(v.es_activa(p));
                if v.es_activa(p) {
                    v.actualizar_barra();
                    v.pintar_progreso(p);
                }
            })
        });
        // Enlaces que piden otra ventana (target=_blank, window.open): pestaña nueva junto a esta.
        let w = Rc::downgrade(self);
        vista.connect_create(move |vw, _| {
            let v = w.upgrade()?;
            let p = v.agregar("about:blank", "", true, false, Some(vw));
            let nueva = p.vista.borrow().clone()?;
            Some(nueva.upcast())
        });
        let c = con.clone();
        vista.connect_close(move |_| c(&|v, p| v.cerrar(p)));
        let w = Rc::downgrade(self);
        vista.connect_decide_policy(move |vw, decision, tipo| {
            let Some(v) = w.upgrade() else { return false };
            v.decidir(vw, decision, tipo)
        });
        let c = con.clone();
        vista.connect_permission_request(move |_, req| {
            let req = req.clone();
            c(&move |v, p| v.pedir_permiso(p, &req));
            true
        });
        let w = Rc::downgrade(self);
        let pw = Rc::downgrade(p);
        vista.connect_enter_fullscreen(move |_| {
            if let (Some(v), Some(p)) = (w.upgrade(), pw.upgrade()) {
                // En la ventanita no hay pantalla completa (taparía todo).
                if pip::es_de(&v, &p) {
                    return true;
                }
                v.cabeza.set_visible(false);
            }
            false
        });
        let w = Rc::downgrade(self);
        vista.connect_leave_fullscreen(move |_| {
            if let Some(v) = w.upgrade() {
                v.cabeza.set_visible(true);
            }
            false
        });
        let w = Rc::downgrade(self);
        vista.connect_mouse_target_changed(move |_, hit, _| {
            let Some(v) = w.upgrade() else { return };
            match hit.link_uri().filter(|_| hit.context_is_link()) {
                Some(u) => {
                    v.enlace.set_text(&u);
                    v.enlace.set_visible(true);
                }
                None => v.enlace.set_visible(false),
            }
        });
        // Clic derecho en un video: «Imagen en imagen».
        let w = Rc::downgrade(self);
        vista.connect_context_menu(move |_, menu, hit| {
            if hit.context_is_media() && hit.media_uri().is_some() {
                let a = gio::SimpleAction::new("vortex-pip", None);
                let w = w.clone();
                a.connect_activate(move |_, _| {
                    if let Some(v) = w.upgrade() {
                        pip::alternar(&v, true);
                    }
                });
                menu.prepend(&webkit6::ContextMenuItem::new_separator());
                menu.prepend(&webkit6::ContextMenuItem::from_gaction(
                    &a,
                    "Imagen en imagen",
                    None,
                ));
            }
            false
        });
        let c = con.clone();
        vista.connect_web_process_terminated(move |_, razon| c(&|v, p| v.pagina_cerrada(p, razon)));
    }

    pub fn es_activa(&self, p: &Pestana) -> bool {
        self.activa.borrow().as_ref().is_some_and(|a| a.id == p.id)
    }

    /// Clic medio o Ctrl+clic en un enlace: pestaña nueva atrás. Lo que la página no sabe mostrar: se baja.
    /// Antes de cada navegación se pone o quita el filtro según el sitio.
    fn decidir(
        self: &Rc<Self>,
        _vw: &webkit6::WebView,
        decision: &webkit6::PolicyDecision,
        tipo: webkit6::PolicyDecisionType,
    ) -> bool {
        match tipo {
            webkit6::PolicyDecisionType::NavigationAction => {
                let Some(nav) = decision.downcast_ref::<webkit6::NavigationPolicyDecision>() else {
                    return false;
                };
                let Some(accion) = nav.navigation_action() else {
                    return false;
                };
                let url = accion
                    .request()
                    .and_then(|r| r.uri())
                    .map(|u| u.to_string())
                    .unwrap_or_default();
                let ctrl = accion.modifiers() & gdk::ModifierType::CONTROL_MASK.bits() != 0;
                if accion.navigation_type() == webkit6::NavigationType::LinkClicked
                    && (accion.mouse_button() == 2 || ctrl)
                    && !url.is_empty()
                {
                    decision.ignore();
                    self.agregar(&url, "", false, false, None);
                    return true;
                }
                false
            }
            webkit6::PolicyDecisionType::Response => {
                let Some(r) = decision.downcast_ref::<webkit6::ResponsePolicyDecision>() else {
                    return false;
                };
                if !r.is_mime_type_supported() && r.is_main_frame_main_resource() {
                    decision.download();
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    pub fn activar(self: &Rc<Self>, p: &Rc<Pestana>) {
        let anterior = self.activa();
        if let Some(a) = &anterior {
            a.ultimo_uso.set(Instant::now());
        }
        *self.activa.borrow_mut() = Some(p.clone());
        p.ultimo_uso.set(Instant::now());
        if p.dormida() {
            self.despertar(p);
        }
        if p.app.is_some() && p.vista.borrow().is_none() {
            let url = p.app.as_ref().map(|a| a.url.clone()).unwrap_or_default();
            *p.url.borrow_mut() = url.clone();
            self.crear_vista(p, None).load_uri(&url);
        }
        self.pila.set_visible_child(&p.cuerpo);
        if let Some(a) = &anterior {
            a.pintar(false);
            a.boton.set_visible(true);
        }
        p.pintar(true);
        self.colocar_barra(p);
        if p.es_nueva()
            && let Some(pag) = self.nuevas.borrow().get(&p.id)
        {
            pag.seguir_viendo(self);
        }
        self.actualizar_barra();
        self.pintar_progreso(p);
        self.poner_titulo_ventana();
        self.mostrar_permiso_de(p);
        if self.buscar.reveals_child() {
            self.cerrar_busqueda();
        }
        if p.es_nueva() {
            self.entrada.grab_focus();
        } else {
            self.enfocar_pagina();
        }
        self.desplazar_a(p);
    }

    /// La barra de direcciones toma el lugar de la pestaña activa (con una app fijada va al principio).
    fn colocar_barra(&self, p: &Rc<Pestana>) {
        if p.app.is_none() {
            p.boton.set_visible(false);
            self.tira.reorder_child_after(&self.barra, Some(&p.boton));
        } else {
            self.tira.reorder_child_after(&self.barra, None::<&gtk::Widget>);
        }
    }

    fn enfocar_pagina(&self) {
        if let Some(v) = self.vista_activa() {
            v.grab_focus();
        }
    }

    pub fn cerrar(self: &Rc<Self>, p: &Rc<Pestana>) {
        if pip::es_de(self, p) {
            pip::soltar(self, true, false, true);
        }
        self.con_video.borrow_mut().remove(&p.id);
        if p.app.is_some() {
            // Una app fijada no se cierra: se duerme y se queda su botón.
            self.dormir(p);
            *p.url.borrow_mut() = String::new();
            *p.estado.borrow_mut() = None;
            let siguiente = self.pestanas.borrow().iter().find(|x| x.app.is_none()).cloned();
            match siguiente {
                Some(s) => self.activar(&s),
                None => {
                    self.agregar("", "", true, false, None);
                }
            }
            return;
        }
        let url = p.url.borrow().clone();
        if !url.is_empty() && !self.privada {
            let estado = p
                .vista
                .borrow()
                .as_ref()
                .and_then(|v| v.session_state())
                .and_then(|s| s.serialize())
                .or_else(|| p.estado.borrow().clone());
            let mut c = self.cerradas.borrow_mut();
            c.push((url, estado));
            if c.len() > 20 {
                c.remove(0);
            }
        }
        let normales: Vec<_> = self
            .pestanas
            .borrow()
            .iter()
            .filter(|x| x.app.is_none())
            .cloned()
            .collect();
        let i = normales.iter().position(|x| x.id == p.id).unwrap_or(0);
        self.pestanas.borrow_mut().retain(|x| x.id != p.id);
        self.nuevas.borrow_mut().remove(&p.id);
        if let Some(v) = p.vista.borrow_mut().take() {
            p.cuerpo.remove(&v);
        }
        self.tira.remove(&p.boton);
        self.pila.remove(&p.cuerpo);
        if self
            .aviso_pendiente
            .borrow()
            .as_ref()
            .is_some_and(|(id, _)| *id == p.id)
        {
            self.responder_permiso(false);
        }
        if self.es_activa(p) {
            *self.activa.borrow_mut() = None;
            let restantes: Vec<_> = self
                .pestanas
                .borrow()
                .iter()
                .filter(|x| x.app.is_none())
                .cloned()
                .collect();
            if restantes.is_empty() {
                self.agregar("", "", true, false, None);
            } else {
                let sig = restantes[i.min(restantes.len() - 1)].clone();
                self.activar(&sig);
            }
        }
    }

    fn reabrir(self: &Rc<Self>) {
        let Some((url, estado)) = self.cerradas.borrow_mut().pop() else {
            return;
        };
        let p = self.agregar(&url, "", false, true, None);
        *p.estado.borrow_mut() = estado;
        self.activar(&p);
    }

    fn mover_activa(self: &Rc<Self>, paso: i32) {
        let todas: Vec<_> = self
            .pestanas
            .borrow()
            .iter()
            .filter(|p| p.app.is_none())
            .cloned()
            .collect();
        if todas.is_empty() {
            return;
        }
        let i = self
            .activa()
            .and_then(|a| todas.iter().position(|x| x.id == a.id))
            .unwrap_or(0) as i32;
        let n = todas.len() as i32;
        let sig = ((i + paso) % n + n) % n;
        self.activar(&todas[sig as usize].clone());
    }

    // ---- Dormir y despertar --------------------------------------------------------------------------

    /// Duerme `p`: guarda su historial de atrás/adelante y suelta la página (y su memoria).
    pub fn dormir(&self, p: &Rc<Pestana>) {
        // La que se ve en imagen en imagen no se duerme.
        if pip::es_de(self, p) {
            return;
        }
        let Some(vista) = p.vista.borrow_mut().take() else {
            return;
        };
        if let Some(u) = vista.uri() {
            *p.url.borrow_mut() = u.to_string();
        }
        *p.estado.borrow_mut() = vista.session_state().and_then(|s| s.serialize());
        p.cuerpo.remove(&vista);
        p.cargando.set(false);
        p.suena.set(false);
        let aviso = gtk::Label::new(Some("Pestaña dormida para ahorrar memoria"));
        aviso.add_css_class("dormida-aviso");
        aviso.set_vexpand(true);
        p.cuerpo.append(&aviso);
        p.pintar(self.es_activa(p));
    }

    fn despertar(self: &Rc<Self>, p: &Rc<Pestana>) {
        let url = p.url.borrow().clone();
        let vista = self.crear_vista(p, None);
        if let Some(bytes) = p.estado.borrow_mut().take() {
            let st = webkit6::WebViewSessionState::new(&bytes);
            vista.restore_session_state(&st);
            if let Some(item) = vista.back_forward_list().and_then(|l| l.current_item()) {
                vista.go_to_back_forward_list_item(&item);
                return;
            }
        }
        vista.load_uri(&url);
    }

    /// Duerme lo que lleva rato sin verse. Devuelve si durmió algo.
    pub fn dormir_olvidadas(self: &Rc<Self>, pol: &Politica, presion: Presion) -> bool {
        let ps: Vec<_> = self.pestanas.borrow().clone();
        let visible = self.win.is_visible() && !self.win.is_suspended();
        let estados: Vec<EstadoPestana> = ps
            .iter()
            .map(|p| EstadoPestana {
                // Con la ventana minimizada o tapada, ni la activa cuenta como vista… salvo que suene.
                activa: self.es_activa(p) && visible,
                fijada: p.app.is_some(),
                suena: p.suena.get(),
                dormida: p.vista.borrow().is_none(),
                inactiva_seg: p.ultimo_uso.get().elapsed().as_secs(),
            })
            .collect();
        let fuera = sueno::a_dormir(&estados, pol, presion);
        for &i in &fuera {
            // La activa no se duerme aunque la ventana esté escondida: al volver la verías en blanco.
            if !self.es_activa(&ps[i]) {
                self.dormir(&ps[i]);
            }
        }
        !fuera.is_empty()
    }

    fn pagina_cerrada(self: &Rc<Self>, p: &Rc<Pestana>, razon: webkit6::WebProcessTerminationReason) {
        let texto = match razon {
            webkit6::WebProcessTerminationReason::ExceededMemoryLimit => {
                "Esta página usaba demasiada memoria y se cerró para que la PC no se trabe."
            }
            _ => "Esta página se cerró de golpe.",
        };
        if pip::es_de(self, p) {
            pip::soltar(self, false, false, true);
        }
        if let Some(v) = p.vista.borrow_mut().take() {
            p.cuerpo.remove(&v);
        }
        while let Some(h) = p.cuerpo.first_child() {
            p.cuerpo.remove(&h);
        }
        let caja = gtk::Box::new(gtk::Orientation::Vertical, 12);
        caja.set_valign(gtk::Align::Center);
        caja.set_vexpand(true);
        let l = gtk::Label::new(Some(texto));
        l.add_css_class("titulo-panel");
        caja.append(&l);
        let b = gtk::Button::with_label("Volver a cargar");
        b.add_css_class("primario");
        b.set_halign(gtk::Align::Center);
        let w = Rc::downgrade(self);
        let pw = Rc::downgrade(p);
        b.connect_clicked(move |_| {
            if let (Some(v), Some(p)) = (w.upgrade(), pw.upgrade()) {
                v.despertar(&p);
            }
        });
        caja.append(&b);
        p.cuerpo.append(&caja);
        p.pintar(self.es_activa(p));
    }

    // ---- La barra ------------------------------------------------------------------------------------

    pub fn navegar(self: &Rc<Self>, texto: &str) {
        let Some(app) = self.app() else { return };
        let buscador = app.ajustes.borrow().buscador();
        if let Some(url) = omnibox::interpretar(texto, &buscador) {
            self.abrir_en_activa(&url);
        }
    }

    /// Abre `url` en la pestaña activa (o en una nueva si la activa es una app fijada).
    pub fn abrir_en_activa(self: &Rc<Self>, url: &str) {
        let p = match self.activa() {
            Some(p) if p.app.is_none() => p,
            _ => {
                self.agregar(url, "", true, false, None);
                return;
            }
        };
        *p.url.borrow_mut() = url.to_string();
        // El préstamo se suelta antes: `crear_vista` escribe en `p.vista`.
        let actual = p.vista.borrow().clone();
        let vista = match actual {
            Some(v) => v,
            None => self.crear_vista(&p, None),
        };
        vista.load_uri(url);
        self.editando.set(false);
        vista.grab_focus();
        self.actualizar_barra();
    }

    fn sugerir(self: &Rc<Self>, texto: &str) {
        let lista = &self.sugerencias_lista;
        while let Some(f) = lista.first_child() {
            lista.remove(&f);
        }
        let mut urls = Vec::new();
        let t = texto.trim();
        if t.is_empty() {
            self.sugerencias.popdown();
            self.sugerencias_urls.borrow_mut().clear();
            return;
        }
        let Some(app) = self.app() else { return };
        let buscador = app.ajustes.borrow().buscador();
        let fila = |icono: &str, titulo: &str, sub: &str| {
            let caja = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            let i = gtk::Image::from_icon_name(icono);
            i.add_css_class("secundario");
            caja.append(&i);
            let l = gtk::Label::new(Some(titulo));
            l.set_xalign(0.0);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            l.set_max_width_chars(60);
            caja.append(&l);
            if !sub.is_empty() {
                let s = gtk::Label::new(Some(sub));
                s.add_css_class("url");
                s.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
                s.set_hexpand(true);
                s.set_xalign(0.0);
                caja.append(&s);
            }
            caja
        };
        let almacen = self.motor.almacen.borrow();
        // Lo que se completa solo (como Firefox): el sitio más visitado que empieza igual, primero y elegido.
        let completar = almacen.completar(t).ok().flatten();
        if let Some(d) = &completar {
            urls.push(format!("https://{d}/"));
            lista.append(&fila("go-next-symbolic", d, ""));
        }
        let busqueda = omnibox::interpretar(t, &buscador).unwrap_or_default();
        let es_busqueda = busqueda.starts_with(&buscador.plantilla.replace("{}", ""));
        urls.push(busqueda);
        lista.append(&fila(
            if es_busqueda {
                "system-search-symbolic"
            } else {
                "go-next-symbolic"
            },
            &if es_busqueda {
                format!("Buscar «{t}» en {}", buscador.nombre)
            } else {
                t.to_string()
            },
            "",
        ));
        for s in almacen.sugerencias(t, 6).unwrap_or_default() {
            if urls.contains(&s.url)
                || completar.as_ref().is_some_and(|d| {
                    dominio(&s.url) == *d && s.url.trim_end_matches('/').ends_with(d.as_str())
                })
            {
                continue;
            }
            let (dom, resto) = omnibox::partir_para_barra(&s.url);
            let titulo = if s.titulo.is_empty() {
                dom.clone()
            } else {
                s.titulo.clone()
            };
            lista.append(&fila(
                if s.marcador {
                    "starred-symbolic"
                } else {
                    "document-open-recent-symbolic"
                },
                &titulo,
                &format!("{dom}{resto}"),
            ));
            urls.push(s.url);
        }
        drop(almacen);
        *self.sugerencias_urls.borrow_mut() = urls;
        if let Some(r) = lista.row_at_index(0) {
            lista.select_row(Some(&r));
        }
        self.sugerencias.set_size_request(self.entrada.width(), -1);
        self.sugerencias.popup();
    }

    pub fn actualizar_barra(&self) {
        let Some(app) = self.app() else { return };
        let p = self.activa();
        let vista = p.as_ref().and_then(|p| p.vista.borrow().clone());
        self.atras
            .set_sensitive(vista.as_ref().is_some_and(|v| v.can_go_back()));
        self.adelante
            .set_sensitive(vista.as_ref().is_some_and(|v| v.can_go_forward()));
        let cargando = p.as_ref().is_some_and(|p| p.cargando.get());
        self.recargar.set_icon_name(if cargando {
            "process-stop-symbolic"
        } else {
            "view-refresh-symbolic"
        });
        self.recargar.set_tooltip_text(Some(if cargando {
            "Detener (Esc)"
        } else {
            "Volver a cargar (Ctrl+R)"
        }));
        let url = p.as_ref().map(|p| p.url.borrow().clone()).unwrap_or_default();
        let url = if url == "about:blank" { String::new() } else { url };
        self.tecla_l.set_visible(url.is_empty() && !self.editando.get());
        if !self.editando.get() {
            let (dom, resto) = omnibox::partir_para_barra(&url);
            self.entrada.set_text(&format!("{dom}{resto}"));
            // El dominio en el color del texto y lo demás en gris: se ve de un vistazo dónde estás.
            let attrs = gtk::pango::AttrList::new();
            if let Ok(c) = gtk::pango::Color::parse(&crate::estilo::color("tenue")) {
                let mut a = gtk::pango::AttrColor::new_foreground(c.red(), c.green(), c.blue());
                a.set_start_index(dom.len() as u32);
                attrs.insert(a);
            }
            self.entrada.set_attributes(&attrs);
        }
        let seguro = url.starts_with("https://");
        self.entrada.set_primary_icon_name(Some(if url.is_empty() {
            "system-search-symbolic"
        } else if seguro {
            "channel-secure-symbolic"
        } else {
            "channel-insecure-symbolic"
        }));
        self.entrada
            .set_primary_icon_tooltip_text(Some(if url.is_empty() {
                "Buscar"
            } else if seguro {
                "Conexión cifrada"
            } else {
                "Esta conexión no está cifrada"
            }));
        let es_web = url.starts_with("http");
        let marcada =
            es_web && !self.privada && self.motor.almacen.borrow().es_marcador(&url).unwrap_or(false);
        self.estrella.set_icon_name(if marcada {
            "starred-symbolic"
        } else {
            "non-starred-symbolic"
        });
        self.estrella.set_sensitive(es_web && !self.privada);
        self.estrella.set_tooltip_text(Some(if marcada {
            "Quitar de marcadores (Ctrl+D)"
        } else {
            "Guardar en marcadores (Ctrl+D)"
        }));
        let d = dominio(&url);
        let ajustes = app.ajustes.borrow();
        let bloquea = ajustes.bloquea_en(&d);
        let hay_filtro = app.filtro.borrow().is_some();
        self.escudo.set_icon_name(if bloquea && hay_filtro {
            "security-high-symbolic"
        } else {
            "security-low-symbolic"
        });
        if bloquea && hay_filtro {
            self.escudo.remove_css_class("apagado");
        } else {
            self.escudo.add_css_class("apagado");
        }
        let n = app.reglas.get();
        self.escudo.set_tooltip_text(Some(&if !ajustes.bloquear {
            "El bloqueo de anuncios está apagado (se prende en el menú)".to_string()
        } else if !hay_filtro {
            "Preparando el bloqueo de anuncios (la primera vez baja las listas)".to_string()
        } else if !bloquea {
            format!("Anuncios permitidos en {d}: toca para volver a bloquearlos")
        } else if d.is_empty() {
            format!("Bloqueando anuncios y rastreadores ({n} reglas)")
        } else {
            format!(
                "Bloqueando anuncios y rastreadores en {d} ({n} reglas). Toca si el sitio no funciona bien"
            )
        }));
        self.escudo.set_sensitive(!d.is_empty() || !hay_filtro);
        let con_video = p
            .as_ref()
            .is_some_and(|p| self.con_video.borrow().contains(&p.id) || pip::es_de(self, p));
        self.pip_btn.set_visible(con_video);
        let en_pip = p.as_ref().is_some_and(|p| pip::es_de(self, p));
        self.pip_btn.set_tooltip_text(Some(if en_pip {
            "Regresar el video a la pestaña (Alt+P)"
        } else {
            "Ver el video en imagen en imagen (Alt+P)"
        }));
    }

    fn pintar_progreso(&self, p: &Pestana) {
        if p.cargando.get() && p.progreso.get() < 1.0 {
            self.progreso.set_fraction(p.progreso.get().max(0.08));
            self.progreso.set_opacity(1.0);
        } else {
            self.progreso.set_opacity(0.0);
        }
        let cargando = p.cargando.get();
        self.recargar.set_icon_name(if cargando {
            "process-stop-symbolic"
        } else {
            "view-refresh-symbolic"
        });
    }

    fn poner_titulo_ventana(&self) {
        let nombre = self.activa().map(|p| p.nombre()).unwrap_or_default();
        let sufijo = if self.privada {
            "Vortex Web (privada)"
        } else {
            "Vortex Web"
        };
        self.win
            .set_title(Some(&if nombre.is_empty() || nombre == "Nueva pestaña" {
                sufijo.to_string()
            } else {
                format!("{nombre} — {sufijo}")
            }));
    }

    fn recargar_o_detener(&self) {
        if let Some(p) = self.activa()
            && let Some(v) = p.vista.borrow().clone()
        {
            if p.cargando.get() {
                v.stop_loading();
            } else {
                v.reload();
            }
        }
    }

    fn zoom(&self, paso: Option<f64>) {
        if let Some(v) = self.vista_activa() {
            let z = match paso {
                Some(d) => (v.zoom_level() + d).clamp(0.3, 3.0),
                None => 1.0,
            };
            v.set_zoom_level(z);
        }
    }

    fn alternar_marcador(&self) {
        let Some(p) = self.activa() else { return };
        let url = p.url.borrow().clone();
        if !url.starts_with("http") || self.privada {
            return;
        }
        let a = self.motor.almacen.borrow();
        if a.es_marcador(&url).unwrap_or(false) {
            let _ = a.desmarcar(&url);
        } else {
            let _ = a.marcar(&url, &p.titulo.borrow(), "", vortex_web::ahora());
        }
        drop(a);
        self.actualizar_barra();
    }

    // ---- Bloqueo de anuncios -------------------------------------------------------------------------

    fn aplicar_bloqueo(&self, vista: &webkit6::WebView, dom: &str) {
        let Some(app) = self.app() else { return };
        let Some(ucm) = vista.user_content_manager() else {
            return;
        };
        ucm.remove_all_filters();
        let bloquea = app.ajustes.borrow().bloquea_en(dom);
        if bloquea && let Some(f) = app.filtro.borrow().as_ref() {
            ucm.add_filter(f);
        }
        if bloquea
            && app.ligero()
            && let Some(f) = app.filtro_ligero.borrow().as_ref()
        {
            ucm.add_filter(f);
        }
    }

    /// Prende o apaga el modo ligero en todas las pestañas y recarga la que estás viendo.
    pub fn aplicar_ligero_a_todas(&self) {
        self.poner_scripts_ligero();
        self.aplicar_bloqueo_a_todas();
        if let Some(v) = self.vista_activa() {
            v.reload();
        }
    }

    /// El script de H.264 en todas las pestañas (vale desde su siguiente carga).
    pub fn poner_scripts_ligero(&self) {
        let Some(app) = self.app() else { return };
        let si = app.ligero();
        for p in self.pestanas.borrow().iter() {
            if let Some(ucm) = p.vista.borrow().as_ref().and_then(|v| v.user_content_manager()) {
                crate::ligero::aplicar(&ucm, si);
            }
        }
    }

    pub fn aplicar_bloqueo_a_todas(&self) {
        for p in self.pestanas.borrow().iter() {
            if let Some(v) = p.vista.borrow().as_ref() {
                self.aplicar_bloqueo(v, &dominio(&p.url.borrow()));
            }
        }
        self.actualizar_barra();
    }

    fn alternar_bloqueo_sitio(&self) {
        let Some(app) = self.app() else { return };
        let d = self
            .activa()
            .map(|p| dominio(&p.url.borrow()))
            .unwrap_or_default();
        if d.is_empty() {
            return;
        }
        app.ajustes.borrow_mut().alternar_bloqueo(&d);
        app.guardar_ajustes();
        for v in app.ventanas_vivas() {
            v.aplicar_bloqueo_a_todas();
        }
        if let Some(v) = self.vista_activa() {
            v.reload();
        }
    }

    // ---- Permisos ------------------------------------------------------------------------------------

    fn pedir_permiso(self: &Rc<Self>, p: &Rc<Pestana>, req: &webkit6::PermissionRequest) {
        let d = dominio(&p.url.borrow());
        // Las apps fijadas avisan de mensajes sin preguntar; el bloqueo del mouse (juegos) también va.
        if req.is::<webkit6::NotificationPermissionRequest>() && p.app.is_some() {
            req.allow();
            return;
        }
        if req.is::<webkit6::PointerLockPermissionRequest>() {
            req.allow();
            return;
        }
        let que = if req.is::<webkit6::NotificationPermissionRequest>() {
            "mandarte notificaciones".to_string()
        } else if let Some(m) = req.downcast_ref::<webkit6::UserMediaPermissionRequest>() {
            match (m.is_for_video_device(), m.is_for_audio_device()) {
                (true, true) => "usar tu cámara y tu micrófono".into(),
                (true, false) => "usar tu cámara".into(),
                _ => "usar tu micrófono".into(),
            }
        } else if req.is::<webkit6::GeolocationPermissionRequest>() {
            "saber dónde estás".into()
        } else if req.is::<webkit6::DeviceInfoPermissionRequest>() {
            "ver qué cámaras y micrófonos tienes".into()
        } else if req.is::<webkit6::ClipboardPermissionRequest>() {
            "leer lo que copiaste".into()
        } else if req.is::<webkit6::WebsiteDataAccessPermissionRequest>() {
            "guardar datos dentro de otra página".into()
        } else {
            req.deny();
            return;
        };
        if let Some((_, vieja)) = self.aviso_pendiente.borrow_mut().take() {
            vieja.deny();
        }
        self.aviso_texto.set_text(&format!(
            "{} quiere {que}",
            if d.is_empty() {
                "Esta página".to_string()
            } else {
                d
            }
        ));
        *self.aviso_pendiente.borrow_mut() = Some((p.id, req.clone()));
        self.mostrar_permiso_de(p);
    }

    fn mostrar_permiso_de(&self, p: &Pestana) {
        let suyo = self
            .aviso_pendiente
            .borrow()
            .as_ref()
            .is_some_and(|(id, _)| *id == p.id);
        self.aviso.set_reveal_child(suyo);
    }

    fn responder_permiso(&self, si: bool) {
        if let Some((_, req)) = self.aviso_pendiente.borrow_mut().take() {
            if si {
                req.allow();
            } else {
                req.deny();
            }
        }
        self.aviso.set_reveal_child(false);
    }

    // ---- Buscar en la página -------------------------------------------------------------------------

    fn abrir_busqueda(self: &Rc<Self>) {
        let Some(v) = self.vista_activa() else { return };
        self.buscar.set_reveal_child(true);
        self.buscar_entrada.grab_focus();
        if let Some(fc) = v.find_controller() {
            let w = Rc::downgrade(self);
            fc.connect_counted_matches(move |_, n| {
                if let Some(v) = w.upgrade() {
                    v.buscar_cuenta.set_text(&match n {
                        1 => "1 resultado".to_string(),
                        n => format!("{n} resultados"),
                    });
                }
            });
            let w = Rc::downgrade(self);
            fc.connect_failed_to_find_text(move |_| {
                if let Some(v) = w.upgrade() {
                    v.buscar_cuenta.set_text(if v.buscar_entrada.text().is_empty() {
                        ""
                    } else {
                        "Sin resultados"
                    });
                }
            });
        }
        let t = self.buscar_entrada.text();
        if !t.is_empty() {
            self.buscar_texto(&t, 0);
        }
    }

    fn buscar_texto(&self, texto: &str, dir: i32) {
        let Some(fc) = self.vista_activa().and_then(|v| v.find_controller()) else {
            return;
        };
        if texto.is_empty() {
            fc.search_finish();
            self.buscar_cuenta.set_text("");
            return;
        }
        let opciones = (webkit6::FindOptions::CASE_INSENSITIVE | webkit6::FindOptions::WRAP_AROUND).bits();
        match dir {
            0 => {
                fc.search(texto, opciones, 1000);
                fc.count_matches(texto, opciones, 1000);
            }
            1 => fc.search_next(),
            _ => fc.search_previous(),
        }
    }

    fn cerrar_busqueda(&self) {
        if let Some(fc) = self.vista_activa().and_then(|v| v.find_controller()) {
            fc.search_finish();
        }
        self.buscar.set_reveal_child(false);
        self.buscar_cuenta.set_text("");
        self.enfocar_pagina();
    }

    // ---- Descargas -----------------------------------------------------------------------------------

    pub fn pintar_descargas(&self, fraccion: Option<f64>, ds: &[Rc<Descarga>]) {
        match fraccion {
            Some(f) => {
                self.descargas_mini.set_fraction(f);
                self.descargas_mini.set_visible(true);
            }
            None => self.descargas_mini.set_visible(false),
        }
        let Some(pop) = self.descargas_btn.popover() else {
            return;
        };
        if !pop.is_visible() {
            return;
        }
        if firma(ds) != *self.firma_descargas.borrow() {
            // Cambió la lista: se rehace el panel.
            if let Some(app) = self.app() {
                let (contenido, filas) = descargas::panel(&app, ds);
                pop.set_child(Some(&contenido));
                *self.panel_descargas.borrow_mut() = filas;
                *self.firma_descargas.borrow_mut() = firma(ds);
            }
            return;
        }
        for (d, barra, texto) in self.panel_descargas.borrow().iter() {
            if let Some(b) = barra {
                b.set_fraction(d.fraccion());
            }
            texto.set_text(&d.texto());
        }
    }

    // ---- Sesión --------------------------------------------------------------------------------------

    fn restaurar(self: &Rc<Self>, urls: &[String]) {
        if !urls.is_empty() {
            for (i, u) in urls.iter().enumerate() {
                self.agregar(u, "", i == 0, false, None);
            }
            return;
        }
        if self.privada {
            self.agregar("", "", true, false, None);
            return;
        }
        let s = Sesion::cargar(&ruta_sesion(&self.perfil));
        if s.pestanas.is_empty() {
            self.agregar("", "", true, false, None);
            return;
        }
        // Todas dormidas; solo se despierta la que estabas viendo.
        let mut activa = None;
        for (i, g) in s.pestanas.iter().enumerate() {
            let p = self.agregar(&g.url, &g.titulo, false, true, None);
            if i == s.activa {
                activa = Some(p);
            }
        }
        if let Some(p) = activa {
            self.activar(&p);
        }
    }

    pub fn guardar_sesion(&self) {
        if self.privada {
            return;
        }
        let ps = self.pestanas.borrow();
        let normales: Vec<_> = ps
            .iter()
            .filter(|p| p.app.is_none() && !p.url.borrow().is_empty())
            .collect();
        let activa = self
            .activa()
            .and_then(|a| normales.iter().position(|p| p.id == a.id))
            .unwrap_or(0);
        let s = Sesion {
            pestanas: normales
                .iter()
                .map(|p| PestanaGuardada {
                    url: p.url.borrow().clone(),
                    titulo: p.titulo.borrow().clone(),
                    perfil: self.perfil.clone(),
                    fijada: false,
                })
                .collect(),
            activa,
        };
        let _ = s.guardar(&ruta_sesion(&self.perfil));
    }

    /// El reloj y los números de las pestañas nuevas.
    pub fn refrescar_nuevas(&self) {
        let Some(app) = self.app() else { return };
        let dormidas = self.pestanas.borrow().iter().filter(|p| p.dormida()).count();
        for pag in self.nuevas.borrow().values() {
            pag.refrescar(&app, dormidas);
        }
    }

    pub fn rehacer_sitios(self: &Rc<Self>) {
        for pag in self.nuevas.borrow().values() {
            pag.llenar_sitios(self);
        }
    }

    pub fn contar_dormidas(&self) -> usize {
        self.pestanas.borrow().iter().filter(|p| p.dormida()).count()
    }
}

fn firma(ds: &[Rc<Descarga>]) -> Vec<(usize, Estado)> {
    ds.iter()
        .map(|d| (Rc::as_ptr(d) as usize, d.estado.get()))
        .collect()
}

fn menu() -> gio::Menu {
    let m = gio::Menu::new();
    let s1 = gio::Menu::new();
    s1.append(Some("Pestaña nueva"), Some("win.nueva-pestana"));
    s1.append(Some("Ventana nueva"), Some("win.nueva-ventana"));
    s1.append(Some("Ventana privada"), Some("win.ventana-privada"));
    s1.append(Some("Reabrir la pestaña cerrada"), Some("win.reabrir"));
    m.append_section(None, &s1);
    let s2 = gio::Menu::new();
    s2.append(Some("Marcadores"), Some("win.marcadores"));
    s2.append(Some("Historial"), Some("win.historial"));
    s2.append(Some("Descargas"), Some("win.descargas"));
    s2.append(Some("Contraseñas"), Some("win.contrasenas"));
    s2.append(Some("Traer de otro navegador…"), Some("win.importar"));
    m.append_section(None, &s2);
    let s3 = gio::Menu::new();
    s3.append(Some("Buscar en la página"), Some("win.buscar"));
    let zoom = gio::Menu::new();
    zoom.append(Some("Acercar"), Some("win.zoom-mas"));
    zoom.append(Some("Alejar"), Some("win.zoom-menos"));
    zoom.append(Some("Tamaño normal"), Some("win.zoom-normal"));
    s3.append_submenu(Some("Zoom"), &zoom);
    m.append_section(None, &s3);
    let s4 = gio::Menu::new();
    let buscadores = gio::Menu::new();
    for (i, b) in vortex_web::omnibox::Buscador::todos().iter().enumerate() {
        let item = gio::MenuItem::new(Some(&b.nombre), None);
        item.set_action_and_target_value(Some("app.buscador"), Some(&i.to_string().to_variant()));
        buscadores.append_item(&item);
    }
    s4.append_submenu(Some("Buscador"), &buscadores);
    s4.append(Some("Bloquear anuncios y rastreadores"), Some("app.bloquear"));
    s4.append(Some("Modo ligero"), Some("app.ligero"));
    s4.append(Some("Ver código de la página"), Some("win.codigo"));
    s4.append(
        Some("Vortex Scanner: copiar y replicar la página"),
        Some("win.escaner"),
    );
    s4.append(Some("Herramientas para programar"), Some("win.inspector"));
    m.append_section(None, &s4);
    m
}

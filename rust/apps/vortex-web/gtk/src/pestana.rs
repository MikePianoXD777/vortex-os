//! Una pestaña: su página (o nada, si está dormida), lo que se sabe de ella aunque duerma (dirección,
//! título, ícono, historial de atrás/adelante) y su botón en la tira.

use gtk::{gdk, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::time::Instant;
use vortex_web::sesion::AppFijada;

pub struct Pestana {
    pub id: u64,
    /// `None`: dormida (o pestaña nueva sin página).
    pub vista: RefCell<Option<webkit6::WebView>>,
    pub url: RefCell<String>,
    pub titulo: RefCell<String>,
    pub favicon: RefCell<Option<gdk::Texture>>,
    /// La dirección que no abrió y cuya página de error se está cargando (no va al historial).
    pub pagina_error: RefCell<Option<String>>,
    /// El historial de atrás/adelante guardado al dormirse.
    pub estado: RefCell<Option<glib::Bytes>>,
    /// Si es una app fijada (WhatsApp, Discord…), cuál.
    pub app: Option<AppFijada>,
    pub ultimo_uso: Cell<Instant>,
    pub grupo: Cell<usize>,
    pub cargando: Cell<bool>,
    pub progreso: Cell<f64>,
    pub suena: Cell<bool>,
    /// Lo que va en la pila de la ventana: la página, la pestaña nueva o el aviso de que se cerró.
    pub cuerpo: gtk::Box,
    /// El botón en la tira (o el de la app fijada).
    pub boton: gtk::Widget,
    pub icono: gtk::Image,
    pub etiqueta: Option<gtk::Label>,
    pub punto: Option<gtk::Box>,
    pub letra: Option<gtk::Label>,
}

impl Pestana {
    pub fn dormida(&self) -> bool {
        self.vista.borrow().is_none() && !self.url.borrow().is_empty()
    }

    pub fn es_nueva(&self) -> bool {
        self.vista.borrow().is_none() && self.url.borrow().is_empty()
    }

    /// Lo que se lee en la pestaña.
    pub fn nombre(&self) -> String {
        if let Some(a) = &self.app {
            return a.nombre.clone();
        }
        let t = self.titulo.borrow();
        if !t.trim().is_empty() {
            return t.trim().to_string();
        }
        let u = self.url.borrow();
        if u.is_empty() {
            "Nueva pestaña".into()
        } else {
            let d = vortex_web::omnibox::dominio(&u);
            if d.is_empty() { u.clone() } else { d }
        }
    }

    /// Repinta el botón: nombre, ícono, y si está activa, dormida o sonando.
    pub fn pintar(&self, activa: bool) {
        let b = &self.boton;
        let dormida = self.dormida();
        for (clase, si) in [("activa", activa), ("dormida", dormida)] {
            if si {
                b.add_css_class(clase);
            } else {
                b.remove_css_class(clase);
            }
        }
        let nombre = self.nombre();
        b.set_tooltip_text(Some(&if dormida {
            format!("{nombre}\nDormida para ahorrar memoria: se despierta al tocarla")
        } else {
            nombre.clone()
        }));
        if let Some(e) = &self.etiqueta {
            e.set_text(&nombre);
            // Dormida: solo el ícono, atenuado (se despierta al tocarla).
            e.set_visible(!dormida);
            if let Some(x) = b.last_child() {
                x.set_visible(!dormida);
            }
            b.set_size_request(if dormida { ANCHO_DORMIDA } else { ANCHO }, -1);
            b.set_halign(if dormida {
                gtk::Align::Center
            } else {
                gtk::Align::Fill
            });
        }
        if self.suena.get() {
            self.icono.set_icon_name(Some("audio-volume-high-symbolic"));
        } else if dormida && self.favicon.borrow().is_none() {
            self.icono.set_icon_name(Some("weather-clear-night-symbolic"));
        } else if let Some(f) = self.favicon.borrow().as_ref() {
            self.icono.set_paintable(Some(f));
        } else if self.app.is_some() {
            // Sin ícono todavía: la letra de la app.
            self.icono.set_visible(false);
            if let Some(l) = &self.letra {
                l.set_visible(true);
            }
            self.pintar_punto();
            return;
        } else if self.cargando.get() {
            self.icono.set_icon_name(Some("content-loading-symbolic"));
        } else {
            self.icono.set_icon_name(Some("web-browser-symbolic"));
        }
        self.icono.set_visible(true);
        if let Some(l) = &self.letra {
            l.set_visible(false);
        }
        self.pintar_punto();
    }

    /// Las apps fijadas ponen «(3)» en el título cuando hay mensajes: se ve un punto.
    fn pintar_punto(&self) {
        if let Some(p) = &self.punto {
            p.set_visible(hay_mensajes(&self.titulo.borrow()));
        }
    }
}

/// «(3) WhatsApp», «(1) Discord | #general» → hay mensajes sin leer.
pub fn hay_mensajes(titulo: &str) -> bool {
    let t = titulo.trim_start();
    t.strip_prefix('(')
        .and_then(|r| r.split_once(')'))
        .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '+'))
        || t.starts_with('•')
        || t.starts_with('●')
}

/// El ancho de una pestaña (la dormida solo enseña su ícono).
const ANCHO: i32 = 150;
const ANCHO_DORMIDA: i32 = 46;

/// El botón de una pestaña normal: ícono, nombre y la X.
pub fn boton_pestana() -> (gtk::Box, gtk::Image, gtk::Label, gtk::Button) {
    let caja = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    caja.add_css_class("pestana");
    caja.set_size_request(ANCHO, -1);
    // Ancho fijo: que la etiqueta se estire dentro, no la pestaña en toda la tira.
    caja.set_hexpand(false);
    let icono = gtk::Image::from_icon_name("web-browser-symbolic");
    icono.add_css_class("favicon");
    icono.set_pixel_size(16);
    caja.append(&icono);
    let etiqueta = gtk::Label::new(Some("Nueva pestaña"));
    etiqueta.set_hexpand(true);
    etiqueta.set_xalign(0.0);
    etiqueta.set_ellipsize(gtk::pango::EllipsizeMode::End);
    etiqueta.set_width_chars(1);
    caja.append(&etiqueta);
    let cerrar = gtk::Button::from_icon_name("window-close-symbolic");
    cerrar.add_css_class("cerrar");
    cerrar.set_tooltip_text(Some("Cerrar pestaña (Ctrl+W)"));
    cerrar.set_valign(gtk::Align::Center);
    caja.append(&cerrar);
    (caja, icono, etiqueta, cerrar)
}

/// El botón de una app fijada: su ícono (o su letra) y un punto si hay mensajes.
pub fn boton_app(app: &AppFijada) -> (gtk::Button, gtk::Image, gtk::Label, gtk::Box) {
    let boton = gtk::Button::new();
    boton.add_css_class("app-fijada");
    boton.set_tooltip_text(Some(&app.nombre));
    let encima = gtk::Overlay::new();
    let centro = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    centro.set_halign(gtk::Align::Center);
    centro.set_valign(gtk::Align::Center);
    let icono = gtk::Image::new();
    icono.set_pixel_size(18);
    let tema = gtk::IconTheme::for_display(&gdk::Display::default().expect("pantalla"));
    let letra = gtk::Label::new(Some(
        &app.nombre
            .chars()
            .next()
            .map(|c| c.to_string())
            .unwrap_or_default(),
    ));
    letra.add_css_class("letra");
    if !app.icono.is_empty() && tema.has_icon(&app.icono) {
        icono.set_icon_name(Some(&app.icono));
        letra.set_visible(false);
    } else {
        icono.set_visible(false);
    }
    centro.append(&icono);
    centro.append(&letra);
    encima.set_child(Some(&centro));
    let punto = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    punto.add_css_class("punto");
    punto.set_halign(gtk::Align::End);
    punto.set_valign(gtk::Align::Start);
    punto.set_visible(false);
    punto.set_can_target(false);
    encima.add_overlay(&punto);
    boton.set_child(Some(&encima));
    (boton, icono, letra, punto)
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn mensajes() {
        assert!(super::hay_mensajes("(3) WhatsApp"));
        assert!(super::hay_mensajes("(99+) Discord | #general"));
        assert!(!super::hay_mensajes("WhatsApp"));
        assert!(!super::hay_mensajes("(en vivo) Noticias"));
    }
}

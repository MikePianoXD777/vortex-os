//! Las contraseñas en las páginas: llenarlas y preguntar si se guardan.
//!
//! `claves.js` corre en el mundo aislado «vortex» y solo en el marco principal. El sitio siempre se saca
//! de la dirección de la pestaña (`WebView::uri`), nunca de lo que mande el script: así una página no
//! puede pedir las contraseñas de otra. En una ventana privada se llenan, pero nunca se guardan.

use crate::pestana::Pestana;
use crate::pip::MUNDO;
use crate::ventana::Ventana;
use gtk::{gio, prelude::*};
use std::rc::Rc;
use std::time::{Duration, Instant};
use vortex_web::contrasenas;
use webkit6::prelude::*;

pub const MENSAJES: &str = "vortexClaves";

thread_local! {
    static SCRIPT: webkit6::UserScript = webkit6::UserScript::for_world(
        include_str!("claves.js"),
        webkit6::UserContentInjectedFrames::TopFrame,
        webkit6::UserScriptInjectionTime::End,
        MUNDO,
        &[],
        &[],
    );
}

pub fn preparar(ucm: &webkit6::UserContentManager) {
    SCRIPT.with(|s| ucm.add_script(s));
    ucm.register_script_message_handler(MENSAJES, Some(MUNDO));
}

/// Una contraseña que espera respuesta en la barra.
pub struct Pendiente {
    origen: String,
    usuario: String,
    contrasena: String,
}

/// La barra «¿Guardar la contraseña…?» (debajo de la de permisos).
pub struct Barra {
    pub revelar: gtk::Revealer,
    texto: gtk::Label,
    guardar: gtk::Button,
    nunca: gtk::Button,
    ahora_no: gtk::Button,
}

pub fn barra() -> Barra {
    let revelar = gtk::Revealer::new();
    let caja = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    caja.add_css_class("aviso-permiso");
    let icono = gtk::Image::from_icon_name("dialog-password-symbolic");
    caja.append(&icono);
    let texto = gtk::Label::new(None);
    texto.set_hexpand(true);
    texto.set_xalign(0.0);
    texto.set_wrap(true);
    caja.append(&texto);
    let ahora_no = gtk::Button::with_label("Ahora no");
    ahora_no.add_css_class("secundario-btn");
    let nunca = gtk::Button::with_label("Nunca en este sitio");
    nunca.add_css_class("secundario-btn");
    let guardar = gtk::Button::with_label("Guardar");
    guardar.add_css_class("primario");
    caja.append(&ahora_no);
    caja.append(&nunca);
    caja.append(&guardar);
    revelar.set_child(Some(&caja));
    Barra {
        revelar,
        texto,
        guardar,
        nunca,
        ahora_no,
    }
}

/// Conecta los botones de la barra (después de crear la ventana).
pub fn conectar(v: &Rc<Ventana>) {
    let b = &v.claves_barra;
    let w = Rc::downgrade(v);
    b.guardar.connect_clicked(move |_| {
        if let Some(v) = w.upgrade() {
            responder(&v, Respuesta::Guardar);
        }
    });
    let w = Rc::downgrade(v);
    b.nunca.connect_clicked(move |_| {
        if let Some(v) = w.upgrade() {
            responder(&v, Respuesta::Nunca);
        }
    });
    let w = Rc::downgrade(v);
    b.ahora_no.connect_clicked(move |_| {
        if let Some(v) = w.upgrade() {
            responder(&v, Respuesta::AhoraNo);
        }
    });
}

enum Respuesta {
    Guardar,
    Nunca,
    AhoraNo,
}

fn responder(v: &Rc<Ventana>, r: Respuesta) {
    v.claves_barra.revelar.set_reveal_child(false);
    let Some(p) = v.clave_pendiente.borrow_mut().take() else {
        return;
    };
    let Some(cofre) = v.app().and_then(|a| a.cofre(&v.perfil)) else {
        return;
    };
    let c = cofre.borrow();
    match r {
        Respuesta::Guardar => {
            let _ = c.guardar(&p.origen, &p.usuario, &p.contrasena, vortex_web::ahora());
        }
        Respuesta::Nunca => {
            let _ = c.nunca(&p.origen);
        }
        Respuesta::AhoraNo => {}
    }
}

fn origen_de(p: &Pestana) -> Option<(webkit6::WebView, String)> {
    let vista = p.vista.borrow().clone()?;
    let o = contrasenas::origen(&vista.uri()?)?;
    Some((vista, o))
}

/// Lo que manda `claves.js` desde la página de `p` (un objeto JSON).
pub fn mensaje(v: &Rc<Ventana>, p: &Rc<Pestana>, json: &str) {
    let Ok(m) = serde_json::from_str::<serde_json::Value>(json) else {
        return;
    };
    let texto = |k: &str| m.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let Some((vista, origen)) = origen_de(p) else {
        return;
    };
    let Some(app) = v.app() else { return };
    match texto("tipo").as_str() {
        "pedir" => app.con_cofre(&v.perfil, move |cofre| {
            let Some(cofre) = cofre else { return };
            let lista = cofre.borrow().de(&origen);
            if lista.is_empty() {
                return;
            }
            let datos: Vec<_> = lista
                .iter()
                .map(|c| serde_json::json!({ "u": c.usuario, "c": c.contrasena }))
                .collect();
            let js = format!(
                "window.vortexClaves && vortexClaves.llenar({})",
                serde_json::Value::Array(datos)
            );
            vista.evaluate_javascript(&js, Some(MUNDO), None, None::<&gio::Cancellable>, |_| {});
        }),
        "usada" => {
            let usuario = texto("usuario");
            app.con_cofre(&v.perfil, move |cofre| {
                if let Some(c) = cofre {
                    let _ = c.borrow().usar(&origen, &usuario, vortex_web::ahora());
                }
            });
        }
        // El primer paso de un inicio en dos partes (Google, Microsoft): se recuerda el usuario.
        "usuario" => {
            *v.ultimo_usuario.borrow_mut() = Some((origen, texto("usuario"), Instant::now()));
        }
        "guardar" => {
            if v.privada {
                return;
            }
            let contrasena = texto("contrasena");
            if contrasena.is_empty() || contrasena.len() > 500 {
                return;
            }
            let mut usuario = texto("usuario");
            if usuario.is_empty()
                && let Some((o, u, t)) = v.ultimo_usuario.borrow().as_ref()
                && *o == origen
                && t.elapsed() < Duration::from_secs(600)
            {
                usuario = u.clone();
            }
            let w = Rc::downgrade(v);
            app.con_cofre(&v.perfil, move |cofre| {
                let (Some(cofre), Some(v)) = (cofre, w.upgrade()) else {
                    return;
                };
                let c = cofre.borrow();
                if c.es_nunca(&origen) {
                    return;
                }
                let antes = c.que_hay(&origen, &usuario);
                if antes.as_deref() == Some(contrasena.as_str()) {
                    let _ = c.usar(&origen, &usuario, vortex_web::ahora());
                    return;
                }
                drop(c);
                preguntar(
                    &v,
                    Pendiente {
                        origen,
                        usuario,
                        contrasena,
                    },
                    antes.is_some(),
                );
            });
        }
        _ => {}
    }
}

fn preguntar(v: &Rc<Ventana>, p: Pendiente, actualizar: bool) {
    let sitio = p
        .origen
        .split_once("://")
        .map(|(_, h)| h.to_string())
        .unwrap_or_else(|| p.origen.clone());
    let de = if p.usuario.is_empty() {
        String::new()
    } else {
        format!(" de {}", p.usuario)
    };
    let b = &v.claves_barra;
    b.texto.set_text(&if actualizar {
        format!("¿Actualizar la contraseña{de} en {sitio}?")
    } else {
        format!("¿Guardar la contraseña{de} en {sitio}? Se guarda cifrada en esta cuenta.")
    });
    b.guardar
        .set_label(if actualizar { "Actualizar" } else { "Guardar" });
    *v.clave_pendiente.borrow_mut() = Some(p);
    b.revelar.set_reveal_child(true);
}

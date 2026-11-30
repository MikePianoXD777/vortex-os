//! «Ver código de la página» (Ctrl+U): abre en una pestaña nueva el HTML de la página, el original (como
//! lo mandó el sitio) y el de después de correr su JavaScript, resaltado, para copiarlo o guardarlo.
//!
//! La vista se sirve con el esquema propio `vortex://` (local: las páginas web no lo pueden abrir) y se
//! guardan solo las últimas vistas, porque una página grande pesa varios MB. «Copiar» y «Guardar» le
//! piden a la app el código exacto que se leyó (mensaje `vortexCodigo`, que solo se atiende desde una
//! página `vortex://`).

use crate::pip::MUNDO;
use crate::ventana::Ventana;
use gtk::{gio, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use vortex_web::codigo;
use webkit6::prelude::*;

pub const ESQUEMA: &str = "vortex";
pub const MENSAJES: &str = "vortexCodigo";
const GUARDADAS: usize = 6;

/// Una vista abierta: la página del visor y el código tal cual se leyó.
struct Vista {
    clave: String,
    html: Rc<[u8]>,
    sitio: String,
    original: Option<Rc<str>>,
    actual: Option<Rc<str>>,
}

thread_local! {
    static PAGINAS: RefCell<VecDeque<Vista>> = const { RefCell::new(VecDeque::new()) };
    static CUENTA: Cell<u32> = const { Cell::new(0) };
}

/// Los botones de la página del visor (en el mundo de la página: es nuestra).
pub fn preparar(ucm: &webkit6::UserContentManager) {
    ucm.register_script_message_handler(MENSAJES, None);
}

/// «copiar-original», «guardar-actual»…: solo si quien lo pide es una vista `vortex://codigo/`.
pub fn mensaje(vw: &webkit6::WebView, pedido: &str) {
    let Some(uri) = vw.uri().map(|u| u.to_string()) else {
        return;
    };
    if !uri.starts_with(&format!("{ESQUEMA}://codigo/")) {
        return;
    }
    let Some((accion, cual)) = pedido.split_once('-') else {
        return;
    };
    let datos = PAGINAS.with(|p| {
        p.borrow().iter().find(|x| x.clave == uri).and_then(|x| {
            let t = if cual == "actual" {
                x.actual.clone()
            } else {
                x.original.clone()
            };
            Some((x.sitio.clone(), t?))
        })
    });
    let Some((sitio, texto)) = datos else {
        avisar(vw, "Esta vista ya se cerró: ábrela otra vez con Ctrl+U");
        return;
    };
    match accion {
        "copiar" => {
            vw.clipboard().set_text(&texto);
            avisar(vw, "Copiado");
        }
        "guardar" => {
            let carpeta =
                vortex_web::descargas::carpeta(&vortex_core::rutas::home(), &vortex_core::rutas::config());
            let _ = std::fs::create_dir_all(&carpeta);
            let sufijo = if cual == "actual" { "-despues-de-js" } else { "" };
            let destino = vortex_web::descargas::destino_libre(&carpeta, &format!("{sitio}{sufijo}.html"));
            let nombre = destino
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            match std::fs::write(&destino, texto.as_bytes()) {
                Ok(()) => avisar(vw, &format!("Guardado en Descargas: {nombre}")),
                Err(_) => avisar(vw, "No se pudo guardar"),
            }
        }
        _ => {}
    }
}

fn avisar(vw: &webkit6::WebView, texto: &str) {
    let js = format!(
        "window.vortexAviso && vortexAviso({})",
        serde_json::to_string(texto).unwrap_or_default()
    );
    vw.evaluate_javascript(&js, None, None, None::<&gio::Cancellable>, |_| {});
}

/// Registra `vortex://` en el contexto (una vez, al crear la app).
pub fn registrar(contexto: &webkit6::WebContext) {
    contexto.register_uri_scheme(ESQUEMA, |req| {
        let uri = req.uri().map(|u| u.to_string()).unwrap_or_default();
        let pagina = PAGINAS.with(|p| p.borrow().iter().find(|x| x.clave == uri).map(|x| x.html.clone()));
        match pagina {
            Some(html) => {
                let bytes = glib::Bytes::from(&*html);
                let largo = bytes.len() as i64;
                let flujo = gio::MemoryInputStream::from_bytes(&bytes);
                req.finish(&flujo, largo, Some("text/html"));
            }
            None => {
                let mut e = glib::Error::new(
                    gio::IOErrorEnum::NotFound,
                    "Esta vista del código ya se cerró: ábrela otra vez con Ctrl+U en la página.",
                );
                req.finish_error(&mut e);
            }
        }
    });
    if let Some(s) = contexto.security_manager() {
        s.register_uri_scheme_as_local(ESQUEMA);
    }
}

/// Abre el código de la pestaña activa en una pestaña nueva.
pub fn ver(v: &Rc<Ventana>) {
    let Some(p) = v.activa() else { return };
    let Some(vista) = p.vista.borrow().clone() else {
        return;
    };
    let Some(url) = vista.uri().map(|u| u.to_string()) else {
        return;
    };
    if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file://")) {
        return;
    }
    let sitio = glib::Uri::parse(&url, glib::UriFlags::NONE)
        .ok()
        .and_then(|u| u.host())
        .map(|h| h.to_string())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "pagina".into());
    let w = Rc::downgrade(v);
    glib::MainContext::default().spawn_local(async move {
        let original = match vista.main_resource() {
            Some(r) => r
                .data_future()
                .await
                .ok()
                .map(|d| String::from_utf8_lossy(&d).into_owned()),
            None => None,
        };
        let actual = vista
            .evaluate_javascript_future(
                "(document.doctype ? new XMLSerializer().serializeToString(document.doctype) + '\\n' : '') \
                 + document.documentElement.outerHTML",
                Some(MUNDO),
                None,
            )
            .await
            .ok()
            .map(|x| x.to_str().to_string());
        if original.is_none() && actual.is_none() {
            return;
        }
        let (u, s) = (url.clone(), sitio.clone());
        let Ok((pagina, original, actual)) = gio::spawn_blocking(move || {
            let p = codigo::pagina(&u, &s, original.as_deref(), actual.as_deref());
            (p, original, actual)
        })
        .await
        else {
            return;
        };
        let Some(v) = w.upgrade() else { return };
        let n = CUENTA.with(|c| {
            c.set(c.get() + 1);
            c.get()
        });
        let clave = format!("{ESQUEMA}://codigo/{sitio}?{n}");
        PAGINAS.with(|p| {
            let mut p = p.borrow_mut();
            p.push_back(Vista {
                clave: clave.clone(),
                html: Rc::from(pagina.into_bytes()),
                sitio: sitio.clone(),
                original: original.map(Rc::from),
                actual: actual.map(Rc::from),
            });
            while p.len() > GUARDADAS {
                p.pop_front();
            }
        });
        v.agregar(&clave, &format!("Código de {sitio}"), true, false, None);
    });
}

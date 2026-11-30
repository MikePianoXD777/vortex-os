//! Imagen en imagen para cualquier video.
//!
//! WebKitGTK no trae la API, así que va por partes:
//! - `pip-pagina.js` (mundo de la página) da `requestPictureInPicture` a los sitios, para que su propio
//!   botón de PiP funcione.
//! - `pip.js` (mundo aislado «vortex», la página no lo ve) pone el botón «Imagen en imagen» al pasar el
//!   mouse por un video, elige el video para el menú y el atajo, y lo marca.
//! - `pip.css` (hoja de usuario) hace que el video marcado llene la página y esconde lo demás.
//! - Aquí: la página entera (el mismo WebView, sin recargar nada) se pasa a una ventanita sin bordes
//!   que Hyprland deja flotando y fija encima de todo (regla por título en `config/hypr/hyprland.lua`).

use crate::pestana::Pestana;
use crate::ventana::Ventana;
use gtk::{gio, glib, prelude::*};
use std::rc::Rc;
use std::time::Duration;
use webkit6::prelude::*;

pub const MUNDO: &str = "vortex";
pub const MENSAJES: &str = "vortexPip";
/// Hyprland la reconoce por este título.
pub const TITULO: &str = "Vortex Web · Imagen en imagen";

thread_local! {
    static CONTENIDO: (webkit6::UserScript, webkit6::UserScript, webkit6::UserStyleSheet) = (
        webkit6::UserScript::new(
            include_str!("pip-pagina.js"),
            webkit6::UserContentInjectedFrames::AllFrames,
            webkit6::UserScriptInjectionTime::Start,
            &[],
            &[],
        ),
        webkit6::UserScript::for_world(
            include_str!("pip.js"),
            webkit6::UserContentInjectedFrames::AllFrames,
            webkit6::UserScriptInjectionTime::End,
            MUNDO,
            &[],
            &[],
        ),
        webkit6::UserStyleSheet::new(
            include_str!("pip.css"),
            webkit6::UserContentInjectedFrames::AllFrames,
            webkit6::UserStyleLevel::User,
            &[],
            &[],
        ),
    );
}

/// Pone los scripts, la hoja y el canal de mensajes en el contenido de una página.
pub fn preparar(ucm: &webkit6::UserContentManager) {
    CONTENIDO.with(|(pagina, aislado, hoja)| {
        ucm.add_script(pagina);
        ucm.add_script(aislado);
        ucm.add_style_sheet(hoja);
    });
    ucm.register_script_message_handler(MENSAJES, Some(MUNDO));
}

/// La ventanita abierta.
pub struct Pip {
    pub pestana: Rc<Pestana>,
    pub vista: webkit6::WebView,
    pub ventana: gtk::Window,
    overlay: gtk::Overlay,
    pausa: gtk::Button,
}

fn correr(vista: &webkit6::WebView, js: &str) {
    vista.evaluate_javascript(js, Some(MUNDO), None, None::<&gio::Cancellable>, |_| {});
}

/// Lo que manda `pip.js` desde la página de `p`.
pub fn mensaje(v: &Rc<Ventana>, p: &Rc<Pestana>, m: &str) {
    match m {
        "abrir" => abrir(v, p),
        "salir" => {
            if es_de(v, p) {
                soltar(v, false, true, true);
            }
        }
        "pausa" | "sigue" => {
            v.pip_pausado.set(m == "pausa");
            if let Some(pip) = v.pip.borrow().as_ref()
                && pip.pestana.id == p.id
            {
                pintar_pausa(&pip.pausa, m == "pausa");
            }
        }
        // La primera vez que la página muestra video (y es la que se ve): sale el botón de la barra.
        "video" if v.con_video.borrow_mut().insert(p.id) && v.es_activa(p) => v.actualizar_barra(),
        _ => {}
    }
}

/// Pasa a la ventanita el video de una página que no es la activa («Seguir viendo»).
pub fn elegir_en(vista: &webkit6::WebView) {
    correr(vista, "window.vortexPip && vortexPip.elegir(false)");
}

/// ¿La ventanita es de `p`?
pub fn es_de(v: &Ventana, p: &Pestana) -> bool {
    v.pip.borrow().as_ref().is_some_and(|x| x.pestana.id == p.id)
}

/// El atajo, el botón de la barra y el menú: abre el video de la pestaña activa, o regresa si ya está.
/// `menu`: el video donde se dio clic derecho.
pub fn alternar(v: &Rc<Ventana>, menu: bool) {
    if v.pip.borrow().is_some() && !menu {
        soltar(v, false, true, true);
        return;
    }
    let Some(vista) = v.activa().and_then(|p| p.vista.borrow().clone()) else {
        return;
    };
    correr(&vista, &format!("window.vortexPip && vortexPip.elegir({menu})"));
}

fn pintar_pausa(b: &gtk::Button, pausado: bool) {
    if pausado {
        b.set_icon_name("media-playback-start-symbolic");
        b.set_tooltip_text(Some("Reproducir"));
    } else {
        b.set_icon_name("media-playback-pause-symbolic");
        b.set_tooltip_text(Some("Pausar"));
    }
}

fn boton(icono: &str, ayuda: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icono);
    b.add_css_class("pip-boton");
    b.set_tooltip_text(Some(ayuda));
    b.set_valign(gtk::Align::Center);
    b
}

/// Pasa la página de `p` a la ventanita.
pub fn abrir(v: &Rc<Ventana>, p: &Rc<Pestana>) {
    if let Some(pip) = v.pip.borrow().as_ref()
        && pip.pestana.id == p.id
    {
        pip.ventana.present();
        return;
    }
    // Solo una a la vez: la anterior regresa a su pestaña (sin pausar: como en Firefox al cambiar).
    soltar(v, false, false, true);
    let Some(vista) = p.vista.borrow().clone() else {
        return;
    };
    if vista.parent().as_ref() == Some(p.cuerpo.upcast_ref()) {
        p.cuerpo.remove(&vista);
    }

    // Lo que se ve en la pestaña mientras tanto.
    let aviso = gtk::Box::new(gtk::Orientation::Vertical, 14);
    aviso.add_css_class("pip-aviso");
    aviso.set_valign(gtk::Align::Center);
    aviso.set_halign(gtk::Align::Center);
    aviso.set_vexpand(true);
    let icono = gtk::Image::from_icon_name("vortex-pip-symbolic");
    icono.set_pixel_size(48);
    icono.add_css_class("pip-aviso-icono");
    aviso.append(&icono);
    let l = gtk::Label::new(Some("Este video se está viendo en imagen en imagen"));
    l.add_css_class("titulo-panel");
    aviso.append(&l);
    let traer = gtk::Button::with_label("Traerlo de vuelta");
    traer.add_css_class("primario");
    traer.set_halign(gtk::Align::Center);
    let w = Rc::downgrade(v);
    traer.connect_clicked(move |_| {
        if let Some(v) = w.upgrade() {
            soltar(&v, false, true, true);
        }
    });
    aviso.append(&traer);
    p.cuerpo.append(&aviso);

    // La ventanita.
    let ventana = gtk::Window::builder()
        .title(TITULO)
        .default_width(480)
        .default_height(270)
        .decorated(false)
        .build();
    ventana.add_css_class("pip");
    if let Some(app) = v.win.application() {
        ventana.set_application(Some(&app));
    }
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&vista));

    let barra = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    barra.add_css_class("pip-barra");
    let volver = boton("go-previous-symbolic", "Regresar a la pestaña (Alt+P)");
    let pausa = boton("media-playback-pause-symbolic", "Pausar");
    pintar_pausa(&pausa, v.pip_pausado.get());
    let titulo = gtk::Label::new(Some(&p.nombre()));
    titulo.add_css_class("pip-titulo");
    titulo.set_hexpand(true);
    titulo.set_xalign(0.0);
    titulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let cerrar = boton("window-close-symbolic", "Cerrar y pausar");
    barra.append(&volver);
    barra.append(&titulo);
    barra.append(&pausa);
    barra.append(&cerrar);
    // Se arrastra desde la barra.
    let asa = gtk::WindowHandle::new();
    asa.set_child(Some(&barra));
    let revelar = gtk::Revealer::new();
    revelar.set_transition_type(gtk::RevealerTransitionType::Crossfade);
    revelar.set_transition_duration(160);
    revelar.set_valign(gtk::Align::Start);
    revelar.set_child(Some(&asa));
    overlay.add_overlay(&revelar);

    // La barra sale al mover el mouse y se va sola.
    let movimiento = gtk::EventControllerMotion::new();
    let espera: Rc<std::cell::Cell<Option<glib::SourceId>>> = Rc::default();
    let mostrar = {
        let revelar = revelar.clone();
        let espera = espera.clone();
        move || {
            revelar.set_reveal_child(true);
            if let Some(id) = espera.take() {
                id.remove();
            }
            let r = revelar.clone();
            let e = espera.clone();
            espera.set(Some(glib::timeout_add_local_once(
                Duration::from_millis(2200),
                move || {
                    e.set(None);
                    r.set_reveal_child(false);
                },
            )));
        }
    };
    let m = mostrar.clone();
    movimiento.connect_enter(move |_, _, _| m());
    let m = mostrar.clone();
    movimiento.connect_motion(move |_, _, _| m());
    let r = revelar.clone();
    let e = espera.clone();
    movimiento.connect_leave(move |_| {
        if let Some(id) = e.take() {
            id.remove();
        }
        r.set_reveal_child(false);
    });
    overlay.add_controller(movimiento);
    ventana.set_child(Some(&overlay));

    let w = Rc::downgrade(v);
    volver.connect_clicked(move |_| {
        if let Some(v) = w.upgrade() {
            soltar(&v, false, true, true);
        }
    });
    let vw = vista.clone();
    pausa.connect_clicked(move |_| correr(&vw, "window.vortexPip && vortexPip.alternar()"));
    let w = Rc::downgrade(v);
    cerrar.connect_clicked(move |_| {
        if let Some(v) = w.upgrade() {
            soltar(&v, true, false, true);
        }
    });
    // Alt+F4, Super+Q…: se cierra y se pausa, como en Firefox.
    let w = Rc::downgrade(v);
    ventana.connect_close_request(move |win| {
        if let Some(v) = w.upgrade()
            && v.pip.borrow().as_ref().is_some_and(|x| &x.ventana == win)
        {
            soltar(&v, true, false, false);
        }
        glib::Propagation::Proceed
    });
    // Esc o Alt+P en la ventanita: regresar.
    let teclas = gtk::EventControllerKey::new();
    teclas.set_propagation_phase(gtk::PropagationPhase::Capture);
    let w = Rc::downgrade(v);
    teclas.connect_key_pressed(move |_, tecla, _, mods| {
        let alt_p = mods.contains(gtk::gdk::ModifierType::ALT_MASK)
            && matches!(tecla, gtk::gdk::Key::p | gtk::gdk::Key::P);
        if (tecla == gtk::gdk::Key::Escape || alt_p)
            && let Some(v) = w.upgrade()
        {
            soltar(&v, false, true, true);
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    ventana.add_controller(teclas);

    *v.pip.borrow_mut() = Some(Pip {
        pestana: p.clone(),
        vista: vista.clone(),
        ventana: ventana.clone(),
        overlay,
        pausa,
    });
    ventana.present();
    p.pintar(v.es_activa(p));
    if v.es_activa(p) {
        v.actualizar_barra();
    }
}

/// Cierra la ventanita y regresa la página a su pestaña.
/// `pausar`: como al cerrarla en Firefox. `volver`: además se va a esa pestaña.
/// `cerrar_ventana`: falso cuando ya se está cerrando sola.
pub fn soltar(v: &Rc<Ventana>, pausar: bool, volver: bool, cerrar_ventana: bool) {
    let Some(pip) = v.pip.borrow_mut().take() else {
        return;
    };
    let p = pip.pestana.clone();
    correr(
        &pip.vista,
        &format!("window.vortexPip && vortexPip.salir({pausar})"),
    );
    pip.overlay.set_child(None::<&gtk::Widget>);
    while let Some(h) = p.cuerpo.first_child() {
        p.cuerpo.remove(&h);
    }
    // La pestaña sigue abierta (si se cerró mientras tanto, la página se suelta aquí).
    if v.pestanas.borrow().iter().any(|x| x.id == p.id) {
        p.cuerpo.append(&pip.vista);
    } else {
        *p.vista.borrow_mut() = None;
    }
    if cerrar_ventana {
        pip.ventana.close();
    }
    if volver && v.pestanas.borrow().iter().any(|x| x.id == p.id) {
        v.activar(&p);
        v.win.present();
    } else if v.es_activa(&p) {
        v.actualizar_barra();
    }
    p.pintar(v.es_activa(&p));
}

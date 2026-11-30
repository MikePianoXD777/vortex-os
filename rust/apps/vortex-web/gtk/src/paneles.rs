//! Los paneles que salen de la barra: cuentas, marcadores, historial y traer de otro navegador.

use crate::ventana::Ventana;
use gtk::{gio, glib, prelude::*};
use std::rc::Rc;
use vortex_web::galletas::{Galleta, MismoSitio};
use vortex_web::importar::{self, Fuente};
use vortex_web::omnibox;

pub(crate) fn titulo(texto: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(texto));
    l.add_css_class("titulo-panel");
    l.set_xalign(0.0);
    l
}

pub(crate) fn nota(texto: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(texto));
    l.add_css_class("secundario");
    l.set_xalign(0.0);
    l.set_wrap(true);
    l.set_max_width_chars(42);
    l
}

/// Un panel colgado de la barra (abajo a la derecha).
pub(crate) fn popover_en_barra(v: &Rc<Ventana>, hijo: &impl IsA<gtk::Widget>) -> gtk::Popover {
    let p = gtk::Popover::new();
    p.set_child(Some(hijo));
    p.set_parent(&v.ancla_paneles);
    p.set_position(gtk::PositionType::Bottom);
    p.set_has_arrow(false);
    p.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    p
}

// ---- Cuentas -----------------------------------------------------------------------------------------

pub fn cuentas(v: &Rc<Ventana>) -> gtk::Popover {
    let pop = gtk::Popover::new();
    let Some(app) = v.app.upgrade() else { return pop };
    let caja = gtk::Box::new(gtk::Orientation::Vertical, 6);
    caja.set_size_request(300, -1);
    caja.append(&titulo("Cuentas"));
    caja.append(&nota("Cada cuenta guarda aparte sus sesiones abiertas, historial y marcadores: puedes tener dos Google o dos WhatsApp a la vez."));
    let lista = gtk::ListBox::new();
    lista.add_css_class("lista");
    lista.set_selection_mode(gtk::SelectionMode::None);
    lista.set_margin_top(6);
    let perfiles = app.perfiles.borrow().perfiles.clone();
    for p in &perfiles {
        let fila = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let m = gtk::Label::new(Some(&p.inicial()));
        m.add_css_class("monograma");
        fila.append(&m);
        let n = gtk::Label::new(Some(&p.nombre));
        n.set_hexpand(true);
        n.set_xalign(0.0);
        fila.append(&n);
        if p.id == v.perfil && !v.privada {
            fila.append(&gtk::Image::from_icon_name("object-select-symbolic"));
        }
        let r = gtk::ListBoxRow::new();
        r.set_child(Some(&fila));
        r.set_widget_name(&p.id);
        lista.append(&r);
    }
    let w = Rc::downgrade(v);
    let pw = pop.downgrade();
    lista.connect_row_activated(move |_, r| {
        let Some(v) = w.upgrade() else { return };
        let Some(app) = v.app.upgrade() else { return };
        let id = r.widget_name().to_string();
        if let Some(p) = pw.upgrade() {
            p.popdown();
        }
        if id == v.perfil && !v.privada {
            return;
        }
        // Si ya hay una ventana de esa cuenta, se trae; si no, se abre.
        match app
            .ventanas_vivas()
            .into_iter()
            .find(|x| x.perfil == id && !x.privada)
        {
            Some(x) => x.win.present(),
            None => {
                app.abrir_ventana(Some(&id), false, &[]);
            }
        }
    });
    caja.append(&lista);

    let nombre = gtk::Entry::new();
    nombre.add_css_class("campo");
    nombre.set_placeholder_text(Some("Nombre de la cuenta (Escuela, Trabajo…)"));
    nombre.set_margin_top(8);
    caja.append(&nombre);
    let botones = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let agregar = gtk::Button::with_label("Agregar cuenta");
    agregar.add_css_class("primario");
    agregar.set_hexpand(true);
    let renombrar = gtk::Button::with_label("Renombrar esta");
    renombrar.add_css_class("secundario-btn");
    renombrar.set_sensitive(!v.privada);
    botones.append(&agregar);
    botones.append(&renombrar);
    caja.append(&botones);
    let w = Rc::downgrade(v);
    let nw = nombre.downgrade();
    let pw = pop.downgrade();
    let crear = move || {
        let (Some(v), Some(n)) = (w.upgrade(), nw.upgrade()) else {
            return;
        };
        let Some(app) = v.app.upgrade() else { return };
        let texto = n.text().to_string();
        if texto.trim().is_empty() {
            n.grab_focus();
            return;
        }
        let id = app.perfiles.borrow_mut().crear(&texto);
        let _ = app.perfiles.borrow().guardar();
        if let Some(p) = pw.upgrade() {
            p.popdown();
        }
        app.abrir_ventana(Some(&id), false, &[]);
    };
    let c = crear.clone();
    agregar.connect_clicked(move |_| c());
    nombre.connect_activate(move |_| crear());
    let w = Rc::downgrade(v);
    let nw = nombre.downgrade();
    renombrar.connect_clicked(move |_| {
        let (Some(v), Some(n)) = (w.upgrade(), nw.upgrade()) else {
            return;
        };
        let Some(app) = v.app.upgrade() else { return };
        if app.perfiles.borrow_mut().renombrar(&v.perfil, &n.text()) {
            let _ = app.perfiles.borrow().guardar();
            // El chip se repinta al abrir otra ventana; esta lo dice en el título.
            n.set_text("");
            n.set_placeholder_text(Some("Listo: el nombre nuevo sale en la próxima ventana"));
        } else {
            n.grab_focus();
        }
    });

    let privada = gtk::Button::with_label("Abrir ventana privada");
    privada.add_css_class("secundario-btn");
    privada.set_action_name(Some("win.ventana-privada"));
    privada.set_margin_top(4);
    caja.append(&privada);
    if !v.privada && perfiles.len() > 1 {
        let quitar = gtk::Button::with_label("Quitar esta cuenta…");
        quitar.add_css_class("secundario-btn");
        quitar.add_css_class("peligro-btn");
        let w = Rc::downgrade(v);
        let pw = pop.downgrade();
        quitar.connect_clicked(move |_| {
            let Some(v) = w.upgrade() else { return };
            if let Some(p) = pw.upgrade() {
                p.popdown();
            }
            confirmar_quitar(&v);
        });
        caja.append(&quitar);
    }
    pop.set_child(Some(&caja));
    pop
}

fn confirmar_quitar(v: &Rc<Ventana>) {
    let Some(app) = v.app.upgrade() else { return };
    let nombre = app
        .perfiles
        .borrow()
        .buscar(&v.perfil)
        .map(|p| p.nombre.clone())
        .unwrap_or_default();
    let d = gtk::AlertDialog::builder()
        .modal(true)
        .message(format!("¿Quitar la cuenta «{nombre}»?"))
        .detail("Se borran de Vortex Web sus sesiones abiertas, historial y marcadores. Tus cuentas de Google, WhatsApp, etc. no se borran: solo se cierra la sesión aquí.")
        .buttons(["Cancelar", "Quitar"])
        .cancel_button(0)
        .default_button(0)
        .build();
    let w = Rc::downgrade(v);
    d.choose(Some(&v.win), None::<&gio::Cancellable>, move |r| {
        if r != Ok(1) {
            return;
        }
        let Some(v) = w.upgrade() else { return };
        let Some(app) = v.app.upgrade() else { return };
        let id = v.perfil.clone();
        if app.perfiles.borrow_mut().quitar(&id) {
            let _ = app.perfiles.borrow().guardar();
            let _ = std::fs::remove_file(vortex_web::carpeta_datos().join(format!("sesion-{id}.json")));
            // Se cierran sus ventanas y, ya sin páginas abiertas, se borran sus datos.
            for x in app
                .ventanas_vivas()
                .into_iter()
                .filter(|x| x.perfil == id && !x.privada)
            {
                x.win.close();
            }
            app.soltar_cofre(&id);
            let perfiles = app.perfiles.borrow().clone();
            glib::timeout_add_seconds_local_once(2, move || perfiles.borrar_datos(&id));
            if app.ventanas_vivas().is_empty() {
                app.abrir_ventana(None, false, &[]);
            }
        }
    });
}

// ---- Marcadores e historial --------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lista {
    Marcadores,
    Historial,
}

pub fn lista(v: &Rc<Ventana>, tipo: Lista) {
    let caja = gtk::Box::new(gtk::Orientation::Vertical, 8);
    caja.set_size_request(400, -1);
    caja.append(&titulo(match tipo {
        Lista::Marcadores => "Marcadores",
        Lista::Historial => "Historial",
    }));
    let buscar = gtk::SearchEntry::new();
    buscar.add_css_class("campo");
    buscar.set_placeholder_text(Some("Buscar"));
    caja.append(&buscar);
    let lb = gtk::ListBox::new();
    lb.add_css_class("lista");
    lb.set_selection_mode(gtk::SelectionMode::None);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&lb)
        .min_content_height(380)
        .max_content_height(380)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    caja.append(&scroll);
    let pop = popover_en_barra(v, &caja);
    let llenar: Rc<dyn Fn(&str)> = {
        let w = Rc::downgrade(v);
        let lb = lb.clone();
        let pw = pop.downgrade();
        Rc::new(move |filtro: &str| {
            let Some(v) = w.upgrade() else { return };
            while let Some(h) = lb.first_child() {
                lb.remove(&h);
            }
            let filas: Vec<(String, String, String)> = {
                let a = v.motor.almacen.borrow();
                match tipo {
                    Lista::Marcadores => {
                        let f = filtro.to_lowercase();
                        a.marcadores()
                            .unwrap_or_default()
                            .into_iter()
                            .filter(|m| {
                                f.is_empty()
                                    || m.titulo.to_lowercase().contains(&f)
                                    || m.url.to_lowercase().contains(&f)
                            })
                            .take(300)
                            .map(|m| (m.titulo, m.url, m.carpeta))
                            .collect()
                    }
                    Lista::Historial => {
                        let vs = if filtro.is_empty() {
                            a.historial(300)
                        } else {
                            a.buscar_historial(filtro, 300)
                        };
                        vs.unwrap_or_default()
                            .into_iter()
                            .map(|h| (h.titulo, h.url, hace(h.ultima)))
                            .collect()
                    }
                }
            };
            if filas.is_empty() {
                let l = nota(match (tipo, filtro.is_empty()) {
                    (Lista::Marcadores, true) => {
                        "Todavía no guardas nada. Toca la estrella de la barra (o Ctrl+D) en una página."
                    }
                    (Lista::Historial, true) => "El historial está vacío.",
                    _ => "Nada coincide.",
                });
                l.set_margin_top(10);
                lb.append(&l);
                return;
            }
            for (tit, url, extra) in filas {
                let fila = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let textos = gtk::Box::new(gtk::Orientation::Vertical, 2);
                textos.set_hexpand(true);
                let (dom, resto) = omnibox::partir_para_barra(&url);
                let t = gtk::Label::new(Some(if tit.is_empty() { &dom } else { &tit }));
                t.set_xalign(0.0);
                t.set_ellipsize(gtk::pango::EllipsizeMode::End);
                t.set_max_width_chars(40);
                textos.append(&t);
                let sub = if extra.is_empty() {
                    format!("{dom}{resto}")
                } else {
                    format!("{dom}  ·  {extra}")
                };
                let s = gtk::Label::new(Some(&sub));
                s.add_css_class("url");
                s.set_xalign(0.0);
                s.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
                s.set_max_width_chars(46);
                textos.append(&s);
                fila.append(&textos);
                let borrar = gtk::Button::from_icon_name("user-trash-symbolic");
                borrar.add_css_class("icono");
                borrar.set_tooltip_text(Some(match tipo {
                    Lista::Marcadores => "Quitar de marcadores",
                    Lista::Historial => "Borrar del historial",
                }));
                fila.append(&borrar);
                let r = gtk::ListBoxRow::new();
                r.set_child(Some(&fila));
                r.set_activatable(true);
                let w2 = w.clone();
                let u = url.clone();
                let rw = r.downgrade();
                borrar.connect_clicked(move |_| {
                    let Some(v) = w2.upgrade() else { return };
                    let a = v.motor.almacen.borrow();
                    let _ = match tipo {
                        Lista::Marcadores => a.desmarcar(&u),
                        Lista::Historial => a.borrar_visita(&u),
                    };
                    if let Some(r) = rw.upgrade() {
                        r.set_visible(false);
                    }
                });
                let w3 = w.clone();
                let pw2 = pw.clone();
                let click = gtk::GestureClick::new();
                // Solo el texto abre la página (la papelera va aparte).
                click.connect_released(move |_, _, _, _| {
                    let Some(v) = w3.upgrade() else { return };
                    if let Some(p) = pw2.upgrade() {
                        p.popdown();
                    }
                    v.abrir_en_activa(&url);
                });
                textos.add_controller(click);
                lb.append(&r);
            }
        })
    };
    llenar("");
    let l2 = llenar.clone();
    buscar.connect_search_changed(move |e| l2(&e.text()));
    if tipo == Lista::Historial && !v.privada {
        let borrar = gtk::Button::with_label("Borrar todo el historial…");
        borrar.add_css_class("secundario-btn");
        borrar.add_css_class("peligro-btn");
        let w = Rc::downgrade(v);
        let l3 = llenar.clone();
        borrar.connect_clicked(move |_| {
            let Some(v) = w.upgrade() else { return };
            let d = gtk::AlertDialog::builder()
                .modal(true)
                .message("¿Borrar todo el historial de esta cuenta?")
                .detail("Tus marcadores y sesiones abiertas no se tocan.")
                .buttons(["Cancelar", "Borrar"])
                .cancel_button(0)
                .default_button(0)
                .build();
            let w = Rc::downgrade(&v);
            let l3 = l3.clone();
            d.choose(Some(&v.win), None::<&gio::Cancellable>, move |r| {
                if r == Ok(1)
                    && let Some(v) = w.upgrade()
                {
                    let _ = v.motor.almacen.borrow().borrar_historial(None);
                    l3("");
                }
            });
        });
        caja.append(&borrar);
    }
    pop.popup();
    buscar.grab_focus();
}

/// «hace 5 min», «ayer»…
fn hace(t: i64) -> String {
    let s = (vortex_web::ahora() - t).max(0);
    match s {
        0..=59 => "ahora".into(),
        60..=3599 => format!("hace {} min", s / 60),
        3600..=86_399 => format!("hace {} h", s / 3600),
        86_400..=172_799 => "ayer".into(),
        _ => format!("hace {} días", s / 86_400),
    }
}

// ---- Traer de otro navegador -------------------------------------------------------------------------

pub fn importar(v: &Rc<Ventana>) {
    let caja = gtk::Box::new(gtk::Orientation::Vertical, 8);
    caja.set_size_request(380, -1);
    caja.append(&titulo("Traer de otro navegador"));
    let fuentes = importar::detectar(&vortex_core::rutas::home());
    if v.privada {
        caja.append(&nota(
            "En una ventana privada no se guarda nada: abre una normal para traer tus cosas.",
        ));
    } else if fuentes.is_empty() {
        caja.append(&nota("No encontré otros navegadores en esta cuenta de la PC (busco Firefox, Brave, Chrome, Chromium, Vivaldi, Edge y Opera, también los de Flatpak)."));
    } else {
        caja.append(&nota("Se traen los marcadores, el historial, las sesiones abiertas (sigues con la sesión iniciada en tus páginas) y las contraseñas guardadas. Lo que ya tenías no se borra."));
        let estado = nota("");
        // Los navegadores con varios perfiles: cada perfil como una cuenta de Vortex Web.
        let mut navegadores: Vec<String> = Vec::new();
        for f in &fuentes {
            if !navegadores.contains(&f.navegador) {
                navegadores.push(f.navegador.clone());
            }
        }
        for nav in &navegadores {
            let suyos: Vec<Fuente> = fuentes.iter().filter(|f| &f.navegador == nav).cloned().collect();
            if suyos.len() < 2 {
                continue;
            }
            let b = gtk::Button::with_label(&format!(
                "Traer los {} perfiles de {nav} como cuentas",
                suyos.len()
            ));
            b.add_css_class("primario");
            let w = Rc::downgrade(v);
            let ew = estado.downgrade();
            b.connect_clicked(move |b| {
                let Some(v) = w.upgrade() else { return };
                b.set_sensitive(false);
                if let Some(e) = ew.upgrade() {
                    e.set_text("Trayendo…");
                }
                let ew = ew.clone();
                traer_como_cuentas(&v, suyos.clone(), move |t| {
                    if let Some(e) = ew.upgrade() {
                        e.set_text(&t);
                    }
                });
            });
            caja.append(&b);
        }
        if navegadores.len() < fuentes.len() {
            caja.append(&nota("O uno solo, a la cuenta de esta ventana:"));
        }
        for f in fuentes {
            let b = gtk::Button::with_label(&f.nombre);
            b.add_css_class("secundario-btn");
            let w = Rc::downgrade(v);
            let ew = estado.downgrade();
            b.connect_clicked(move |b| {
                let Some(v) = w.upgrade() else { return };
                b.set_sensitive(false);
                if let Some(e) = ew.upgrade() {
                    e.set_text("Trayendo…");
                }
                let ew = ew.clone();
                traer(&v, &f, move |t| {
                    if let Some(e) = ew.upgrade() {
                        e.set_text(&t);
                    }
                });
            });
            caja.append(&b);
        }
        caja.append(&estado);
    }
    popover_en_barra(v, &caja).popup();
}

/// Mete las sesiones (cookies) traídas en la cuenta de `sesion`.
pub fn meter_galletas(sesion: &webkit6::NetworkSession, galletas: &[Galleta]) {
    let Some(cm) = sesion.cookie_manager() else { return };
    for g in galletas {
        let mut c = webkit6::soup::Cookie::new(&g.nombre, &g.valor, &g.dominio, &g.ruta, -1);
        if g.expira > 0
            && let Ok(f) = glib::DateTime::from_unix_utc(g.expira)
        {
            c.set_expires(&f);
        }
        c.set_secure(g.segura);
        c.set_http_only(g.solo_http);
        c.set_same_site_policy(match g.mismo_sitio {
            MismoSitio::Estricto => webkit6::soup::SameSitePolicy::Strict,
            MismoSitio::Laxo => webkit6::soup::SameSitePolicy::Lax,
            MismoSitio::Ninguno => webkit6::soup::SameSitePolicy::None,
        });
        cm.add_cookie(&c, None::<&gio::Cancellable>, |_| {});
    }
}

/// Mete las contraseñas traídas en el cofre de la cuenta. Devuelve cuántas entraron.
async fn meter_claves(
    app: &Rc<crate::app::App>,
    perfil: &str,
    claves: &[vortex_web::contrasenas::Clave],
) -> usize {
    if claves.is_empty() {
        return 0;
    }
    app.cofre_cuando_este(perfil)
        .await
        .and_then(|c| c.borrow_mut().importar(claves, vortex_web::ahora()).ok())
        .unwrap_or(0)
}

/// «12 marcadores, 340 páginas del historial, 85 sesiones y 30 contraseñas».
fn resumen(m: usize, h: usize, g: usize, c: usize) -> String {
    let cuenta = |n: usize, uno: &str, varios: &str| {
        if n == 1 {
            format!("1 {uno}")
        } else {
            format!("{n} {varios}")
        }
    };
    let mut partes = Vec::new();
    if m > 0 {
        partes.push(cuenta(m, "marcador", "marcadores"));
    }
    if h > 0 {
        partes.push(cuenta(h, "página del historial", "páginas del historial"));
    }
    if g > 0 {
        partes.push(cuenta(g, "cookie de sesión", "cookies de sesión"));
    }
    if c > 0 {
        partes.push(cuenta(c, "contraseña", "contraseñas"));
    }
    match partes.len() {
        0 => String::new(),
        1 => partes.remove(0),
        _ => {
            let ultima = partes.pop().unwrap_or_default();
            format!("{} y {ultima}", partes.join(", "))
        }
    }
}

/// Trae cada perfil de `fuentes` (los de un mismo navegador) como una cuenta nueva, con sus marcadores,
/// historial y sesiones.
pub fn traer_como_cuentas(v: &Rc<Ventana>, fuentes: Vec<Fuente>, listo: impl Fn(String) + 'static) {
    let w = Rc::downgrade(v);
    let navegador = fuentes.first().map(|f| f.navegador.clone()).unwrap_or_default();
    glib::MainContext::default().spawn_local(async move {
        let mut nombres = Vec::new();
        let mut avisos: Vec<String> = Vec::new();
        for (i, f) in fuentes.into_iter().enumerate() {
            listo(format!("Trayendo «{}»…", f.perfil));
            let tmp = vortex_web::carpeta_cache().join(format!("importar-{}-{i}", std::process::id()));
            let fuente = f.clone();
            let Ok(datos) = gio::spawn_blocking(move || importar::leer(&fuente, &tmp)).await else {
                continue;
            };
            let Some(v) = w.upgrade() else { return };
            let Some(app) = v.app.upgrade() else { return };
            let id = {
                let mut p = app.perfiles.borrow_mut();
                // Si ya tienes una cuenta con ese nombre, se le pone el del navegador.
                let nombre = if p.perfiles.iter().any(|x| x.nombre == f.perfil) {
                    format!("{} ({})", f.perfil, f.navegador)
                } else {
                    f.perfil.clone()
                };
                let id = p.crear(&nombre);
                let _ = p.guardar();
                nombres.push(nombre);
                id
            };
            let motor = app.motor(&id, false);
            {
                let mut a = motor.almacen.borrow_mut();
                let _ = a.importar_marcadores(&datos.marcadores, vortex_web::ahora());
                let _ = a.importar_visitas(&datos.visitas);
            }
            meter_galletas(&motor.sesion, &datos.galletas);
            meter_claves(&app, &id, &datos.claves).await;
            if let Some(a) = &datos.aviso_claves {
                avisos.push(a.clone());
            }
        }
        avisos.dedup();
        let extra = avisos.iter().map(|a| format!(" {a}")).collect::<String>();
        listo(if nombres.is_empty() {
            format!("No se pudo leer nada de {navegador}.")
        } else {
            format!(
                "Listo: {} cuentas nuevas ({}). Cámbiate de cuenta con el botón de arriba a la derecha.{extra}",
                nombres.len(),
                nombres.join(", ")
            )
        });
    });
}

/// Trae marcadores, historial y sesiones de `fuente` a la cuenta de la ventana (en otro hilo) y llama a `listo` con el resumen.
pub fn traer(v: &Rc<Ventana>, fuente: &Fuente, listo: impl Fn(String) + 'static) {
    let fuente = fuente.clone();
    let nombre = fuente.nombre.clone();
    let w = Rc::downgrade(v);
    glib::MainContext::default().spawn_local(async move {
        let tmp = vortex_web::carpeta_cache().join(format!("importar-{}", std::process::id()));
        let leido = gio::spawn_blocking(move || importar::leer(&fuente, &tmp)).await;
        let Some(v) = w.upgrade() else { return };
        let Ok(datos) = leido else {
            listo("No se pudo leer.".into());
            return;
        };
        let (m, h) = {
            let mut a = v.motor.almacen.borrow_mut();
            let m = a
                .importar_marcadores(&datos.marcadores, vortex_web::ahora())
                .unwrap_or(0);
            (m, a.importar_visitas(&datos.visitas).unwrap_or(0))
        };
        meter_galletas(&v.motor.sesion, &datos.galletas);
        let c = match v.app() {
            Some(app) => meter_claves(&app, &v.perfil, &datos.claves).await,
            None => 0,
        };
        let r = resumen(m, h, datos.galletas.len(), c);
        let extra = datos.aviso_claves.map(|a| format!(" {a}")).unwrap_or_default();
        listo(if r.is_empty() {
            format!("{nombre} no tenía nada nuevo que traer.{extra}")
        } else {
            format!("Listo: {r} de {nombre}.{extra}")
        });
        v.actualizar_barra();
    });
}

/// Las contraseñas guardadas de la cuenta: buscar, ver, copiar y borrar.
pub fn contrasenas(v: &Rc<Ventana>) {
    let Some(app) = v.app() else { return };
    let w = Rc::downgrade(v);
    app.con_cofre(&v.perfil, move |cofre| {
        if let Some(v) = w.upgrade() {
            panel_contrasenas(&v, cofre);
        }
    });
}

fn panel_contrasenas(v: &Rc<Ventana>, cofre: Option<Rc<std::cell::RefCell<vortex_web::contrasenas::Cofre>>>) {
    let caja = gtk::Box::new(gtk::Orientation::Vertical, 8);
    caja.set_size_request(420, -1);
    caja.append(&titulo("Contraseñas"));
    let Some(cofre) = cofre else {
        caja.append(&nota(
            "No se pudieron abrir: el llavero del sistema no respondió. Si se te pide desbloquearlo, hazlo y vuelve a abrir este panel.",
        ));
        popover_en_barra(v, &caja).popup();
        return;
    };
    caja.append(&nota(if v.privada {
        "Las de tu cuenta. En esta ventana privada se llenan, pero no se guardan nuevas."
    } else {
        "Se guardan cifradas en esta cuenta y se llenan solas en su sitio. La llave para abrirlas se guarda en el llavero del sistema."
    }));
    let buscar = gtk::SearchEntry::new();
    buscar.add_css_class("campo");
    buscar.set_placeholder_text(Some("Buscar sitio o usuario"));
    caja.append(&buscar);
    let lb = gtk::ListBox::new();
    lb.add_css_class("lista");
    lb.set_selection_mode(gtk::SelectionMode::None);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&lb)
        .min_content_height(360)
        .max_content_height(360)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    caja.append(&scroll);
    let pop = popover_en_barra(v, &caja);
    let llenar: Rc<dyn Fn(&str)> = {
        let lb = lb.clone();
        let w = Rc::downgrade(v);
        let cofre = cofre.clone();
        Rc::new(move |filtro: &str| {
            while let Some(h) = lb.first_child() {
                lb.remove(&h);
            }
            let f = filtro.to_lowercase();
            let todas: Vec<_> = cofre
                .borrow()
                .todas()
                .into_iter()
                .filter(|c| {
                    f.is_empty()
                        || c.origen.to_lowercase().contains(&f)
                        || c.usuario.to_lowercase().contains(&f)
                })
                .collect();
            if todas.is_empty() {
                let l = nota(if f.is_empty() {
                    "Todavía no hay contraseñas. Se te pregunta al entrar a un sitio, o tráelas de Firefox o Brave con «Traer de otro navegador»."
                } else {
                    "Nada coincide."
                });
                l.set_margin_top(10);
                lb.append(&l);
                return;
            }
            for c in todas {
                let fila = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                let textos = gtk::Box::new(gtk::Orientation::Vertical, 2);
                textos.set_hexpand(true);
                let sitio = c.origen.split_once("://").map(|(_, h)| h).unwrap_or(&c.origen);
                let t = gtk::Label::new(Some(sitio));
                t.set_xalign(0.0);
                t.set_ellipsize(gtk::pango::EllipsizeMode::End);
                t.set_max_width_chars(34);
                textos.append(&t);
                let usuario = if c.usuario.is_empty() {
                    "(sin usuario)"
                } else {
                    &c.usuario
                };
                let u = gtk::Label::new(Some(usuario));
                u.add_css_class("url");
                u.set_xalign(0.0);
                u.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
                u.set_max_width_chars(38);
                textos.append(&u);
                let clave = gtk::Label::new(Some("••••••••"));
                clave.add_css_class("url");
                clave.set_xalign(0.0);
                clave.set_selectable(false);
                clave.set_ellipsize(gtk::pango::EllipsizeMode::End);
                clave.set_max_width_chars(38);
                textos.append(&clave);
                fila.append(&textos);
                let ver = gtk::Button::from_icon_name("view-reveal-symbolic");
                ver.add_css_class("icono");
                ver.set_tooltip_text(Some("Mostrar"));
                ver.set_valign(gtk::Align::Center);
                let secreto = c.contrasena.clone();
                let cw = clave.downgrade();
                ver.connect_clicked(move |b| {
                    let Some(l) = cw.upgrade() else { return };
                    let oculta = l.text() == "••••••••";
                    l.set_text(if oculta {
                        &secreto
                    } else {
                        "••••••••"
                    });
                    b.set_icon_name(if oculta {
                        "view-conceal-symbolic"
                    } else {
                        "view-reveal-symbolic"
                    });
                    b.set_tooltip_text(Some(if oculta { "Ocultar" } else { "Mostrar" }));
                });
                fila.append(&ver);
                let copiar = gtk::Button::from_icon_name("edit-copy-symbolic");
                copiar.add_css_class("icono");
                copiar.set_tooltip_text(Some("Copiar la contraseña"));
                copiar.set_valign(gtk::Align::Center);
                let secreto = c.contrasena.clone();
                let w2 = w.clone();
                copiar.connect_clicked(move |b| {
                    if let Some(v) = w2.upgrade() {
                        v.win.clipboard().set_text(&secreto);
                        b.set_tooltip_text(Some("Copiada"));
                    }
                });
                fila.append(&copiar);
                let borrar = gtk::Button::from_icon_name("user-trash-symbolic");
                borrar.add_css_class("icono");
                borrar.set_tooltip_text(Some("Borrar"));
                borrar.set_valign(gtk::Align::Center);
                let (o, us) = (c.origen.clone(), c.usuario.clone());
                let cofre2 = cofre.clone();
                let r = gtk::ListBoxRow::new();
                let rw = r.downgrade();
                borrar.connect_clicked(move |_| {
                    let _ = cofre2.borrow().borrar(&o, &us);
                    if let Some(r) = rw.upgrade() {
                        r.set_visible(false);
                    }
                });
                fila.append(&borrar);
                r.set_child(Some(&fila));
                r.set_activatable(false);
                lb.append(&r);
            }
        })
    };
    llenar("");
    let l2 = llenar.clone();
    buscar.connect_search_changed(move |e| l2(&e.text()));
    if !v.privada {
        let traer = gtk::Button::with_label("Traer de Firefox, Brave u otro navegador…");
        traer.add_css_class("secundario-btn");
        let w = Rc::downgrade(v);
        let pw = pop.downgrade();
        traer.connect_clicked(move |_| {
            if let Some(p) = pw.upgrade() {
                p.popdown();
            }
            if let Some(v) = w.upgrade() {
                importar(&v);
            }
        });
        caja.append(&traer);
    }
    pop.popup();
    buscar.grab_focus();
}

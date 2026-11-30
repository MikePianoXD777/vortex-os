//! La pestaña nueva: reloj, buscador, tus sitios de siempre y lo que el navegador está ahorrando.
//! Es un widget de GTK, no una página web: abrir una pestaña nueva no gasta un proceso.

use crate::app::App;
use crate::ventana::Ventana;
use gtk::{glib, prelude::*};
use std::rc::Rc;
use vortex_web::{descargas, importar};

pub struct Pagina {
    pub raiz: gtk::Widget,
    reloj: gtk::Label,
    fecha: gtk::Label,
    numeros: gtk::Label,
}

const DIAS: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];
const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

/// Los sitios de fábrica, para cuando todavía no hay historial.
const DE_FABRICA: [(&str, &str); 6] = [
    ("YouTube", "https://www.youtube.com/"),
    ("Gmail", "https://mail.google.com/"),
    ("Google Drive", "https://drive.google.com/"),
    ("Wikipedia", "https://es.wikipedia.org/"),
    ("Classroom", "https://classroom.google.com/"),
    ("GitHub", "https://github.com/"),
];

fn marca_importar(perfil: &str) -> std::path::PathBuf {
    vortex_web::carpeta_datos().join(format!("importar-ofrecido-{perfil}"))
}

pub fn construir(v: &Rc<Ventana>) -> Pagina {
    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 0);
    raiz.add_css_class("nueva");
    raiz.set_vexpand(true);
    let centro = gtk::Box::new(gtk::Orientation::Vertical, 0);
    centro.set_valign(gtk::Align::Center);
    centro.set_halign(gtk::Align::Center);
    centro.set_vexpand(true);
    centro.set_width_request(560);
    raiz.append(&centro);

    let reloj = gtk::Label::new(None);
    reloj.add_css_class("reloj");
    centro.append(&reloj);
    let fecha = gtk::Label::new(None);
    fecha.add_css_class("fecha");
    fecha.set_margin_bottom(26);
    centro.append(&fecha);

    let buscador = v
        .app
        .upgrade()
        .map(|a| a.ajustes.borrow().buscador().nombre)
        .unwrap_or_default();
    let entrada = gtk::Entry::new();
    entrada.add_css_class("buscar-grande");
    entrada.set_primary_icon_name(Some("system-search-symbolic"));
    entrada.set_placeholder_text(Some(&format!("Buscar en {buscador}")));
    entrada.set_margin_bottom(28);
    let w = Rc::downgrade(v);
    entrada.connect_activate(move |e| {
        if let Some(v) = w.upgrade() {
            v.navegar(&e.text());
        }
    });
    centro.append(&entrada);

    // Tus sitios: los más visitados de esta cuenta (y los de fábrica mientras no haya).
    let accesos = gtk::FlowBox::new();
    accesos.set_selection_mode(gtk::SelectionMode::None);
    accesos.set_homogeneous(true);
    accesos.set_max_children_per_line(6);
    accesos.set_min_children_per_line(3);
    accesos.set_column_spacing(14);
    accesos.set_row_spacing(14);
    accesos.set_halign(gtk::Align::Center);
    let mut sitios: Vec<(String, String)> = if v.privada {
        Vec::new()
    } else {
        v.motor
            .almacen
            .borrow()
            .mas_visitados(6)
            .unwrap_or_default()
            .into_iter()
            .map(|s| (nombre_sitio(&s.titulo), s.url))
            .collect()
    };
    for (n, u) in DE_FABRICA {
        if sitios.len() >= 6 {
            break;
        }
        let d = vortex_web::omnibox::dominio(u);
        if !sitios.iter().any(|(_, x)| vortex_web::omnibox::dominio(x) == d) {
            sitios.push((n.to_string(), u.to_string()));
        }
    }
    for (nombre, url) in sitios {
        let caja = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let b = gtk::Button::new();
        b.add_css_class("acceso");
        b.set_halign(gtk::Align::Center);
        b.set_tooltip_text(Some(&url));
        let letra = gtk::Label::new(Some(
            &nombre
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default(),
        ));
        letra.add_css_class("acceso-letra");
        b.set_child(Some(&letra));
        poner_favicon(v, &url, &b);
        let w = Rc::downgrade(v);
        let u = url.clone();
        b.connect_clicked(move |_| {
            if let Some(v) = w.upgrade() {
                v.abrir_en_activa(&u);
            }
        });
        caja.append(&b);
        let l = gtk::Label::new(Some(&nombre));
        l.add_css_class("acceso-nombre");
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        l.set_max_width_chars(11);
        caja.append(&l);
        accesos.append(&caja);
    }
    centro.append(&accesos);

    // La primera vez: traer marcadores e historial del navegador que ya usabas.
    if !v.privada && !marca_importar(&v.perfil).exists() {
        let fuentes = importar::detectar(&vortex_core::rutas::home());
        if let Some(f) = importar::mas_usado(&fuentes) {
            // Si ese navegador tiene varios perfiles, cada uno se trae como una cuenta.
            let perfiles: Vec<importar::Fuente> = fuentes
                .iter()
                .filter(|x| x.navegador == f.navegador)
                .cloned()
                .collect();
            let banda = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            banda.add_css_class("importar");
            banda.set_margin_top(28);
            let pregunta = if perfiles.len() > 1 {
                format!(
                    "¿Traer tus {} perfiles de {} como cuentas? Con marcadores, historial y tus sesiones abiertas.",
                    perfiles.len(),
                    f.navegador
                )
            } else {
                format!(
                    "¿Traer de {} tus marcadores, historial y sesiones abiertas?",
                    f.nombre
                )
            };
            let l = gtk::Label::new(Some(&pregunta));
            l.set_hexpand(true);
            l.set_xalign(0.0);
            l.set_wrap(true);
            banda.append(&l);
            let no = gtk::Button::with_label("No, gracias");
            no.add_css_class("secundario-btn");
            let si = gtk::Button::with_label("Traer");
            si.add_css_class("primario");
            banda.append(&no);
            banda.append(&si);
            let perfil = v.perfil.clone();
            let bw = banda.downgrade();
            no.connect_clicked(move |_| {
                let _ = std::fs::create_dir_all(vortex_web::carpeta_datos());
                let _ = std::fs::write(marca_importar(&perfil), "");
                if let Some(b) = bw.upgrade() {
                    b.set_visible(false);
                }
            });
            let w = Rc::downgrade(v);
            let fuente = f.clone();
            let lw = l.downgrade();
            let sw = si.downgrade();
            let nw = no.downgrade();
            si.connect_clicked(move |_| {
                let Some(v) = w.upgrade() else { return };
                if let (Some(si), Some(no)) = (sw.upgrade(), nw.upgrade()) {
                    si.set_visible(false);
                    no.set_visible(false);
                }
                if let Some(l) = lw.upgrade() {
                    l.set_text("Trayendo…");
                }
                let _ = std::fs::create_dir_all(vortex_web::carpeta_datos());
                let _ = std::fs::write(marca_importar(&v.perfil), "");
                let lw = lw.clone();
                let poner = move |texto: String| {
                    if let Some(l) = lw.upgrade() {
                        l.set_text(&texto);
                    }
                };
                if perfiles.len() > 1 {
                    crate::paneles::traer_como_cuentas(&v, perfiles.clone(), poner);
                } else {
                    crate::paneles::traer(&v, &fuente, poner);
                }
            });
            centro.append(&banda);
        }
    }

    let numeros = gtk::Label::new(None);
    numeros.add_css_class("estadisticas");
    numeros.set_margin_top(30);
    numeros.set_wrap(true);
    numeros.set_justify(gtk::Justification::Center);
    centro.append(&numeros);

    let pagina = Pagina {
        raiz: raiz.upcast(),
        reloj,
        fecha,
        numeros,
    };
    if let Some(app) = v.app.upgrade() {
        pagina.refrescar(&app, v.contar_dormidas());
    }
    pagina
}

/// «youtube.com» → «YouTube», «es.wikipedia.org» → «Wikipedia», «banorte.com.mx» → «Banorte».
fn nombre_sitio(dominio: &str) -> String {
    // Una IP se queda como está.
    if dominio
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == ':')
    {
        return dominio.to_string();
    }
    let partes: Vec<&str> = dominio.split('.').collect();
    let n = partes.len();
    let base = match n {
        0 | 1 => dominio,
        _ if n >= 3
            && partes[n - 1].len() == 2
            && ["com", "org", "net", "gob", "edu", "co"].contains(&partes[n - 2]) =>
        {
            partes[n - 3]
        }
        _ => partes[n - 2],
    };
    let conocidos = [
        ("youtube", "YouTube"),
        ("github", "GitHub"),
        ("whatsapp", "WhatsApp"),
        ("facebook", "Facebook"),
        ("instagram", "Instagram"),
        ("tiktok", "TikTok"),
        ("chatgpt", "ChatGPT"),
        ("claude", "Claude"),
    ];
    if let Some((_, n)) = conocidos.iter().find(|(k, _)| *k == base) {
        return n.to_string();
    }
    let mut c = base.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => dominio.to_string(),
    }
}

/// El ícono del sitio, si WebKit ya lo tiene guardado de una visita anterior.
fn poner_favicon(v: &Rc<Ventana>, url: &str, boton: &gtk::Button) {
    let Some(db) = v
        .motor
        .sesion
        .website_data_manager()
        .and_then(|w| w.favicon_database())
    else {
        return;
    };
    let bw = boton.downgrade();
    db.favicon(url, None::<&gtk::gio::Cancellable>, move |r| {
        if let (Ok(textura), Some(b)) = (r, bw.upgrade()) {
            let img = gtk::Image::from_paintable(Some(&textura));
            img.set_pixel_size(26);
            b.set_child(Some(&img));
        }
    });
}

impl Pagina {
    pub fn refrescar(&self, app: &Rc<App>, dormidas: usize) {
        let ahora = glib::DateTime::now_local().ok();
        if let Some(t) = &ahora {
            self.reloj
                .set_text(&t.format("%H:%M").map(|s| s.to_string()).unwrap_or_default());
            let dia = DIAS[(t.day_of_week() as usize).saturating_sub(1) % 7];
            let mes = MESES[(t.month() as usize).saturating_sub(1) % 12];
            self.fecha
                .set_text(&format!("{dia} {} de {mes}", t.day_of_month()));
        }
        let mut partes = Vec::new();
        match dormidas {
            0 => {}
            1 => partes.push("1 pestaña dormida".to_string()),
            n => partes.push(format!("{n} pestañas dormidas")),
        }
        let kb = app.ahorrado_kb.get();
        if kb > 50 * 1024 {
            partes.push(format!("{} liberados", descargas::tamano(kb * 1024)));
        }
        let ajustes = app.ajustes.borrow();
        if ajustes.bloquear && app.filtro.borrow().is_some() {
            partes.push("Anuncios y rastreadores bloqueados".into());
        } else if ajustes.bloquear {
            partes.push("Preparando el bloqueo de anuncios".into());
        }
        self.numeros.set_text(&partes.join("  ·  "));
    }
}

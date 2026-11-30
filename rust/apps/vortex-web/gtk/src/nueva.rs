//! La pestaña nueva, tipo tablero: saludo y reloj, tus sitios, cuánta memoria gasta el navegador,
//! «Seguir viendo» (el video que dejaste en otra pestaña) y lo de hoy. Es un widget de GTK, no una
//! página web: abrir una pestaña nueva no gasta un proceso.

use crate::app::App;
use crate::pestana::Pestana;
use crate::pip::{self, MUNDO};
use crate::ventana::Ventana;
use gtk::{gio, glib, graphene, prelude::*};
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use vortex_web::{descargas, importar, omnibox, sueno};
use webkit6::prelude::*;

pub struct Pagina {
    pub raiz: gtk::Widget,
    reloj: gtk::Label,
    fecha: gtk::Label,
    saludo: gtk::Label,
    sitios: gtk::Box,
    mem_valor: gtk::Label,
    mem_sub: gtk::Label,
    mem_barra: gtk::ProgressBar,
    hoy: [gtk::Label; 5],
    hoy_barra: gtk::ProgressBar,
    seguir: Seguir,
}

/// «Seguir viendo»: el video que dejaste a medias en otra pestaña.
struct Seguir {
    mini: gtk::Picture,
    mini_icono: gtk::Image,
    titulo: gtk::Label,
    sub: gtk::Label,
    botones: gtk::Box,
    pestana: Rc<RefCell<Option<Weak<Pestana>>>>,
}

const DIAS: [&str; 7] = [
    "Lunes",
    "Martes",
    "Miércoles",
    "Jueves",
    "Viernes",
    "Sábado",
    "Domingo",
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
const DE_FABRICA: [&str; 6] = [
    "https://www.youtube.com/",
    "https://mail.google.com/",
    "https://drive.google.com/",
    "https://es.wikipedia.org/",
    "https://classroom.google.com/",
    "https://github.com/",
];
const CUANTOS_SITIOS: usize = 6;

fn marca_importar(perfil: &str) -> std::path::PathBuf {
    vortex_web::carpeta_datos().join(format!("importar-ofrecido-{perfil}"))
}

pub fn construir(v: &Rc<Ventana>) -> Pagina {
    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 22);
    raiz.set_margin_top(44);
    raiz.set_margin_bottom(36);
    raiz.set_margin_start(64);
    raiz.set_margin_end(64);
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&raiz)
        .build();
    scroll.add_css_class("nueva");

    // Saludo y reloj.
    let cabecera = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let izq = gtk::Box::new(gtk::Orientation::Vertical, 4);
    izq.set_hexpand(true);
    izq.set_valign(gtk::Align::End);
    let fecha = gtk::Label::new(None);
    fecha.add_css_class("fecha");
    fecha.set_xalign(0.0);
    let saludo = gtk::Label::new(None);
    saludo.add_css_class("saludo");
    saludo.set_xalign(0.0);
    saludo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    izq.append(&fecha);
    izq.append(&saludo);
    cabecera.append(&izq);
    let reloj = gtk::Label::new(None);
    reloj.add_css_class("reloj");
    reloj.set_valign(gtk::Align::End);
    cabecera.append(&reloj);
    raiz.append(&cabecera);

    let rejilla = gtk::Grid::new();
    rejilla.set_column_homogeneous(true);
    rejilla.set_row_homogeneous(true);
    rejilla.set_column_spacing(16);
    rejilla.set_row_spacing(16);
    rejilla.set_vexpand(true);

    // Tus sitios.
    let (c, cuerpo) = caja("TUS SITIOS");
    let sitios = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    sitios.set_homogeneous(true);
    sitios.set_vexpand(true);
    sitios.set_valign(gtk::Align::Center);
    cuerpo.append(&sitios);
    rejilla.attach(&c, 0, 0, 2, 1);

    // Memoria.
    let (c, cuerpo) = caja("MEMORIA");
    let mem_valor = gtk::Label::new(None);
    mem_valor.add_css_class("grande");
    mem_valor.set_xalign(0.0);
    mem_valor.set_vexpand(true);
    mem_valor.set_valign(gtk::Align::End);
    let mem_sub = gtk::Label::new(None);
    mem_sub.add_css_class("dato");
    mem_sub.set_xalign(0.0);
    mem_sub.set_wrap(true);
    let mem_barra = gtk::ProgressBar::new();
    mem_barra.add_css_class("memoria");
    mem_barra.set_margin_top(14);
    cuerpo.append(&mem_valor);
    cuerpo.append(&mem_sub);
    cuerpo.append(&mem_barra);
    rejilla.attach(&c, 2, 0, 1, 1);

    // Seguir viendo.
    let caja_s = gtk::Box::new(gtk::Orientation::Horizontal, 20);
    caja_s.add_css_class("caja");
    let encima = gtk::Overlay::new();
    encima.add_css_class("miniatura");
    encima.set_overflow(gtk::Overflow::Hidden);
    encima.set_size_request(220, 124);
    encima.set_valign(gtk::Align::Center);
    let mini = gtk::Picture::new();
    mini.set_content_fit(gtk::ContentFit::Cover);
    mini.set_size_request(220, 124);
    encima.set_child(Some(&mini));
    let mini_icono = gtk::Image::from_icon_name("media-playback-start-symbolic");
    mini_icono.set_pixel_size(28);
    mini_icono.set_halign(gtk::Align::Center);
    mini_icono.set_valign(gtk::Align::Center);
    encima.add_overlay(&mini_icono);
    caja_s.append(&encima);
    let der = gtk::Box::new(gtk::Orientation::Vertical, 4);
    der.set_hexpand(true);
    der.set_valign(gtk::Align::Center);
    let e = gtk::Label::new(Some("SEGUIR VIENDO"));
    e.add_css_class("etq");
    e.set_xalign(0.0);
    der.append(&e);
    let titulo = gtk::Label::new(None);
    titulo.add_css_class("medio");
    titulo.set_xalign(0.0);
    titulo.set_margin_top(6);
    titulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    der.append(&titulo);
    let sub = gtk::Label::new(None);
    sub.add_css_class("dato");
    sub.set_xalign(0.0);
    sub.set_wrap(true);
    der.append(&sub);
    let botones = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    botones.set_margin_top(14);
    let continuar = gtk::Button::with_label("Continuar");
    continuar.add_css_class("primario");
    continuar.add_css_class("redondo");
    let en_pip = gtk::Button::with_label("Imagen en imagen");
    en_pip.add_css_class("contorno");
    botones.append(&continuar);
    botones.append(&en_pip);
    der.append(&botones);
    caja_s.append(&der);
    rejilla.attach(&caja_s, 0, 1, 2, 1);
    let pestana: Rc<RefCell<Option<Weak<Pestana>>>> = Rc::new(RefCell::new(None));
    let w = Rc::downgrade(v);
    let pc = pestana.clone();
    continuar.connect_clicked(move |_| {
        let (Some(v), Some(p)) = (w.upgrade(), pc.borrow().as_ref().and_then(Weak::upgrade)) else {
            return;
        };
        v.activar(&p);
        if let Some(vista) = p.vista.borrow().as_ref() {
            vista.evaluate_javascript(
                &format!("{}?.play()", VIDEO_JS),
                Some(MUNDO),
                None,
                None::<&gio::Cancellable>,
                |_| {},
            );
        }
    });
    let pc = pestana.clone();
    en_pip.connect_clicked(move |_| {
        if let Some(p) = pc.borrow().as_ref().and_then(Weak::upgrade)
            && let Some(vista) = p.vista.borrow().as_ref()
        {
            pip::elegir_en(vista);
        }
    });

    // Hoy.
    let (c, cuerpo) = caja("HOY");
    cuerpo.set_spacing(10);
    let hoy = [
        "Pestañas dormidas",
        "Memoria liberada",
        "Descargas",
        "Bloqueo de anuncios",
        "Modo ligero",
    ]
    .map(|n| {
        let f = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let l = gtk::Label::new(Some(n));
        l.add_css_class("dato");
        l.set_xalign(0.0);
        l.set_hexpand(true);
        let valor = gtk::Label::new(None);
        valor.add_css_class("dato-valor");
        f.append(&l);
        f.append(&valor);
        cuerpo.append(&f);
        valor
    });
    let hoy_barra = gtk::ProgressBar::new();
    hoy_barra.add_css_class("mini");
    hoy_barra.set_vexpand(true);
    hoy_barra.set_valign(gtk::Align::End);
    cuerpo.append(&hoy_barra);
    rejilla.attach(&c, 2, 1, 1, 1);
    raiz.append(&rejilla);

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
            raiz.append(&banda);
        }
    }

    let pagina = Pagina {
        raiz: scroll.upcast(),
        reloj,
        fecha,
        saludo,
        sitios,
        mem_valor,
        mem_sub,
        mem_barra,
        hoy,
        hoy_barra,
        seguir: Seguir {
            mini,
            mini_icono,
            titulo,
            sub,
            botones,
            pestana,
        },
    };
    pagina.llenar_sitios(v);
    if let Some(app) = v.app.upgrade() {
        pagina.refrescar(&app, v.contar_dormidas());
    }
    pagina.seguir_viendo(v);
    pagina
}

/// Una caja del tablero con su etiqueta; devuelve (la caja, donde va el contenido).
fn caja(etiqueta: &str) -> (gtk::Box, gtk::Box) {
    let c = gtk::Box::new(gtk::Orientation::Vertical, 4);
    c.add_css_class("caja");
    let e = gtk::Label::new(Some(etiqueta));
    e.add_css_class("etq");
    e.set_xalign(0.0);
    c.append(&e);
    let cuerpo = gtk::Box::new(gtk::Orientation::Vertical, 4);
    cuerpo.set_vexpand(true);
    c.append(&cuerpo);
    (c, cuerpo)
}

/// El nombre de la persona para el saludo (el primero de su nombre completo, o su usuario).
fn nombre_persona() -> String {
    let real = glib::real_name().to_string_lossy().to_string();
    let primero = real.split_whitespace().next().unwrap_or("").to_string();
    let n = if primero.is_empty() || primero == "Unknown" {
        glib::user_name().to_string_lossy().to_string()
    } else {
        primero
    };
    let mut c = n.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => n,
    }
}

/// 252 → «4:12»; 3725 → «1:02:05».
fn tiempo(seg: f64) -> String {
    let s = seg.max(0.0) as u64;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Para «Seguir viendo» (cuerpo de una función asíncrona, con `v` ya puesto): tiempo, si está en pausa,
/// dónde está en la página y un cuadro (el que se ve, o la portada del video si todavía no hay).
const SEGUIR_JS: &str = r#"
if (!v) return '';
const r = v.getBoundingClientRect();
const pintar = (fuente, w, h) => {
  const c = document.createElement('canvas');
  c.width = 440; c.height = Math.round(440 * (h || 9) / (w || 16));
  const g = c.getContext('2d');
  g.drawImage(fuente, 0, 0, c.width, c.height);
  // Un cuadro negro (el video todavía no pinta, o el motor no deja leerlo) no sirve.
  const d = g.getImageData(0, 0, c.width, c.height).data;
  let suma = 0;
  for (let k = 0; k < d.length; k += 4 * 97) suma += d[k] + d[k + 1] + d[k + 2];
  if (suma / (d.length / (4 * 97)) < 24) return '';
  return c.toDataURL('image/jpeg', 0.85);
};
let cuadro = '';
try {
  if (v.readyState >= 2 && v.currentTime > 0.5) cuadro = pintar(v, v.videoWidth, v.videoHeight);
} catch (e) {}
if (!cuadro) {
  const src = v.poster || document.querySelector('meta[property="og:image"]')?.content;
  if (src) {
    try {
      const i = new Image();
      i.crossOrigin = 'anonymous';
      i.src = src;
      await Promise.race([i.decode(), new Promise((_, no) => setTimeout(no, 3000))]);
      cuadro = pintar(i, i.naturalWidth, i.naturalHeight);
    } catch (e) {}
  }
}
return JSON.stringify([[v.currentTime, v.duration, v.paused ? 1 : 0, r.x, r.y, r.width, r.height,
  window.innerWidth], cuadro]);
"#;

/// El video más largo de la página (el principal, no los de anuncios o vistas previas).
const VIDEO_JS: &str = "[...document.querySelectorAll('video')].filter(x => x.duration > 0)\
    .sort((a, b) => b.duration - a.duration)[0]";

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
    // Los de Google se llaman por su producto: mail.google.com → «Gmail».
    if base == "google" && n >= 3 {
        let productos = [
            ("mail", "Gmail"),
            ("drive", "Drive"),
            ("docs", "Docs"),
            ("classroom", "Classroom"),
            ("maps", "Maps"),
            ("calendar", "Calendar"),
            ("photos", "Fotos"),
            ("meet", "Meet"),
            ("translate", "Traductor"),
        ];
        if let Some((_, nombre)) = productos.iter().find(|(k, _)| *k == partes[0]) {
            return nombre.to_string();
        }
    }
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
        if let Ok(t) = glib::DateTime::now_local() {
            self.reloj
                .set_text(&t.format("%H:%M").map(|s| s.to_string()).unwrap_or_default());
            let dia = DIAS[(t.day_of_week() as usize).saturating_sub(1) % 7];
            let mes = MESES[(t.month() as usize).saturating_sub(1) % 12];
            self.fecha
                .set_text(&format!("{dia} {} de {mes}", t.day_of_month()));
            let saludo = match t.hour() {
                5..=11 => "Buenos días",
                12..=18 => "Buenas tardes",
                _ => "Buenas noches",
            };
            self.saludo.set_text(&format!("{saludo}, {}", nombre_persona()));
        }
        // Memoria: lo que gasta todo Vortex Web (sus procesos web y él mismo).
        let yo = std::process::id();
        let kb = sueno::memoria_procesos_web(yo) + sueno::pss_kb(yo);
        let total_kb = app.ram_mb * 1024;
        self.mem_valor.set_text(&descargas::tamano(kb * 1024));
        let mut sub = format!(
            "Todo Vortex Web, de {} que tiene la PC",
            descargas::tamano(total_kb * 1024)
        );
        let liberado = app.ahorrado_kb.get();
        if liberado > 50 * 1024 {
            sub.push_str(&format!(
                ". Dormir pestañas ya liberó {}",
                descargas::tamano(liberado * 1024)
            ));
        }
        self.mem_sub.set_text(&sub);
        if total_kb > 0 {
            self.mem_barra
                .set_fraction((kb as f64 / total_kb as f64).clamp(0.01, 1.0));
        }
        // Hoy.
        self.hoy[0].set_text(&dormidas.to_string());
        self.hoy[1].set_text(&if liberado > 0 {
            descargas::tamano(liberado * 1024)
        } else {
            "—".into()
        });
        let ds = app.descargas.borrow();
        let bajando: Vec<_> = ds
            .iter()
            .filter(|d| d.estado.get() == crate::descargas::Estado::Bajando)
            .collect();
        self.hoy[2].set_text(&match bajando.len() {
            0 if ds.is_empty() => "Ninguna".to_string(),
            0 => format!("{} listas", ds.len()),
            1 => "1 en curso".to_string(),
            n => format!("{n} en curso"),
        });
        if bajando.is_empty() {
            self.hoy_barra.set_visible(false);
        } else {
            let f = bajando.iter().map(|d| d.d.estimated_progress()).sum::<f64>() / bajando.len() as f64;
            self.hoy_barra.set_fraction(f);
            self.hoy_barra.set_visible(true);
        }
        let ajustes = app.ajustes.borrow();
        self.hoy[3].set_text(if !ajustes.bloquear {
            "Apagado"
        } else if app.filtro.borrow().is_some() {
            "Activo"
        } else {
            "Preparando"
        });
        drop(ajustes);
        self.hoy[4].set_text(if app.ligero() { "Prendido" } else { "Apagado" });
    }

    /// Vuelve a poner los sitios (al abrir la pestaña o al agregar o quitar uno).
    pub fn llenar_sitios(&self, v: &Rc<Ventana>) {
        while let Some(h) = self.sitios.first_child() {
            self.sitios.remove(&h);
        }
        let Some(app) = v.app.upgrade() else { return };
        let mut candidatos: Vec<String> = if v.privada {
            Vec::new()
        } else {
            v.motor
                .almacen
                .borrow()
                .mas_visitados(CUANTOS_SITIOS * 2)
                .unwrap_or_default()
                .into_iter()
                .map(|s| s.url)
                .collect()
        };
        candidatos.extend(DE_FABRICA.iter().map(|u| u.to_string()));
        let lista = app.ajustes.borrow().tus_sitios(&candidatos, CUANTOS_SITIOS);
        for url in lista {
            let nombre = nombre_sitio(&omnibox::dominio(&url));
            let caja = gtk::Box::new(gtk::Orientation::Vertical, 8);
            let b = gtk::Button::new();
            b.add_css_class("acceso");
            b.set_halign(gtk::Align::Center);
            b.set_tooltip_text(Some(&format!("{url}\nClic derecho para quitarlo")));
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
            // Clic derecho: quitarlo.
            let menu = gtk::Popover::new();
            menu.set_parent(&b);
            let quitar = gtk::Button::with_label("Quitar de tus sitios");
            quitar.add_css_class("secundario-btn");
            menu.set_child(Some(&quitar));
            let w = Rc::downgrade(v);
            let u = url.clone();
            let mw = menu.downgrade();
            quitar.connect_clicked(move |_| {
                if let Some(m) = mw.upgrade() {
                    m.popdown();
                }
                let Some(v) = w.upgrade() else { return };
                if let Some(app) = v.app.upgrade() {
                    app.ajustes.borrow_mut().quitar_sitio(&u);
                    app.guardar_ajustes();
                    rehacer_todas(&app);
                }
            });
            let clic = gtk::GestureClick::new();
            clic.set_button(3);
            let mw = menu.downgrade();
            clic.connect_pressed(move |_, _, _, _| {
                if let Some(m) = mw.upgrade() {
                    m.popup();
                }
            });
            b.add_controller(clic);
            caja.append(&b);
            let l = gtk::Label::new(Some(&nombre));
            l.add_css_class("acceso-nombre");
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            l.set_max_width_chars(11);
            caja.append(&l);
            self.sitios.append(&caja);
        }
        // «Agregar».
        let caja = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let b = gtk::MenuButton::new();
        b.add_css_class("acceso");
        b.add_css_class("agregar");
        b.set_halign(gtk::Align::Center);
        b.set_icon_name("list-add-symbolic");
        b.set_tooltip_text(Some("Agregar un sitio"));
        let pop = gtk::Popover::new();
        let pc = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let t = gtk::Label::new(Some("Agregar a tus sitios"));
        t.add_css_class("titulo-panel");
        t.set_xalign(0.0);
        let entrada = gtk::Entry::new();
        entrada.add_css_class("campo");
        entrada.set_placeholder_text(Some("Dirección, p. ej. classroom.google.com"));
        entrada.set_width_chars(30);
        let listo = gtk::Button::with_label("Agregar");
        listo.add_css_class("primario");
        listo.set_halign(gtk::Align::End);
        pc.append(&t);
        pc.append(&entrada);
        pc.append(&listo);
        pop.set_child(Some(&pc));
        b.set_popover(Some(&pop));
        let w = Rc::downgrade(v);
        let ew = entrada.downgrade();
        let pw = pop.downgrade();
        let agregar = Rc::new(move || {
            let (Some(v), Some(e)) = (w.upgrade(), ew.upgrade()) else {
                return;
            };
            let Some(app) = v.app.upgrade() else { return };
            let texto = e.text().trim().to_string();
            let buscador = app.ajustes.borrow().buscador();
            let url = if texto.contains(char::is_whitespace) {
                None
            } else {
                omnibox::interpretar(&texto, &buscador)
                    .filter(|u| !omnibox::dominio(u).is_empty() && !u.starts_with(&buscador.buscar("")))
            };
            let Some(url) = url else {
                e.add_css_class("error");
                return;
            };
            if let Some(p) = pw.upgrade() {
                p.popdown();
            }
            app.ajustes.borrow_mut().agregar_sitio(&url);
            app.guardar_ajustes();
            rehacer_todas(&app);
        });
        let a = agregar.clone();
        entrada.connect_activate(move |_| a());
        listo.connect_clicked(move |_| agregar());
        entrada.connect_changed(|e| e.remove_css_class("error"));
        caja.append(&b);
        let l = gtk::Label::new(Some("Agregar"));
        l.add_css_class("acceso-nombre");
        caja.append(&l);
        self.sitios.append(&caja);
    }

    /// Busca en las otras pestañas un video a medias y lo pone en «Seguir viendo».
    pub fn seguir_viendo(&self, v: &Rc<Ventana>) {
        let s = &self.seguir;
        let candidata = v
            .pestanas
            .borrow()
            .iter()
            .filter(|p| {
                v.con_video.borrow().contains(&p.id)
                    && p.vista.borrow().is_some()
                    && !pip::es_de(v, p)
                    && !v.es_activa(p)
            })
            .max_by_key(|p| p.ultimo_uso.get())
            .cloned();
        let Some(p) = candidata else {
            pintar_vacio(s);
            return;
        };
        let Some(vista) = p.vista.borrow().clone() else {
            pintar_vacio(s);
            return;
        };
        *s.pestana.borrow_mut() = Some(Rc::downgrade(&p));
        let titulo = s.titulo.downgrade();
        let sub = s.sub.downgrade();
        let botones = s.botones.downgrade();
        let mini = s.mini.downgrade();
        let icono = s.mini_icono.downgrade();
        let nombre = p.nombre();
        let sitio = nombre_sitio(&omnibox::dominio(&p.url.borrow()));
        let js = format!("const v = {VIDEO_JS};{SEGUIR_JS}");
        glib::MainContext::default().spawn_local(async move {
            let datos: Option<(Vec<f64>, String)> = vista
                .call_async_javascript_function_future(&js, None, Some(MUNDO), None)
                .await
                .ok()
                .and_then(|x| serde_json::from_str(&x.to_str()).ok());
            let (Some(titulo), Some(sub), Some(botones)) =
                (titulo.upgrade(), sub.upgrade(), botones.upgrade())
            else {
                return;
            };
            let Some((d, cuadro)) = datos.filter(|(d, _)| d.len() == 8) else {
                titulo.set_text("Nada a medias");
                sub.set_text(
                    "Cuando dejes un video a medias en otra pestaña, aquí lo retomas o lo pasas a imagen en imagen.",
                );
                botones.set_visible(false);
                return;
            };
            titulo.set_text(&nombre);
            sub.set_text(&format!(
                "{sitio} · {} de {}{}",
                tiempo(d[0]),
                tiempo(d[1]),
                if d[2] == 0.0 { " · sonando" } else { "" }
            ));
            botones.set_visible(true);
            // La miniatura: el cuadro donde va el video (si la página deja leerlo)…
            if let Some(t) = textura_de_data_url(&cuadro)
                && let (Some(mini), Some(icono)) = (mini.upgrade(), icono.upgrade())
            {
                mini.set_paintable(Some(&t));
                icono.set_visible(false);
                return;
            }
            // …o lo que se ve de la página, recortado al video.
            if let Ok(t) = vista
                .snapshot_future(webkit6::SnapshotRegion::Visible, webkit6::SnapshotOptions::NONE)
                .await
                && let (Some(mini), Some(icono)) = (mini.upgrade(), icono.upgrade())
            {
                let escala = if d[7] > 0.0 { t.width() as f64 / d[7] } else { 1.0 };
                let (tw, th) = (t.width() as f64, t.height() as f64);
                let x = (d[3] * escala).clamp(0.0, tw);
                let y = (d[4] * escala).clamp(0.0, th);
                let w = (d[5] * escala).min(tw - x);
                let h = (d[6] * escala).min(th - y);
                let (x, y, w, h) = if w > 40.0 && h > 30.0 { (x, y, w, h) } else { (0.0, 0.0, tw, th) };
                let snap = gtk::Snapshot::new();
                snap.append_texture(
                    &t,
                    &graphene::Rect::new(-x as f32, -y as f32, tw as f32, th as f32),
                );
                let recorte = snap.to_paintable(Some(&graphene::Size::new(w as f32, h as f32)));
                mini.set_paintable(recorte.as_ref());
                icono.set_visible(false);
            }
        });
    }
}

/// «data:image/jpeg;base64,…» → la imagen.
fn textura_de_data_url(url: &str) -> Option<gtk::gdk::Texture> {
    let b64 = url.strip_prefix("data:image/")?.split_once(";base64,")?.1;
    let bytes = glib::base64_decode(b64);
    if bytes.len() < 1000 {
        // Un cuadro negro o vacío pesa casi nada: mejor la captura.
        return None;
    }
    gtk::gdk::Texture::from_bytes(&glib::Bytes::from_owned(bytes)).ok()
}

fn pintar_vacio(s: &Seguir) {
    *s.pestana.borrow_mut() = None;
    s.titulo.set_text("Nada a medias");
    s.sub.set_text(
        "Cuando dejes un video a medias en otra pestaña, aquí lo retomas o lo pasas a imagen en imagen.",
    );
    s.botones.set_visible(false);
    s.mini.set_paintable(None::<&gtk::gdk::Paintable>);
    s.mini_icono.set_visible(true);
}

/// Vuelve a poner los sitios en todas las pestañas nuevas abiertas.
fn rehacer_todas(app: &Rc<App>) {
    let app = app.clone();
    glib::idle_add_local_once(move || {
        for v in app.ventanas_vivas() {
            v.rehacer_sitios();
        }
    });
}

//! Vortex Scanner (Ctrl+Shift+U y el menú): escanea la página que estás viendo y guarda en Descargas una
//! copia que se ve igual sin internet, con sus imágenes, estilos y fuentes, la captura de la página
//! completa y `diseno.md`, el resumen de su diseño para replicarla. El trabajo pesado (bajar y escribir)
//! va en otro hilo; aquí se lee la página y se muestra el panel.

use crate::paneles;
use crate::pip::MUNDO;
use crate::ventana::Ventana;
use gtk::{gio, glib, prelude::*};
use std::cell::Cell;
use std::rc::Rc;
use vortex_web::escaner::{self, Lectura};
use webkit6::prelude::*;

const LEER_JS: &str = include_str!("escaner.js");
/// Más grande que esto (en píxeles), la captura es solo de lo que se ve.
const MAX_CAPTURA: u64 = 50_000_000;

/// Lo que regresa el hilo que guarda.
struct Hecho {
    r: escaner::Resultado,
    colores: Vec<String>,
    tecnologias: Vec<String>,
    familias: Vec<String>,
}

pub fn abrir(v: &Rc<Ventana>) {
    let Some(vista) = v.activa().and_then(|p| p.vista.borrow().clone()) else {
        return;
    };
    let url = vista.uri().map(|u| u.to_string()).unwrap_or_default();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return;
    }
    let sitio = glib::Uri::parse(&url, glib::UriFlags::NONE)
        .ok()
        .and_then(|u| u.host())
        .map(|h| h.trim_start_matches("www.").to_string())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "pagina".into());

    let caja = gtk::Box::new(gtk::Orientation::Vertical, 10);
    caja.set_size_request(400, -1);
    caja.append(&paneles::titulo("Vortex Scanner"));
    caja.append(&paneles::nota(&format!(
        "Saca una copia de {sitio} que se ve sin internet y un resumen de su diseño (colores, letras, medidas y con qué está hecha) para replicarla. Se guarda en Descargas."
    )));
    let estado = paneles::nota("Leyendo la página…");
    caja.append(&estado);
    let barra = gtk::ProgressBar::new();
    barra.add_css_class("mini");
    caja.append(&barra);
    let resultados = gtk::Box::new(gtk::Orientation::Vertical, 10);
    resultados.set_visible(false);
    caja.append(&resultados);
    let pop = paneles::popover_en_barra(v, &caja);
    pop.popup();

    let trabajando = Rc::new(Cell::new(true));
    let t = trabajando.clone();
    let bw = barra.downgrade();
    glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
        match bw.upgrade() {
            Some(b) if t.get() => {
                b.pulse();
                glib::ControlFlow::Continue
            }
            _ => glib::ControlFlow::Break,
        }
    });

    let w = Rc::downgrade(v);
    let ew = estado.downgrade();
    let rw = resultados.downgrade();
    let bw = barra.downgrade();
    glib::MainContext::default().spawn_local(async move {
        let decir = |texto: &str| {
            if let Some(e) = ew.upgrade() {
                e.set_text(texto);
            }
        };
        let original = match vista.main_resource() {
            Some(r) => r
                .data_future()
                .await
                .ok()
                .map(|d| String::from_utf8_lossy(&d).into_owned()),
            None => None,
        };
        let json = match vista
            .call_async_javascript_function_future(LEER_JS, None, Some(MUNDO), None)
            .await
        {
            Ok(x) => x.to_str().to_string(),
            Err(e) => {
                trabajando.set(false);
                decir(&format!("No se pudo leer la página: {e}"));
                return;
            }
        };
        decir("Tomando la captura de la página completa…");
        // La medida para decidir si la captura es de toda la página.
        let (ancho, alto) = serde_json::from_str::<serde_json::Value>(&json)
            .ok()
            .map(|j| {
                let a = &j["analisis"];
                (a["ancho"].as_u64().unwrap_or(0), a["alto"].as_u64().unwrap_or(0))
            })
            .unwrap_or((0, 0));
        let region = if ancho * alto > 0 && ancho * alto <= MAX_CAPTURA {
            webkit6::SnapshotRegion::FullDocument
        } else {
            webkit6::SnapshotRegion::Visible
        };
        let captura = vista
            .snapshot_future(region, webkit6::SnapshotOptions::NONE)
            .await
            .ok()
            .map(|t| t.save_to_png_bytes().to_vec());
        decir("Bajando imágenes, estilos y fuentes…");
        let agente = WebViewExt::settings(&vista)
            .and_then(|s| s.user_agent())
            .map(|s| s.to_string())
            .unwrap_or_default();
        let fecha = glib::DateTime::now_local()
            .ok()
            .and_then(|d| d.format("%d/%m/%Y %H:%M").ok())
            .map(|s| s.to_string())
            .unwrap_or_default();
        let home = vortex_core::rutas::home();
        let descargas = vortex_web::descargas::carpeta(&home, &vortex_core::rutas::config());
        let (u, s) = (url.clone(), sitio.clone());
        let hecho = gio::spawn_blocking(move || -> Result<Hecho, String> {
            let lectura: Lectura = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&descargas).map_err(|e| e.to_string())?;
            let carpeta = vortex_web::descargas::destino_libre(&descargas, &format!("{s} - Vortex Scanner"));
            std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
            let r = escaner::guardar(
                &carpeta,
                &u,
                &lectura,
                original.as_deref(),
                captura.as_deref(),
                &agente,
                &fecha,
            )
            .map_err(|e| e.to_string())?;
            let a = &lectura.analisis;
            let mut colores: Vec<String> = Vec::new();
            for (c, _) in a.fondos.iter().take(6).chain(a.colores.iter().take(6)) {
                let h = escaner::color_hex(c);
                if h.starts_with('#') && !colores.contains(&h) {
                    colores.push(h);
                }
            }
            let familias = a
                .familias
                .iter()
                .filter_map(|(f, _)| f.split(',').next())
                .map(|f| f.trim().trim_matches(['"', '\'']).to_string())
                .filter(|f| !f.is_empty())
                .fold(Vec::new(), |mut v, f| {
                    if !v.contains(&f) {
                        v.push(f);
                    }
                    v
                });
            Ok(Hecho {
                r,
                colores,
                tecnologias: a.tecnologias.clone(),
                familias,
            })
        })
        .await;
        trabajando.set(false);
        if let Some(b) = bw.upgrade() {
            b.set_visible(false);
        }
        let hecho = match hecho {
            Ok(Ok(h)) => h,
            Ok(Err(e)) => {
                decir(&format!("No se pudo guardar: {e}"));
                return;
            }
            Err(_) => {
                decir("No se pudo guardar.");
                return;
            }
        };
        let (Some(v), Some(res)) = (w.upgrade(), rw.upgrade()) else {
            return;
        };
        let carpeta_nombre = hecho
            .r
            .carpeta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        decir(&format!(
            "Listo: {} archivos, {}{}. En Descargas, «{carpeta_nombre}».",
            hecho.r.archivos,
            vortex_web::descargas::tamano(hecho.r.bytes),
            if hecho.r.fallidos > 0 {
                format!(" ({} no se pudieron bajar)", hecho.r.fallidos)
            } else {
                String::new()
            }
        ));
        mostrar(&v, &res, &hecho);
    });
}

fn fila(titulo: &str, valor: &str) -> gtk::Box {
    let f = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let t = gtk::Label::new(Some(titulo));
    t.add_css_class("etq");
    t.set_xalign(0.0);
    let v = gtk::Label::new(Some(valor));
    v.set_xalign(0.0);
    v.set_wrap(true);
    v.set_max_width_chars(48);
    f.append(&t);
    f.append(&v);
    f
}

fn mostrar(v: &Rc<Ventana>, res: &gtk::Box, h: &Hecho) {
    res.set_visible(true);
    if !h.colores.is_empty() {
        let f = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let t = gtk::Label::new(Some("COLORES"));
        t.add_css_class("etq");
        t.set_xalign(0.0);
        f.append(&t);
        let muestras: String = h
            .colores
            .iter()
            .take(10)
            .map(|c| {
                let c7: String = c.chars().take(7).collect();
                format!("<span background=\"{c7}\" foreground=\"{c7}\">\u{2003}\u{2003}</span> ")
            })
            .collect();
        let l = gtk::Label::new(None);
        l.set_markup(&muestras);
        l.set_xalign(0.0);
        l.set_tooltip_text(Some(&h.colores.join("  ")));
        f.append(&l);
        res.append(&f);
    }
    if !h.familias.is_empty() {
        res.append(&fila(
            "LETRAS",
            &h.familias.iter().take(4).cloned().collect::<Vec<_>>().join(", "),
        ));
    }
    if !h.tecnologias.is_empty() {
        res.append(&fila("HECHA CON", &h.tecnologias.join(", ")));
    }
    if !h.r.medias.is_empty() {
        res.append(&fila(
            "DISEÑO ADAPTABLE",
            &format!("{} media queries", h.r.medias.len()),
        ));
    }
    let botones = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    botones.set_margin_top(4);
    let ver = gtk::Button::with_label("Ver la copia");
    ver.add_css_class("primario");
    let carpeta = gtk::Button::with_label("Abrir carpeta");
    carpeta.add_css_class("secundario-btn");
    let copiar = gtk::Button::with_label("Copiar resumen");
    copiar.add_css_class("secundario-btn");
    copiar.set_tooltip_text(Some(
        "El diseño en texto (diseno.md): para replicarla a mano o dárselo a una IA",
    ));
    botones.append(&ver);
    botones.append(&carpeta);
    botones.append(&copiar);
    res.append(&botones);

    let index = gio::File::for_path(h.r.carpeta.join("index.html"))
        .uri()
        .to_string();
    let w = Rc::downgrade(v);
    ver.connect_clicked(move |_| {
        if let Some(v) = w.upgrade() {
            v.agregar(&index, "", true, false, None);
        }
    });
    let dir = gio::File::for_path(&h.r.carpeta);
    let w = Rc::downgrade(v);
    carpeta.connect_clicked(move |_| {
        let win = w.upgrade().map(|v| v.win.clone());
        gtk::FileLauncher::new(Some(&dir)).launch(win.as_ref(), None::<&gio::Cancellable>, |_| {});
    });
    let resumen = h.r.resumen.clone();
    copiar.connect_clicked(move |b| {
        b.clipboard().set_text(&resumen);
        b.set_label("Copiado");
    });
}

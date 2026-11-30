//! Las descargas: van directo a Descargas sin preguntar (con un nombre que no pise nada), se ven en el
//! panel del botón con su avance, velocidad y tiempo, y avisan al terminar.

use crate::app::App;
use gtk::{gio, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;
use vortex_web::descargas as nucleo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Bajando,
    Lista,
    Fallo,
    Cancelada,
}

pub struct Descarga {
    pub d: webkit6::Download,
    pub nombre: RefCell<String>,
    pub destino: RefCell<Option<PathBuf>>,
    pub estado: Cell<Estado>,
    /// Para la velocidad: (momento, bytes) de la última muestra.
    muestra: Cell<(Instant, u64)>,
    velocidad: Cell<f64>,
}

impl Descarga {
    pub fn recibido(&self) -> u64 {
        self.d.received_data_length()
    }

    pub fn total(&self) -> u64 {
        self.d.response().map(|r| r.content_length()).unwrap_or(0)
    }

    pub fn fraccion(&self) -> f64 {
        match self.estado.get() {
            Estado::Lista => 1.0,
            _ => self.d.estimated_progress().clamp(0.0, 1.0),
        }
    }

    /// La línea de estado («62 % · 4,1 MB/s · 12 s», «Listo · 2,3 MB»…).
    pub fn texto(&self) -> String {
        match self.estado.get() {
            Estado::Bajando => nucleo::estado(self.recibido(), self.total(), self.velocidad.get()),
            Estado::Lista => format!("Listo · {}", nucleo::tamano(self.recibido())),
            Estado::Fallo => "No se pudo bajar".into(),
            Estado::Cancelada => "Cancelada".into(),
        }
    }

    fn medir(&self) {
        let (t0, b0) = self.muestra.get();
        let dt = t0.elapsed().as_secs_f64();
        if dt >= 0.8 {
            let b = self.recibido();
            let v = (b.saturating_sub(b0)) as f64 / dt;
            // Suavizada para que no brinque.
            let previa = self.velocidad.get();
            self.velocidad
                .set(if previa == 0.0 { v } else { previa * 0.6 + v * 0.4 });
            self.muestra.set((Instant::now(), b));
        }
    }
}

/// Una descarga nueva (de cualquier pestaña de cualquier cuenta).
pub fn empezar(app: &Rc<App>, d: &webkit6::Download) {
    let carpeta = nucleo::carpeta(&vortex_core::rutas::home(), &vortex_core::rutas::config());
    let desc = Rc::new(Descarga {
        d: d.clone(),
        nombre: RefCell::new("Descarga".into()),
        destino: RefCell::new(None),
        estado: Cell::new(Estado::Bajando),
        muestra: Cell::new((Instant::now(), 0)),
        velocidad: Cell::new(0.0),
    });
    let dd = desc.clone();
    d.connect_decide_destination(move |d, sugerido| {
        let _ = std::fs::create_dir_all(&carpeta);
        let destino = nucleo::destino_libre(&carpeta, sugerido);
        *dd.nombre.borrow_mut() = destino
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        d.set_destination(&destino.to_string_lossy());
        *dd.destino.borrow_mut() = Some(destino);
        true
    });
    let dd = Rc::downgrade(&desc);
    d.connect_received_data(move |_, _| {
        if let Some(d) = dd.upgrade() {
            d.medir();
        }
    });
    let w = Rc::downgrade(app);
    let dd = Rc::downgrade(&desc);
    d.connect_finished(move |_| {
        let (Some(app), Some(d)) = (w.upgrade(), dd.upgrade()) else {
            return;
        };
        if d.estado.get() == Estado::Bajando {
            d.estado.set(Estado::Lista);
            let n = gio::Notification::new("Descarga lista");
            n.set_body(Some(&d.nombre.borrow()));
            n.set_icon(&gio::ThemedIcon::new("folder-download-symbolic"));
            app.gtk.send_notification(None, &n);
        }
        refrescar(&app);
    });
    let dd = Rc::downgrade(&desc);
    d.connect_failed(move |_, e| {
        if let Some(d) = dd.upgrade() {
            // Cancelar también llega como fallo.
            if d.estado.get() == Estado::Bajando {
                d.estado
                    .set(if e.matches(webkit6::DownloadError::CancelledByUser) {
                        Estado::Cancelada
                    } else {
                        Estado::Fallo
                    });
            }
        }
    });
    app.descargas.borrow_mut().insert(0, desc);
    // El panel se abre solo en la ventana activa, como en Firefox y Brave.
    if let Some(v) = app.ventana_activa() {
        v.descargas_btn.popup();
    }
    refrescar(app);
    // Mientras haya algo bajando, el avance se pinta dos veces por segundo.
    let w = Rc::downgrade(app);
    glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
        let Some(app) = w.upgrade() else {
            return glib::ControlFlow::Break;
        };
        refrescar(&app);
        if app
            .descargas
            .borrow()
            .iter()
            .any(|d| d.estado.get() == Estado::Bajando)
        {
            glib::ControlFlow::Continue
        } else {
            glib::ControlFlow::Break
        }
    });
}

/// Repinta el avance en los botones y en los paneles abiertos de todas las ventanas.
pub fn refrescar(app: &Rc<App>) {
    let ds = app.descargas.borrow().clone();
    let activas: Vec<_> = ds.iter().filter(|d| d.estado.get() == Estado::Bajando).collect();
    let fraccion = if activas.is_empty() {
        None
    } else {
        Some(activas.iter().map(|d| d.fraccion()).sum::<f64>() / activas.len() as f64)
    };
    for v in app.ventanas_vivas() {
        v.pintar_descargas(fraccion, &ds);
    }
}

fn abrir(uri: &str) {
    let _ = gio::AppInfo::launch_default_for_uri(uri, None::<&gio::AppLaunchContext>);
}

/// Una fila del panel ya pintada: lo que cambia sin rehacerla (la barra y el texto).
pub type Fila = (Rc<Descarga>, Option<gtk::ProgressBar>, gtk::Label);

/// El contenido del panel de descargas. Se rehace solo cuando cambia la lista o el estado de alguna;
/// el avance se pinta sobre las mismas filas (así un clic no se pierde a media actualización).
pub fn panel(app: &Rc<App>, ds: &[Rc<Descarga>]) -> (gtk::Widget, Vec<Fila>) {
    let mut filas = Vec::new();
    let caja = gtk::Box::new(gtk::Orientation::Vertical, 6);
    caja.set_size_request(340, -1);
    let cabeza = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let t = gtk::Label::new(Some("Descargas"));
    t.add_css_class("titulo-panel");
    t.set_hexpand(true);
    t.set_xalign(0.0);
    cabeza.append(&t);
    let carpeta = gtk::Button::with_label("Abrir carpeta");
    carpeta.add_css_class("secundario-btn");
    carpeta.connect_clicked(|_| {
        let c = nucleo::carpeta(&vortex_core::rutas::home(), &vortex_core::rutas::config());
        let _ = std::fs::create_dir_all(&c);
        abrir(&gio::File::for_path(c).uri());
    });
    cabeza.append(&carpeta);
    caja.append(&cabeza);
    if ds.is_empty() {
        let l = gtk::Label::new(Some("Lo que bajes aparece aquí y se guarda en Descargas."));
        l.add_css_class("secundario");
        l.set_wrap(true);
        l.set_margin_top(8);
        l.set_margin_bottom(8);
        caja.append(&l);
        return (caja.upcast(), filas);
    }
    for d in ds.iter().take(8) {
        let fila = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        fila.set_margin_top(4);
        let nombre = d.nombre.borrow().clone();
        let tipo = gio::content_type_guess(Some(&nombre), None::<&[u8]>).0;
        let icono = gtk::Image::from_gicon(&gio::content_type_get_symbolic_icon(&tipo));
        icono.set_pixel_size(20);
        fila.append(&icono);
        let centro = gtk::Box::new(gtk::Orientation::Vertical, 3);
        centro.set_hexpand(true);
        let n = gtk::Label::new(Some(&nombre));
        n.set_xalign(0.0);
        n.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        n.set_max_width_chars(30);
        centro.append(&n);
        let barra = (d.estado.get() == Estado::Bajando).then(|| {
            let barra = gtk::ProgressBar::new();
            barra.add_css_class("mini");
            barra.set_fraction(d.fraccion());
            centro.append(&barra);
            barra
        });
        let s = gtk::Label::new(Some(&d.texto()));
        s.add_css_class("secundario");
        s.set_xalign(0.0);
        centro.append(&s);
        filas.push((d.clone(), barra, s));
        fila.append(&centro);
        match d.estado.get() {
            Estado::Bajando => {
                let b = gtk::Button::from_icon_name("process-stop-symbolic");
                b.add_css_class("icono");
                b.set_tooltip_text(Some("Cancelar"));
                let dd = d.clone();
                let w = Rc::downgrade(app);
                b.connect_clicked(move |_| {
                    dd.estado.set(Estado::Cancelada);
                    dd.d.cancel();
                    if let Some(app) = w.upgrade() {
                        refrescar(&app);
                    }
                });
                fila.append(&b);
            }
            Estado::Lista => {
                let b = gtk::Button::from_icon_name("folder-open-symbolic");
                b.add_css_class("icono");
                b.set_tooltip_text(Some("Abrir"));
                let destino = d.destino.borrow().clone();
                b.connect_clicked(move |_| {
                    if let Some(p) = &destino {
                        abrir(&gio::File::for_path(p).uri());
                    }
                });
                fila.append(&b);
            }
            _ => {}
        }
        caja.append(&fila);
    }
    let hechas = ds.iter().any(|d| d.estado.get() != Estado::Bajando);
    if hechas {
        let limpiar = gtk::Button::with_label("Quitar de la lista las terminadas");
        limpiar.add_css_class("secundario-btn");
        limpiar.set_margin_top(6);
        let w = Rc::downgrade(app);
        limpiar.connect_clicked(move |_| {
            if let Some(app) = w.upgrade() {
                app.descargas
                    .borrow_mut()
                    .retain(|d| d.estado.get() == Estado::Bajando);
                refrescar(&app);
            }
        });
        caja.append(&limpiar);
    }
    (caja.upcast(), filas)
}

//! Vortex Web: el navegador ligero de Vortexine's OS (GTK4 + WebKitGTK 6).
//!
//! Una sola instancia: abrir otra vez (o un enlace desde otra app) abre una pestaña en la ventana que ya
//! está, así todo comparte el mismo proceso de interfaz, de red y los mismos procesos web.

mod app;
mod claves;
mod codigo;
mod descargas;
mod error;
mod escaner;
mod estilo;
mod ligero;
mod nueva;
mod paneles;
mod pestana;
mod pip;
mod ventana;

use gtk::{gio, glib, prelude::*};

fn main() -> glib::ExitCode {
    // Que el menú contextual y los errores de WebKit salgan en español aunque el sistema no lo pida.
    glib::set_application_name("Vortex Web");
    glib::set_prgname(Some("vortex-web"));
    let gtk_app = gtk::Application::builder()
        .application_id("org.vortexine.Web")
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    gtk_app.connect_startup(|_| estilo::cargar());
    gtk_app.connect_activate(|a| {
        let app = app::App::obtener(a);
        match app.ventana_activa() {
            Some(v) => v.win.present(),
            None => {
                app.abrir_ventana(None, false, &[]);
            }
        }
    });
    gtk_app.connect_open(|a, archivos, _| {
        let app = app::App::obtener(a);
        let urls: Vec<String> = archivos.iter().map(|f| f.uri().to_string()).collect();
        match app.ventana_activa() {
            Some(v) => {
                for (i, u) in urls.iter().enumerate() {
                    // La primera, en la pestaña nueva vacía si es la que está abierta.
                    match v.activa().filter(|p| i == 0 && p.es_nueva() && p.app.is_none()) {
                        Some(_) => v.abrir_en_activa(u),
                        None => {
                            v.agregar(u, "", i == 0, false, None);
                        }
                    }
                }
                v.win.present();
            }
            None => {
                app.abrir_ventana(None, false, &urls);
            }
        }
    });
    gtk_app.run()
}

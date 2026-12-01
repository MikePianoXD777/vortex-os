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
    // Con NVIDIA, GTK dibuja con GL: con Vulkan copia cada cuadro de la página por el procesador (ver
    // vortex_web::graficos). Sin tocar el entorno de este proceso: se vuelve a arrancar ya con la variable.
    let elegido = std::env::var("GSK_RENDERER").ok();
    if let Some(r) =
        vortex_web::graficos::renderizador(vortex_web::graficos::hay_nvidia(), elegido.as_deref())
        && let Ok(yo) = std::env::current_exe()
    {
        use std::os::unix::process::CommandExt;
        let error = std::process::Command::new(yo)
            .args(std::env::args_os().skip(1))
            .env("GSK_RENDERER", r)
            .exec();
        eprintln!("vortex-web: no pude volver a arrancar con GSK_RENDERER={r}: {error}");
    }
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

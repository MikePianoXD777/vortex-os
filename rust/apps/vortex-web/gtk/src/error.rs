//! La página que sale cuando un sitio no abre (sin internet, dirección mal escrita, el sitio caído), en
//! español y con el diseño de la app en vez de la línea en inglés de WebKit.

use gtk::{gio, glib};
use webkit6::prelude::*;

/// Conecta la página de error a `vista`; `al_fallar` recibe la dirección que no abrió (para no guardarla
/// en el historial).
pub fn conectar(vista: &webkit6::WebView, al_fallar: impl Fn(&str) + 'static) {
    vista.connect_load_failed(move |vw, _, uri, error| {
        // Lo que no es un error de verdad: la carga se cortó (otra dirección, Esc) o se volvió descarga.
        if error.matches(webkit6::NetworkError::Cancelled) || error.kind::<webkit6::PolicyError>().is_some() {
            return false;
        }
        al_fallar(uri);
        vw.load_alternate_html(&pagina(uri, error), uri, Some(uri));
        true
    });
}

/// (título, explicación) según el error.
fn motivo(error: &glib::Error) -> (&'static str, &'static str) {
    let texto = error.message().to_lowercase();
    if error.matches(gio::ResolverError::NotFound)
        || error.matches(gio::ResolverError::TemporaryFailure)
        || texto.contains("resolve")
    {
        (
            "No se encontró el sitio",
            "Revisa que la dirección esté bien escrita y que tengas internet.",
        )
    } else if error.matches(gio::IOErrorEnum::ConnectionRefused) || texto.contains("refused") {
        (
            "El sitio no quiso conectar",
            "El servidor está apagado o no acepta conexiones ahora. Prueba en un momento.",
        )
    } else if error.matches(gio::IOErrorEnum::TimedOut)
        || texto.contains("timed out")
        || texto.contains("timeout")
    {
        (
            "El sitio tardó demasiado",
            "No respondió a tiempo. Puede ser tu conexión o el sitio; prueba otra vez.",
        )
    } else if error.matches(gio::IOErrorEnum::NetworkUnreachable)
        || error.matches(gio::IOErrorEnum::HostUnreachable)
    {
        (
            "Sin conexión a internet",
            "Revisa el wifi o el cable y vuelve a intentar.",
        )
    } else {
        (
            "No se pudo abrir esta página",
            "Algo falló al cargarla. Vuelve a intentar en un momento.",
        )
    }
}

fn escapar(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn pagina(uri: &str, error: &glib::Error) -> String {
    let (titulo, texto) = motivo(error);
    let sitio = glib::Uri::parse(uri, glib::UriFlags::NONE)
        .ok()
        .and_then(|u| u.host())
        .map(|h| h.to_string())
        .unwrap_or_else(|| uri.to_string());
    include_str!("error.html")
        .replace("{titulo}", titulo)
        .replace("{texto}", texto)
        .replace("{sitio}", &escapar(&sitio))
        .replace("{detalle}", &escapar(error.message()))
}

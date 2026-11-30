//! Los colores y el CSS de la ventana. Salen de la paleta de Vortexine (la de Ajustes: de fábrica negro,
//! blanco y grises); si cambias el tema, la ventana cambia sola en unos segundos. Todo de color sólido:
//! nada de blur ni transparencias.

use std::cell::RefCell;
use vortex_core::paleta::{self, Paleta, Vigia};

thread_local! {
    static PROVEEDOR: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
    static VIGIA: RefCell<Option<Vigia>> = const { RefCell::new(None) };
}

fn c<'a>(p: &'a Paleta, k: &str) -> &'a str {
    p.get(k).map(String::as_str).unwrap_or("#000000")
}

/// El CSS de la ventana con la paleta `p`.
pub fn css(p: &Paleta) -> String {
    let fondo = c(p, "fondo");
    let texto = c(p, "texto");
    let suave = c(p, "suave");
    let tenue = c(p, "tenue");
    let tarjeta = c(p, "tarjeta");
    let tarjeta_hover = c(p, "tarjetaHover");
    let campo = c(p, "campo");
    let borde = c(p, "borde");
    let borde_campo = c(p, "bordeCampo");
    let borde_hover = c(p, "bordeHover");
    let realce = c(p, "realceFuerte");
    let peligro = c(p, "peligro");
    let dormida = paleta::mezclar(tenue, fondo, 0.45);
    let apagado = paleta::mezclar(borde, fondo, 0.2);
    format!(
        r#"
window.vortex-web, window.vortex-web .fondo {{ background: {fondo}; color: {texto}; }}
window.vortex-web {{ font-feature-settings: "tnum"; }}
.tira {{ background: {fondo}; padding: 7px 8px 0 8px; min-height: 40px; }}
.apps {{ padding-right: 8px; margin-right: 4px; border-right: 1px solid {borde}; }}
.pestana {{ background: transparent; border-radius: 10px; padding: 0 4px 0 10px; min-height: 32px;
           color: {tenue}; transition: background 140ms ease-out, color 140ms ease-out; }}
.pestana:hover {{ background: {tarjeta}; color: {suave}; }}
.pestana.activa {{ background: {tarjeta_hover}; color: {texto}; }}
.pestana.dormida {{ color: {dormida}; }}
.pestana.dormida image.favicon {{ opacity: 0.45; }}
.pestana button.cerrar {{ min-width: 22px; min-height: 22px; padding: 0; border-radius: 7px;
           background: transparent; border: none; box-shadow: none; color: {tenue}; opacity: 0;
           transition: opacity 120ms ease-out; }}
.pestana:hover button.cerrar, .pestana.activa button.cerrar {{ opacity: 1; }}
.pestana button.cerrar:hover {{ background: {borde}; color: {texto}; }}
.pestana .suena {{ color: {texto}; }}
button.app-fijada {{ min-width: 32px; min-height: 32px; padding: 0; border-radius: 10px; background: {tarjeta};
           border: none; box-shadow: none; color: {texto}; transition: background 140ms ease-out; }}
button.app-fijada:hover {{ background: {tarjeta_hover}; }}
button.app-fijada.activa {{ background: {realce}; box-shadow: inset 0 -2px {texto}; }}
.punto {{ background: {texto}; border-radius: 99px; min-width: 7px; min-height: 7px; margin: 5px; }}
.letra {{ font-weight: 700; font-size: 13px; }}
.herramientas {{ background: {fondo}; padding: 7px 10px 7px 10px; border-bottom: 1px solid {borde}; }}
button.icono {{ background: transparent; border: none; box-shadow: none; border-radius: 10px; min-width: 34px;
           min-height: 34px; padding: 0; color: {texto}; transition: background 120ms ease-out; }}
button.icono:hover {{ background: {tarjeta}; }}
button.icono:active {{ background: {tarjeta_hover}; }}
button.icono:disabled {{ color: {apagado}; }}
button.icono.apagado {{ color: {tenue}; }}
menubutton.icono > button {{ background: transparent; border: none; box-shadow: none; border-radius: 10px;
           min-width: 34px; min-height: 34px; padding: 0; color: {texto}; }}
menubutton.icono > button:hover, menubutton.icono > button:checked {{ background: {tarjeta}; }}
entry.barra {{ background: {campo}; border: 1px solid {borde}; border-radius: 12px; min-height: 36px;
           padding: 0 12px; color: {texto}; caret-color: {texto}; box-shadow: none; outline: none; }}
entry.barra:focus-within {{ border-color: {borde_hover}; background: {tarjeta}; }}
entry.barra image {{ color: {tenue}; }}
entry.barra selection {{ background: {realce}; color: {texto}; }}
progressbar.progreso trough {{ min-height: 2px; background: transparent; border: none; box-shadow: none; }}
progressbar.progreso progress {{ min-height: 2px; background: {texto}; border-radius: 2px; border: none; }}
progressbar.mini trough {{ min-height: 2px; background: {borde}; border-radius: 2px; border: none; }}
progressbar.mini progress {{ min-height: 2px; background: {texto}; border-radius: 2px; border: none; }}
menubutton.chip > button {{ border: 1px solid {borde_campo}; border-radius: 999px; padding: 2px 10px 2px 3px;
           background: transparent; box-shadow: none; min-height: 26px; color: {texto}; }}
menubutton.chip > button:hover {{ background: {tarjeta}; }}
.monograma {{ background: {texto}; color: {fondo}; border-radius: 999px; min-width: 24px; min-height: 24px;
           font-weight: 700; font-size: 11px; }}
.monograma.privada {{ background: {tarjeta_hover}; color: {texto}; }}
popover > contents {{ background: {tarjeta}; border: 1px solid {borde}; border-radius: 14px; padding: 8px;
           color: {texto}; box-shadow: none; }}
popover > arrow {{ background: {tarjeta}; border: 1px solid {borde}; }}
popover.menu > contents {{ padding: 6px; }}
popover.menu modelbutton {{ border-radius: 8px; min-height: 32px; padding: 0 10px; color: {texto}; }}
popover.menu modelbutton:hover {{ background: {tarjeta_hover}; }}
popover.menu separator {{ background: {borde}; margin: 4px 6px; }}
popover.sugerencias > contents {{ padding: 6px; }}
list.lista, list.lista row {{ background: transparent; color: {texto}; }}
list.lista row {{ border-radius: 10px; padding: 7px 10px; }}
list.lista row:hover {{ background: {tarjeta_hover}; }}
list.lista row:selected {{ background: {realce}; }}
.titulo-panel {{ font-weight: 700; font-size: 15px; }}
.secundario, .url {{ color: {tenue}; font-size: 12px; }}
.nueva {{ background: {fondo}; }}
.reloj {{ font-size: 72px; font-weight: 300; letter-spacing: -2px; color: {texto}; }}
.fecha {{ color: {tenue}; font-size: 14px; }}
entry.buscar-grande {{ min-height: 46px; border-radius: 15px; font-size: 15px; padding: 0 16px; background: {campo};
           border: 1px solid {borde_campo}; color: {texto}; box-shadow: none; }}
entry.buscar-grande:focus-within {{ border-color: {borde_hover}; }}
button.acceso {{ background: {tarjeta}; border: 1px solid {borde}; border-radius: 16px; min-width: 58px;
           min-height: 58px; padding: 0; box-shadow: none; color: {texto}; transition: background 140ms ease-out, border-color 140ms ease-out; }}
button.acceso:hover {{ background: {tarjeta_hover}; border-color: {borde_hover}; }}
.acceso-letra {{ font-size: 21px; font-weight: 700; }}
.acceso-nombre {{ color: {suave}; font-size: 12px; }}
.estadisticas {{ color: {tenue}; font-size: 12px; }}
.importar {{ background: {tarjeta}; border: 1px solid {borde}; border-radius: 14px; padding: 10px 14px; }}
.aviso-permiso {{ background: {tarjeta}; border-bottom: 1px solid {borde}; padding: 8px 12px; }}
.barra-buscar {{ background: {tarjeta}; border-top: 1px solid {borde}; padding: 6px 10px; }}
button.primario {{ background: {texto}; color: {fondo}; border-radius: 10px; border: none; box-shadow: none;
           padding: 4px 14px; font-weight: 600; }}
button.primario:hover {{ background: {suave}; }}
button.secundario-btn {{ background: {tarjeta_hover}; color: {texto}; border-radius: 10px; border: none; box-shadow: none;
           padding: 4px 14px; }}
button.secundario-btn:hover {{ background: {borde}; }}
button.peligro-btn {{ color: {peligro}; }}
.dormida-aviso {{ color: {tenue}; }}
window.pip {{ background: #000; }}
.pip-barra {{ background: linear-gradient(to bottom, alpha(#000, 0.85), alpha(#000, 0)); padding: 6px 6px 18px 6px; }}
.pip-titulo {{ color: #f2f2f2; font-size: 12px; font-weight: 600; margin: 0 6px; }}
button.pip-boton {{ background: alpha(#000, 0.55); color: #f2f2f2; border-radius: 999px; border: none; box-shadow: none;
           min-width: 30px; min-height: 30px; padding: 0; }}
button.pip-boton:hover {{ background: alpha(#fff, 0.18); }}
.pip-aviso-icono {{ color: {tenue}; }}
entry.campo {{ background: {campo}; border: 1px solid {borde}; border-radius: 10px; color: {texto}; box-shadow: none; min-height: 32px; }}
scrolledwindow undershoot, scrolledwindow overshoot {{ background: none; }}
"#
    )
}

/// Pone el CSS en la pantalla y empieza a vigilar la paleta.
pub fn cargar() {
    let Some(pantalla) = gtk::gdk::Display::default() else {
        return;
    };
    // Los controles que no pintamos nosotros (barras de desplazamiento, menús) en su variante oscura.
    // Y los íconos de Adwaita (vienen con GTK): el tema del sistema (Breeze, Papirus…) no siempre trae
    // los simbólicos que usa la ventana y saldrían rotos.
    if let Some(s) = gtk::Settings::default() {
        s.set_gtk_interface_color_scheme(gtk::InterfaceColorScheme::Dark);
        s.set_gtk_icon_theme_name(Some("Adwaita"));
    }
    let vigia = Vigia::de_matugen();
    let proveedor = gtk::CssProvider::new();
    proveedor.load_from_string(&css(vigia.actual()));
    gtk::style_context_add_provider_for_display(
        &pantalla,
        &proveedor,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    PROVEEDOR.with(|p| *p.borrow_mut() = Some(proveedor));
    VIGIA.with(|v| *v.borrow_mut() = Some(vigia));
    gtk::glib::timeout_add_seconds_local(3, || {
        let nueva = VIGIA.with(|v| v.borrow_mut().as_mut().and_then(|v| v.revisar().cloned()));
        if let Some(p) = nueva {
            PROVEEDOR.with(|pr| {
                if let Some(pr) = pr.borrow().as_ref() {
                    pr.load_from_string(&css(&p));
                }
            });
        }
        gtk::glib::ControlFlow::Continue
    });
}

/// Un color de la paleta actual (para los textos con atributos de Pango).
pub fn color(clave: &str) -> String {
    VIGIA.with(|v| {
        v.borrow()
            .as_ref()
            .and_then(|v| v.actual().get(clave).cloned())
            .unwrap_or_else(|| "#8a8a8a".into())
    })
}

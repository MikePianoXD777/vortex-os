//! `apptheme.py`: pone los colores del shell en las demás apps (kitty, GTK, Qt, VS Code…). Cada app del catálogo
//! (`assets/matugen/apps/ID/app.json`) dice qué plantillas pinta matugen y cómo se conectan con su configuración: una
//! línea entre marcas, valores de un .ini o de un JSON, o gsettings. Todo se anota en apps-state.json para poder
//! dejar los archivos como estaban.
//!
//! Escribe el mismo JSON, los mismos archivos y el mismo estado que el de Python: quien actualiza sigue donde iba.
//! Las expresiones regulares de app.json son las de Rust (sin «mirar adelante o atrás»; las de fábrica no lo usan).

mod archivos;
mod catalogo;
mod contexto;
mod integrar;
mod motor;

use std::fmt;
use std::path::Path;
use vortex_core::json::{J, dumps, obj, v};

/// Lo que puede fallar: algo de la app (el mensaje va tal cual) o del sistema.
#[derive(Debug)]
pub enum Fallo {
    App(String),
    Sistema { error: std::io::Error, ruta: String },
}

type Resultado<T> = Result<T, Fallo>;

fn app<T>(mensaje: impl Into<String>) -> Resultado<T> {
    Err(Fallo::App(mensaje.into()))
}

/// El texto de un error del sistema sin el «(os error N)» de Rust.
fn motivo(e: &std::io::Error) -> String {
    let t = e.to_string();
    match t.find(" (os error ") {
        Some(i) => t[..i].to_string(),
        None => t,
    }
}

impl Fallo {
    fn en(ruta: &Path) -> impl FnOnce(std::io::Error) -> Fallo {
        let ruta = ruta.to_string_lossy().into_owned();
        move |error| Fallo::Sistema { error, ruta }
    }
}

/// Como `str(exc)` de Python: «[Errno 13] Permission denied: '/ruta'».
impl fmt::Display for Fallo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::App(t) => f.write_str(t),
            Self::Sistema { error, ruta } => match error.raw_os_error() {
                Some(n) => write!(f, "[Errno {n}] {}: '{ruta}'", motivo(error)),
                None => write!(f, "{error}: '{ruta}'"),
            },
        }
    }
}

const USO: &str = "usage: apptheme [-h] {list,apply,undo,customize,reset} ...";
const USO_APPLY: &str =
    "usage: apptheme apply [-h] [--enabled ENABLED] [--mode {dark,light}] [--force] [--only ONLY]
                      [--sync-color-scheme]";

fn mal_uso(uso: &str, motivo: &str) -> i32 {
    eprintln!("{uso}\napptheme: error: {motivo}");
    2
}

/// Las opciones de «apply».
#[derive(Default)]
struct Pedido {
    /// Las apps que se piden, en vez de las de los ajustes.
    activas: Option<Vec<String>>,
    modo: Option<String>,
    forzar: bool,
    /// Solo estas; las demás se quedan como están.
    solo: Option<Vec<String>>,
    esquema_de_color: bool,
}

fn leer_pedido(args: &[String]) -> Result<Pedido, String> {
    let lista = |t: &str| t.split(',').map(String::from).collect::<Vec<_>>();
    let mut p = Pedido::default();
    let mut i = args.iter();
    while let Some(a) = i.next() {
        let (nombre, pegado) = match a.split_once('=') {
            Some((n, x)) if n.starts_with("--") => (n, Some(x.to_string())),
            _ => (a.as_str(), None),
        };
        match nombre {
            "--force" => p.forzar = true,
            "--sync-color-scheme" => p.esquema_de_color = true,
            "--enabled" | "--mode" | "--only" => {
                let Some(valor) = pegado.or_else(|| i.next().cloned()) else {
                    return Err(format!("argument {nombre}: expected one argument"));
                };
                match nombre {
                    "--enabled" => {
                        p.activas = Some(lista(&valor).into_iter().filter(|x| !x.is_empty()).collect());
                    }
                    "--only" => p.solo = (!valor.is_empty()).then(|| lista(&valor)),
                    _ if valor == "dark" || valor == "light" => p.modo = Some(valor),
                    _ => {
                        return Err(format!(
                            "argument --mode: invalid choice: '{valor}' (choose from dark, light)"
                        ));
                    }
                }
            }
            _ => return Err(format!("unrecognized arguments: {a}")),
        }
    }
    Ok(p)
}

pub fn orden(src: &Path, args: &[String]) -> i32 {
    let Some((que, resto)) = args.split_first() else {
        return mal_uso(USO, "the following arguments are required: cmd");
    };
    let cx = contexto::Contexto::nuevo(src);
    let resultado = match (que.as_str(), resto) {
        ("-h" | "--help", _) => {
            println!("{USO}");
            return 0;
        }
        ("list", []) => motor::listar(&cx),
        ("apply", _) => match leer_pedido(resto) {
            Ok(p) => motor::aplicar(&cx, &p),
            Err(e) => return mal_uso(USO_APPLY, &e),
        },
        ("undo", [_, ..]) => motor::deshacer(&cx, resto),
        ("customize", [id]) => motor::personalizar(&cx, id),
        ("reset", [id]) => motor::restaurar(&cx, id),
        ("undo" | "customize" | "reset", []) => {
            return mal_uso(USO, "the following arguments are required: id");
        }
        ("list" | "customize" | "reset", _) => return mal_uso(USO, "unrecognized arguments"),
        _ => return mal_uso(USO, &format!("argument cmd: invalid choice: '{que}'")),
    };
    let salida = resultado.unwrap_or_else(|e| match &e {
        Fallo::App(t) => obj([("ok", v(false)), ("error", v(t.clone()))]),
        Fallo::Sistema { error, .. } => {
            let tipo = match error.kind() {
                std::io::ErrorKind::NotFound => "FileNotFoundError",
                std::io::ErrorKind::PermissionDenied => "PermissionError",
                _ => "OSError",
            };
            obj([
                ("ok", v(false)),
                ("error", v("internal")),
                ("detail", v(format!("{tipo}: {e}"))),
            ])
        }
    });
    crate::decir(&(dumps(&salida, None) + "\n"));
    i32::from(!salida.get("ok").is_none_or(J::verdad))
}

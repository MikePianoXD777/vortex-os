//! `theme_sorter.py`: los temas del panel de Ajustes en orden (los tuyos, Matugen, los neutros y los de color, por tono
//! y luz) con un separador entre grupos. Lo que cuesta calcular de cada tema queda en una caché.

use crate::decir;
use sha1::{Digest, Sha1};
use std::path::Path;
use vortex_core::json::{J, cargar, dumps, obj, ordenado, solo_ascii, v};

const ACENTOS: [&str; 10] = [
    "blue", "red", "green", "peach", "mauve", "teal", "sapphire", "pink", "yellow", "maroon",
];
const FONDOS: [&str; 3] = ["base", "mantle", "crust"];
const SATURACION_MINIMA: f64 = 0.12;
const NEUTRO: i64 = -1;

/// `#rrggbb` → (r, g, b) de 0 a 1.
fn rgb(color: Option<&J>) -> Option<(f64, f64, f64)> {
    let h = color?.texto()?.trim_start_matches('#');
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).map(|x| f64::from(x) / 255.0);
    Some((c(0).ok()?, c(2).ok()?, c(4).ok()?))
}

fn hsl((r, g, b): (f64, f64, f64)) -> (f64, f64, f64) {
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if mx == mn {
        return (0.0, 0.0, l);
    }
    let d = mx - mn;
    let s = if l > 0.5 {
        d / (2.0 - mx - mn)
    } else {
        d / (mx + mn)
    };
    let h = if mx == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    ((h * 60.0).rem_euclid(360.0), s, l)
}

/// El grupo de un tono: 0 rojo, 1 naranja, 2 amarillo, 3 verde, 4 cian, 5 azul, 6 morado, 7 rosa.
fn grupo(tono: Option<f64>) -> i64 {
    match tono {
        None => NEUTRO,
        Some(t) if t < 15.0 => 0,
        Some(t) if t < 45.0 => 1,
        Some(t) if t < 70.0 => 2,
        Some(t) if t < 160.0 => 3,
        Some(t) if t < 200.0 => 4,
        Some(t) if t < 255.0 => 5,
        Some(t) if t < 290.0 => 6,
        Some(t) if t < 345.0 => 7,
        Some(t) if t < 360.0 => 0,
        Some(_) => NEUTRO,
    }
}

fn tono_principal(colores: &J, de_color: bool) -> Option<f64> {
    if !de_color {
        let fondos: Vec<(f64, f64, f64)> = FONDOS
            .iter()
            .filter_map(|k| rgb(colores.get(k)))
            .map(hsl)
            .collect();
        let n = fondos.len() as f64;
        let (sat, luz) = if fondos.is_empty() {
            (0.0, 0.5)
        } else {
            (
                fondos.iter().map(|c| c.1).sum::<f64>() / n,
                fondos.iter().map(|c| c.2).sum::<f64>() / n,
            )
        };
        if sat < 0.22 || !(0.12..=0.88).contains(&luz) {
            return None;
        }
    }
    let (mut x, mut y, mut hubo) = (0.0, 0.0, false);
    for k in FONDOS.iter().chain(&ACENTOS) {
        let Some((h, s, _)) = rgb(colores.get(k)).map(hsl) else {
            continue;
        };
        if s < SATURACION_MINIMA {
            continue;
        }
        let mut peso = s;
        if FONDOS.contains(k) {
            peso *= 3.0;
        } else if de_color {
            peso *= 1.5;
        }
        let a = h.to_radians();
        x += a.cos() * peso;
        y += a.sin() * peso;
        hubo = true;
    }
    if !hubo || (x.abs() < 1e-6 && y.abs() < 1e-6) {
        return None;
    }
    Some(y.atan2(x).to_degrees().rem_euclid(360.0))
}

fn clasificar(colores: &J, de_color: bool) -> J {
    let luz = FONDOS
        .iter()
        .find_map(|k| rgb(colores.get(k)))
        .map_or(0.5, |c| hsl(c).2);
    let tono = tono_principal(colores, de_color);
    obj([
        ("lightness", v(luz)),
        ("lightness_group", v(if luz < 0.5 { "dark" } else { "light" })),
        ("hue_bucket", v(grupo(tono))),
        ("hue_angle", v(tono.unwrap_or(-1.0))),
    ])
}

fn numero(j: &J, clave: &str, defecto: f64) -> f64 {
    match j.get(clave) {
        Some(J::V(x)) => x.as_f64().unwrap_or(defecto),
        _ => defecto,
    }
}

/// Un tema con su lugar en la lista.
struct Tema {
    orden: (i64, i64, f64, f64, String),
    grupo: String,
    datos: J,
}

fn leer_carpeta(dir: &Path, categoria: &str, tuyos: bool, cache: &mut J, salida: &mut Vec<Tema>) {
    let Ok(archivos) = std::fs::read_dir(dir) else {
        return;
    };
    for a in archivos.flatten() {
        let archivo = a.file_name().to_string_lossy().into_owned();
        if !archivo.ends_with(".json") {
            continue;
        }
        let Ok(crudo) = std::fs::read(a.path()) else {
            continue;
        };
        let texto = String::from_utf8_lossy(&crudo);
        let Some(mut datos @ J::Obj(_)) = cargar(texto.trim_start_matches('\u{feff}')) else {
            continue;
        };
        datos.poner("category", v(categoria));
        if tuyos {
            datos.poner("isCustom", v(true));
        }
        let huella: String = Sha1::digest(&crudo).iter().map(|b| format!("{b:02x}")).collect();
        let clave = format!("{categoria}_{archivo}");
        let guardado = cache
            .get(&clave)
            .filter(|c| c.get("fingerprint").and_then(J::texto) == Some(&huella))
            .cloned();
        let info = guardado.unwrap_or_else(|| {
            let colores = datos.get("colors").cloned().unwrap_or(J::Obj(Vec::new()));
            let mut i = clasificar(&colores, datos.get("isColorFocused").is_some_and(J::verdad));
            i.poner("fingerprint", v(huella));
            cache.poner(&clave, i.clone());
            i
        });
        let nombre = datos.get("name").and_then(J::texto).unwrap_or("").to_lowercase();
        let (orden, grupo) = if nombre == "matugen" {
            ((1, 0, 0.0, 0.0, nombre), "matugen".into())
        } else if datos.get("isCustom").is_some_and(J::verdad) {
            ((0, 0, 0.0, 0.0, nombre), "user".into())
        } else {
            let luz = numero(&info, "lightness", 0.5);
            let tipo = info
                .get("lightness_group")
                .and_then(J::texto)
                .unwrap_or("dark")
                .to_string();
            let claro = i64::from(tipo != "dark");
            let tono = numero(&info, "hue_bucket", -1.0) as i64;
            if tono == NEUTRO {
                ((2 + claro, 0, luz, 0.0, nombre), format!("neutral_{tipo}"))
            } else {
                let angulo = numero(&info, "hue_angle", -1.0);
                (
                    (4 + claro, tono, luz, angulo, nombre),
                    format!("colorful_{tipo}_{tono}"),
                )
            }
        };
        salida.push(Tema { orden, grupo, datos });
    }
}

fn guardar_cache(ruta: &Path, cache: &J) -> std::io::Result<()> {
    if let Some(d) = ruta.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut tmp = ruta.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, solo_ascii(&dumps(&ordenado(cache), Some(2))))?;
    std::fs::rename(&tmp, ruta)
}

pub fn ordenar(sistema: &Path, tuyos: &Path, ruta_cache: &Path) -> J {
    let mut cache = std::fs::read_to_string(ruta_cache)
        .ok()
        .and_then(|t| cargar(&t))
        .filter(|j| j.objeto().is_some())
        .unwrap_or(J::Obj(Vec::new()));
    let antes = cache.clone();
    let mut temas = Vec::new();
    leer_carpeta(sistema, "system", false, &mut cache, &mut temas);
    leer_carpeta(tuyos, "user", true, &mut cache, &mut temas);
    if cache != antes
        && let Err(e) = guardar_cache(ruta_cache, &cache)
    {
        eprintln!("temas: {}: {e}", ruta_cache.display());
    }
    temas.sort_by(|a, b| {
        let (a, b) = (&a.orden, &b.orden);
        (a.0, a.1)
            .cmp(&(b.0, b.1))
            .then(a.2.total_cmp(&b.2))
            .then(a.3.total_cmp(&b.3))
            .then(a.4.cmp(&b.4))
    });
    let separador = || obj([("isDivider", v(true))]);
    let mut salida = Vec::new();
    let mut anterior: Option<String> = None;
    for t in temas {
        let nuevo_grupo = match &anterior {
            Some(g) => *g != t.grupo,
            None => t.grupo != "user",
        };
        if nuevo_grupo {
            salida.push(separador());
        }
        salida.push(t.datos);
        anterior = Some(t.grupo);
    }
    J::Lista(salida)
}

pub fn orden(args: &[String]) -> i32 {
    let arg = |i: usize, defecto: &str| args.get(i).cloned().unwrap_or_else(|| defecto.into());
    let (sistema, tuyos, cache) = (arg(0, ""), arg(1, ""), arg(2, "theme_sort_cache.json"));
    let salida = ordenar(Path::new(&sistema), Path::new(&tuyos), Path::new(&cache));
    decir(&(solo_ascii(&dumps(&salida, None)) + "\n"));
    0
}

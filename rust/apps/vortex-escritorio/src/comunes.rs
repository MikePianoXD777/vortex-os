//! Lo que se queda en todos los escritorios (Mike, 02/12/2026: «arregla que tus configs de sensibilidad o
//! monitor se queden en todos los escritorios»): la sensibilidad y la aceleración del mouse, y los monitores
//! (resolución, Hz, acomodo, escala y cuál es el principal).
//!
//! Al cambiar de escritorio (`vortex-escritorio cambiar`), antes de salir, se lee lo que tiene el escritorio en
//! el que estás y se guarda en `~/.config/vortex/comunes.json`, con la lista de los escritorios que todavía
//! no lo tienen. Al entrar a cada uno se le pone, una sola vez: lo que cambies después ahí se queda hasta el
//! siguiente cambio de escritorio.
//!
//! - Vortex Shell (Hyprland): `~/.config/vortex/hypr-comunes.lua`, que `hyprland.lua` carga antes de
//!   `hypr-mio.lua`. Las líneas de `hypr-mio.lua` que dirían otra cosa (la sensibilidad, `hl.monitor`) se
//!   dejan como comentario, con una nota.
//! - KDE Plasma (Mac y KDE): el mouse en `kcminputrc` (un grupo por mouse conectado) antes de arrancar; los
//!   monitores con `kscreen-doctor` al entrar.
//! - GNOME (Windows 11): el mouse con `dconf` antes de arrancar; los monitores con `gdctl` al entrar.
//!
//! Los tres usan los mismos nombres de conector (`DP-2`, `HDMI-A-2`…) y la misma escala de sensibilidad de
//! libinput (de -1 a 1), así que no hay que traducir nada.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ini;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mouse {
    /// De -1 (más lenta) a 1 (más rápida); 0 es la normal.
    pub sensibilidad: f64,
    /// Sin aceleración (el perfil «flat» de libinput): lo que mueves la mano es lo que se mueve el puntero.
    pub plano: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Monitor {
    /// El conector: `DP-2`, `HDMI-A-2`, `eDP-1`…
    pub nombre: String,
    pub ancho: u32,
    pub alto: u32,
    pub hz: f64,
    pub x: i32,
    pub y: i32,
    pub escala: f64,
    pub principal: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Comunes {
    /// De qué escritorio salió (`hyprland`, `plasma` o `gnome`).
    pub de: String,
    #[serde(default)]
    pub mouse: Option<Mouse>,
    /// Vacía si no se supo (entonces no se toca nada).
    #[serde(default)]
    pub monitores: Vec<Monitor>,
    /// Lo que falta poner: `hyprland`, `plasma`, `plasma-pantallas`, `gnome` y `gnome-pantallas`.
    #[serde(default)]
    pub pendientes: Vec<String>,
}

/// Los escritorios de abajo (no los estilos: Mac y KDE comparten Plasma).
pub const HYPRLAND: &str = "hyprland";
pub const PLASMA: &str = "plasma";
pub const GNOME: &str = "gnome";

impl Comunes {
    /// Recién leído de `de`: les falta a todos los demás.
    pub fn nuevo(de: &str, mouse: Option<Mouse>, monitores: Vec<Monitor>) -> Self {
        let mut pendientes = Vec::new();
        for (base, extra) in [
            (HYPRLAND, None),
            (PLASMA, Some("plasma-pantallas")),
            (GNOME, Some("gnome-pantallas")),
        ] {
            if base != de {
                pendientes.push(base.to_string());
                if let Some(e) = extra {
                    pendientes.push(e.to_string());
                }
            }
        }
        Comunes {
            de: de.into(),
            mouse,
            monitores,
            pendientes,
        }
    }

    pub fn falta(&self, que: &str) -> bool {
        self.pendientes.iter().any(|p| p == que)
    }

    pub fn hecho(&mut self, que: &str) {
        self.pendientes.retain(|p| p != que);
    }
}

pub fn archivo(config: &Path) -> PathBuf {
    config.join("vortex/comunes.json")
}

pub fn leer(config: &Path) -> Option<Comunes> {
    serde_json::from_str(&fs::read_to_string(archivo(config)).ok()?).ok()
}

pub fn guardar(config: &Path, c: &Comunes) -> io::Result<()> {
    let f = archivo(config);
    if let Some(d) = f.parent() {
        fs::create_dir_all(d)?;
    }
    let texto = serde_json::to_string_pretty(c).map_err(io::Error::other)?;
    vortex_core::config::escribir_seguro(&f, texto + "\n")
}

/// Redondeo para que no salgan cosas como -0.30000001.
fn r(x: f64, decimales: i32) -> f64 {
    let m = 10f64.powi(decimales);
    (x * m).round() / m
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

// ============================================================================================ leer

/// Hyprland: `hyprctl monitors -j`, `hyprctl getoption input:sensitivity -j` y `… input:accel_profile -j`.
/// Principal: el que está en 0,0 (Hyprland no tiene esa idea; los demás escritorios sí).
pub fn de_hyprland(monitores: &str, sensibilidad: &str, perfil: &str) -> (Option<Mouse>, Vec<Monitor>) {
    let mouse = serde_json::from_str::<Value>(sensibilidad)
        .ok()
        .and_then(|v| num(&v["float"]))
        .map(|s| Mouse {
            sensibilidad: r(s.clamp(-1.0, 1.0), 2),
            plano: serde_json::from_str::<Value>(perfil)
                .ok()
                .and_then(|v| v["str"].as_str().map(|s| s.trim() == "flat"))
                .unwrap_or(false),
        });
    let mut lista = Vec::new();
    if let Ok(Value::Array(ms)) = serde_json::from_str::<Value>(monitores) {
        for m in ms {
            if m["disabled"].as_bool() == Some(true) {
                continue;
            }
            let (Some(nombre), Some(ancho), Some(alto)) =
                (m["name"].as_str(), m["width"].as_u64(), m["height"].as_u64())
            else {
                continue;
            };
            lista.push(Monitor {
                nombre: nombre.into(),
                ancho: ancho as u32,
                alto: alto as u32,
                hz: r(num(&m["refreshRate"]).unwrap_or(60.0), 3),
                x: m["x"].as_i64().unwrap_or(0) as i32,
                y: m["y"].as_i64().unwrap_or(0) as i32,
                escala: r(num(&m["scale"]).unwrap_or(1.0), 3),
                principal: false,
            });
        }
    }
    marcar_principal(&mut lista);
    (mouse, lista)
}

/// Si ninguno es el principal: el de 0,0 (o el primero).
fn marcar_principal(lista: &mut [Monitor]) {
    if lista.iter().any(|m| m.principal) || lista.is_empty() {
        return;
    }
    let i = lista.iter().position(|m| m.x == 0 && m.y == 0).unwrap_or(0);
    lista[i].principal = true;
}

/// Plasma: `kscreen-doctor -j` (las salidas conectadas y encendidas, con su modo actual).
pub fn de_kscreen(json: &str) -> Vec<Monitor> {
    let mut lista = Vec::new();
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return lista;
    };
    for o in v["outputs"].as_array().into_iter().flatten() {
        if o["connected"].as_bool() != Some(true) || o["enabled"].as_bool() != Some(true) {
            continue;
        }
        let Some(nombre) = o["name"].as_str() else {
            continue;
        };
        let actual = o["currentModeId"]
            .as_str()
            .map(str::to_string)
            .or_else(|| o["currentModeId"].as_u64().map(|n| n.to_string()));
        let Some(modo) = o["modes"].as_array().into_iter().flatten().find(|m| {
            m["id"]
                .as_str()
                .map(str::to_string)
                .or_else(|| m["id"].as_u64().map(|n| n.to_string()))
                == actual
        }) else {
            continue;
        };
        lista.push(Monitor {
            nombre: nombre.into(),
            ancho: modo["size"]["width"].as_u64().unwrap_or(0) as u32,
            alto: modo["size"]["height"].as_u64().unwrap_or(0) as u32,
            hz: r(num(&modo["refreshRate"]).unwrap_or(60.0), 3),
            x: o["pos"]["x"].as_i64().unwrap_or(0) as i32,
            y: o["pos"]["y"].as_i64().unwrap_or(0) as i32,
            escala: r(num(&o["scale"]).unwrap_or(1.0), 3),
            principal: o["priority"].as_u64() == Some(1),
        });
    }
    lista.retain(|m| m.ancho > 0 && m.alto > 0);
    marcar_principal(&mut lista);
    lista
}

/// Los grupos de `kcminputrc` donde KWin guarda cada mouse: `[Libinput][VENDOR][PRODUCTO][Nombre]`.
pub fn grupo_kwin(vendor: u32, producto: u32, nombre: &str) -> String {
    format!("[Libinput][{vendor}][{producto}][{nombre}]")
}

/// Plasma: el mouse de `kcminputrc` (el primer grupo de libinput que tenga la aceleración puesta).
/// `PointerAccelerationProfile`: 1 = plano, 2 = adaptable (los valores de libinput).
pub fn mouse_de_kcminput(texto: &str) -> Option<Mouse> {
    let mut grupo = String::new();
    let mut sens: Option<f64> = None;
    let mut perfil: Option<u32> = None;
    let mut hallado: Option<Mouse> = None;
    let cerrar = |sens: Option<f64>, perfil: Option<u32>| {
        sens.map(|s| Mouse {
            sensibilidad: r(s.clamp(-1.0, 1.0), 2),
            plano: perfil == Some(1),
        })
    };
    for l in texto.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if grupo.starts_with("[Libinput]") && hallado.is_none() {
                hallado = cerrar(sens, perfil);
            }
            grupo = t.to_string();
            sens = None;
            perfil = None;
            continue;
        }
        if !grupo.starts_with("[Libinput]") {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            match k.trim() {
                "PointerAcceleration" => sens = v.trim().parse().ok(),
                "PointerAccelerationProfile" => perfil = v.trim().parse().ok(),
                _ => {}
            }
        }
    }
    if grupo.starts_with("[Libinput]") && hallado.is_none() {
        hallado = cerrar(sens, perfil);
    }
    hallado
}

/// GNOME: el mouse, de `gsettings get org.gnome.desktop.peripherals.mouse speed` y `… accel-profile`.
pub fn mouse_de_gnome(velocidad: &str, perfil: &str) -> Option<Mouse> {
    let s: f64 = velocidad.trim().parse().ok()?;
    Some(Mouse {
        sensibilidad: r(s.clamp(-1.0, 1.0), 2),
        plano: perfil.trim().trim_matches('\'') == "flat",
    })
}

fn etiqueta<'a>(texto: &'a str, nombre: &str) -> Option<&'a str> {
    let abre = format!("<{nombre}>");
    let cierra = format!("</{nombre}>");
    let i = texto.find(&abre)? + abre.len();
    let j = texto[i..].find(&cierra)? + i;
    Some(texto[i..j].trim())
}

fn bloques<'a>(texto: &'a str, nombre: &str) -> Vec<&'a str> {
    let abre = format!("<{nombre}>");
    let cierra = format!("</{nombre}>");
    let mut v = Vec::new();
    let mut resto = texto;
    while let Some(i) = resto.find(&abre) {
        let dentro = &resto[i + abre.len()..];
        let Some(j) = dentro.find(&cierra) else { break };
        v.push(&dentro[..j]);
        resto = &dentro[j + cierra.len()..];
    }
    v
}

/// GNOME: los monitores de `~/.config/monitors.xml`: la configuración que tiene justo los conectores
/// conectados (`conectados`, de /sys/class/drm). Sin ella (GNOME con lo de fábrica), nada.
pub fn de_monitors_xml(xml: &str, conectados: &[String]) -> Vec<Monitor> {
    let mut quiero: Vec<&str> = conectados.iter().map(String::as_str).collect();
    quiero.sort_unstable();
    for conf in bloques(xml, "configuration").into_iter().rev() {
        let mut lista = Vec::new();
        for lm in bloques(conf, "logicalmonitor") {
            let x = etiqueta(lm, "x").and_then(|v| v.parse().ok()).unwrap_or(0);
            let y = etiqueta(lm, "y").and_then(|v| v.parse().ok()).unwrap_or(0);
            let escala = etiqueta(lm, "scale").and_then(|v| v.parse().ok()).unwrap_or(1.0);
            let principal = etiqueta(lm, "primary") == Some("yes");
            for m in bloques(lm, "monitor") {
                let (Some(nombre), Some(modo)) = (etiqueta(m, "connector"), etiqueta(m, "mode")) else {
                    continue;
                };
                lista.push(Monitor {
                    nombre: nombre.into(),
                    ancho: etiqueta(modo, "width").and_then(|v| v.parse().ok()).unwrap_or(0),
                    alto: etiqueta(modo, "height").and_then(|v| v.parse().ok()).unwrap_or(0),
                    hz: etiqueta(modo, "rate")
                        .and_then(|v| v.parse().ok())
                        .map(|h| r(h, 3))
                        .unwrap_or(60.0),
                    x,
                    y,
                    escala: r(escala, 3),
                    principal,
                });
            }
        }
        let mut nombres: Vec<&str> = lista.iter().map(|m| m.nombre.as_str()).collect();
        nombres.sort_unstable();
        if !lista.is_empty() && (quiero.is_empty() || nombres == quiero) {
            lista.retain(|m| m.ancho > 0 && m.alto > 0);
            marcar_principal(&mut lista);
            return lista;
        }
    }
    Vec::new()
}

/// Los conectores con algo conectado (`/sys/class/drm/card1-DP-2/status` = connected → `DP-2`).
pub fn conectados(drm: &Path) -> Vec<String> {
    let mut v = Vec::new();
    for e in fs::read_dir(drm).into_iter().flatten().flatten() {
        let nombre = e.file_name().to_string_lossy().into_owned();
        let Some((tarjeta, conector)) = nombre.split_once('-') else {
            continue;
        };
        if !tarjeta.starts_with("card") || conector.is_empty() {
            continue;
        }
        if fs::read_to_string(e.path().join("status")).is_ok_and(|s| s.trim() == "connected") {
            v.push(conector.to_string());
        }
    }
    v.sort();
    v.dedup();
    v
}

/// Los mouse conectados, de `/proc/bus/input/devices`: (vendor, producto, nombre), con los números en
/// decimal (como los escribe KWin).
pub fn ratones(devices: &str) -> Vec<(u32, u32, String)> {
    let mut v = Vec::new();
    for bloque in devices.split("\n\n") {
        let mut id = None;
        let mut nombre = None;
        let mut es_mouse = false;
        for l in bloque.lines() {
            if let Some(resto) = l.strip_prefix("I: ") {
                let campo = |k: &str| {
                    resto
                        .split_whitespace()
                        .find_map(|p| p.strip_prefix(k))
                        .and_then(|h| u32::from_str_radix(h, 16).ok())
                };
                id = campo("Vendor=").zip(campo("Product="));
            } else if let Some(resto) = l.strip_prefix("N: Name=") {
                nombre = Some(resto.trim().trim_matches('"').to_string());
            } else if let Some(resto) = l.strip_prefix("H: Handlers=") {
                es_mouse = resto.split_whitespace().any(|h| h.starts_with("mouse"));
            }
        }
        if let (true, Some((ven, pro)), Some(n)) = (es_mouse, id, nombre) {
            v.push((ven, pro, n));
        }
    }
    v
}

// ======================================================================================= escribir

fn texto_num(x: f64) -> String {
    let s = format!("{:.3}", r(x, 3));
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// Hyprland: el archivo que carga `hyprland.lua` antes de `hypr-mio.lua`.
pub fn lua_hyprland(c: &Comunes) -> String {
    let mut s = String::from(
        "-- Lo que se queda en todos los escritorios: tu mouse y tus monitores (lo escribe vortex-escritorio al\n\
         -- cambiar de escritorio; se carga antes de hypr-mio.lua, que sigue ganando).\n",
    );
    if let Some(m) = &c.mouse {
        s.push_str(&format!(
            "hl.config({{ input = {{ sensitivity = {}, accel_profile = \"{}\" }} }})\n",
            texto_num(m.sensibilidad),
            if m.plano { "flat" } else { "adaptive" }
        ));
    }
    for m in &c.monitores {
        s.push_str(&format!(
            "hl.monitor({{ output = \"{}\", mode = \"{}x{}@{}\", position = \"{}x{}\", scale = {} }})\n",
            m.nombre,
            m.ancho,
            m.alto,
            texto_num(m.hz),
            m.x,
            m.y,
            texto_num(m.escala)
        ));
    }
    s
}

/// `hypr-mio.lua` sin las líneas que dirían otra cosa que `hypr-comunes.lua` (la sensibilidad y la
/// aceleración del mouse, los `hl.monitor`): quedan como comentario con una nota. `None` si no había nada.
pub fn hypr_mio_sin_choques(texto: &str, c: &Comunes) -> Option<String> {
    let mut cambio = false;
    let mut salida = Vec::new();
    for l in texto.lines() {
        let t = l.trim_start();
        let choca = !t.starts_with("--")
            && ((c.mouse.is_some()
                && t.starts_with("hl.config(")
                && (t.contains("sensitivity") || t.contains("accel_profile")))
                || (!c.monitores.is_empty() && t.starts_with("hl.monitor(")));
        if choca {
            salida.push(format!(
                "-- (va en hypr-comunes.lua, que sigue a todos los escritorios) {l}"
            ));
            cambio = true;
        } else {
            salida.push(l.to_string());
        }
    }
    cambio.then(|| salida.join("\n") + "\n")
}

/// Plasma: el mouse en `kcminputrc`, en el grupo de cada mouse conectado.
pub fn kcminput(texto: &str, ratones: &[(u32, u32, String)], m: &Mouse) -> String {
    let mut t = texto.to_string();
    for (ven, pro, nombre) in ratones {
        let g = grupo_kwin(*ven, *pro, nombre);
        t = ini::poner(&t, &g, "PointerAcceleration", &texto_num(m.sensibilidad));
        t = ini::poner(
            &t,
            &g,
            "PointerAccelerationProfile",
            if m.plano { "1" } else { "2" },
        );
    }
    t
}

/// Plasma: lo que se le pasa a `kscreen-doctor` (todo en una sola llamada, como pide).
pub fn args_kscreen(ms: &[Monitor]) -> Vec<String> {
    let mut v = Vec::new();
    for m in ms {
        let o = format!("output.{}", m.nombre);
        v.push(format!("{o}.enable"));
        v.push(format!("{o}.mode.{}x{}@{}", m.ancho, m.alto, m.hz.round() as u32));
        v.push(format!("{o}.position.{},{}", m.x, m.y));
        v.push(format!("{o}.scale.{}", texto_num(m.escala)));
        if m.principal {
            v.push(format!("{o}.priority.1"));
        }
    }
    v
}

/// GNOME: el modo que `gdctl` conoce (de `gdctl show --modes`) más parecido: misma resolución y los Hz más
/// cercanos. Los modos salen como `1920x1080@199.984` en la sección de cada monitor.
pub fn modo_gdctl(show: &str, m: &Monitor) -> Option<String> {
    // La sección del monitor: desde la línea que nombra su conector hasta la del siguiente «Monitor».
    let mut dentro = false;
    let mut mejor: Option<(f64, String)> = None;
    for l in show.lines() {
        let t = l.trim().trim_start_matches(['├', '└', '│', '─', ' ']);
        if t.starts_with("Monitor ") || t.starts_with("Logical monitor") {
            dentro = t.starts_with("Monitor ")
                && t.split_whitespace()
                    .any(|p| p.trim_matches(['(', ')', ',']) == m.nombre);
            continue;
        }
        if !dentro {
            continue;
        }
        for p in t.split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')') {
            let Some((res, hz)) = p.split_once('@') else {
                continue;
            };
            let Some((w, h)) = res.split_once('x') else {
                continue;
            };
            let (Ok(w), Ok(h), Ok(f)) = (w.parse::<u32>(), h.parse::<u32>(), hz.parse::<f64>()) else {
                continue;
            };
            if w == m.ancho && h == m.alto {
                let d = (f - m.hz).abs();
                if mejor.as_ref().is_none_or(|(md, _)| d < *md) {
                    mejor = Some((d, p.to_string()));
                }
            }
        }
    }
    mejor.map(|(_, s)| s)
}

/// GNOME: los argumentos de `gdctl set` (cada monitor en su monitor lógico). `modo` da el nombre exacto del
/// modo (o `None`: entonces GNOME deja el que tenga). Sin `--persistent`: con él, GNOME pregunta «¿Conservar
/// esta configuración?» y, si nadie contesta, la regresa a los 20 s. Lo que se queda lo pone `monitors_xml`.
pub fn args_gdctl(ms: &[Monitor], modo: impl Fn(&Monitor) -> Option<String>) -> Vec<String> {
    let mut v = vec!["set".to_string()];
    for m in ms {
        v.push("--logical-monitor".into());
        if m.principal {
            v.push("--primary".into());
        }
        v.push("--scale".into());
        v.push(texto_num(m.escala));
        v.push("--x".into());
        v.push(m.x.to_string());
        v.push("--y".into());
        v.push(m.y.to_string());
        v.push("--monitor".into());
        v.push(m.nombre.clone());
        if let Some(md) = modo(m) {
            v.push("--mode".into());
            v.push(md);
        }
    }
    v
}

/// Cómo reconoce GNOME a un monitor en `monitors.xml` (lo dice `gdctl show`).
#[derive(Debug, Clone, PartialEq)]
pub struct SpecGnome {
    pub conector: String,
    pub vendor: String,
    pub producto: String,
    pub serial: String,
}

/// Las líneas de `gdctl show` sin las ramitas del árbol (`├──`, `│`…).
fn sin_ramas(l: &str) -> &str {
    l.trim_start_matches(['├', '└', '│', '─', ' '])
}

/// GNOME en vivo, de `gdctl show`: los monitores (con su modo actual y el monitor lógico donde están) y cómo
/// los reconoce GNOME.
pub fn de_gdctl(show: &str) -> (Vec<Monitor>, Vec<SpecGnome>) {
    #[derive(Default)]
    struct Fisico {
        spec: Option<SpecGnome>,
        modo: Option<(u32, u32, f64)>,
    }
    let mut fisicos: Vec<Fisico> = Vec::new();
    let mut logicos: Vec<(i32, i32, f64, bool, Vec<String>)> = Vec::new();
    let mut seccion = 0; // 1 = monitores, 2 = lógicos
    let mut modo_actual = false;
    let mut lista_monitores = false;
    for l in show.lines() {
        let t = sin_ramas(l).trim_end();
        if l.starts_with("Monitors:") {
            seccion = 1;
            continue;
        }
        if l.starts_with("Logical monitors:") {
            seccion = 2;
            continue;
        }
        if seccion == 1 {
            if let Some(resto) = t.strip_prefix("Monitor ") {
                let conector = resto.split_whitespace().next().unwrap_or_default().to_string();
                fisicos.push(Fisico {
                    spec: Some(SpecGnome {
                        conector,
                        vendor: String::new(),
                        producto: String::new(),
                        serial: String::new(),
                    }),
                    modo: None,
                });
                modo_actual = false;
                continue;
            }
            let Some(f) = fisicos.last_mut() else { continue };
            let spec = f.spec.as_mut().expect("siempre hay spec");
            if let Some(v) = t.strip_prefix("Vendor: ") {
                spec.vendor = v.trim().into();
            } else if let Some(v) = t.strip_prefix("Product: ") {
                spec.producto = v.trim().into();
            } else if let Some(v) = t.strip_prefix("Serial: ") {
                spec.serial = v.trim().into();
            } else if t.starts_with("Current mode") {
                modo_actual = true;
            } else if modo_actual {
                modo_actual = false;
                if let Some((res, hz)) = t.split_whitespace().next().and_then(|p| p.split_once('@'))
                    && let Some((w, h)) = res.split_once('x')
                    && let (Ok(w), Ok(h), Ok(hz)) = (w.parse(), h.parse(), hz.parse())
                {
                    f.modo = Some((w, h, hz));
                }
            }
        } else if seccion == 2 {
            if t.starts_with("Logical monitor") {
                logicos.push((0, 0, 1.0, false, Vec::new()));
                lista_monitores = false;
                continue;
            }
            let Some(lm) = logicos.last_mut() else { continue };
            if let Some(v) = t.strip_prefix("Position: ") {
                let v = v.trim_matches(['(', ')']);
                if let Some((x, y)) = v.split_once(',') {
                    lm.0 = x.trim().parse().unwrap_or(0);
                    lm.1 = y.trim().parse().unwrap_or(0);
                }
            } else if let Some(v) = t.strip_prefix("Scale: ") {
                lm.2 = v.trim().parse().unwrap_or(1.0);
            } else if let Some(v) = t.strip_prefix("Primary: ") {
                lm.3 = v.trim() == "yes";
            } else if t.starts_with("Monitors:") {
                lista_monitores = true;
            } else if lista_monitores && let Some(c) = t.split_whitespace().next() {
                lm.4.push(c.to_string());
            }
        }
    }
    let mut lista = Vec::new();
    for (x, y, escala, principal, nombres) in &logicos {
        for n in nombres {
            let Some(f) = fisicos
                .iter()
                .find(|f| f.spec.as_ref().is_some_and(|s| &s.conector == n))
            else {
                continue;
            };
            let Some((ancho, alto, hz)) = f.modo else { continue };
            lista.push(Monitor {
                nombre: n.clone(),
                ancho,
                alto,
                hz: r(hz, 3),
                x: *x,
                y: *y,
                escala: r(*escala, 3),
                principal: *principal,
            });
        }
    }
    marcar_principal(&mut lista);
    (lista, fisicos.into_iter().filter_map(|f| f.spec).collect())
}

fn xml(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// GNOME: `monitors.xml` con esta configuración (la que GNOME usa al entrar si conecta los mismos monitores).
/// Se quedan las de otros juegos de monitores; la de estos se reemplaza. `modo` da los Hz exactos de GNOME.
pub fn monitors_xml(
    previo: &str,
    ms: &[Monitor],
    specs: &[SpecGnome],
    modo: impl Fn(&Monitor) -> Option<String>,
) -> Option<String> {
    let mut nuestros: Vec<&str> = ms.iter().map(|m| m.nombre.as_str()).collect();
    nuestros.sort_unstable();
    let mut conf = String::from("  <configuration>\n    <layoutmode>logical</layoutmode>\n");
    for m in ms {
        let spec = specs.iter().find(|s| s.conector == m.nombre)?;
        let hz = modo(m)
            .and_then(|md| md.split_once('@').map(|(_, hz)| hz.to_string()))
            .unwrap_or_else(|| format!("{:.3}", m.hz));
        conf.push_str(&format!(
            "    <logicalmonitor>\n      <x>{}</x>\n      <y>{}</y>\n      <scale>{}</scale>\n{}      <monitor>\n        <monitorspec>\n          <connector>{}</connector>\n          <vendor>{}</vendor>\n          <product>{}</product>\n          <serial>{}</serial>\n        </monitorspec>\n        <mode>\n          <width>{}</width>\n          <height>{}</height>\n          <rate>{}</rate>\n        </mode>\n      </monitor>\n    </logicalmonitor>\n",
            m.x,
            m.y,
            texto_num(m.escala),
            if m.principal { "      <primary>yes</primary>\n" } else { "" },
            xml(&spec.conector),
            xml(&spec.vendor),
            xml(&spec.producto),
            xml(&spec.serial),
            m.ancho,
            m.alto,
            hz
        ));
    }
    conf.push_str("  </configuration>\n");
    let mut salida = String::from("<monitors version=\"2\">\n");
    for otra in bloques(previo, "configuration") {
        let mut suyos: Vec<&str> = bloques(otra, "connector").into_iter().map(str::trim).collect();
        suyos.sort_unstable();
        if suyos != nuestros {
            salida.push_str(&format!("  <configuration>{otra}</configuration>\n"));
        }
    }
    salida.push_str(&conf);
    salida.push_str("</monitors>\n");
    Some(salida)
}

// ======================================================================================== efectos

fn salida(programa: &str, args: &[&str]) -> String {
    std::process::Command::new(programa)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn correr(programa: &str, args: &[String]) -> bool {
    std::process::Command::new(programa)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Lee el mouse y los monitores del escritorio en el que estás (`base`: hyprland, plasma o gnome) y los
/// deja para los demás. Si no se supo nada, no cambia lo guardado.
pub fn capturar(base: &str, config: &Path) {
    let (mouse, monitores) = match base {
        HYPRLAND => de_hyprland(
            &salida("hyprctl", &["monitors", "-j"]),
            &salida("hyprctl", &["getoption", "input:sensitivity", "-j"]),
            &salida("hyprctl", &["getoption", "input:accel_profile", "-j"]),
        ),
        PLASMA => (
            mouse_de_kcminput(&fs::read_to_string(config.join("kcminputrc")).unwrap_or_default()),
            de_kscreen(&salida("kscreen-doctor", &["-j"])),
        ),
        GNOME => (
            mouse_de_gnome(
                &salida(
                    "gsettings",
                    &["get", "org.gnome.desktop.peripherals.mouse", "speed"],
                ),
                &salida(
                    "gsettings",
                    &["get", "org.gnome.desktop.peripherals.mouse", "accel-profile"],
                ),
            ),
            {
                let vivo = de_gdctl(&salida("gdctl", &["show"])).0;
                if vivo.is_empty() {
                    de_monitors_xml(
                        &fs::read_to_string(config.join("monitors.xml")).unwrap_or_default(),
                        &conectados(Path::new("/sys/class/drm")),
                    )
                } else {
                    vivo
                }
            },
        ),
        _ => return,
    };
    if mouse.is_none() && monitores.is_empty() {
        return;
    }
    let c = Comunes::nuevo(base, mouse, monitores);
    // Lo de Vortex Shell también va a su archivo: así un cambio hecho en vivo (Ajustes) se queda.
    if base == HYPRLAND {
        let _ = fs::create_dir_all(config.join("vortex"));
        let _ = fs::write(config.join("vortex/hypr-comunes.lua"), lua_hyprland(&c));
    }
    let _ = guardar(config, &c);
}

/// Lo que se pone antes de arrancar el escritorio (`base`): archivos y `dconf`, sin que el escritorio corra.
/// `devices`: el contenido de `/proc/bus/input/devices` (para los mouse de Plasma).
pub fn aplicar_antes(base: &str, config: &Path, devices: &str) {
    let Some(mut c) = leer(config) else { return };
    if !c.falta(base) {
        return;
    }
    match base {
        HYPRLAND => {
            let _ = fs::create_dir_all(config.join("vortex"));
            if vortex_core::config::escribir_seguro(&config.join("vortex/hypr-comunes.lua"), lua_hyprland(&c))
                .is_err()
            {
                return;
            }
            let mio = config.join("vortex/hypr-mio.lua");
            if let Some(nuevo) = fs::read_to_string(&mio)
                .ok()
                .and_then(|t| hypr_mio_sin_choques(&t, &c))
            {
                let _ = fs::copy(&mio, config.join("vortex/hypr-mio.lua.antes"));
                let _ = vortex_core::config::escribir_seguro(&mio, nuevo);
            }
        }
        PLASMA => {
            if let Some(m) = &c.mouse {
                let f = config.join("kcminputrc");
                if let Ok(texto) = vortex_core::config::leer_para_editar(&f) {
                    let _ = vortex_core::config::escribir_seguro(&f, kcminput(&texto, &ratones(devices), m));
                }
            }
        }
        GNOME => {
            if let Some(m) = &c.mouse {
                let dconf = |k: &str, v: String| {
                    correr(
                        "dconf",
                        &[
                            "write".into(),
                            format!("/org/gnome/desktop/peripherals/mouse/{k}"),
                            v,
                        ],
                    )
                };
                dconf("speed", texto_num(m.sensibilidad));
                dconf(
                    "accel-profile",
                    format!("'{}'", if m.plano { "flat" } else { "default" }),
                );
            }
        }
        _ => return,
    }
    c.hecho(base);
    let _ = guardar(config, &c);
}

/// Lo que se pone ya con el escritorio corriendo (los monitores de Plasma y GNOME). Lo llama
/// `vortex-escritorio al-entrar`, desde el arranque automático de esos escritorios.
pub fn aplicar_al_entrar(base: &str, config: &Path) {
    let Some(mut c) = leer(config) else { return };
    let que = format!("{base}-pantallas");
    if !c.falta(&que) {
        return;
    }
    let listo = c.monitores.is_empty()
        || match base {
            PLASMA => correr("kscreen-doctor", &args_kscreen(&c.monitores)),
            GNOME => {
                let modos = salida("gdctl", &["show", "--modes"]);
                let modo = |m: &Monitor| modo_gdctl(&modos, m);
                // Una escala que GNOME no acepta (las fraccionarias): con la que tenga.
                let enteros: Vec<Monitor> = c
                    .monitores
                    .iter()
                    .map(|m| Monitor {
                        escala: 1.0,
                        ..m.clone()
                    })
                    .collect();
                let puestos = if correr("gdctl", &args_gdctl(&c.monitores, modo)) {
                    Some(c.monitores.clone())
                } else if correr("gdctl", &args_gdctl(&enteros, modo)) {
                    Some(enteros)
                } else {
                    None
                };
                // Ya se ven; para que se queden la próxima vez, en monitors.xml.
                if let Some(ms) = &puestos {
                    let specs = de_gdctl(&modos).1;
                    let f = config.join("monitors.xml");
                    if let Ok(previo) = vortex_core::config::leer_para_editar(&f)
                        && let Some(nuevo) = monitors_xml(&previo, ms, &specs, modo)
                    {
                        let _ = vortex_core::config::escribir_seguro(&f, nuevo);
                    }
                }
                puestos.is_some()
            }
            _ => false,
        };
    if listo {
        c.hecho(&que);
        let _ = guardar(config, &c);
    }
}

/// El arranque automático de Plasma y GNOME: `vortex-escritorio al-entrar` (los monitores y la compañera).
pub const AUTOARRANQUE: &str = "[Desktop Entry]
Type=Application
Name=Vortexine's OS al entrar
Comment=Pone los monitores que usabas en el otro escritorio y arranca a la compañera
Exec=vortex-escritorio al-entrar
OnlyShowIn=KDE;GNOME;
NoDisplay=true
";

/// Deja el arranque automático; `true` si lo cambió. Sin «X-GNOME-Autostart-Phase»: GNOME 51 se salta las
/// entradas que lo tienen («gnome-session no longer manages session services»).
pub fn poner_autoarranque(config: &Path) -> io::Result<bool> {
    let f = config.join("autostart/vortex-escritorio.desktop");
    if fs::read_to_string(&f).is_ok_and(|t| t == AUTOARRANQUE) {
        return Ok(false);
    }
    if let Some(d) = f.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(f, AUTOARRANQUE)?;
    Ok(true)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn al_volver_a_vortex_shell() {
        let d = tempfile::tempdir().unwrap();
        let config = d.path();
        fs::create_dir_all(config.join("vortex")).unwrap();
        let mio = "hl.config({ input = { sensitivity = -0.3 } })\nhl.workspace_rule({ workspace = \"1\" })\n";
        fs::write(config.join("vortex/hypr-mio.lua"), mio).unwrap();
        // Sin nada guardado no se toca nada.
        aplicar_antes(HYPRLAND, config, "");
        assert!(!config.join("vortex/hypr-comunes.lua").exists());

        // Desde Plasma: más rápido y con aceleración.
        let c = Comunes::nuevo(
            PLASMA,
            Some(Mouse {
                sensibilidad: 0.2,
                plano: false,
            }),
            vec![],
        );
        guardar(config, &c).unwrap();
        aplicar_antes(HYPRLAND, config, "");
        let lua = fs::read_to_string(config.join("vortex/hypr-comunes.lua")).unwrap();
        assert!(lua.contains("sensitivity = 0.2, accel_profile = \"adaptive\""));
        let nuevo = fs::read_to_string(config.join("vortex/hypr-mio.lua")).unwrap();
        assert!(nuevo.starts_with("-- (va en hypr-comunes.lua"));
        assert!(nuevo.contains("\nhl.workspace_rule"));
        assert_eq!(
            fs::read_to_string(config.join("vortex/hypr-mio.lua.antes")).unwrap(),
            mio
        );
        // Ya puesto: lo que cambies después en Vortex Shell se queda.
        let c = leer(config).unwrap();
        assert!(!c.falta(HYPRLAND) && c.falta(GNOME));
        fs::write(config.join("vortex/hypr-comunes.lua"), "-- a mano\n").unwrap();
        aplicar_antes(HYPRLAND, config, "");
        assert_eq!(
            fs::read_to_string(config.join("vortex/hypr-comunes.lua")).unwrap(),
            "-- a mano\n"
        );
    }

    #[test]
    fn al_entrar_a_plasma() {
        let d = tempfile::tempdir().unwrap();
        let config = d.path();
        let c = Comunes::nuevo(
            HYPRLAND,
            Some(Mouse {
                sensibilidad: -0.3,
                plano: true,
            }),
            vec![],
        );
        guardar(config, &c).unwrap();
        let devices = "I: Bus=0003 Vendor=046d Product=c08b Version=0111\nN: Name=\"Logitech G502\"\nH: Handlers=event5 mouse1\n";
        aplicar_antes(PLASMA, config, devices);
        let t = fs::read_to_string(config.join("kcminputrc")).unwrap();
        assert!(t.contains(
            "[Libinput][1133][49291][Logitech G502]\nPointerAcceleration=-0.3\nPointerAccelerationProfile=1"
        ));
        assert!(!leer(config).unwrap().falta(PLASMA));
        // Sin monitores guardados, «al entrar» los da por puestos sin correr nada.
        aplicar_al_entrar(PLASMA, config);
        assert!(!leer(config).unwrap().falta("plasma-pantallas"));

        assert!(poner_autoarranque(config).unwrap());
        assert!(!poner_autoarranque(config).unwrap());
        assert_eq!(
            fs::read_to_string(config.join("autostart/vortex-escritorio.desktop")).unwrap(),
            AUTOARRANQUE
        );
    }

    const HYPR_MONITORES: &str = r#"[{"name":"DP-2","width":1920,"height":1080,"refreshRate":199.98399,"x":0,"y":0,"scale":1.00,"disabled":false},
        {"name":"HDMI-A-2","width":1920,"height":1080,"refreshRate":60.00000,"x":1920,"y":0,"scale":1.00,"disabled":false},
        {"name":"DP-3","width":1280,"height":720,"refreshRate":60.0,"x":0,"y":0,"scale":1,"disabled":true}]"#;

    fn mike() -> (Option<Mouse>, Vec<Monitor>) {
        de_hyprland(
            HYPR_MONITORES,
            r#"{"option": "input:sensitivity", "float": -0.300000, "set": true }"#,
            r#"{"option": "input:accel_profile", "str": "flat", "set": true }"#,
        )
    }

    #[test]
    fn lee_hyprland() {
        let (m, ms) = mike();
        assert_eq!(
            m,
            Some(Mouse {
                sensibilidad: -0.3,
                plano: true
            })
        );
        assert_eq!(ms.len(), 2, "el apagado no cuenta");
        assert_eq!(ms[0].nombre, "DP-2");
        assert_eq!(ms[0].hz, 199.984);
        assert!(ms[0].principal && !ms[1].principal);
        assert_eq!((ms[1].x, ms[1].y), (1920, 0));
    }

    #[test]
    fn pendientes_de_todos_menos_el_de_origen() {
        let (m, ms) = mike();
        let mut c = Comunes::nuevo(HYPRLAND, m, ms);
        assert!(!c.falta(HYPRLAND));
        assert!(
            c.falta(PLASMA) && c.falta("plasma-pantallas") && c.falta(GNOME) && c.falta("gnome-pantallas")
        );
        c.hecho(PLASMA);
        assert!(!c.falta(PLASMA) && c.falta("plasma-pantallas"));
        let g = Comunes::nuevo(GNOME, None, vec![]);
        assert!(g.falta(HYPRLAND) && g.falta(PLASMA) && !g.falta(GNOME) && !g.falta("gnome-pantallas"));
    }

    #[test]
    fn guarda_y_lee() {
        let d = tempfile::tempdir().unwrap();
        let (m, ms) = mike();
        let c = Comunes::nuevo(HYPRLAND, m, ms);
        guardar(d.path(), &c).unwrap();
        assert_eq!(leer(d.path()), Some(c));
    }

    #[test]
    fn escribe_para_hyprland() {
        let (m, ms) = mike();
        let c = Comunes::nuevo(PLASMA, m, ms);
        let lua = lua_hyprland(&c);
        assert!(lua.contains("hl.config({ input = { sensitivity = -0.3, accel_profile = \"flat\" } })"));
        assert!(lua.contains(
            "hl.monitor({ output = \"DP-2\", mode = \"1920x1080@199.984\", position = \"0x0\", scale = 1 })"
        ));
        assert!(lua.contains("output = \"HDMI-A-2\", mode = \"1920x1080@60\", position = \"1920x0\""));

        // Las líneas de Mike que chocan quedan como comentario; lo demás no se toca.
        let mio = "-- nota\nhl.config({ input = { sensitivity = -0.5 } })\nfor i = 1, 8 do end\n\
                   hl.monitor({ output = \"DP-2\", mode = \"1920x1080@60\" })\n-- hl.monitor({ ya comentado })\n";
        let nuevo = hypr_mio_sin_choques(mio, &c).unwrap();
        assert!(nuevo.contains("-- (va en hypr-comunes.lua, que sigue a todos los escritorios) hl.config({ input = { sensitivity = -0.5 } })"));
        assert!(nuevo.contains(
            "-- (va en hypr-comunes.lua, que sigue a todos los escritorios) hl.monitor({ output = \"DP-2\""
        ));
        assert!(nuevo.contains("\nfor i = 1, 8 do end\n"));
        assert!(nuevo.contains("\n-- hl.monitor({ ya comentado })\n"));
        // Sin choques, no se reescribe.
        assert_eq!(hypr_mio_sin_choques("hl.bind(\"SUPER + X\")\n", &c), None);
    }

    #[test]
    fn plasma_ida_y_vuelta() {
        let devices = "I: Bus=0003 Vendor=a8a5 Product=2255 Version=0111\nN: Name=\"YJX-CHIP USB Receiver Mouse\"\nH: Handlers=event3 mouse0 \n\n\
                       I: Bus=0003 Vendor=a8a5 Product=2255 Version=0111\nN: Name=\"YJX-CHIP USB Receiver Keyboard\"\nH: Handlers=sysrq kbd event4 leds \n";
        let rs = ratones(devices);
        assert_eq!(
            rs,
            vec![(0xa8a5, 0x2255, "YJX-CHIP USB Receiver Mouse".to_string())]
        );
        let m = Mouse {
            sensibilidad: -0.3,
            plano: true,
        };
        let t = kcminput("[Keyboard]\nNumLock=0\n", &rs, &m);
        assert!(t.contains("[Libinput][43173][8789][YJX-CHIP USB Receiver Mouse]\nPointerAcceleration=-0.3\nPointerAccelerationProfile=1\n"));
        assert!(t.starts_with("[Keyboard]\nNumLock=0\n"));
        assert_eq!(mouse_de_kcminput(&t), Some(m));
        assert_eq!(mouse_de_kcminput("[Keyboard]\nNumLock=0\n"), None);

        let (_, ms) = mike();
        let a = args_kscreen(&ms);
        assert!(a.contains(&"output.DP-2.mode.1920x1080@200".to_string()));
        assert!(a.contains(&"output.DP-2.priority.1".to_string()));
        assert!(a.contains(&"output.HDMI-A-2.position.1920,0".to_string()));
        assert!(a.contains(&"output.HDMI-A-2.scale.1".to_string()));

        let json = r#"{"outputs":[
          {"name":"DP-2","connected":true,"enabled":true,"currentModeId":"3","priority":1,"pos":{"x":0,"y":0},"scale":1,
           "modes":[{"id":"1","size":{"width":1920,"height":1080},"refreshRate":60.0},{"id":"3","size":{"width":1920,"height":1080},"refreshRate":199.98399353027344}]},
          {"name":"HDMI-A-2","connected":true,"enabled":true,"currentModeId":"7","priority":2,"pos":{"x":1920,"y":0},"scale":1.25,
           "modes":[{"id":"7","size":{"width":1920,"height":1080},"refreshRate":60.0}]},
          {"name":"DP-1","connected":false,"enabled":false,"currentModeId":"","modes":[]}]}"#;
        let k = de_kscreen(json);
        assert_eq!(k.len(), 2);
        assert_eq!((k[0].hz, k[0].principal), (199.984, true));
        assert_eq!((k[1].x, k[1].escala, k[1].principal), (1920, 1.25, false));
    }

    #[test]
    fn gnome_ida_y_vuelta() {
        assert_eq!(
            mouse_de_gnome("-0.3\n", "'flat'\n"),
            Some(Mouse {
                sensibilidad: -0.3,
                plano: true
            })
        );
        assert_eq!(
            mouse_de_gnome("0.0", "'default'"),
            Some(Mouse {
                sensibilidad: 0.0,
                plano: false
            })
        );
        assert_eq!(mouse_de_gnome("", "'flat'"), None);

        let xml = "<monitors version=\"2\">\n<configuration>\n<layoutmode>logical</layoutmode>\n\
            <logicalmonitor><x>0</x><y>0</y><scale>1</scale><primary>yes</primary><monitor><monitorspec>\
            <connector>eDP-1</connector><vendor>X</vendor></monitorspec><mode><width>1280</width><height>800</height>\
            <rate>60.000</rate></mode></monitor></logicalmonitor>\n</configuration>\n<configuration>\n\
            <logicalmonitor><x>1920</x><y>0</y><scale>1</scale><monitor><monitorspec><connector>HDMI-A-2</connector>\
            </monitorspec><mode><width>1920</width><height>1080</height><rate>60.000</rate></mode></monitor></logicalmonitor>\n\
            <logicalmonitor><x>0</x><y>0</y><scale>1</scale><primary>yes</primary><monitor><monitorspec><connector>DP-2</connector>\
            </monitorspec><mode><width>1920</width><height>1080</height><rate>199.984</rate></mode></monitor></logicalmonitor>\n\
            </configuration>\n</monitors>\n";
        let ms = de_monitors_xml(xml, &["DP-2".into(), "HDMI-A-2".into()]);
        assert_eq!(ms.len(), 2);
        let dp = ms.iter().find(|m| m.nombre == "DP-2").unwrap();
        assert_eq!((dp.hz, dp.principal, dp.x), (199.984, true, 0));
        // Con otro juego de monitores conectados, la configuración que le toca.
        assert_eq!(de_monitors_xml(xml, &["eDP-1".into()])[0].ancho, 1280);
        assert!(de_monitors_xml(xml, &["DP-9".into()]).is_empty());

        let show = "Monitors:\n├──Monitor DP-2 (Xiaomi 27\")\n│  ├──Vendor: XMI\n│  └──Modes (3)\n│     ├──1920x1080@199.984\n\
                    │     ├──1920x1080@60.000\n│     └──1280x720@60.000\n└──Monitor HDMI-A-2 (ASUS)\n   └──Modes (1)\n      └──1920x1080@60.000\n\
                    Logical monitors:\n└──Logical monitor #1\n";
        let (_, ms) = mike();
        assert_eq!(modo_gdctl(show, &ms[0]).as_deref(), Some("1920x1080@199.984"));
        assert_eq!(modo_gdctl(show, &ms[1]).as_deref(), Some("1920x1080@60.000"));
        let a = args_gdctl(&ms, |m| modo_gdctl(show, m));
        assert_eq!(
            a.join(" "),
            "set --logical-monitor --primary --scale 1 --x 0 --y 0 --monitor DP-2 --mode 1920x1080@199.984 \
             --logical-monitor --scale 1 --x 1920 --y 0 --monitor HDMI-A-2 --mode 1920x1080@60.000"
        );
    }

    #[test]
    fn gnome_en_vivo_y_su_monitors_xml() {
        let show = "Monitors:\n├──Monitor DP-2 (Xiaomi Corporation 27\")\n│  ├──Vendor: XMI\n│  ├──Product: Mi Monitor\n\
                    │  ├──Serial: 0x00000000\n│  ├──Current mode\n│  │   └──1920x1080@199.984\n│  └──Modes (2)\n\
                    │      ├──1920x1080@199.984\n│      └──1920x1080@60.000\n└──Monitor HDMI-A-2 (ASUS 24\")\n\
                    \u{20}  ├──Vendor: AUS\n   ├──Product: VG249\n   ├──Serial: L9LMQS123\n   ├──Current mode\n\
                    \u{20}  │   └──1920x1080@60.000\n   └──Modes (1)\n       └──1920x1080@60.000\n\n\
                    Logical monitors:\n├──Logical monitor #1\n│  ├──Position: (0, 0)\n│  ├──Scale: 1.0\n│  ├──Transform: normal\n\
                    │  ├──Primary: yes\n│  └──Monitors: (1)\n│      └──DP-2 (Xiaomi Corporation 27\")\n└──Logical monitor #2\n\
                    \u{20}  ├──Position: (1920, 0)\n   ├──Scale: 1.25\n   ├──Primary: no\n   └──Monitors: (1)\n       └──HDMI-A-2 (ASUS 24\")\n";
        let (ms, specs) = de_gdctl(show);
        assert_eq!(ms.len(), 2);
        assert_eq!(
            (ms[0].nombre.as_str(), ms[0].hz, ms[0].principal),
            ("DP-2", 199.984, true)
        );
        assert_eq!((ms[1].x, ms[1].escala, ms[1].principal), (1920, 1.25, false));
        assert_eq!(
            specs[1],
            SpecGnome {
                conector: "HDMI-A-2".into(),
                vendor: "AUS".into(),
                producto: "VG249".into(),
                serial: "L9LMQS123".into()
            }
        );

        // Se reemplaza la configuración de estos monitores y se queda la de la laptop sola.
        let previo = "<monitors version=\"2\">\n<configuration><logicalmonitor><monitor><monitorspec><connector>eDP-1</connector></monitorspec></monitor></logicalmonitor></configuration>\n\
                      <configuration><logicalmonitor><monitor><monitorspec><connector>HDMI-A-2</connector></monitorspec></monitor></logicalmonitor>\
                      <logicalmonitor><monitor><monitorspec><connector>DP-2</connector></monitorspec></monitor></logicalmonitor></configuration>\n</monitors>\n";
        let x = monitors_xml(previo, &ms, &specs, |m| modo_gdctl(show, m)).unwrap();
        assert_eq!(x.matches("<configuration>").count(), 2);
        assert!(x.contains("<connector>eDP-1</connector>"));
        assert!(x.contains("<vendor>XMI</vendor>\n          <product>Mi Monitor</product>\n          <serial>0x00000000</serial>"));
        assert!(x.contains("<rate>199.984</rate>"));
        assert!(x.contains("<x>1920</x>\n      <y>0</y>\n      <scale>1.25</scale>\n      <monitor>"));
        assert!(x.contains("<scale>1</scale>\n      <primary>yes</primary>"));
        // Lo que se lee de vuelta es lo mismo.
        assert_eq!(de_monitors_xml(&x, &["DP-2".into(), "HDMI-A-2".into()]), ms);
        // Un monitor que GNOME no conoce: no se escribe nada.
        assert!(monitors_xml("", &ms, &specs[..1], |_| None).is_none());
    }

    #[test]
    fn conectores_de_drm() {
        let d = tempfile::tempdir().unwrap();
        for (n, s) in [
            ("card1-DP-2", "connected"),
            ("card1-HDMI-A-2", "connected"),
            ("card1-DP-1", "disconnected"),
            ("renderD128", ""),
        ] {
            fs::create_dir_all(d.path().join(n)).unwrap();
            fs::write(d.path().join(n).join("status"), format!("{s}\n")).unwrap();
        }
        assert_eq!(
            conectados(d.path()),
            vec!["DP-2".to_string(), "HDMI-A-2".to_string()]
        );
    }
}

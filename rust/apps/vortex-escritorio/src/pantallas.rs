//! `vortex-pantallas`: cada monitor, en su resolución nativa, a su frecuencia más alta (144, 165, 200, 240 Hz…).
//! Hyprland con `mode = "preferred"` usa el modo que la pantalla dice preferir, que en muchos monitores rápidos es
//! 60 Hz. Lo corre `hyprland.lua` al entrar y cada vez que se conecta un monitor.
//!
//! ```text
//! vortex-pantallas            ajusta todos los monitores
//! vortex-pantallas --probar   solo dice qué modo pondría a cada uno (no cambia nada)
//! ```
//!
//! No toca nada si el usuario puso sus propios monitores en `~/.config/vortex/hypr-mio.lua` (una línea
//! `hl.monitor`), los cambió desde Ajustes → Pantalla o los trajo de otro escritorio (`hypr-comunes.lua`): ahí
//! manda lo suyo.

use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;
use serde_json::value::RawValue;

use crate::decir;
use crate::estilos::Rutas;
use crate::hypr::hyprctl;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Monitor<'a> {
    name: String,
    #[serde(default)]
    disabled: bool,
    width: u32,
    height: u32,
    refresh_rate: f64,
    /// Tal como la escribe Hyprland («1.00»).
    #[serde(borrow)]
    scale: &'a RawValue,
    available_modes: Vec<String>,
    x: Option<i32>,
    y: Option<i32>,
}

/// El texto de los Hz de un modo «2560x1440@143.99Hz», si es de esta resolución.
fn hz_de(modo: &str, ancho: u32, alto: u32) -> Option<&str> {
    let (resolucion, hz) = modo.strip_suffix("Hz")?.split_once('@')?;
    let (w, h) = resolucion.split_once('x')?;
    (w.parse() == Ok(ancho) && h.parse() == Ok(alto) && solo_numero(hz)).then_some(hz)
}

fn solo_numero(t: &str) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit() || b == b'.') && t.parse::<f64>().is_ok()
}

impl Monitor<'_> {
    /// Los Hz más altos en la resolución que tiene ahora. Hyprland arranca con la que la pantalla prefiere, que es la
    /// nativa; la más grande de la lista puede no serlo (una tele o una VM ofrecen 4K o 5K de más). Hasta 240 si los
    /// hay, para no forzar modos raros de 360/480 Hz.
    fn mejor_hz(&self) -> Option<&str> {
        let todos: Vec<(f64, &str)> = self
            .available_modes
            .iter()
            .filter_map(|m| hz_de(m, self.width, self.height))
            .filter_map(|t| Some((t.parse().ok()?, t)))
            .collect();
        let mayor = |tope: f64| {
            todos
                .iter()
                .filter(|(n, _)| *n <= tope)
                .max_by(|a, b| a.0.total_cmp(&b.0))
        };
        mayor(240.5).or_else(|| mayor(f64::INFINITY)).map(|(_, t)| *t)
    }

    /// Solo cambian los Hz, así que se queda en su lugar: con «auto» se iba al final de la fila.
    fn lugar(&self) -> String {
        match (self.x, self.y) {
            (Some(x), Some(y)) => format!("{x}x{y}"),
            _ => "auto".into(),
        }
    }

    /// Solo nombres de salida normales (DP-1, HDMI-A-1, eDP-1…): van dentro de un comando de Lua.
    fn es_normal(&self) -> bool {
        !self.name.is_empty()
            && self
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            && solo_numero(self.scale.get())
    }
}

/// Una línea que empieza con `hl.monitor(`: el usuario puso ahí sus monitores.
fn trae_monitores(lua: &Path) -> bool {
    fs::read(lua).is_ok_and(|b| {
        String::from_utf8_lossy(&b).lines().any(|l| {
            l.trim_start()
                .strip_prefix("hl.monitor")
                .is_some_and(|r| r.trim_start().starts_with('('))
        })
    })
}

/// Si en Ajustes → Pantalla eligió una frecuencia (o modo, o resolución) para este monitor, se respeta.
fn lo_eligio(ajustes: &Value, monitor: &str) -> bool {
    let m = &ajustes["display"]["monitors"][monitor];
    ["framerate", "mode", "resolution"]
        .iter()
        .any(|k| !matches!(m[*k], Value::Null | Value::Bool(false)))
}

pub fn principal(args: &[String]) -> i32 {
    let probar = args.first().is_some_and(|a| a == "--probar");
    let config = Rutas::del_entorno().config;
    if !probar
        && ["mio", "comunes"]
            .iter()
            .any(|n| trae_monitores(&config.join(format!("vortex/hypr-{n}.lua"))))
    {
        return 0;
    }
    let Some(json) = hyprctl(&["monitors", "all", "-j"]) else {
        return 0;
    };
    let ajustes: Value = fs::read(config.join("serpantinum/settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    // Uno por uno: si de un monitor no se entiende algo, los demás se ajustan igual.
    let crudos: Vec<&RawValue> = serde_json::from_str(&json).unwrap_or_default();
    for m in crudos
        .iter()
        .filter_map(|c| serde_json::from_str::<Monitor>(c.get()).ok())
        .filter(|m| !m.disabled && m.es_normal())
    {
        let Some(hz) = m.mejor_hz() else { continue };
        let (nombre, escala) = (&m.name, m.scale.get());
        let modo = format!("{}x{}@{hz}", m.width, m.height);
        if probar {
            decir(&format!("{nombre} → {modo} (escala {escala})\n"));
            continue;
        }
        // Ya está en ese modo (con tolerancia de 0.5 Hz): no lo vuelve a poner.
        let ya = hz.parse::<f64>().is_ok_and(|h| (h - m.refresh_rate).abs() < 0.5);
        if ya || lo_eligio(&ajustes, nombre) {
            continue;
        }
        let orden = format!(
            "hl.monitor({{ output = \"{nombre}\", mode = \"{modo}\", position = \"{}\", scale = {escala} }})",
            m.lugar()
        );
        if hyprctl(&["eval", &orden]).is_none() {
            eprintln!("vortex-pantallas: no pude poner {nombre} en {modo}");
        }
    }
    0
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn solo_los_modos_de_su_resolucion() {
        assert_eq!(hz_de("2560x1440@143.99Hz", 2560, 1440), Some("143.99"));
        for malo in [
            "2560x1440@143.99",
            "3840x2160@60.00Hz",
            "2560x1440@.Hz",
            "2560x1440@1;xHz",
            "raro",
        ] {
            assert_eq!(hz_de(malo, 2560, 1440), None, "{malo}");
        }
    }

    #[test]
    fn se_queda_en_su_lugar() {
        let base =
            r#""name":"DP-1","width":2560,"height":1440,"refreshRate":60.0,"scale":1.00,"availableModes":[]"#;
        let con = format!("{{{base},\"x\":-2560,\"y\":0}}");
        let sin = format!("{{{base}}}");
        assert_eq!(serde_json::from_str::<Monitor>(&con).unwrap().lugar(), "-2560x0");
        assert_eq!(serde_json::from_str::<Monitor>(&sin).unwrap().lugar(), "auto");
    }

    #[test]
    fn lo_elegido_en_ajustes() {
        let a = json!({"display": {"monitors": {"DP-1": {"mode": "x"}, "DP-2": {"framerate": false}}}});
        assert!(lo_eligio(&a, "DP-1"));
        assert!(!lo_eligio(&a, "DP-2") && !lo_eligio(&a, "DP-3") && !lo_eligio(&Value::Null, "DP-1"));
    }
}

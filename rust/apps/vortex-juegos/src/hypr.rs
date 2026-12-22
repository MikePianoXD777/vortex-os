//! Lo que se le pregunta a Hyprland: el monitor con el foco y la ventana activa. Va por su socket (lo mismo que
//! `hyprctl -j`, sin lanzar nada); si no hay socket, con `hyprctl`.

use crate::comun;
use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

const LIMITE: Duration = Duration::from_secs(2);

fn conectar() -> Option<UnixStream> {
    let firma = comun::ruta_var("HYPRLAND_INSTANCE_SIGNATURE")?;
    let s = UnixStream::connect(
        comun::ruta_var("XDG_RUNTIME_DIR")?
            .join("hypr")
            .join(firma)
            .join(".socket.sock"),
    )
    .ok()?;
    s.set_read_timeout(Some(LIMITE)).ok()?;
    s.set_write_timeout(Some(LIMITE)).ok()?;
    Some(s)
}

fn pedir(que: &str) -> Value {
    let texto = if let Some(mut s) = conectar() {
        let mut t = Vec::new();
        let _ = s
            .write_all(format!("j/{que}").as_bytes())
            .and_then(|()| s.read_to_end(&mut t));
        String::from_utf8_lossy(&t).into_owned()
    } else {
        comun::salida("hyprctl", &[que, "-j"])
            .map(|s| s.1)
            .unwrap_or_default()
    };
    serde_json::from_str(&texto).unwrap_or(Value::Null)
}

/// ¿Sigue ahí Hyprland?
pub fn vive() -> bool {
    conectar().is_some() || comun::salida("hyprctl", &["version"]).is_some_and(|s| s.0)
}

/// El nombre del monitor con el foco.
pub fn monitor() -> Option<String> {
    monitor_en(&pedir("monitors"))
}

fn monitor_en(v: &Value) -> Option<String> {
    let m = v
        .as_array()?
        .iter()
        .find(|m| m["focused"].as_bool() == Some(true))?;
    m["name"].as_str().filter(|n| !n.is_empty()).map(String::from)
}

pub struct Ventana(Value);

pub fn ventana() -> Ventana {
    Ventana(pedir("activewindow"))
}

impl Ventana {
    pub fn completa(&self) -> bool {
        match &self.0["fullscreen"] {
            Value::Null | Value::Bool(false) => false,
            Value::Number(n) => n.as_f64() != Some(0.0),
            _ => true,
        }
    }

    /// El primero de esos campos que esté (el `//` de jq: uno vacío sí cuenta).
    pub fn texto(&self, campos: &[&str]) -> &str {
        campos
            .iter()
            .map(|c| &self.0[*c])
            .find(|v| !matches!(v, Value::Null | Value::Bool(false)))
            .and_then(Value::as_str)
            .unwrap_or("")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn el_monitor_con_el_foco() {
        let v = json!([{"name": "DP-2", "focused": false}, {"name": "HDMI-A-2", "focused": true}]);
        assert_eq!(monitor_en(&v).as_deref(), Some("HDMI-A-2"));
        assert_eq!(monitor_en(&json!([{"name": "DP-2", "focused": false}])), None);
        assert_eq!(monitor_en(&Value::Null), None);
    }

    #[test]
    fn la_ventana_activa() {
        let v = Ventana(json!({"class": "a", "initialTitle": null, "title": "b", "fullscreen": 2}));
        assert!(v.completa());
        assert_eq!(v.texto(&["initialTitle", "title", "class"]), "b");
        assert_eq!(
            Ventana(json!({"initialTitle": "", "class": "a"})).texto(&["initialTitle", "class"]),
            ""
        );
        for v in [json!({"fullscreen": 0}), json!({"fullscreen": false}), json!({})] {
            assert!(!Ventana(v).completa());
        }
        assert!(Ventana(json!({"fullscreen": true})).completa());
    }
}

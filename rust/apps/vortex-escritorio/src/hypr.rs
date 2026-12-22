//! Lo que se le pregunta y se le pide a Hyprland con `hyprctl` (lo usan el cambio de escritorio, `vortex-pantallas`,
//! `vortex-cerrar-app` y `vortex-sesiones`).

use std::process::{Command, Stdio};

use serde_json::Value;

/// Corre `hyprctl` y da lo que escribió, o nada si falló. Fuera de la sesión (sin `HYPRLAND_INSTANCE_SIGNATURE`)
/// habla con la primera que haya. `VORTEX_HYPRCTL` cambia el programa (pruebas).
pub fn hyprctl(args: &[&str]) -> Option<String> {
    let programa = std::env::var("VORTEX_HYPRCTL")
        .ok()
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "hyprctl".into());
    let mut c = Command::new(programa);
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none_or(|f| f.is_empty()) {
        c.args(["-i", "0"]);
    }
    let o = c
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Una ventana de `hyprctl clients -j`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ventana {
    pub direccion: String,
    pub clase: String,
    pub pid: u32,
    /// El número de su escritorio (los especiales son negativos).
    pub escritorio: i64,
    pub mapeada: bool,
}

/// Por qué no se pudieron ver las ventanas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallo {
    /// `hyprctl` no está o Hyprland no corre.
    NoResponde,
    /// Contestó algo que no es una lista.
    NoSeEntiende,
}

pub fn ventanas() -> Result<Vec<Ventana>, Fallo> {
    leer_ventanas(&hyprctl(&["clients", "-j"]).ok_or(Fallo::NoResponde)?)
}

fn leer_ventanas(t: &str) -> Result<Vec<Ventana>, Fallo> {
    let Ok(Value::Array(v)) = serde_json::from_str::<Value>(t) else {
        return Err(Fallo::NoSeEntiende);
    };
    let texto = |w: &Value, k: &str| w[k].as_str().unwrap_or_default().to_string();
    Ok(v.iter()
        .map(|w| Ventana {
            direccion: texto(w, "address"),
            clase: texto(w, "class"),
            pid: w["pid"].as_u64().and_then(|p| p.try_into().ok()).unwrap_or(0),
            escritorio: w["workspace"]["id"].as_i64().unwrap_or(0),
            mapeada: w["mapped"].as_bool().unwrap_or(false),
        })
        .collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_las_ventanas() {
        let v = leer_ventanas(
            r#"[{"address":"0x1","mapped":true,"class":"kitty","pid":10,"workspace":{"id":-98}},{"pid":-1}]"#,
        )
        .unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].pid, v[0].escritorio, v[0].mapeada), (10, -98, true));
        assert_eq!((v[1].pid, v[1].clase.as_str(), v[1].mapeada), (0, "", false));
        assert_eq!(leer_ventanas("no"), Err(Fallo::NoSeEntiende));
        assert_eq!(leer_ventanas("{}"), Err(Fallo::NoSeEntiende));
    }
}

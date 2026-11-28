//! Firmware al día (4.6): una vez al mes (`vortex-firmware.timer`) pregunta a fwupd si hay firmware nuevo para la
//! BIOS, el SSD, el ratón, el dock… y avisa con un botón que lo instala en una terminal. La lista de firmware la
//! pone al día `fwupd-refresh.timer` (de fwupd, encendido por `vortex actualizar`).

use crate::{avisar, existe, lanzar, salida};

/// Los equipos con firmware nuevo en la salida de `fwupdmgr get-updates --json`.
pub fn con_actualizacion(json: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    v.get("Devices")
        .and_then(|d| d.as_array())
        .map(|ds| {
            ds.iter()
                .filter(|d| {
                    d.get("Releases")
                        .and_then(|r| r.as_array())
                        .is_some_and(|r| !r.is_empty())
                })
                .filter_map(|d| d.get("Name").and_then(|n| n.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

pub fn principal(solo_ver: bool) -> i32 {
    if !existe("fwupdmgr") {
        if solo_ver {
            println!("fwupd no está instalado.");
        }
        return 0;
    }
    let lista = salida(
        "fwupdmgr",
        &[
            "get-updates",
            "--json",
            "--no-unreported-check",
            "--no-metadata-check",
        ],
    )
    .map(|j| con_actualizacion(&j))
    .unwrap_or_default();
    if solo_ver {
        if lista.is_empty() {
            println!("Tu firmware está al día.");
        } else {
            println!("Hay firmware nuevo para: {}", lista.join(", "));
        }
        return 0;
    }
    if lista.is_empty() {
        return 0;
    }
    let r = avisar(
        "system-software-update",
        "Hay firmware nuevo",
        &format!(
            "Para: {}. Arregla fallas y huecos de seguridad. Conecta el cargador antes de instalarlo.",
            lista.join(", ")
        ),
        &[("instalar", "Instalar"), ("despues", "Después")],
    );
    if r == "instalar" {
        lanzar(
            "kitty",
            &[
                "--title",
                "Firmware",
                "-e",
                "bash",
                "-c",
                "fwupdmgr update; echo; read -r -p 'Listo. Enter para cerrar (si pidió reiniciar, reinicia).' _",
            ],
        );
    }
    0
}

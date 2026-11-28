//! El QR de tu Wi-Fi (4.6): lo escaneas con la cámara del cel y se conecta sin escribir la contraseña. Está en
//! el lanzador («Compartir Wi-Fi») y en el panel de red. La imagen vive en la carpeta temporal de la sesión.

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

use crate::{avisar, lanzar, salida};

/// Escapa lo que el formato `WIFI:` reserva (`\ ; , : "`).
fn escapar(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            '\\' | ';' | ',' | ':' | '"' => vec!['\\', c],
            _ => vec![c],
        })
        .collect()
}

/// El texto del QR (el formato que leen las cámaras de Android y iPhone).
pub fn texto_qr(red: &str, seguridad: &str, clave: &str) -> String {
    let tipo = match seguridad {
        "" | "none" => "nopass",
        s if s.contains("wep") => "WEP",
        _ => "WPA",
    };
    if tipo == "nopass" {
        format!("WIFI:T:nopass;S:{};;", escapar(red))
    } else {
        format!("WIFI:T:{tipo};S:{};P:{};;", escapar(red), escapar(clave))
    }
}

/// La conexión Wi-Fi activa: (nombre de la conexión, red).
fn activa() -> Option<(String, String)> {
    let t = salida(
        "nmcli",
        &["-t", "-f", "NAME,TYPE", "connection", "show", "--active"],
    )?;
    let nombre = t.lines().find_map(|l| {
        let (n, tipo) = l.rsplit_once(':')?;
        (tipo == "802-11-wireless").then(|| n.replace("\\:", ":"))
    })?;
    let red = salida(
        "nmcli",
        &["-g", "802-11-wireless.ssid", "connection", "show", &nombre],
    )?;
    Some((nombre, red.trim().to_string()))
}

pub fn principal() -> i32 {
    let Some((conexion, red)) = activa() else {
        avisar(
            "network-wireless-offline",
            "Compartir Wi-Fi",
            "No estás conectado a ninguna red Wi-Fi.",
            &[],
        );
        return 1;
    };
    let seguridad = salida(
        "nmcli",
        &[
            "-g",
            "802-11-wireless-security.key-mgmt",
            "connection",
            "show",
            &conexion,
        ],
    )
    .unwrap_or_default();
    let seguridad = seguridad.trim();
    let clave = if seguridad.is_empty() {
        String::new()
    } else {
        let campo = if seguridad.contains("wep") {
            "802-11-wireless-security.wep-key0"
        } else {
            "802-11-wireless-security.psk"
        };
        match salida("nmcli", &["-s", "-g", campo, "connection", "show", &conexion]) {
            Some(c) if !c.trim().is_empty() => c.trim_end_matches('\n').to_string(),
            _ => {
                avisar(
                    "network-wireless",
                    "Compartir Wi-Fi",
                    "No pude leer la contraseña de esta red.",
                    &[],
                );
                return 1;
            }
        }
    };
    let Some(dir) = vortex_core::rutas::runtime() else {
        return 1;
    };
    let png = dir.join("wifi-qr.png");
    let qr = dir.join("wifi-qr-solo.png");
    let Ok(mut hijo) = Command::new("qrencode")
        .args(["-s", "12", "-m", "2", "-l", "M", "-o"])
        .arg(&qr)
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return 1;
    };
    if let Some(mut e) = hijo.stdin.take() {
        let _ = e.write_all(texto_qr(&red, seguridad, &clave).as_bytes());
    }
    if !hijo.wait().is_ok_and(|s| s.success()) {
        return 1;
    }
    // Debajo del código, el nombre de la red y la contraseña (por si el cel no tiene cámara que lea QR).
    let pie = if clave.is_empty() {
        format!("{red}\n(sin contraseña)")
    } else {
        format!("{red}\n{clave}")
    };
    // La letra: la sans-serif que tenga el equipo (fontconfig), no un nombre fijo que puede no estar.
    let letra = salida("fc-match", &["-f", "%{file}", "sans-serif"]).filter(|f| !f.is_empty());
    let mut c = Command::new("magick");
    c.arg(&qr)
        .args(["-gravity", "south", "-background", "white", "-splice", "0x150"]);
    if let Some(f) = &letra {
        c.arg("-font").arg(f);
    }
    let hecho = c
        .args(["-pointsize", "34", "-fill", "black"])
        .arg("-annotate")
        .arg("+0+30")
        .arg(&pie)
        .arg(&png)
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let imagen = if hecho { &png } else { &qr };
    lanzar("xdg-open", &[&imagen.to_string_lossy()]);
    // La contraseña no se queda en disco más de lo necesario.
    let _ = fs::remove_file(if hecho { &qr } else { &png });
    0
}

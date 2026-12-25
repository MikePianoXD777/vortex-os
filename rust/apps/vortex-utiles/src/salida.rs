//! Cambiar entre bocinas y audífonos (Super+Shift+B): pasa a la siguiente salida de audio de verdad, se lleva lo
//! que ya está sonando y avisa cuál quedó. Solo corre al presionar el atajo.
//!
//! Una «salida» es cada puerto conectado de cada tarjeta: en muchas PCs las bocinas y los audífonos son el mismo
//! dispositivo con dos puertos. Las virtuales (la del ecualizador, las de grabar) no cuentan.

use std::process::{Command, Stdio};

use serde_json::Value;
use vortex_core::idioma::Textos;

use crate::APP;

#[derive(Debug, Clone, PartialEq)]
pub struct Salida {
    pub sink: String,
    pub indice: u64,
    pub puerto: Option<String>,
    pub descripcion: String,
    pub detalle: String,
    pub clase: Clase,
    activa: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clase {
    Bocinas,
    Audifonos,
    Pantalla,
}

fn texto<'a>(v: &'a Value, clave: &str) -> &'a str {
    v.get(clave).and_then(Value::as_str).unwrap_or("")
}

fn clase(sink: &Value, puerto: &Value) -> Clase {
    let props = &sink["properties"];
    let nombre = texto(sink, "name");
    let p = texto(puerto, "name").to_lowercase();
    let forma = texto(props, "device.form_factor").to_lowercase();
    let suena_a_audifonos = |t: &str| {
        [
            "headphone",
            "headset",
            "audífono",
            "audifono",
            "auricular",
            "earbud",
        ]
        .iter()
        .any(|x| t.contains(x))
    };
    if nombre.contains("hdmi") || p.contains("hdmi") {
        Clase::Pantalla
    } else if p.contains("speaker") && !suena_a_audifonos(&forma) && !nombre.starts_with("bluez_output") {
        Clase::Bocinas
    } else if suena_a_audifonos(&p)
        || suena_a_audifonos(&forma)
        || matches!(forma.as_str(), "hands-free" | "handset")
        || (nombre.starts_with("bluez_output")
            && !matches!(forma.as_str(), "speaker" | "portable" | "car" | "hifi"))
        || (texto(props, "device.bus") == "usb"
            && suena_a_audifonos(&texto(sink, "description").to_lowercase()))
    {
        Clase::Audifonos
    } else {
        Clase::Bocinas
    }
}

/// Las salidas de verdad, en el orden en que las da el sistema.
pub fn salidas(sinks: &[Value]) -> Vec<Salida> {
    let mut v = Vec::new();
    for s in sinks {
        let props = &s["properties"];
        let nombre = texto(s, "name");
        // Lo virtual (easyeffects_sink, auto_null, salidas para grabar o combinar) no tiene aparato detrás.
        let aparato = !texto(props, "device.api").is_empty() || !texto(props, "device.bus").is_empty();
        if nombre.is_empty() || !aparato || nombre.starts_with("easyeffects") {
            continue;
        }
        let descripcion = Some(texto(props, "device.description"))
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| texto(s, "description"))
            .to_string();
        let indice = s["index"].as_u64().unwrap_or(u64::MAX);
        let puertos: &[Value] = s["ports"].as_array().map_or(&[], Vec::as_slice);
        let una = |puerto: &Value, activa: bool| Salida {
            sink: nombre.to_string(),
            indice,
            puerto: Some(texto(puerto, "name").to_string()).filter(|p| !p.is_empty()),
            descripcion: descripcion.clone(),
            detalle: texto(puerto, "description").to_string(),
            clase: clase(s, puerto),
            activa,
        };
        if puertos.is_empty() {
            v.push(una(&Value::Null, true));
            continue;
        }
        // Un HDMI sin nada conectado dice «not available».
        for p in puertos
            .iter()
            .filter(|p| texto(p, "availability") != "not available")
        {
            v.push(una(p, texto(s, "active_port") == texto(p, "name")));
        }
    }
    v
}

/// A cuál toca pasar: la que sigue a la que está puesta (la primera si la puesta no es de verdad).
pub fn siguiente<'a>(salidas: &'a [Salida], defecto: &str) -> Option<&'a Salida> {
    if salidas.is_empty() {
        return None;
    }
    let actual = salidas
        .iter()
        .position(|s| s.sink == defecto && s.activa)
        .or_else(|| salidas.iter().position(|s| s.sink == defecto));
    Some(&salidas[actual.map_or(0, |i| (i + 1) % salidas.len())])
}

/// Lo que ya está sonando en otra salida de verdad. Lo que va al ecualizador se queda ahí: él sigue a la
/// salida por defecto.
pub fn por_mover(sonando: &[Value], salidas: &[Salida], destino: u64) -> Vec<u64> {
    sonando
        .iter()
        .filter(|s| {
            s["sink"]
                .as_u64()
                .is_some_and(|d| d != destino && salidas.iter().any(|x| x.indice == d))
        })
        .filter_map(|s| s["index"].as_u64())
        .collect()
}

/// pactl, con los números sin comas (si no, el JSON sale roto en español).
fn pactl(args: &[&str]) -> Option<String> {
    let o = Command::new("pactl")
        .args(args)
        .env_remove("LC_ALL")
        .env("LC_NUMERIC", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

fn lista(que: &str) -> Option<Vec<Value>> {
    serde_json::from_str(&pactl(&["-f", "json", "list", que])?).ok()
}

/// Un solo aviso: el anterior se cierra antes de mandar el nuevo. Reemplazarlo (`-r`) no sirve: el escritorio
/// no vuelve a contar el tiempo y el segundo se iba casi al salir.
fn avisar_salida(icono: &str, titulo: &str, cuerpo: &str) {
    let marca = vortex_core::rutas::runtime().map(|d| d.join("vortex-salida.aviso"));
    let anterior = marca
        .as_deref()
        .and_then(|m| std::fs::read_to_string(m).ok())
        .and_then(|t| t.trim().parse::<u32>().ok());
    if let Some(n) = anterior {
        let _ = crate::correr(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest=org.freedesktop.Notifications",
                "--object-path=/org/freedesktop/Notifications",
                "--method=org.freedesktop.Notifications.CloseNotification",
                &n.to_string(),
            ],
        );
    }
    let o = Command::new("notify-send")
        .args([
            "-a", APP, "-i", icono, "-t", "2500", "-u", "low", "-p", titulo, cuerpo,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    if let (Ok(o), Some(m)) = (o, marca)
        && o.status.success()
    {
        let _ = std::fs::write(m, o.stdout);
    }
}

pub fn principal() -> i32 {
    let t = Textos::cargar();
    let Some(sinks) = lista("sinks") else {
        avisar_salida(
            "audio-card",
            &t.t(
                "volumepopup.salida.sin_sonido",
                "The sound system isn't responding",
            ),
            "",
        );
        return 1;
    };
    let salidas = salidas(&sinks);
    let defecto = pactl(&["get-default-sink"]).unwrap_or_default();
    let defecto = defecto.trim();
    let Some(nueva) = siguiente(&salidas, defecto) else {
        avisar_salida(
            "audio-card",
            &t.t("volumepopup.salida.ninguna", "There's no audio output"),
            "",
        );
        return 1;
    };

    if nueva.sink != defecto && pactl(&["set-default-sink", &nueva.sink]).is_none() {
        avisar_salida(
            "audio-card",
            &t.t("volumepopup.salida.fallo", "Couldn't switch the audio output"),
            &nueva.descripcion,
        );
        return 1;
    }
    if let Some(p) = &nueva.puerto {
        let _ = pactl(&["set-sink-port", &nueva.sink, p]);
    }
    for i in por_mover(&lista("sink-inputs").unwrap_or_default(), &salidas, nueva.indice) {
        // Algunos programas no se dejan mover; los demás sí pasan.
        let _ = pactl(&["move-sink-input", &i.to_string(), &nueva.sink]);
    }

    let (icono, nombre) = match nueva.clase {
        Clase::Bocinas => ("audio-speakers", t.t("volumepopup.salida.bocinas", "Speakers")),
        Clase::Audifonos => (
            "audio-headphones",
            t.t("volumepopup.salida.audifonos", "Headphones"),
        ),
        Clase::Pantalla => ("video-display", t.t("volumepopup.salida.pantalla", "Screen")),
    };
    let mut cuerpo = nueva.descripcion.clone();
    if !nueva.detalle.is_empty() {
        cuerpo = format!("{cuerpo} · {}", nueva.detalle);
    }
    if salidas.len() == 1 {
        cuerpo = format!(
            "{}\n{cuerpo}",
            t.t("volumepopup.salida.unica", "It's the only audio output")
        );
    }
    avisar_salida(icono, &nombre, &cuerpo);
    0
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn pc() -> Vec<Value> {
        vec![
            json!({"index": 30, "name": "easyeffects_sink", "description": "Easy Effects Sink", "properties": {}}),
            json!({"index": 31, "name": "auto_null", "properties": {}}),
            json!({"index": 40, "name": "alsa_output.pci.analog-stereo", "description": "Audio interno",
                "properties": {"device.api": "alsa", "device.description": "Audio interno"},
                "active_port": "analog-output-lineout",
                "ports": [
                    {"name": "analog-output-lineout", "description": "Line Out", "availability": "availability unknown"},
                    {"name": "analog-output-headphones", "description": "Headphones", "availability": "available"}]}),
            json!({"index": 41, "name": "alsa_output.pci.hdmi-stereo", "properties": {"device.api": "alsa"},
                "active_port": "hdmi-output-0",
                "ports": [{"name": "hdmi-output-0", "description": "HDMI", "availability": "not available"}]}),
            json!({"index": 50, "name": "bluez_output.AA_BB", "description": "WH-1000XM4",
                "properties": {"device.api": "bluez5", "device.form_factor": "headset"}, "ports": []}),
        ]
    }

    #[test]
    fn solo_las_de_verdad_y_conectadas() {
        let s = salidas(&pc());
        let n: Vec<_> = s.iter().map(|x| (x.indice, x.clase)).collect();
        assert_eq!(
            n,
            [
                (40, Clase::Bocinas),
                (40, Clase::Audifonos),
                (50, Clase::Audifonos)
            ]
        );
    }

    #[test]
    fn da_la_vuelta_por_puertos_y_aparatos() {
        let mut sinks = pc();
        let s = salidas(&sinks);
        let a = siguiente(&s, "alsa_output.pci.analog-stereo").unwrap();
        assert_eq!(a.puerto.as_deref(), Some("analog-output-headphones"));
        sinks[2]["active_port"] = json!("analog-output-headphones");
        let s = salidas(&sinks);
        assert_eq!(siguiente(&s, "alsa_output.pci.analog-stereo").unwrap().indice, 50);
        assert_eq!(siguiente(&s, "bluez_output.AA_BB").unwrap().indice, 40);
        // La puesta es virtual o ya no existe: la primera.
        assert_eq!(siguiente(&s, "easyeffects_sink").unwrap().indice, 40);
        assert_eq!(siguiente(&[], "x"), None);
    }

    #[test]
    fn mueve_lo_que_suena_menos_lo_del_ecualizador() {
        let s = salidas(&pc());
        let sonando = vec![
            json!({"index": 1, "sink": 40}),
            json!({"index": 2, "sink": 30}),
            json!({"index": 3, "sink": 50}),
        ];
        assert_eq!(por_mover(&sonando, &s, 50), [1]);
        assert_eq!(por_mover(&sonando, &s, 40), [3]);
    }

    #[test]
    fn bocinas_bluetooth_no_son_audifonos() {
        let s = salidas(&[json!({"index": 1, "name": "bluez_output.CC", "properties":
            {"device.api": "bluez5", "device.form_factor": "speaker"}})]);
        assert_eq!(s[0].clase, Clase::Bocinas);
    }
}

//! Lo que Claude puede ver del escritorio: la pantalla, las ventanas, el portapapeles, el historial de la
//! terminal y el estado del sistema. Cada cosa avisa con una notificación.

use crate::json::{self, J, obj, v};
use crate::util::{
    Args, Error, MAX_TEXTO, Resultado, avisar, ejecutar, ejecutar_bytes, entero, estado_vortex, formato_g,
    home, hyprctl, largo, numero, revisar_permiso, texto,
};
use serde_json::{Value, json};

pub fn ver_pantalla(args: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    let escala = numero(args, "escala", 0.5)?.clamp(0.2, 1.0);
    let mut cmd: Vec<String> = ["grim", "-t", "jpeg", "-q", "75"].map(String::from).to_vec();
    let mut monitor = match args.get("monitor") {
        Some(m) if crate::util::verdad(Some(m)) => Some(crate::util::str_python(m)),
        _ => None,
    };
    let mut factor = 1.0; // escala del monitor en Hyprland (grim -s es relativo al tamaño lógico)
    if let Ok(Value::Array(monitores)) = hyprctl(&["monitors"]) {
        let m = match &monitor {
            Some(nombre) => monitores
                .iter()
                .find(|m| m.get("name").and_then(Value::as_str) == Some(nombre)),
            None => {
                // Por defecto, solo el monitor donde está el usuario.
                let m = monitores.iter().find(|m| crate::util::verdad(m.get("focused")));
                if let Some(m) = m {
                    monitor = m.get("name").map(crate::util::str_python);
                }
                m
            }
        };
        if let Some(m) = m {
            factor = match m.get("scale") {
                Some(s) if crate::util::verdad(Some(s)) => crate::util::a_numero(s).unwrap_or(1.0),
                _ => 1.0,
            };
        }
    }
    // Con escala 1 la captura sale a la resolución real del monitor, también en pantallas HiDPI.
    cmd.push("-s".into());
    cmd.push(formato_g(redondear4(escala * factor)));
    if let Some(m) = &monitor {
        cmd.push("-o".into());
        cmd.push(m.clone());
    }
    cmd.push("-".into());
    let refs: Vec<&str> = cmd.iter().map(String::as_str).collect();
    let imagen = ejecutar_bytes(&refs, 15)?;
    avisar("Claude miró tu pantalla");
    let en = monitor
        .as_ref()
        .map(|m| format!(" del monitor {m}"))
        .unwrap_or_default();
    let coma = monitor
        .as_ref()
        .map(|m| format!(", monitor={m}"))
        .unwrap_or_default();
    Ok(vec![
        json!({"type": "image", "data": crate::base64::codificar(&imagen), "mimeType": "image/jpeg"}),
        texto(format!(
            "Captura al {} % de resolución{en}. Para hacer clic en algo de esta imagen (acción «clic» de Miku): \
             x,y en píxeles de ESTA imagen, escala={}{coma}.",
            entero(escala * 100.0),
            formato_g(redondear4(escala))
        )),
    ])
}

/// `round(x, 4)`.
fn redondear4(x: f64) -> f64 {
    (x * 10_000.0).round() / 10_000.0
}

fn ventana_enfocada(clientes: Option<&Value>) -> Resultado<Value> {
    let v = hyprctl(&["activewindow"])?;
    if crate::util::verdad(Some(&v)) {
        return Ok(v);
    }
    // Con el foco en un panel del shell, activewindow sale vacío: se usa la última ventana enfocada.
    let propios;
    let clientes = match clientes {
        Some(c) => c,
        None => {
            propios = hyprctl(&["clients"])?;
            &propios
        }
    };
    Ok(clientes
        .as_array()
        .and_then(|l| {
            l.iter()
                .find(|c| c.get("focusHistoryID").and_then(Value::as_i64) == Some(0))
        })
        .cloned()
        .unwrap_or_else(|| json!({})))
}

fn campo(v: &Value, k: &str) -> Value {
    v.get(k).cloned().unwrap_or(Value::Null)
}

fn escritorio(c: &Value) -> Value {
    match c.get("workspace") {
        Some(w) if crate::util::verdad(Some(w)) => campo(w, "name"),
        _ => Value::Null,
    }
}

pub fn ventana_activa(_: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    let v = ventana_enfocada(None)?;
    avisar("Claude vio tu ventana activa");
    if !crate::util::verdad(Some(&v)) {
        return Ok(vec![texto("No hay ninguna ventana enfocada.")]);
    }
    let mut pares: Vec<(String, J)> = [
        "class",
        "title",
        "pid",
        "floating",
        "fullscreen",
        "size",
        "xwayland",
    ]
    .iter()
    .map(|k| (k.to_string(), J::V(campo(&v, k))))
    .collect();
    pares.push(("workspace".into(), J::V(escritorio(&v))));
    Ok(vec![texto(json::dumps(&J::Obj(pares), Some(1)))])
}

pub fn ventanas(_: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    let clientes = hyprctl(&["clients"])?;
    let activa = campo(&ventana_enfocada(Some(&clientes))?, "address");
    avisar("Claude vio tus ventanas");
    let mut lista: Vec<(String, J)> = clientes
        .as_array()
        .map(|l| l.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|c| {
            c.get("mapped")
                .map(|m| crate::util::verdad(Some(m)))
                .unwrap_or(true)
        })
        .map(|c| {
            let ws = escritorio(c);
            (
                crate::util::str_python(&ws),
                obj([
                    ("workspace", J::V(ws)),
                    ("class", J::V(campo(c, "class"))),
                    ("title", J::V(campo(c, "title"))),
                    ("enfocada", v(campo(c, "address") == activa)),
                ]),
            )
        })
        .collect();
    // sort estable por str(workspace), como Python
    lista.sort_by(|a, b| a.0.cmp(&b.0));
    let l = J::Lista(lista.into_iter().map(|(_, j)| j).collect());
    Ok(vec![texto(json::dumps(&l, Some(1)))])
}

pub fn portapapeles(_: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    let Ok(mut contenido) = ejecutar(&["wl-paste", "--no-newline", "--type", "text"], 15) else {
        return Ok(vec![texto("El portapapeles está vacío o no tiene texto.")]);
    };
    avisar("Claude leyó tu portapapeles");
    let n = largo(&contenido);
    if n > MAX_TEXTO {
        contenido = format!(
            "{}\n… (recortado, {n} caracteres en total)",
            crate::util::cortar(&contenido, MAX_TEXTO)
        );
    }
    Ok(vec![texto(contenido)])
}

pub fn historial_terminal(args: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    let n = entero(numero(args, "cantidad", 20.0)?).clamp(1, 200);
    // --reverse deja lo más reciente al final sin invertir las líneas de un comando multilínea.
    let de_fish: Vec<String> = ejecutar(&["fish", "-c", &format!("history --max {n} --reverse")], 15)
        .map(|salida| salida.lines().map(String::from).collect())
        .unwrap_or_default();
    // Sin fish, o con su historial vacío (usa bash y fish solo está instalado): el de bash.
    let lineas = if de_fish.is_empty() {
        std::fs::read(home().join(".bash_history"))
            .map(|b| {
                let t = String::from_utf8_lossy(&b).into_owned();
                let todas: Vec<String> = t.lines().map(String::from).collect();
                let desde = todas.len().saturating_sub(n as usize);
                todas[desde..].to_vec()
            })
            .unwrap_or_default()
    } else {
        de_fish
    };
    avisar("Claude leyó tus últimos comandos");
    let t = lineas.join("\n");
    Ok(vec![texto(if t.is_empty() {
        "Historial vacío.".to_string()
    } else {
        t
    })])
}

pub fn estado_sistema(_: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?; // los nombres de proceso delatan lo que hace el usuario: también se cortan en pausa
    let proc = std::env::var("VORTEX_MCP_PROC").unwrap_or_else(|_| "/proc".into());
    let meminfo = std::fs::read_to_string(format!("{proc}/meminfo")).map_err(|e| Error(e.to_string()))?;
    let mut mem = std::collections::HashMap::new();
    for linea in meminfo.lines() {
        if let Some((k, v)) = linea.split_once(':')
            && let Some(n) = v.split_whitespace().next().and_then(|x| x.parse::<i64>().ok())
        {
            mem.insert(k.to_string(), n / 1024);
        }
    }
    let total = *mem.get("MemTotal").ok_or_else(|| Error("'MemTotal'".into()))?;
    let disponible = *mem
        .get("MemAvailable")
        .ok_or_else(|| Error("'MemAvailable'".into()))?;
    let carga: Vec<String> = std::fs::read_to_string(format!("{proc}/loadavg"))
        .map_err(|e| Error(e.to_string()))?
        .split_whitespace()
        .take(3)
        .map(String::from)
        .collect();
    let top: Vec<String> = ejecutar(
        &["ps", "-eo", "comm,pid,%cpu,rss", "--sort=-%cpu", "--no-headers"],
        15,
    )?
    .lines()
    .take(8)
    .map(|l| format!("  {}", l.split_whitespace().collect::<Vec<_>>().join(" ")))
    .collect();
    let nucleos = crate::util::nucleos();
    let mut lineas = vec![
        format!("RAM: {} MB usados de {total} MB", total - disponible),
        format!("Carga (1/5/15 min): {} · núcleos: {nucleos}", carga.join(" ")),
        format!(
            "Modo juego: {}",
            if estado_vortex().join("modo-juego").exists() {
                "sí"
            } else {
                "no"
            }
        ),
        "Procesos con más CPU (nombre, pid, %cpu, RSS en KB):".to_string(),
    ];
    lineas.extend(top);
    Ok(vec![texto(lineas.join("\n"))])
}

//! Aviso cuando una app se cierra de golpe (4.6). systemd-coredump guarda cada programa que truena en
//! `/var/lib/systemd/coredump`; `vortex-cierres.path` vigila esa carpeta y corre esto, que avisa solo de las apps
//! que abres tú (las que tienen su ícono en el lanzador: un proceso interno que truena no le dice nada a nadie) y
//! ofrece crear el reporte de «Algo no funciona». Una vez por hora por app, como mucho.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{avisar, salida};

const UNA_HORA_US: u64 = 3600 * 1_000_000;
const GENERICOS: &[&str] = &[
    "flatpak",
    "sh",
    "bash",
    "env",
    "java",
    "node",
    "electron",
    "wine",
    "gtk-launch",
];

/// Un programa que tronó.
#[derive(Debug, Clone, PartialEq)]
pub struct Cierre {
    pub tiempo: u64,
    pub pid: u64,
    pub uid: u64,
    pub exe: String,
}

/// Lo de `coredumpctl --json=short list`.
pub fn leer_lista(json: &str) -> Vec<Cierre> {
    let Ok(serde_json::Value::Array(v)) = serde_json::from_str(json) else {
        return Vec::new();
    };
    v.iter()
        .filter_map(|e| {
            Some(Cierre {
                tiempo: e.get("time")?.as_u64()?,
                pid: e.get("pid")?.as_u64()?,
                uid: e.get("uid")?.as_u64()?,
                exe: e.get("exe")?.as_str()?.to_string(),
            })
        })
        .collect()
}

/// El nombre de cada app del lanzador, por el programa que corre su `Exec=` («firefox» → «Firefox»).
pub fn apps_del_lanzador(carpetas: &[PathBuf]) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for c in carpetas {
        let Ok(es) = fs::read_dir(c) else { continue };
        for e in es.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "desktop") {
                continue;
            }
            let Ok(t) = fs::read_to_string(&p) else { continue };
            // Los intérpretes y lanzadores genéricos no dicen qué app es (un «python3» que truena casi
            // nunca es la app que se lanza con él).
            // Las de Flatpak se lanzan con «flatpak run ID»: el programa que truena se llama como su ID (el
            // nombre del .desktop), p. ej. «/app/share/codium/com.vscodium.codium».
            if let Some((programa, nombre)) = leer_desktop(&t)
                && programa == "flatpak"
                && let Some(id) = p.file_stem()
            {
                m.entry(id.to_string_lossy().into_owned()).or_insert(nombre);
                continue;
            }
            if let Some((programa, nombre)) = leer_desktop(&t)
                && !GENERICOS.contains(&programa.as_str())
                && !programa.starts_with("python")
            {
                m.entry(programa).or_insert(nombre);
            }
        }
    }
    m
}

/// (programa de `Exec=`, `Name[es]=` o `Name=`) de la sección principal de un .desktop.
pub fn leer_desktop(t: &str) -> Option<(String, String)> {
    let (mut exec, mut nombre, mut nombre_es, mut en_principal) = (None, None, None, false);
    for l in t.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            en_principal = l == "[Desktop Entry]";
            continue;
        }
        if !en_principal {
            continue;
        }
        if let Some(v) = l.strip_prefix("Exec=") {
            exec = programa_de(v);
        } else if let Some(v) = l.strip_prefix("Name=") {
            nombre = Some(v.to_string());
        } else if let Some(v) = l.strip_prefix("Name[es]=") {
            nombre_es = Some(v.to_string());
        }
    }
    Some((exec?, nombre_es.or(nombre)?))
}

/// El nombre del programa de una línea de comandos (sin `env VAR=…` ni la ruta).
pub fn programa_de(linea: &str) -> Option<String> {
    linea
        .split_whitespace()
        .map(|t| t.trim_matches(|c| c == '"' || c == '\''))
        .find(|t| *t != "env" && !t.contains('='))
        .and_then(|t| t.rsplit('/').next())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

/// El nombre de la app que tronó, si es una del lanzador. Para los programas de Python, Java o Node se mira
/// también el script que corrían.
pub fn nombre_app(exe: &str, linea: Option<&str>, apps: &HashMap<String, String>) -> Option<String> {
    let base = exe.rsplit('/').next().unwrap_or(exe);
    if let Some(n) = apps.get(base) {
        return Some(n.clone());
    }
    linea?
        .split_whitespace()
        .take(4)
        .filter(|t| !t.starts_with('-'))
        .filter_map(|t| t.trim_matches(['\'', '"', '$']).rsplit('/').next())
        .find_map(|t| apps.get(t).cloned())
}

fn carpetas_apps() -> Vec<PathBuf> {
    let datos = vortex_core::rutas::datos();
    let local = datos.parent().map(Path::to_path_buf).unwrap_or_default();
    vec![
        local.join("applications"),
        local.join("flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        PathBuf::from("/usr/share/applications"),
    ]
}

fn ahora_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

pub fn principal() -> i32 {
    let estado = vortex_core::rutas::estado();
    let _ = fs::create_dir_all(&estado);
    let visto_f = estado.join("cierres-visto");
    let avisos_f = estado.join("cierres-avisos");
    let ahora = ahora_us();
    // La primera vez cuenta lo de los últimos 5 minutos (el cierre que despertó a la vigilancia), no lo de antes.
    let visto = fs::read_to_string(&visto_f)
        .ok()
        .and_then(|t| t.trim().parse::<u64>().ok())
        .unwrap_or(ahora.saturating_sub(300 * 1_000_000));
    let desde = format!("--since=@{}", visto / 1_000_000);
    let uid: u64 = salida("id", &["-u"])
        .and_then(|u| u.trim().parse().ok())
        .unwrap_or(u64::MAX);
    // La vigilancia despierta cuando aparece el archivo del coredump, a veces un instante antes de que el registro
    // lo tenga: se pregunta unas veces más.
    let mut lista: Vec<Cierre> = Vec::new();
    for intento in 0..6 {
        if intento > 0 {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        lista = salida("coredumpctl", &["--json=short", "--no-pager", "list", &desde])
            .map(|j| leer_lista(&j))
            .unwrap_or_default()
            .into_iter()
            .filter(|c| c.tiempo > visto && c.uid == uid)
            .collect();
        if !lista.is_empty() {
            break;
        }
    }
    let _ = fs::write(
        &visto_f,
        lista
            .iter()
            .map(|c| c.tiempo)
            .max()
            .unwrap_or(visto)
            .max(visto)
            .to_string(),
    );
    if lista.is_empty() {
        return 0;
    }
    let apps = apps_del_lanzador(&carpetas_apps());
    let mut avisados: HashMap<String, u64> = fs::read_to_string(&avisos_f)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter_map(|(n, t)| Some((n.to_string(), t.parse().ok()?)))
        .collect();
    let mut nombres = Vec::new();
    for c in &lista {
        let linea = salida("coredumpctl", &["info", "--no-pager", &c.pid.to_string()]).and_then(|t| {
            t.lines().find_map(|l| {
                l.trim()
                    .strip_prefix("Command Line:")
                    .map(|s| s.trim().to_string())
            })
        });
        let Some(n) = nombre_app(&c.exe, linea.as_deref(), &apps) else {
            continue;
        };
        if avisados
            .get(&n)
            .is_some_and(|t| ahora.saturating_sub(*t) < UNA_HORA_US)
            || nombres.contains(&n)
        {
            continue;
        }
        avisados.insert(n.clone(), ahora);
        nombres.push(n);
    }
    let texto: String = avisados.iter().map(|(n, t)| format!("{n}\t{t}\n")).collect();
    let _ = fs::write(&avisos_f, texto);
    if nombres.is_empty() {
        return 0;
    }
    let titulo = match nombres.as_slice() {
        [uno] => format!("«{uno}» se cerró de golpe"),
        _ => format!("Se cerraron de golpe: {}", nombres.join(", ")),
    };
    let r = avisar(
        "dialog-warning",
        &titulo,
        "Puede que se haya perdido lo que no guardaste. Si vuelve a pasar, un reporte ayuda a arreglarlo.",
        &[("reporte", "Crear reporte")],
    );
    if r == "reporte" {
        let dice = Command::new("vortex-reporte")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "No se pudo crear el reporte.".to_string());
        avisar("document-save", "Reporte", &dice, &[]);
    }
    0
}

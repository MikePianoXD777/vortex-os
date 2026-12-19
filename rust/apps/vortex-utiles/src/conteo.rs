//! `conteo` (5.1.7): cuántas PCs usan Vortexine's, sin saber quién. Como el «countme» de Fedora: una vez por
//! semana la PC avisa «una más esta semana» con la versión y la edición (gratis o Reimagined). **No manda ningún
//! identificador**: ni machine-id, ni usuario, ni nombre de la PC, ni nada que permita saber que dos avisos son
//! de la misma PC. El servidor solo suma; no guarda la IP.
//!
//! Viene prendido y se apaga con `vortex conteo apagar` (o se vuelve a prender con `vortex conteo prender`). La
//! primera vez avisa una sola vez qué es y cómo apagarlo. Lo llama el temporizador `vortex-conteo.timer`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::semana::semana_iso;
#[cfg(test)]
use crate::semana::{dias_desde_epoca, fecha};

/// El servidor (código en `servidor/conteo/`, público para que se pueda ver qué guarda).
pub const SERVIDOR: &str = "https://vortex-conteo.vortexine.workers.dev";

/// Lo único que se manda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aviso {
    /// Semana ISO, por ejemplo "2026-W51".
    pub semana: String,
    /// Versión de Vortexine's (VERSION de /etc/os-release), por ejemplo "5.1.6".
    pub version: String,
    /// "gratis" o "reimagined".
    pub edicion: &'static str,
}

impl Aviso {
    pub fn json(&self) -> String {
        serde_json::json!({
            "semana": self.semana,
            "version": self.version,
            "edicion": self.edicion,
        })
        .to_string()
    }
}

/// Dónde se guarda lo poquito que hace falta: si está apagado y la última semana avisada.
fn carpeta() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("vortex").join("conteo")
}

pub fn apagado(dir: &Path) -> bool {
    dir.join("apagado").exists()
}

/// La versión, de VERSION en os-release (solo números y puntos; si no, "desconocida").
pub fn version_de(os_release: &str) -> String {
    let v = os_release
        .lines()
        .find_map(|l| l.strip_prefix("VERSION="))
        .map(|v| v.trim().trim_matches('"').to_string())
        .unwrap_or_default();
    if !v.is_empty() && v.len() <= 16 && v.chars().all(|c| c.is_ascii_digit() || c == '.') {
        v
    } else {
        "desconocida".into()
    }
}

/// Reimagined si su paquete está instalado.
fn edicion() -> &'static str {
    let si = Command::new("pacman")
        .args(["-Q", "vortex-reimagined"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if si { "reimagined" } else { "gratis" }
}

fn hoy() -> i64 {
    let s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    i64::try_from(s / 86_400).unwrap_or(0)
}

/// Lo que haría `enviar` ahora: None si está apagado o si esta semana ya avisó.
pub fn pendiente(dir: &Path, os_release: &str, dias: i64, edicion: &'static str) -> Option<Aviso> {
    if apagado(dir) {
        return None;
    }
    let semana = semana_iso(dias);
    let ultima = fs::read_to_string(dir.join("ultima-semana")).unwrap_or_default();
    if ultima.trim() == semana {
        return None;
    }
    Some(Aviso {
        semana,
        version: version_de(os_release),
        edicion,
    })
}

/// POST sin nada más que el JSON: sin cookies, sin encabezados propios, sin seguir redirecciones.
fn mandar(cuerpo: &str) -> bool {
    let hijo = Command::new("curl")
        .args([
            "-sS",
            "-f",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--connect-timeout",
            "15",
            "--max-time",
            "30",
            "-A",
            "vortexine-conteo",
            "-H",
            "content-type: application/json",
            "--data-binary",
            "@-",
            "-o",
            "/dev/null",
        ])
        .arg(format!("{SERVIDOR}/contar"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut hijo) = hijo else { return false };
    if let Some(mut e) = hijo.stdin.take() {
        let _ = e.write_all(cuerpo.as_bytes());
    }
    hijo.wait().is_ok_and(|s| s.success())
}

/// La primera vez (y solo una) avisa qué es y cómo apagarlo.
fn avisar_una_vez(dir: &Path) {
    let marca = dir.join("avisado");
    if marca.exists() {
        return;
    }
    crate::lanzar(
        "notify-send",
        &[
            "-a",
            crate::APP,
            "-i",
            "dialog-information",
            "Vortexine's cuenta cuántas PCs lo usan",
            "Una vez por semana avisa «una PC más», con la versión. Sin tu nombre ni nada que diga que eres tú. \
             Para apagarlo: vortex conteo apagar",
        ],
    );
    let _ = fs::write(marca, "");
}

fn enviar() -> i32 {
    if Path::new("/etc/vortex/live").exists() {
        return 0; // el USB en vivo no cuenta
    }
    let dir = carpeta();
    let _ = fs::create_dir_all(&dir);
    let os = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let Some(aviso) = pendiente(&dir, &os, hoy(), edicion()) else {
        return 0;
    };
    avisar_una_vez(&dir);
    if mandar(&aviso.json()) {
        let _ = fs::write(dir.join("ultima-semana"), &aviso.semana);
    }
    0 // sin internet se intenta en la próxima vuelta del temporizador; nunca es un error para nadie
}

fn estado() -> i32 {
    let dir = carpeta();
    if apagado(&dir) {
        println!("El conteo anónimo está apagado. Para prenderlo: vortex conteo prender");
    } else {
        let ultima = fs::read_to_string(dir.join("ultima-semana")).unwrap_or_default();
        let ultima = if ultima.trim().is_empty() {
            "todavía ninguna".to_string()
        } else {
            ultima.trim().to_string()
        };
        let os = fs::read_to_string("/etc/os-release").unwrap_or_default();
        println!(
            "El conteo anónimo está prendido. Última semana avisada: {ultima}.\nLo único que se manda: {}\nPara apagarlo: vortex conteo apagar",
            Aviso {
                semana: semana_iso(hoy()),
                version: version_de(&os),
                edicion: edicion()
            }
            .json()
        );
    }
    0
}

fn poner(apagar: bool) -> i32 {
    let dir = carpeta();
    if let Err(e) = fs::create_dir_all(&dir) {
        eprintln!("vortex: no pude crear {}: {e}", dir.display());
        return 1;
    }
    let marca = dir.join("apagado");
    let r = if apagar {
        fs::write(&marca, "")
    } else {
        fs::remove_file(&marca).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        })
    };
    match r {
        Ok(()) => {
            println!(
                "{}",
                if apagar {
                    "Listo: el conteo anónimo quedó apagado. Esta PC ya no avisa nada."
                } else {
                    "Listo: el conteo anónimo quedó prendido."
                }
            );
            0
        }
        Err(e) => {
            eprintln!("vortex: no pude cambiarlo: {e}");
            1
        }
    }
}

/// Lo que el servidor devuelve en `/resumen`: una fila por semana, versión y edición.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fila {
    pub semana: String,
    pub version: String,
    pub edicion: String,
    pub n: u64,
}

pub fn leer_resumen(json: &str) -> Option<Vec<Fila>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let filas = v.get("filas")?.as_array()?;
    Some(
        filas
            .iter()
            .filter_map(|f| {
                Some(Fila {
                    semana: f.get("semana")?.as_str()?.to_string(),
                    version: f.get("version")?.as_str()?.to_string(),
                    edicion: f.get("edicion")?.as_str()?.to_string(),
                    n: f.get("n")?.as_u64()?,
                })
            })
            .collect(),
    )
}

/// Una línea por semana (la más nueva primero): total, gratis, Reimagined y las versiones.
pub fn tabla(filas: &[Fila]) -> String {
    let mut semanas: Vec<&str> = filas.iter().map(|f| f.semana.as_str()).collect();
    semanas.sort_unstable();
    semanas.dedup();
    let mut s = String::from("Semana     PCs  Gratis  Reimagined  Versiones\n");
    for sem in semanas.iter().rev() {
        let de: Vec<&Fila> = filas.iter().filter(|f| f.semana == *sem).collect();
        let suma = |e: &str| de.iter().filter(|f| f.edicion == e).map(|f| f.n).sum::<u64>();
        let mut versiones: Vec<(String, u64)> = Vec::new();
        for f in &de {
            match versiones.iter_mut().find(|(v, _)| *v == f.version) {
                Some((_, n)) => *n += f.n,
                None => versiones.push((f.version.clone(), f.n)),
            }
        }
        versiones.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
        let versiones: Vec<String> = versiones.iter().map(|(v, n)| format!("{v} ({n})")).collect();
        let (g, r) = (suma("gratis"), suma("reimagined"));
        s.push_str(&format!(
            "{sem:<9} {:>4}  {g:>6}  {r:>10}  {}\n",
            g + r,
            versiones.join(", ")
        ));
    }
    s
}

/// `vortex conteo ver`: solo en la PC de Mike, con su llave de admin en `~/.config/vortex/conteo/llave-admin`.
fn ver() -> i32 {
    let Ok(llave) = fs::read_to_string(carpeta().join("llave-admin")) else {
        eprintln!(
            "vortex: los números solo se ven con la llave de admin (~/.config/vortex/conteo/llave-admin)."
        );
        return 1;
    };
    // La llave va por la entrada de curl (-K -), nunca como argumento: los argumentos los ve «ps».
    let hijo = Command::new("curl")
        .args([
            "-sS",
            "-f",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--max-time",
            "30",
            "-K",
            "-",
        ])
        .arg(format!("{SERVIDOR}/resumen"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn();
    let Ok(mut hijo) = hijo else {
        eprintln!("vortex: no encontré curl");
        return 1;
    };
    if let Some(mut e) = hijo.stdin.take() {
        let _ = writeln!(e, "header = \"authorization: Bearer {}\"", llave.trim());
    }
    let Ok(salida) = hijo.wait_with_output() else {
        return 1;
    };
    match leer_resumen(&String::from_utf8_lossy(&salida.stdout)) {
        Some(filas) if salida.status.success() => {
            print!("{}", tabla(&filas));
            0
        }
        _ => {
            eprintln!("vortex: el servidor no dio los números (¿sin internet o la llave no es?)");
            1
        }
    }
}

pub fn principal(args: &[&str]) -> i32 {
    match args {
        ["enviar"] => enviar(),
        [] | ["estado"] => estado(),
        ["apagar"] => poner(true),
        ["prender"] => poner(false),
        ["ver"] => ver(),
        _ => {
            eprintln!("uso: vortex conteo [estado|apagar|prender|ver]");
            2
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn semanas_iso() {
        // 2026-12-19 (sábado) cae en la semana 51; 2027-01-01 (viernes) todavía en la 53 de 2026;
        // 2024-12-30 (lunes) ya es la 1 de 2025.
        assert_eq!(semana_iso(dias_desde_epoca(2026, 12, 19)), "2026-W51");
        assert_eq!(semana_iso(dias_desde_epoca(2027, 1, 1)), "2026-W53");
        assert_eq!(semana_iso(dias_desde_epoca(2024, 12, 30)), "2025-W01");
        assert_eq!(semana_iso(0), "1970-W01");
        assert_eq!(fecha(dias_desde_epoca(2026, 2, 28)), (2026, 2, 28));
    }

    #[test]
    fn version_limpia() {
        assert_eq!(
            version_de("NAME=\"Vortexine's OS\"\nVERSION=\"5.1.6\"\n"),
            "5.1.6"
        );
        assert_eq!(version_de("VERSION=5.2\n"), "5.2");
        // Nada raro sale del equipo aunque alguien edite os-release.
        assert_eq!(version_de("VERSION=\"5.1 (Mike)\"\n"), "desconocida");
        assert_eq!(version_de(""), "desconocida");
    }

    #[test]
    fn solo_manda_lo_minimo() {
        let a = Aviso {
            semana: "2026-W51".into(),
            version: "5.1.6".into(),
            edicion: "gratis",
        };
        let v: serde_json::Value = serde_json::from_str(&a.json()).unwrap();
        let claves: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(claves.len(), 3, "ningún dato de más: {claves:?}");
        assert_eq!(v["edicion"], "gratis");
    }

    #[test]
    fn una_vez_por_semana_y_se_apaga() {
        let t = tempfile::tempdir().unwrap();
        let os = "VERSION=\"5.1.6\"\n";
        let dia = dias_desde_epoca(2026, 12, 19);
        let a = pendiente(t.path(), os, dia, "reimagined").expect("la primera vez sí avisa");
        assert_eq!(a.edicion, "reimagined");
        fs::write(t.path().join("ultima-semana"), &a.semana).unwrap();
        assert!(
            pendiente(t.path(), os, dia + 1, "reimagined").is_none(),
            "misma semana: nada"
        );
        assert!(
            pendiente(t.path(), os, dia + 2, "reimagined").is_some(),
            "lunes: semana nueva"
        );
        fs::write(t.path().join("apagado"), "").unwrap();
        assert!(
            pendiente(t.path(), os, dia + 9, "reimagined").is_none(),
            "apagado: nunca"
        );
    }

    #[test]
    fn tabla_por_semana() {
        let json = r#"{"filas":[
            {"semana":"2026-W51","version":"5.1.7","edicion":"gratis","n":14},
            {"semana":"2026-W51","version":"5.1.6","edicion":"gratis","n":3},
            {"semana":"2026-W51","version":"5.1.7","edicion":"reimagined","n":4},
            {"semana":"2026-W50","version":"5.1.6","edicion":"gratis","n":12}]}"#;
        let filas = leer_resumen(json).unwrap();
        let t = tabla(&filas);
        let lineas: Vec<&str> = t.lines().collect();
        assert!(
            lineas[1].starts_with("2026-W51") && lineas[1].contains("  21 "),
            "{t}"
        );
        assert!(lineas[1].contains("5.1.7 (18), 5.1.6 (3)"), "{t}");
        assert!(lineas[2].starts_with("2026-W50"), "{t}");
        assert!(leer_resumen("no es json").is_none());
    }
}

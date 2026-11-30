//! Al cambiar de escritorio, las apps abiertas se guardan, se cierran con cuidado (si una tiene algo sin
//! guardar, no se cambia) y se vuelven a abrir solas en el escritorio nuevo (Mike, 30/11/2026: «que al
//! cambiar de escritorio que reinicie guardando todo, para que no tengas que andar reiniciando tú mismo»).
//!
//! - En Vortex Shell (Hyprland) las ventanas salen de `hyprctl clients -j`.
//! - En Plasma, de las unidades `app-<id>-<algo>.scope` de systemd, que Plasma le pone a cada app que abre
//!   (y que aquí también se les pone al reabrirlas), así que salen con su lanzador (`.desktop`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::estilos::Rutas;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    pub nombre: String,
    /// Su lanzador (`/usr/share/applications/…desktop`), si lo tiene.
    #[serde(default)]
    pub desktop: Option<String>,
    /// Si no tiene lanzador, el mismo comando con que estaba abierta.
    #[serde(default)]
    pub comando: Option<String>,
}

/// Lo que no se guarda: el shell, las compañeras de escritorio (las abre Vortex solo) y el login.
const NO_GUARDAR: &[&str] = &[
    "",
    "quickshell",
    "org.quickshell",
    "vortex-miku",
    "vortex-mascota",
    "vortex-greeter",
    "xdg-desktop-portal-gtk",
];

/// Lo de Plasma que no es una app tuya.
fn es_de_plasma(id: &str) -> bool {
    let id = id.to_lowercase();
    [
        "org.kde.plasmashell",
        "org.kde.kwin",
        "org.kde.kded",
        "org.kde.xwaylandvideobridge",
        "org.kde.polkit",
        "org.kde.kscreen",
        "org.kde.plasma",
        "org.kde.ksmserver",
        "org.kde.kwalletd",
        "org.kde.discover.notifier",
        "vortex-escritorio",
    ]
    .iter()
    .any(|p| id.starts_with(p))
}

pub fn carpetas_apps(r: &Rutas) -> Vec<PathBuf> {
    vec![
        r.datos.join("applications"),
        r.datos.join("flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from("/usr/share/applications"),
    ]
}

fn desktops(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for d in dirs {
        let Ok(es) = fs::read_dir(d) else { continue };
        let mut a: Vec<PathBuf> = es
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "desktop"))
            .collect();
        a.sort();
        v.extend(a);
    }
    v
}

fn valor(texto: &str, clave: &str) -> Option<String> {
    let mut entrada = false;
    for l in texto.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            entrada = t == "[Desktop Entry]";
            continue;
        }
        if entrada
            && let Some((k, v)) = t.split_once('=')
            && k.trim() == clave
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

/// El lanzador de una ventana por su clase (app_id): por `StartupWMClass` y, si no, por el nombre del
/// archivo (`org.kde.dolphin` → `org.kde.dolphin.desktop`; `firefox` → `firefox.desktop`).
pub fn desktop_de_clase(clase: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if clase.is_empty() {
        return None;
    }
    let todos = desktops(dirs);
    let clase_min = clase.to_lowercase();
    for p in &todos {
        if let Ok(t) = fs::read_to_string(p)
            && valor(&t, "StartupWMClass").is_some_and(|c| c.to_lowercase() == clase_min)
        {
            return Some(p.clone());
        }
    }
    let tallo = |p: &PathBuf| {
        p.file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    todos
        .iter()
        .find(|p| tallo(p) == clase_min)
        .or_else(|| {
            todos
                .iter()
                .find(|p| tallo(p).ends_with(&format!(".{clase_min}")))
        })
        .cloned()
}

/// Quita el escape de systemd (`\x2d` → `-`).
fn desescapar(s: &str) -> String {
    let mut o = String::new();
    let mut i = 0;
    let b = s.as_bytes();
    while i < b.len() {
        if b[i] == b'\\'
            && i + 3 < b.len()
            && b[i + 1] == b'x'
            && let Ok(n) = u8::from_str_radix(&s[i + 2..i + 4], 16)
        {
            o.push(n as char);
            i += 4;
            continue;
        }
        o.push(b[i] as char);
        i += 1;
    }
    o
}

/// El escape de systemd para un nombre de unidad (`vortex-player` → `vortex\x2dplayer`).
pub fn escapar(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b':' {
                (b as char).to_string()
            } else {
                format!("\\x{b:02x}")
            }
        })
        .collect()
}

/// Las claves de app que puede tener una unidad `app-[lanzador-]<id>(-<algo>.scope|@<algo>.service)`, o
/// `dbus-:<bus>-<id>@<n>.service` (las apps que se abren por D-Bus, como Nautilus).
pub fn ids_de_unidad(unidad: &str) -> Vec<String> {
    if let Some(r) = unidad.strip_prefix("dbus-:") {
        return r
            .strip_suffix(".service")
            .and_then(|s| s.split_once('-'))
            .and_then(|(_, s)| s.split_once('@'))
            .map(|(id, _)| vec![desescapar(id)])
            .unwrap_or_default();
    }
    let Some(r) = unidad.strip_prefix("app-") else {
        return vec![];
    };
    let r = if let Some(s) = r.strip_suffix(".scope") {
        // El final es un número o una cadena al azar.
        match s.rsplit_once('-') {
            Some((a, _)) => a,
            None => return vec![],
        }
    } else if let Some(s) = r.strip_suffix(".service") {
        s.split_once('@').map(|(a, _)| a).unwrap_or(s)
    } else {
        return vec![];
    };
    let r = desescapar(r);
    let mut v = vec![r.clone()];
    if let Some((_, sin_lanzador)) = r.split_once('-') {
        v.push(sin_lanzador.to_string());
    }
    v
}

fn nombre_de(desktop: &Path) -> String {
    fs::read_to_string(desktop)
        .ok()
        .and_then(|t| valor(&t, "Name"))
        .unwrap_or_else(|| {
            desktop
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
}

fn agregar(lista: &mut Vec<App>, a: App) {
    let repetida = lista.iter().any(|o| {
        (a.desktop.is_some() && o.desktop == a.desktop) || (a.comando.is_some() && o.comando == a.comando)
    });
    if !repetida {
        lista.push(a);
    }
}

fn hyprctl(args: &[&str]) -> Option<String> {
    let mut c = Command::new("hyprctl");
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        c.args(["-i", "0"]);
    }
    let o = c.args(args).stderr(Stdio::null()).output().ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Las ventanas de Hyprland que cuentan como apps: (dirección, clase, pid).
fn ventanas_hyprland() -> Vec<(String, String, u32)> {
    let Some(t) = hyprctl(&["clients", "-j"]) else {
        return vec![];
    };
    let Ok(serde_json::Value::Array(v)) = serde_json::from_str::<serde_json::Value>(&t) else {
        return vec![];
    };
    v.iter()
        .filter_map(|w| {
            let clase = w.get("class")?.as_str()?.to_string();
            let dir = w.get("address")?.as_str()?.to_string();
            let pid = w.get("pid").and_then(|p| p.as_u64()).unwrap_or(0) as u32;
            (!NO_GUARDAR.contains(&clase.as_str())).then_some((dir, clase, pid))
        })
        .collect()
}

fn comando_de_pid(pid: u32) -> Option<String> {
    let crudo = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let partes: Vec<String> = crudo
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| {
            let s = String::from_utf8_lossy(p);
            format!("'{}'", s.replace('\'', r"'\''"))
        })
        .collect();
    (!partes.is_empty()).then(|| partes.join(" "))
}

/// Las apps abiertas en Vortex Shell.
pub fn apps_hyprland(r: &Rutas) -> Vec<App> {
    let dirs = carpetas_apps(r);
    let mut lista = Vec::new();
    for (_, clase, pid) in ventanas_hyprland() {
        let app = match desktop_de_clase(&clase, &dirs) {
            Some(d) => App {
                nombre: nombre_de(&d),
                desktop: Some(d.to_string_lossy().into_owned()),
                comando: None,
            },
            None => match comando_de_pid(pid) {
                Some(c) => App {
                    nombre: clase.clone(),
                    desktop: None,
                    comando: Some(c),
                },
                None => continue,
            },
        };
        agregar(&mut lista, app);
    }
    lista
}

/// Cierra las ventanas de Hyprland como si les picaras la ✕ y espera a que se vayan. Si alguna se queda
/// (tiene algo sin guardar y está preguntando), devuelve sus nombres y no se cambia de escritorio.
pub fn cerrar_hyprland(espera: Duration) -> Result<(), Vec<String>> {
    for (dir, _, _) in ventanas_hyprland() {
        let _ = hyprctl(&[
            "dispatch",
            &format!("hl.dsp.window.close({{ window = \"address:{dir}\" }})"),
        ]);
    }
    let inicio = Instant::now();
    loop {
        let quedan = ventanas_hyprland();
        if quedan.is_empty() {
            return Ok(());
        }
        if inicio.elapsed() >= espera {
            let mut n: Vec<String> = quedan.into_iter().map(|(_, c, _)| c).collect();
            n.dedup();
            return Err(n);
        }
        sleep(Duration::from_millis(400));
    }
}

/// Las apps abiertas en Plasma (sus unidades `app-*` de systemd).
pub fn apps_plasma(r: &Rutas) -> Vec<App> {
    let dirs = carpetas_apps(r);
    let Ok(o) = Command::new("systemctl")
        .args([
            "--user",
            "list-units",
            "--plain",
            "--no-legend",
            "--state=running",
            "app-*",
            "dbus-:*",
        ])
        .output()
    else {
        return vec![];
    };
    let mut lista = Vec::new();
    for linea in String::from_utf8_lossy(&o.stdout).lines() {
        let Some(unidad) = linea.split_whitespace().next() else {
            continue;
        };
        // Lo que arranca solo al entrar (autostart) no se reabre: vuelve a arrancar solo.
        if unidad.contains("@autostart") {
            continue;
        }
        for id in ids_de_unidad(unidad) {
            if es_de_plasma(&id) {
                break;
            }
            if let Some(d) = dirs
                .iter()
                .map(|d| d.join(format!("{id}.desktop")))
                .find(|p| p.is_file())
            {
                // Los ocultos (NoDisplay) son demonios que arrancan solos, como el de KDE Connect.
                let oculto = fs::read_to_string(&d)
                    .ok()
                    .and_then(|t| valor(&t, "NoDisplay"))
                    .is_some_and(|v| v == "true");
                if oculto {
                    break;
                }
                agregar(
                    &mut lista,
                    App {
                        nombre: nombre_de(&d),
                        desktop: Some(d.to_string_lossy().into_owned()),
                        comando: None,
                    },
                );
                break;
            }
        }
    }
    lista
}

fn archivo(r: &Rutas) -> PathBuf {
    r.estado.join("vortex/escritorio-apps.json")
}

pub fn guardar(r: &Rutas, apps: &[App]) -> std::io::Result<()> {
    let f = archivo(r);
    if let Some(d) = f.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(
        f,
        serde_json::to_string_pretty(apps).unwrap_or_else(|_| "[]".into()),
    )
}

/// Las apps por reabrir (y se olvidan: se reabren una sola vez).
pub fn tomar(r: &Rutas) -> Vec<App> {
    let f = archivo(r);
    let v = fs::read_to_string(&f)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let _ = fs::remove_file(f);
    v
}

/// La orden que abre la app (con su lanzador: `gio launch` respeta su `Exec`, `Terminal` y demás).
pub fn orden(a: &App) -> Option<String> {
    if let Some(d) = &a.desktop {
        return Some(format!("gio launch '{}'", d.replace('\'', r"'\''")));
    }
    a.comando.clone()
}

fn esperar<F: FnMut() -> bool>(max: Duration, mut listo: F) -> bool {
    let inicio = Instant::now();
    while inicio.elapsed() < max {
        if listo() {
            return true;
        }
        sleep(Duration::from_millis(500));
    }
    false
}

fn corre(programa: &str) -> bool {
    let Ok(es) = fs::read_dir("/proc") else {
        return false;
    };
    es.flatten()
        .any(|e| fs::read_to_string(e.path().join("comm")).is_ok_and(|c| c.trim() == programa))
}

/// El entorno de la sesión gráfica (el que Plasma le pasa a systemd al arrancar).
fn entorno_systemd() -> Vec<(String, String)> {
    let Ok(o) = Command::new("systemctl")
        .args(["--user", "show-environment"])
        .output()
    else {
        return vec![];
    };
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| l.split_once('='))
        // Los valores con caracteres raros salen como $'…': esos no hacen falta.
        .filter(|(_, v)| !v.starts_with("$'"))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Vuelve a abrir las apps cuando el escritorio ya está arriba. `espera`: el programa del escritorio y su
/// nombre en `XDG_CURRENT_DESKTOP` (Plasma o GNOME); `None` es Vortex Shell.
pub fn reabrir(apps: &[App], espera: Option<(&str, &str)>) {
    if apps.is_empty() {
        return;
    }
    if let Some((programa, escritorio)) = espera {
        let listo = esperar(Duration::from_secs(120), || {
            corre(programa)
                && entorno_systemd()
                    .iter()
                    .any(|(k, v)| k == "XDG_CURRENT_DESKTOP" && v.contains(escritorio))
        });
        if !listo {
            return;
        }
        sleep(Duration::from_secs(3));
        let env = entorno_systemd();
        for (i, a) in apps.iter().enumerate() {
            let Some(o) = orden(a) else { continue };
            let id = a
                .desktop
                .as_deref()
                .and_then(|d| Path::new(d).file_stem())
                .map(|s| escapar(&s.to_string_lossy()))
                .unwrap_or_else(|| "vortex".into());
            let unidad = format!("app-{id}-{}{i}.scope", std::process::id());
            // En su unidad app-*.scope, como las que abre Plasma: así cuenta la próxima vez que cambies.
            let _ = Command::new("systemd-run")
                .args([
                    "--user",
                    "--scope",
                    "--quiet",
                    "--collect",
                    "--unit",
                    &unidad,
                    "--",
                    "sh",
                    "-c",
                    &o,
                ])
                .env_clear()
                .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            sleep(Duration::from_millis(300));
        }
    } else {
        if !esperar(Duration::from_secs(120), || {
            hyprctl(&["version"]).is_some() && corre("quickshell")
        }) {
            return;
        }
        sleep(Duration::from_secs(4));
        for a in apps {
            let Some(o) = orden(a) else { continue };
            let _ = hyprctl(&["eval", &format!("hl.dispatch(hl.dsp.exec_cmd([==[{o}]==]))")]);
            sleep(Duration::from_millis(300));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn unidades_de_systemd() {
        assert_eq!(
            ids_de_unidad("app-org.kde.dolphin-1234.scope"),
            vec!["org.kde.dolphin"]
        );
        assert_eq!(
            ids_de_unidad("app-flatpak-com.discordapp.Discord-98765.scope"),
            vec!["flatpak-com.discordapp.Discord", "com.discordapp.Discord"]
        );
        assert_eq!(
            ids_de_unidad("app-org.kde.konsole@a1b2.service"),
            vec!["org.kde.konsole"]
        );
        assert_eq!(
            ids_de_unidad("app-vortex\\x2dplayer-77.scope")[0],
            "vortex-player"
        );
        // Lo que se escapa al reabrir se lee igual la próxima vez.
        assert_eq!(
            ids_de_unidad(&format!("app-{}-123.scope", escapar("vortex-player")))[0],
            "vortex-player"
        );
        assert!(ids_de_unidad("plasma-kwin_wayland.service").is_empty());
        assert_eq!(
            ids_de_unidad("dbus-:1.2-org.gnome.Nautilus@0.service"),
            vec!["org.gnome.Nautilus"]
        );
        // GNOME abre las apps en `app-gnome-<id>-<pid>.scope`.
        assert_eq!(
            ids_de_unidad("app-gnome-org.gnome.Nautilus-4321.scope")[1],
            "org.gnome.Nautilus"
        );
        assert!(es_de_plasma("org.kde.plasmashell"));
        assert!(!es_de_plasma("org.kde.dolphin"));
    }

    #[test]
    fn lanzador_por_clase() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().to_path_buf();
        fs::write(
            a.join("org.kde.dolphin.desktop"),
            "[Desktop Entry]\nName=Dolphin\nExec=dolphin\n",
        )
        .unwrap();
        fs::write(
            a.join("vortex-player.desktop"),
            "[Desktop Entry]\nName=Vortex Player\nExec=vortex-player\nStartupWMClass=VortexPlayer\n",
        )
        .unwrap();
        let dirs = vec![a];
        assert!(
            desktop_de_clase("org.kde.dolphin", &dirs)
                .unwrap()
                .ends_with("org.kde.dolphin.desktop")
        );
        assert!(
            desktop_de_clase("dolphin", &dirs)
                .unwrap()
                .ends_with("org.kde.dolphin.desktop")
        );
        assert!(
            desktop_de_clase("vortexplayer", &dirs)
                .unwrap()
                .ends_with("vortex-player.desktop")
        );
        assert!(desktop_de_clase("nada", &dirs).is_none());
        assert_eq!(nombre_de(&dirs[0].join("vortex-player.desktop")), "Vortex Player");
    }

    #[test]
    fn guardar_tomar_y_orden() {
        let d = tempfile::tempdir().unwrap();
        let r = Rutas {
            config: d.path().join("c"),
            datos: d.path().join("d"),
            estado: d.path().join("e"),
            runtime: d.path().join("r"),
            lnf: vec![],
        };
        let mut l = Vec::new();
        let a = App {
            nombre: "Archivos".into(),
            desktop: Some("/usr/share/applications/it's.desktop".into()),
            comando: None,
        };
        agregar(&mut l, a.clone());
        agregar(&mut l, a);
        agregar(
            &mut l,
            App {
                nombre: "x".into(),
                desktop: None,
                comando: Some("'/opt/x' '--y'".into()),
            },
        );
        assert_eq!(l.len(), 2);
        guardar(&r, &l).unwrap();
        let t = tomar(&r);
        assert_eq!(t, l);
        assert!(tomar(&r).is_empty());
        assert_eq!(
            orden(&t[0]).unwrap(),
            r"gio launch '/usr/share/applications/it'\''s.desktop'"
        );
        assert_eq!(orden(&t[1]).unwrap(), "'/opt/x' '--y'");
    }
}

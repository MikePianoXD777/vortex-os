//! `vortex-cerrar-app`: cierra una app POR COMPLETO y libera su memoria al instante (4.0).
//!
//! Cerrar la ventana no siempre cierra la app: Discord, Steam, Spotify y muchas más se quedan en la bandeja o con
//! procesos sueltos, y su RAM sigue ocupada. Esto cierra todo lo que es de esa app:
//!
//! - Flatpak: `flatpak kill` de su id.
//! - Si la app tiene su propio scope de systemd (el gestor de Vortex mete ahí cada app con ventana) y en ese scope
//!   solo hay procesos de ella: se para el scope entero.
//! - Si no (abierta desde una terminal, gestor apagado): se cierra su árbol de procesos.
//!
//! Primero se le pide que cierre (SIGTERM) y, si a los 5 s sigue, se fuerza. Lo que nunca cierra: Hyprland, el shell
//! (aunque cuelgue de la app), la sesión, los procesos de otro usuario y aquello de lo que cuelga este comando. Antes
//! de forzar comprueba que cada número de proceso siga siendo el mismo programa: el sistema los reutiliza.

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use vortex_core::procesos::cual;
use vortex_gestor::procesos::cgroup_de;

use crate::consumo::pss_kb;
use crate::{decir, hypr};

const AYUDA: &str = include_str!("cerrar_app_ayuda.txt");
const PROC: &str = "/proc";

/// Lo que se necesita de `/proc/PID/stat`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Proceso {
    comm: String,
    estado: char,
    padre: u32,
    /// Cuándo arrancó: con el número, dice si sigue siendo el mismo programa.
    inicio: u64,
}

type Tabla = BTreeMap<u32, Proceso>;

/// «PID (nombre) S PADRE …»; el nombre puede traer paréntesis y espacios.
fn leer_stat(t: &str) -> Option<Proceso> {
    let (antes, resto) = t.rsplit_once(')')?;
    let campos: Vec<&str> = resto.split_whitespace().collect();
    Some(Proceso {
        comm: antes.split_once('(')?.1.to_string(),
        estado: campos.first()?.chars().next()?,
        padre: campos.get(1)?.parse().ok()?,
        inicio: campos.get(19)?.parse().ok()?,
    })
}

fn proceso(pid: u32) -> Option<Proceso> {
    let b = std::fs::read(format!("{PROC}/{pid}/stat")).ok()?;
    leer_stat(&String::from_utf8_lossy(&b))
}

/// Todos los procesos de una vez (como `ps`): `task/*/children` puede saltarse hijos si algo termina mientras se lee.
fn tabla() -> Tabla {
    std::fs::read_dir(PROC)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter_map(|pid| Some((pid, proceso(pid)?)))
        .collect()
}

fn es_hyprland(comm: &str) -> bool {
    matches!(comm, "Hyprland" | "start-hyprland")
}

/// El shell: aunque se haya abierto desde la app (una terminal), no es de ella.
fn es_shell(comm: &str) -> bool {
    matches!(comm, "quickshell" | "qs") || comm.starts_with(".quickshell-wra")
}

/// Lo que nunca se cierra desde aquí: la sesión y el propio sistema.
fn es_del_sistema(comm: &str) -> bool {
    es_hyprland(comm)
        || es_shell(comm)
        || matches!(
            comm,
            "Xwayland" | "systemd" | "dbus-daemon" | "dbus-broker" | "wireplumber"
        )
        || comm.starts_with("pipewire")
        || comm.contains("greet")
}

/// El proceso y todos sus descendientes, sin el shell (ni lo que cuelga de él).
fn arbol(t: &Tabla, raiz: u32) -> Vec<u32> {
    let mut hijos: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (pid, p) in t {
        if !es_shell(&p.comm) && p.comm != "systemd" {
            hijos.entry(p.padre).or_default().push(*pid);
        }
    }
    let mut vistos = BTreeSet::from([raiz]);
    let mut a = vec![raiz];
    let mut i = 0;
    while i < a.len() {
        for h in hijos.get(&a[i]).into_iter().flatten() {
            if vistos.insert(*h) {
                a.push(*h);
            }
        }
        i += 1;
    }
    a
}

/// Un proceso y todos de los que cuelga.
fn ancestros(t: &Tabla, pid: u32) -> BTreeSet<u32> {
    let mut v = BTreeSet::new();
    let mut p = pid;
    while p > 0 && v.insert(p) {
        p = t.get(&p).map_or(0, |x| x.padre);
    }
    v
}

/// El proceso que se pidió, si se puede cerrar; si no, por qué no.
fn revisar(t: &Tabla, texto: &str, uid: u32, yo: u32) -> Result<u32, &'static str> {
    const NO: &str = "es del sistema o no existe";
    let pid: u32 = texto.parse().map_err(|_| NO)?;
    // «007» o «+7» no son un número de proceso como lo escribe el sistema.
    if pid <= 1 || pid.to_string() != texto {
        return Err(NO);
    }
    let p = t.get(&pid).ok_or(NO)?;
    let mio = std::fs::metadata(format!("{PROC}/{pid}")).is_ok_and(|m| m.uid() == uid);
    if !mio || es_del_sistema(&p.comm) {
        return Err(NO);
    }
    if ancestros(t, yo).contains(&pid) {
        return Err("este mismo comando corre dentro de él");
    }
    if arbol(t, pid)
        .iter()
        .any(|h| t.get(h).is_some_and(|x| es_hyprland(&x.comm)))
    {
        return Err("Hyprland corre dentro de él");
    }
    Ok(pid)
}

/// La app de una unidad de Flatpak: `app-flatpak-ID-NÚMERO.scope`.
fn id_flatpak(unidad: &str) -> Option<&str> {
    let (id, n) = unidad
        .strip_prefix("app-flatpak-")?
        .strip_suffix(".scope")?
        .rsplit_once('-')?;
    (!id.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

/// Las unidades que se pueden parar enteras (nunca la de la sesión).
fn unidad_de_app(unidad: &str) -> bool {
    (unidad.ends_with(".scope") && !unidad.starts_with("session-"))
        || (unidad.starts_with("app-") && unidad.ends_with(".service"))
}

fn procesos_de_cgroup(cg: &str) -> Vec<u32> {
    std::fs::read_to_string(format!("/sys/fs/cgroup{cg}/cgroup.procs"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect()
}

/// Lo que ocupan (PSS: la memoria compartida se reparte, no se cuenta dos veces).
fn kb_de(pids: &[u32]) -> u64 {
    pids.iter()
        .filter_map(|p| std::fs::read_to_string(format!("{PROC}/{p}/smaps_rollup")).ok())
        .map(|t| pss_kb(&t))
        .sum()
}

fn nombre_de(pid: u32, t: &Tabla) -> String {
    let cmd = std::fs::read(format!("{PROC}/{pid}/cmdline")).unwrap_or_default();
    let cmd = String::from_utf8_lossy(&cmd).replace('\0', " ");
    let primero = cmd.split_whitespace().next().unwrap_or_default();
    match primero.rsplit('/').next() {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => t.get(&pid).map(|p| p.comm.clone()).unwrap_or_default(),
    }
}

/// Los que siguen siendo el mismo programa que se vio en la tabla y no han terminado.
fn vivos(pids: &[u32], t: &Tabla) -> Vec<u32> {
    pids.iter()
        .copied()
        .filter(|pid| {
            let antes = t.get(pid).map(|p| p.inicio);
            proceso(*pid).is_some_and(|p| p.estado != 'Z' && Some(p.inicio) == antes)
        })
        .collect()
}

fn mandar(senal: &str, pids: &[u32]) {
    if pids.is_empty() {
        return;
    }
    let _ = Command::new("kill")
        .arg(senal)
        .args(pids.iter().map(u32::to_string))
        .stderr(Stdio::null())
        .status();
}

/// TERM a todos, y KILL a los que sigan después de la espera.
fn cerrar_procesos(pids: &[u32], t: &Tabla, espera_s: u64) {
    mandar("-TERM", &vivos(pids, t));
    for _ in 0..espera_s * 10 {
        if vivos(pids, t).is_empty() {
            return;
        }
        sleep(Duration::from_millis(100));
    }
    mandar("-KILL", &vivos(pids, t));
}

fn salio_bien(programa: &str, args: &[&str]) -> bool {
    Command::new(programa)
        .args(args)
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn aviso(t: &str) {
    eprintln!("vortex-cerrar-app: {t}");
}

/// La primera letra en mayúscula.
fn con_mayuscula(t: &str) -> String {
    let mut c = t.chars();
    c.next()
        .map(|p| p.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn notificar(nombre: &str, mb: u64) {
    if cual("notify-send").is_none() {
        return;
    }
    let titulo = format!("{} se cerró por completo", con_mayuscula(nombre));
    let cuerpo = if mb >= 1 {
        format!("Se liberaron {mb} MB de memoria.")
    } else {
        String::new()
    };
    let _ = Command::new("notify-send")
        .args([
            "-a",
            "Vortexine's OS",
            "-i",
            &nombre.to_lowercase(),
            &titulo,
            &cuerpo,
        ])
        .status();
}

pub fn principal(args: &[String]) -> i32 {
    let espera_s = std::env::var("VORTEX_CERRAR_ESPERA")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let mut explicar = false;
    let mut nombre_app = String::new();
    let mut pedidos: Vec<String> = Vec::new();
    let mut resto = args.iter();
    while let Some(a) = resto.next() {
        match a.as_str() {
            "--explicar" => explicar = true,
            "--pid" => pedidos.push(resto.next().cloned().unwrap_or_default()),
            "--nombre" => nombre_app = resto.next().cloned().unwrap_or_default(),
            // Ventana de Hyprland → su proceso.
            d if d.starts_with("0x") => pedidos.extend(
                hypr::ventanas()
                    .unwrap_or_default()
                    .into_iter()
                    .find(|v| v.direccion == d)
                    .map(|v| v.pid.to_string()),
            ),
            "-h" | "--help" | "ayuda" => {
                decir(AYUDA);
                return 0;
            }
            otro => {
                aviso(&format!("no entiendo «{otro}»"));
                return 2;
            }
        }
    }
    if pedidos.is_empty() {
        aviso("no encontré la app");
        return 1;
    }

    let uid = vortex_gestor::sis::euid();
    let yo = std::process::id();
    let mut hecho = false;
    let mut liberado = 0;
    let mut nombre = String::new();
    let mut vistos = BTreeSet::new();
    for pedido in &pedidos {
        if !vistos.insert(pedido) {
            continue;
        }
        let t = tabla();
        let pid = match revisar(&t, pedido, uid, yo) {
            Ok(p) => p,
            Err(por_que) => {
                aviso(&format!("no cierro el proceso {pedido}: {por_que}"));
                continue;
            }
        };
        nombre = nombre_de(pid, &t);
        let cg = cgroup_de(Path::new(PROC), pid).unwrap_or_default();
        let unidad = cg.rsplit('/').next().unwrap_or_default();
        let mios = arbol(&t, pid);

        if let Some(id) = id_flatpak(unidad)
            && cual("flatpak").is_some()
        {
            if explicar {
                decir(&format!("flatpak {id}\n"));
                continue;
            }
            let propios = ancestros(&t, yo);
            let todos: Vec<u32> = procesos_de_cgroup(&cg)
                .into_iter()
                .filter(|p| !propios.contains(p) && t.get(p).is_some_and(|x| !es_shell(&x.comm)))
                .collect();
            liberado += kb_de(&todos);
            if !salio_bien("flatpak", &["kill", id]) {
                cerrar_procesos(&todos, &t, espera_s);
            }
            hecho = true;
            continue;
        }

        // ¿El scope es solo de esta app? (todos sus procesos son el proceso o sus descendientes)
        let todos = if unidad_de_app(unidad) {
            procesos_de_cgroup(&cg)
        } else {
            Vec::new()
        };
        if !todos.is_empty() && todos.iter().all(|p| mios.contains(p)) {
            if explicar {
                decir(&format!("unidad {unidad}\n"));
                continue;
            }
            liberado += kb_de(&todos);
            if !salio_bien("systemctl", &["--user", "stop", unidad]) {
                cerrar_procesos(&todos, &t, espera_s);
            }
        } else {
            if explicar {
                decir(&format!("arbol {}\n", mios.len()));
                continue;
            }
            liberado += kb_de(&mios);
            cerrar_procesos(&mios, &t, espera_s);
        }
        hecho = true;
    }

    if explicar {
        return 0;
    }
    if !hecho {
        return 1;
    }
    if !nombre_app.is_empty() {
        nombre = nombre_app;
    }
    notificar(&nombre, liberado / 1024);
    0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tabla_de(l: &[(u32, u32, &str)]) -> Tabla {
        l.iter()
            .map(|(pid, padre, comm)| {
                let p = Proceso {
                    comm: comm.to_string(),
                    estado: 'S',
                    padre: *padre,
                    inicio: 1,
                };
                (*pid, p)
            })
            .collect()
    }

    #[test]
    fn stat_con_nombre_raro() {
        let t = "42 (a) (b c)) S 7 42 42 0 -1 4194304 1 0 0 0 0 0 0 0 20 0 1 0 98765 1 1";
        let p = leer_stat(t).unwrap();
        assert_eq!(
            (p.comm.as_str(), p.estado, p.padre, p.inicio),
            ("a) (b c)", 'S', 7, 98765)
        );
    }

    #[test]
    fn el_shell_que_cuelga_de_la_app_no_es_de_ella() {
        let t = tabla_de(&[
            (10, 1, "kitty"),
            (11, 10, "bash"),
            (12, 11, "quickshell"),
            (13, 12, "firefox"),
            (14, 11, "vim"),
            (20, 1, "otra"),
        ]);
        assert_eq!(arbol(&t, 10), [10, 11, 14]);
    }

    #[test]
    fn lo_que_no_se_cierra() {
        // Un usuario con procesos de verdad: los de esta prueba. La tabla es inventada.
        let yo = std::process::id();
        let uid = vortex_gestor::sis::euid();
        let con = |comm: &str| tabla_de(&[(yo, 1, comm)]);
        let pid = yo.to_string();
        // `yo` del comando es otro, para que no lo pare eso.
        assert_eq!(revisar(&con("app"), &pid, uid, 0), Ok(yo));
        for comm in [
            "Hyprland",
            "start-hyprland",
            "quickshell",
            "qs",
            ".quickshell-wra",
            "Xwayland",
            "systemd",
            "dbus-daemon",
            "dbus-broker",
            "pipewire-pulse",
            "wireplumber",
            "greetd",
            "vortex-greeter",
        ] {
            assert!(revisar(&con(comm), &pid, uid, 0).is_err(), "{comm}");
        }
        assert!(revisar(&con("app"), &pid, uid + 1, 0).is_err(), "de otro usuario");
        assert!(revisar(&con("app"), &pid, uid, yo).is_err(), "él mismo");
        for malo in ["", "0", "1", "-1", "+5", "abc", "99999999999"] {
            assert!(revisar(&con("app"), malo, uid, 0).is_err(), "{malo}");
        }
        assert!(revisar(&con("app"), &format!("0{pid}"), uid, 0).is_err());
        // De quien cuelga el comando (la terminal donde se escribió), y la sesión con Hyprland dentro.
        let t = tabla_de(&[
            (yo, 1, "kitty"),
            (4_000_001, yo, "bash"),
            (4_000_002, 4_000_001, "x"),
        ]);
        assert!(revisar(&t, &pid, uid, 4_000_002).is_err());
        let t = tabla_de(&[(yo, 1, "vortex-sesion"), (4_000_001, yo, "Hyprland")]);
        assert!(revisar(&t, &pid, uid, 0).is_err());
    }

    #[test]
    fn un_numero_reutilizado_ya_no_es_la_app() {
        let yo = std::process::id();
        let mut t = Tabla::from([(yo, proceso(yo).unwrap())]);
        assert_eq!(vivos(&[yo], &t), [yo]);
        t.get_mut(&yo).unwrap().inicio += 1;
        assert!(vivos(&[yo], &t).is_empty());
        assert!(vivos(&[yo], &Tabla::new()).is_empty());
    }

    #[test]
    fn unidades() {
        assert_eq!(
            id_flatpak("app-flatpak-com.spotify.Client-1234.scope"),
            Some("com.spotify.Client")
        );
        assert_eq!(id_flatpak("app-flatpak-x.scope"), None);
        assert_eq!(id_flatpak("app-flatpak-x-1a.scope"), None);
        assert!(unidad_de_app("vortex-app-1.scope") && unidad_de_app("app-org.kde.dolphin@1.service"));
        assert!(
            !unidad_de_app("session-2.scope") && !unidad_de_app("pipewire.service") && !unidad_de_app("")
        );
    }

    #[test]
    fn mayuscula() {
        assert_eq!(con_mayuscula("ópera"), "Ópera");
        assert_eq!(con_mayuscula(""), "");
    }
}

use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, SystemTime};

use vortex_escritorio::estilos::{self, ESTILOS, Estilo, Rutas};
use vortex_escritorio::{
    CATALOGO, Escritorio, Sesion, apps, buscar, consumo, instalado, linea_para_login, orden_de_arranque,
    sesiones, variables,
};

/// Vortex Shell, la sesión de siempre.
const VORTEX_SESION: &str = "vortex-sesion";

const AYUDA: &str = "vortex escritorio — el escritorio que usas: Vortex Shell, Mac, Windows 11 o KDE Plasma

  vortex escritorio                     los escritorios, cuánta RAM usa cada uno y de quién es el diseño
  vortex escritorio vortex|mac|windows|kde
                                        cambia de escritorio: guarda y cierra tus apps, entra al otro
                                        (sin volver a poner tu contraseña) y las vuelve a abrir
  vortex escritorio instalar kde        instala KDE Plasma (lo usan Mac, Windows 11 y KDE; pide tu contraseña)
  vortex escritorio instalar gnome|cosmic|xfce   otros escritorios (se eligen en el inicio de sesión)
  vortex escritorio quitar NOMBRE       lo desinstala (Vortex Shell no se puede quitar)
  vortex escritorio consumo             cuánta RAM usas ahora (todos tus procesos)

También en Ajustes → Pantalla → Escritorio.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a1 = args.get(1).map(String::as_str);
    match args.first().map(String::as_str) {
        None | Some("lista") => {
            print!("{}", texto_lista());
            ExitCode::SUCCESS
        }
        Some("estilos") => {
            println!("{}", estilos_json());
            ExitCode::SUCCESS
        }
        Some("estado") => {
            println!("{}", estilos::leer_eleccion(&Rutas::del_entorno()).clave);
            ExitCode::SUCCESS
        }
        Some("consumo") => {
            println!("{} MB", consumo::ahora_mb());
            ExitCode::SUCCESS
        }
        Some("sesiones") => {
            for l in lineas_login() {
                println!("{l}");
            }
            ExitCode::SUCCESS
        }
        // `entrar` es el de la 4.0 (lo que se eligió en el login).
        Some("sesion" | "entrar") => sesion(a1),
        // Para `config/greeter/entrar-bloqueado` (al prender): sale bien si se puede entrar directo con el
        // shell bloqueado (Vortex Shell); mal si el elegido va sobre Plasma, que no sabe arrancar bloqueado
        // (entonces sale el inicio de sesión). VORTEX_INICIO_RAIZ es para las pruebas.
        Some("arranque-bloqueado") => {
            let raiz =
                std::path::PathBuf::from(std::env::var("VORTEX_INICIO_RAIZ").unwrap_or_default() + "/");
            let hay_plasma = vortex_escritorio::sesiones_en(
                &raiz.join(vortex_escritorio::WAYLAND.trim_start_matches('/')),
                &raiz.join(vortex_escritorio::X11.trim_start_matches('/')),
            )
            .iter()
            .any(|s| s.id == "plasma");
            if estilos::puede_arrancar_bloqueado(estilos::leer_eleccion(&Rutas::del_entorno()), hay_plasma) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Some("cambiar" | "usar") => match a1.and_then(estilos::estilo) {
            Some(e) => cambiar(e),
            None => {
                eprintln!("¿Cuál? vortex, mac, windows o kde.");
                ExitCode::from(2)
            }
        },
        Some(accion @ ("instalar" | "quitar")) => {
            let Some(e) = a1.and_then(buscar) else {
                eprintln!(
                    "¿Cuál? Puede ser: {}.",
                    CATALOGO.iter().map(|e| e.clave).collect::<Vec<_>>().join(", ")
                );
                return ExitCode::from(2);
            };
            if accion == "instalar" {
                instalar(e)
            } else {
                quitar(e)
            }
        }
        Some("-h" | "--help" | "ayuda") => {
            println!("{AYUDA}");
            ExitCode::SUCCESS
        }
        Some(otro) => match estilos::estilo(otro) {
            Some(e) => cambiar(e),
            None => {
                eprintln!("No conozco «{otro}».\n\n{AYUDA}");
                ExitCode::from(2)
            }
        },
    }
}

fn plasma() -> Option<Sesion> {
    sesiones().into_iter().find(|s| s.id == "plasma")
}

fn disponible(e: &Estilo) -> bool {
    e.lnf.is_none() || plasma().is_some()
}

/// En qué escritorio estás ahora mismo (por las variables de la sesión).
fn actual() -> Option<&'static Estilo> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        return Some(estilos::vortex());
    }
    let d = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if d.split(':').any(|x| x == "KDE") {
        // Una terminal que no viene de la sesión (SSH, una TTY) no trae VORTEX_ESCRITORIO: entonces se
        // toma del entorno de systemd, que la sesión supervisora deja puesto mientras Plasma corre.
        return std::env::var("VORTEX_ESCRITORIO")
            .ok()
            .or_else(|| de_systemd("VORTEX_ESCRITORIO"))
            .and_then(|c| estilos::estilo(&c))
            .filter(|e| e.lnf.is_some())
            .or_else(|| estilos::estilo("kde"));
    }
    None
}

/// Una variable del entorno de systemd del usuario (`systemctl --user show-environment`).
fn de_systemd(clave: &str) -> Option<String> {
    let s = Command::new("systemctl")
        .args(["--user", "show-environment"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let prefijo = format!("{clave}=");
    String::from_utf8_lossy(&s.stdout)
        .lines()
        .find_map(|l| l.strip_prefix(&prefijo).map(str::to_string))
        .filter(|v| !v.is_empty())
}

fn mb(e: &Estilo) -> String {
    if e.mb == 0 {
        "sin medir".into()
    } else {
        format!("≈ {} MB", e.mb)
    }
}

fn texto_lista() -> String {
    let r = Rutas::del_entorno();
    let elegido = estilos::leer_eleccion(&r);
    let mut t = String::from("Escritorios (RAM recién entrado, sin apps abiertas):\n");
    for e in ESTILOS {
        let marca = if e == elegido { "●" } else { "○" };
        let falta = if disponible(e) {
            ""
        } else {
            "  (falta KDE Plasma: vortex escritorio instalar kde)"
        };
        t.push_str(&format!(
            "  {marca} {:<12} {:<10} {}{falta}\n      {}\n",
            e.nombre,
            mb(e),
            e.descripcion,
            e.credito
        ));
    }
    let otros: Vec<String> = sesiones()
        .into_iter()
        .filter(|s| s.id != "plasma")
        .map(|s| s.nombre)
        .collect();
    if !otros.is_empty() {
        t.push_str(&format!(
            "\nOtros instalados (se eligen en el inicio de sesión): {}\n",
            otros.join(", ")
        ));
    }
    t.push_str(&format!(
        "\nAhora usas {} MB.\nPara cambiar: vortex escritorio vortex|mac|windows|kde\n",
        consumo::ahora_mb()
    ));
    t
}

fn estilos_json() -> String {
    let r = Rutas::del_entorno();
    let elegido = estilos::leer_eleccion(&r);
    let ahora = actual();
    let lista: Vec<serde_json::Value> = ESTILOS
        .iter()
        .map(|e| {
            serde_json::json!({
                "clave": e.clave,
                "nombre": e.nombre,
                "descripcion": e.descripcion,
                "credito": e.credito,
                "mb": e.mb,
                "disponible": disponible(e),
                "elegido": e == elegido,
                "actual": ahora == Some(e),
            })
        })
        .collect();
    serde_json::json!({
        "estilos": lista,
        "plasma": plasma().is_some(),
        "ahora_mb": consumo::ahora_mb(),
    })
    .to_string()
}

/// Para el login: los estilos de Plasma (si está instalado) y los otros escritorios; Plasma «a secas» no
/// sale, porque es el estilo KDE Plasma. Vortex Shell lo pone el login.
fn lineas_login() -> Vec<String> {
    let lista = sesiones();
    let mut v = Vec::new();
    if lista.iter().any(|s| s.id == "plasma") {
        for e in ESTILOS.iter().filter(|e| e.lnf.is_some()) {
            v.push(format!("{}\twayland\tKDE\t{}", e.clave, e.nombre));
        }
    }
    v.extend(lista.iter().filter(|s| s.id != "plasma").map(linea_para_login));
    v
}

fn avisar(titulo: &str, texto: &str) {
    let _ = Command::new("notify-send")
        .args([
            "-a",
            "Vortexine's OS",
            "-i",
            "preferences-desktop",
            "-t",
            "6000",
            titulo,
            texto,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Cambia de escritorio: guarda la elección, guarda y cierra tus apps y termina el escritorio de ahora;
/// la sesión (`sesion`) entra al nuevo sin pedir la contraseña y las vuelve a abrir.
fn cambiar(e: &'static Estilo) -> ExitCode {
    let r = Rutas::del_entorno();
    if !disponible(e) {
        eprintln!(
            "{} va sobre KDE Plasma, y no está instalado. Instálalo con: vortex escritorio instalar kde",
            e.nombre
        );
        avisar(
            &format!("Falta KDE Plasma para {}", e.nombre),
            "Instálalo con «vortex escritorio instalar kde» (o desde Ajustes → Pantalla → Escritorio).",
        );
        return ExitCode::FAILURE;
    }
    if let Err(err) = estilos::guardar_eleccion(&r, e) {
        eprintln!("No pude guardar la elección: {err}");
        return ExitCode::FAILURE;
    }
    let ahora = actual();
    if ahora == Some(e) {
        println!("Ya estás en {}.", e.nombre);
        return ExitCode::SUCCESS;
    }
    let Some(ahora) = ahora else {
        println!(
            "Listo: la próxima vez que entres será {}.\n{}",
            e.nombre, e.credito
        );
        return ExitCode::SUCCESS;
    };
    avisar(
        &format!("Cambiando a {}…", e.nombre),
        &format!("{}\nTus apps se guardan y se vuelven a abrir solas.", e.credito),
    );
    let guardadas = if ahora.lnf.is_none() {
        let g = apps::apps_hyprland(&r);
        if let Err(quedan) = apps::cerrar_hyprland(Duration::from_secs(20)) {
            let t = format!(
                "Estas apps no se cerraron (¿tienen algo sin guardar?): {}. Guárdalo, ciérralas y vuelve a intentar.",
                quedan.join(", ")
            );
            eprintln!("{t}");
            avisar("No se cambió de escritorio", &t);
            return ExitCode::FAILURE;
        }
        g
    } else {
        apps::apps_plasma(&r)
    };
    let _ = apps::guardar(&r, &guardadas);
    let _ = std::fs::write(r.marca_cambio(), e.clave);
    println!(
        "Cambiando a {} ({} apps se vuelven a abrir)…",
        e.nombre,
        guardadas.len()
    );
    if ahora.lnf.is_none() {
        let _ = Command::new("systemctl")
            .args(["--user", "stop", "graphical-session.target"])
            .status();
        let _ = Command::new("hyprctl")
            .args(["dispatch", "hl.dsp.exit()"])
            .status();
    } else {
        // Plasma cierra lo suyo (pregunta si algo tiene cambios sin guardar) y termina.
        let ok = Command::new("busctl")
            .args([
                "--user",
                "call",
                "org.kde.Shutdown",
                "/Shutdown",
                "org.kde.Shutdown",
                "logout",
            ])
            .status()
            .is_ok_and(|s| s.success());
        if !ok && let Ok(id) = std::env::var("XDG_SESSION_ID") {
            let _ = Command::new("loginctl").args(["terminate-session", &id]).status();
        }
    }
    ExitCode::SUCCESS
}

/// ¿Se pidió cambiar de escritorio hace poco? (Si la marca es vieja, fue un cambio que se canceló y
/// ahora cerraste sesión de verdad.)
fn cambio_pendiente(r: &Rutas) -> bool {
    let m = r.marca_cambio();
    let fresca = std::fs::metadata(&m)
        .and_then(|d| d.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|d| d < Duration::from_secs(300));
    let _ = std::fs::remove_file(m);
    fresca
}

/// Lo que dejó el escritorio anterior en systemd (sus servicios y sus variables), para que el nuevo
/// arranque limpio.
fn limpiar_anterior() {
    let systemctl = |a: &[&str]| {
        let _ = Command::new("systemctl")
            .arg("--user")
            .args(a)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    };
    if Command::new("systemctl")
        .args(["--user", "-q", "is-active", "graphical-session.target"])
        .status()
        .is_ok_and(|s| s.success())
    {
        systemctl(&["stop", "graphical-session.target"]);
    }
    systemctl(&[
        "stop",
        "xdg-desktop-portal.service",
        "xdg-desktop-portal-kde.service",
        "xdg-desktop-portal-hyprland.service",
        "xdg-desktop-portal-gtk.service",
    ]);
    systemctl(&[
        "unset-environment",
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_DESKTOP",
        "DESKTOP_SESSION",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "KDE_FULL_SESSION",
        "KDE_SESSION_VERSION",
        "KDE_APPLICATIONS_AS_SCOPE",
        "QT_QPA_PLATFORMTHEME",
        "HYPRLAND_INSTANCE_SIGNATURE",
    ]);
}

/// La sesión gráfica (la arranca greetd por `config/greeter/entrar`): entra al escritorio elegido y, cuando
/// termina porque pediste cambiar, entra al nuevo sin pasar por el login. `id`: lo que se eligió en el
/// login (manda sobre lo de Ajustes); los que no son estilos (GNOME…) arrancan como siempre.
fn sesion(id: Option<&str>) -> ExitCode {
    let r = Rutas::del_entorno();
    if let Some(id) = id.filter(|i| !i.is_empty()) {
        match estilos::estilo(id) {
            Some(e) => {
                let _ = estilos::guardar_eleccion(&r, e);
            }
            None => return entrar_otro(id),
        }
    }
    let path = std::env::var("PATH").unwrap_or_default();
    let vt = std::env::var("XDG_VTNR").ok();
    loop {
        let mut e = estilos::leer_eleccion(&r);
        let ses_plasma = plasma();
        if e.lnf.is_some() && ses_plasma.is_none() {
            eprintln!(
                "vortex-escritorio: {} necesita KDE Plasma y no está; entro a Vortex Shell.",
                e.nombre
            );
            e = estilos::vortex();
        }
        limpiar_anterior();
        let reabrir = apps::tomar(&r);
        let mut c = match (e.lnf, ses_plasma) {
            (Some(_), Some(s)) => {
                if let Err(err) = estilos::preparar_plasma(&r, e) {
                    eprintln!("vortex-escritorio: no pude preparar {}: {err}", e.nombre);
                }
                match orden_de_arranque(&s, &path, vt.as_deref()) {
                    Ok(o) => {
                        let mut c = Command::new(&o[0]);
                        c.args(&o[1..]);
                        for (k, v) in variables(&s) {
                            c.env(k, v);
                        }
                        c.env("DESKTOP_SESSION", "plasma");
                        c
                    }
                    Err(err) => {
                        eprintln!("vortex-escritorio: {err}");
                        e = estilos::vortex();
                        comando_vortex(&path)
                    }
                }
            }
            _ => comando_vortex(&path),
        };
        c.env("VORTEX_ESCRITORIO", e.clave)
            .env("VORTEX_ESCRITORIO_SESION", "1")
            .stdin(Stdio::null());
        let Ok(mut hijo) = c.spawn() else {
            eprintln!("vortex-escritorio: no pude arrancar {}", e.nombre);
            if e.lnf.is_some() {
                let _ = estilos::guardar_eleccion(&r, estilos::vortex());
                continue;
            }
            return ExitCode::FAILURE;
        };
        if !reabrir.is_empty() {
            let plasma = e.lnf.is_some();
            std::thread::spawn(move || apps::reabrir(&reabrir, plasma));
        }
        let _ = hijo.wait();
        if !cambio_pendiente(&r) {
            limpiar_anterior();
            return ExitCode::SUCCESS;
        }
    }
}

/// Vortex Shell: vortex-sesion (o Hyprland a secas), sin las variables de otro escritorio.
fn comando_vortex(path: &str) -> Command {
    let programa = if vortex_escritorio::en_path(VORTEX_SESION, path).is_some() {
        VORTEX_SESION
    } else {
        "start-hyprland"
    };
    let mut c = Command::new(programa);
    for v in [
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_DESKTOP",
        "DESKTOP_SESSION",
        "KDE_FULL_SESSION",
        "KDE_SESSION_VERSION",
    ] {
        c.env_remove(v);
    }
    c
}

/// Otro escritorio (GNOME, COSMIC, XFCE…): como en la 4.0, se arranca y ya. Si no existe o no arranca,
/// Vortex Shell: nunca te quedas sin escritorio.
fn entrar_otro(id: &str) -> ExitCode {
    let path = std::env::var("PATH").unwrap_or_default();
    let vt = std::env::var("XDG_VTNR").ok();
    if let Some(s) = sesiones().into_iter().find(|s| s.id == id) {
        match orden_de_arranque(&s, &path, vt.as_deref()) {
            Ok(orden) => {
                let mut c = Command::new(&orden[0]);
                c.args(&orden[1..]);
                for (k, v) in variables(&s) {
                    c.env(k, v);
                }
                let e = c.exec();
                eprintln!("vortex-escritorio: no pude arrancar «{}»: {e}", s.nombre);
            }
            Err(e) => eprintln!("vortex-escritorio: {e}"),
        }
    } else {
        eprintln!("vortex-escritorio: ya no está la sesión «{id}»; entro a Vortex Shell.");
    }
    let e = comando_vortex(&path).exec();
    eprintln!("vortex-escritorio: tampoco pude abrir Vortex Shell: {e}");
    ExitCode::FAILURE
}

fn pacman(args: &[&str], paquetes: &[&str]) -> bool {
    Command::new("sudo")
        .arg("pacman")
        .args(args)
        .args(paquetes)
        .status()
        .is_ok_and(|s| s.success())
}

fn instalar(e: &Escritorio) -> ExitCode {
    if instalado(e, &sesiones()) {
        println!("{} ya está instalado.", e.nombre);
        return ExitCode::SUCCESS;
    }
    println!("Voy a instalar {} ({}).", e.nombre, e.paquetes.join(" "));
    if !pacman(&["-S", "--needed"], e.paquetes) {
        eprintln!("No se instaló {}.", e.nombre);
        return ExitCode::FAILURE;
    }
    if e.clave == "kde" {
        println!(
            "\nKDE Plasma listo. Ya puedes elegir Mac, Windows 11 o KDE Plasma en Ajustes → Pantalla → Escritorio\n\
             (o con «vortex escritorio mac|windows|kde»). Vortex Shell sigue ahí: «vortex escritorio vortex»."
        );
    } else {
        println!(
            "\n{} listo. Para usarlo: cierra sesión y elígelo abajo a la izquierda del inicio de sesión.",
            e.nombre
        );
    }
    ExitCode::SUCCESS
}

/// Quita solo los paquetes que están instalados (los grupos, como `xfce4`, por sus paquetes).
fn quitar(e: &Escritorio) -> ExitCode {
    let mut quitar: Vec<String> = Vec::new();
    for p in e.paquetes {
        let solo = Command::new("pacman").args(["-Qq", p]).output();
        if solo.as_ref().is_ok_and(|o| o.status.success()) {
            quitar.push((*p).to_string());
            continue;
        }
        if let Ok(o) = Command::new("pacman").args(["-Qqg", p]).output()
            && o.status.success()
        {
            quitar.extend(String::from_utf8_lossy(&o.stdout).lines().map(String::from));
        }
    }
    if quitar.is_empty() {
        println!("{} no está instalado.", e.nombre);
        return ExitCode::SUCCESS;
    }
    // Sin Plasma, los estilos Mac, Windows 11 y KDE ya no se pueden: se vuelve a Vortex Shell.
    if e.clave == "kde" {
        let r = Rutas::del_entorno();
        if estilos::leer_eleccion(&r).lnf.is_some() {
            let _ = estilos::guardar_eleccion(&r, estilos::vortex());
        }
    }
    let refs: Vec<&str> = quitar.iter().map(String::as_str).collect();
    if !pacman(&["-Rs"], &refs) {
        eprintln!("No se quitó {}.", e.nombre);
        return ExitCode::FAILURE;
    }
    println!(
        "{} quitado. Si era el que usabas, la próxima vez entras a Vortex Shell.",
        e.nombre
    );
    ExitCode::SUCCESS
}

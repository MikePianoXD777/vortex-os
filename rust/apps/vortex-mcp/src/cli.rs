//! «vortex-mcp navegador …»: abrir, cerrar y ver el navegador de Claude (lo llama «vortex claude navegador»).

use crate::archivos::carpeta_claude;
use crate::herramientas_nav::capitalizar;
use crate::navegador::{
    NAVEGADORES, es_navegador, http_get_local, leer_estado_navegador, nav_estado, perfil_de, pid_vivo,
    protocolo_de,
};
use crate::textos::{PREFERENCIAS_CHROMIUM, USER_CHROME, USER_JS};
use crate::url::url_permitida;
use crate::util::{avisar, conf, cual, pausa, runtime, str_python};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn ejecutable_de(nombre: &str) -> Option<String> {
    if let Some(b) = std::env::var("VORTEX_NAVEGADOR_BINARIO")
        .ok()
        .filter(|v| !v.is_empty())
    {
        return Some(b);
    }
    let (_, _, binarios) = NAVEGADORES.iter().find(|(n, _, _)| *n == nombre)?;
    binarios
        .iter()
        .find_map(|b| cual(b))
        .map(|p| p.display().to_string())
}

fn puerto_libre() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(9222)
}

#[allow(unsafe_code)] // killpg/kill: mandar SIGTERM al navegador de Claude (y a todo su grupo)
fn terminar(pid: i64, grupo: bool) -> bool {
    if pid <= 0 || pid > i64::from(i32::MAX) {
        return false;
    }
    // SAFETY: solo se manda una señal a un pid que se leyó del estado del navegador de Claude.
    unsafe {
        if grupo {
            libc::killpg(pid as libc::pid_t, libc::SIGTERM) == 0
        } else {
            libc::kill(pid as libc::pid_t, libc::SIGTERM) == 0
        }
    }
}

fn borrar_arbol(p: &std::path::Path) {
    let _ = fs::remove_dir_all(p);
}

fn chmod(p: &std::path::Path, modo: u32) {
    let _ = fs::set_permissions(p, fs::Permissions::from_mode(modo));
}

pub fn cli_navegador(argv: &[String]) -> i32 {
    let primero = argv.first().map(String::as_str);
    let orden = match primero {
        Some(a) if !a.starts_with("--") && !es_navegador(a) && !a.contains("://") => a.to_string(),
        _ => "abrir".to_string(),
    };
    let argv: Vec<String> = if primero == Some(orden.as_str()) {
        argv[1..].to_vec()
    } else {
        argv.to_vec()
    };
    if orden == "estado" {
        return match leer_estado_navegador() {
            Some(e) => {
                println!(
                    "abierto: {} (puerto {})",
                    e.get("nombre").map(str_python).unwrap_or_default(),
                    e.get("puerto").map(str_python).unwrap_or_default()
                );
                0
            }
            None => {
                println!("cerrado");
                1
            }
        };
    }
    if orden == "cerrar" {
        let e = leer_estado_navegador();
        let _ = fs::remove_file(nav_estado());
        let Some(e) = e else {
            println!("El navegador de Claude no estaba abierto.");
            return 0;
        };
        let pid = e
            .get("pid")
            .and_then(|p| p.as_i64().or_else(|| p.as_str().and_then(|s| s.parse().ok())))
            .unwrap_or(0);
        if !terminar(pid, true) {
            terminar(pid, false);
        }
        if e.get("protocolo").and_then(Value::as_str) == Some("cdp") {
            // Chromium no tiene «borrar al cerrar»: se borra el perfil entero (se rehace al abrir).
            for _ in 0..20 {
                if !pid_vivo(pid) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            let perfil = match e.get("perfil") {
                Some(p) if crate::util::verdad(Some(p)) => std::path::PathBuf::from(str_python(p)),
                _ => perfil_de(&e.get("nombre").map(str_python).unwrap_or_default()),
            };
            borrar_arbol(&perfil);
        }
        if let Ok(c) = carpeta_claude() {
            borrar_arbol(&c.join(".entrando").join("navegador"));
        }
        println!("Cerré el navegador de Claude (olvida cookies, almacenamiento e historial).");
        return 0;
    }
    if orden != "abrir" {
        eprintln!(
            "uso: vortex-mcp navegador [abrir] [firefox|brave|chromium|chrome] [--headless] [URL] | cerrar | estado"
        );
        return 2;
    }
    if pausa().exists() {
        eprintln!("Claude está en pausa: primero «vortex claude reanudar».");
        return 1;
    }
    if leer_estado_navegador().is_some() {
        println!(
            "El navegador de Claude ya está abierto (ciérralo con «vortex claude navegador cerrar» para cambiarlo)."
        );
        return 0;
    }
    let elegido = match argv.iter().find(|a| es_navegador(a)) {
        Some(a) => a.clone(),
        None => {
            let preferido = fs::read_to_string(conf().join("claude-navegador"))
                .map(|t| t.trim().to_lowercase())
                .unwrap_or_default();
            if es_navegador(&preferido) {
                preferido
            } else if cual("firefox").is_some() {
                "firefox".into()
            } else {
                NAVEGADORES
                    .iter()
                    .map(|(n, _, _)| *n)
                    .find(|n| ejecutable_de(n).is_some())
                    .unwrap_or("firefox")
                    .to_string()
            }
        }
    };
    let protocolo = protocolo_de(&elegido);
    let Some(binario) = ejecutable_de(&elegido) else {
        let paquete = match elegido.as_str() {
            "brave" => "brave-bin (AUR)",
            "chromium" => "chromium",
            "chrome" => "google-chrome (AUR)",
            otro => otro,
        };
        eprintln!(
            "No encuentro {} instalado (paquete: {paquete}).",
            capitalizar(&elegido)
        );
        return 1;
    };
    let headless = argv.iter().any(|a| a == "--headless");
    let urls: Vec<&String> = argv
        .iter()
        .filter(|a| !a.starts_with("--") && !es_navegador(a))
        .collect();
    if let Some(u) = urls.first()
        && !url_permitida(u)
    {
        eprintln!("Solo abro páginas http o https.");
        return 2;
    }
    let perfil = perfil_de(&elegido);
    // Lo que baje el navegador por su cuenta (antes de que Claude se conecte y las bloquee, o si la persona lo usa
    // a mano) cae en una zona aparte que las herramientas no tocan, nunca directo en la carpeta de Claude.
    let aparte = match carpeta_claude() {
        Ok(c) => c.join(".entrando").join("navegador"),
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    borrar_arbol(&aparte); // lo que quedó de la vez anterior se tira
    let _ = fs::create_dir_all(&aparte);
    if let Some(p) = aparte.parent() {
        chmod(p, 0o700);
    }
    chmod(&aparte, 0o700);
    let _ = fs::create_dir_all(runtime());
    let puerto = puerto_libre();
    let mut cmd: Vec<String> = Vec::new();
    let mut moz_headless = false;
    if protocolo == "bidi" {
        let _ = fs::create_dir_all(&perfil);
        let _ = fs::write(
            perfil.join("user.js"),
            format!(
                "{USER_JS}user_pref(\"browser.download.dir\", \"{}\");\nuser_pref(\"browser.download.folderList\", 2);\n",
                aparte.display()
            ),
        );
        let _ = fs::create_dir_all(perfil.join("chrome"));
        let _ = fs::write(perfil.join("chrome/userChrome.css"), USER_CHROME);
        cmd.extend(
            [binario.as_str(), "--new-instance", "--no-remote", "--profile"]
                .iter()
                .map(|s| s.to_string()),
        );
        cmd.push(perfil.display().to_string());
        cmd.extend(["--remote-debugging-port".to_string(), puerto.to_string()]);
        cmd.extend(
            ["--name", "vortex-claude", "--class", "vortex-claude"]
                .iter()
                .map(|s| s.to_string()),
        );
        if headless {
            cmd.push("--headless".into());
            moz_headless = true;
        }
    } else {
        borrar_arbol(&perfil); // cada vez desde cero: no queda nada de la vez anterior
        let _ = fs::create_dir_all(perfil.join("Default"));
        chmod(&perfil, 0o700);
        let mut prefs: Value = serde_json::from_str(PREFERENCIAS_CHROMIUM).unwrap_or_else(|_| json!({}));
        prefs["download"]["default_directory"] = json!(aparte.display().to_string());
        let _ = fs::write(
            perfil.join("Default/Preferences"),
            crate::json::dumps(&crate::json::J::V(prefs), None),
        );
        let _ = fs::write(perfil.join("First Run"), "");
        cmd.push(binario.clone());
        cmd.push(format!("--user-data-dir={}", perfil.display()));
        cmd.push(format!("--remote-debugging-port={puerto}"));
        cmd.extend(
            [
                "--remote-debugging-address=127.0.0.1",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-sync",
                "--password-store=basic",
                "--enable-automation",
                "--disable-features=Translate,MediaRouter,OptimizationHints,AutofillServerCommunication",
                "--class=vortex-claude",
                "--new-window",
            ]
            .iter()
            .map(|s| s.to_string()),
        );
        if headless {
            cmd.push("--headless=new".into());
        }
    }
    cmd.push(
        urls.first()
            .map(|u| u.to_string())
            .unwrap_or_else(|| "about:blank".into()),
    );
    let log = runtime().join("navegador-claude.log");
    let Ok(salida) = fs::File::create(&log) else {
        eprintln!("No pude escribir {}", log.display());
        return 1;
    };
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..])
        .stdin(Stdio::null())
        .stdout(salida.try_clone().map(Stdio::from).unwrap_or(Stdio::null()))
        .stderr(Stdio::from(salida));
    if moz_headless {
        c.env("MOZ_HEADLESS", "1");
    }
    nueva_sesion(&mut c);
    let mut p = match c.spawn() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{}", crate::ws::texto_os(&e));
            return 1;
        }
    };
    let limite = Instant::now() + Duration::from_secs(40);
    let mut listo = false;
    while Instant::now() < limite {
        if matches!(p.try_wait(), Ok(Some(_))) {
            eprintln!(
                "{} se cerró al arrancar (mira {}).",
                capitalizar(&elegido),
                log.display()
            );
            return 1;
        }
        let ok = if protocolo == "cdp" {
            http_get_local(puerto, "/json/version").is_ok()
        } else {
            std::net::TcpStream::connect_timeout(
                &std::net::SocketAddr::from(([127, 0, 0, 1], puerto)),
                Duration::from_secs(1),
            )
            .is_ok()
        };
        if ok {
            listo = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    if !listo {
        terminar(i64::from(p.id()), true);
        eprintln!("{} no abrió el control remoto a tiempo.", capitalizar(&elegido));
        return 1;
    }
    let estado = crate::json::obj([
        ("pid", crate::json::v(p.id())),
        ("puerto", crate::json::v(puerto)),
        ("perfil", crate::json::v(perfil.display().to_string())),
        ("nombre", crate::json::v(elegido.clone())),
        ("protocolo", crate::json::v(protocolo)),
        ("inicio", crate::json::J::V(json!(crate::util::ahora()))),
    ]);
    let _ = fs::write(nav_estado(), crate::json::dumps(&estado, None));
    avisar(&format!(
        "Abrí un {} aparte para Claude (sin tus cuentas). Ciérralo, o corta todo con «vortex claude pausa».",
        capitalizar(&elegido)
    ));
    println!(
        "Listo: el navegador de Claude ({}) está abierto. Ciérralo con «vortex claude navegador cerrar».",
        capitalizar(&elegido)
    );
    let cliente: Option<Value> = fs::read_to_string(runtime().join("mcp-cliente.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let confirma = cliente
        .as_ref()
        .is_some_and(|c| crate::util::verdad(c.get("elicitation")));
    if !confirma {
        println!(
            "Ojo: lo delicado (bajar ejecutables, subir archivos de otra carpeta o a internet) te lo pregunto con una \
             notificación con botones{} Si no contestas en un minuto, es que no.",
            if cliente.is_some() {
                ", porque tu Claude no sabe preguntar con un cuadro."
            } else {
                "."
            }
        );
    }
    0
}

/// El navegador va en su propia sesión (como `start_new_session=True` de Python): no lo cierra la terminal y
/// `killpg` lo encuentra entero.
#[allow(unsafe_code)]
fn nueva_sesion(c: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: setsid es seguro entre fork y exec (async-signal-safe) y no toca memoria del padre.
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
}

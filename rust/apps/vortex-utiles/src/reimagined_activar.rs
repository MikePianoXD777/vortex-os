//! La primera instalación de Vortex Reimagined, desde la versión gratis.
//!
//! Aquí no hay nada de Reimagined: ni su código, ni la llave de las licencias. Solo un cliente del servidor:
//!
//! 1. `vortex-utiles reimagined activar` (como la persona) lee la clave por la entrada y pide permiso de
//!    administrador una sola vez (`pkexec vortex-utiles reimagined activar-raiz`, la clave por la entrada).
//! 2. Como root: manda la clave y el hash de `/etc/machine-id` a `/activar` y recibe el token de esta PC (el
//!    servidor revisa la clave). Guarda el token en `/etc/vortex-reimagined/token` (600).
//! 3. Baja la llave GPG del repo y solo la acepta si su huella es [`HUELLA_REPO`]. Se la da a pacman y escribe
//!    `/etc/pacman.d/vortex-reimagined.conf` (lo mismo que hace después `vortex-licencia preparar-pacman`).
//! 4. Baja la base del repo, revisa su firma, y baja el paquete con su firma; revisa el sha256 contra la base.
//! 5. `pacman -U` del paquete (pacman revisa su firma) y, ya como la persona, `vortex-licencia activar-local`
//!    guarda la activación sin volver a pedir la contraseña.
//!
//! Las siguientes actualizaciones ya las baja `vortex-licencia bajar` desde `vortex actualizar`.

use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;
use sha2::{Digest, Sha256};

/// El servidor de licencias.
pub const SERVIDOR: &str = "https://vortex-licencias.vortexine.workers.dev";
/// La huella de la llave GPG con la que se firma el repo de Reimagined.
pub const HUELLA_REPO: &str = "B823C5B124416F933AD693BAFEAE0E68D1CF9357";
pub const REPO: &str = "vortex-reimagined";
const ARCHIVO_TOKEN: &str = "/etc/vortex-reimagined/token";
const CARPETA_REPO: &str = "/var/cache/vortex-reimagined";
const ARCHIVO_CONF: &str = "/etc/pacman.d/vortex-reimagined.conf";
const LINEA_INCLUDE: &str = "Include = /etc/pacman.d/vortex-reimagined.conf";
const LLAVERO: &str = "/etc/pacman.d/gnupg";

/// Los códigos de salida (la tarjeta de Ajustes los traduce a texto).
pub mod codigo {
    pub const BIEN: i32 = 0;
    pub const USO: i32 = 2;
    pub const CLAVE_MALA: i32 = 3;
    pub const ANULADA: i32 = 4;
    pub const OTRA_PC: i32 = 5;
    pub const SIN_RED: i32 = 6;
    pub const INSTALAR: i32 = 7;
    pub const SIN_PERMISO: i32 = 126;
}

/// Lo que respondió `/activar`.
#[derive(Debug, PartialEq, Eq)]
pub enum Activar {
    Token(String),
    ClaveMala,
    Anulada,
    OtraPc(String),
    Servidor(String),
}

/// Lee la respuesta de `/activar` (código HTTP y cuerpo).
pub fn leer_activar(http: u16, cuerpo: &str) -> Activar {
    let v: Value = serde_json::from_str(cuerpo).unwrap_or(Value::Null);
    let mensaje = v.get("error").and_then(Value::as_str).unwrap_or("").to_string();
    match http {
        200 => match v.get("token").and_then(Value::as_str) {
            Some(t) if token_valido(t) => Activar::Token(t.to_string()),
            _ => Activar::Servidor("respuesta rara del servidor".into()),
        },
        400 => Activar::ClaveMala,
        403 => Activar::Anulada,
        409 => Activar::OtraPc(mensaje),
        0 => Activar::Servidor("sin conexión".into()),
        c => Activar::Servidor(format!("el servidor respondió {c}")),
    }
}

/// Los mismos caracteres que acepta `vortex-licencia guardar-token`.
pub fn token_valido(t: &str) -> bool {
    (32..=512).contains(&t.len())
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'-'))
}

/// Una clave con forma de clave (la revisa el servidor; esto solo evita mandar basura).
pub fn clave_valida(c: &str) -> bool {
    (8..=256).contains(&c.len())
        && c.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+' | b'/' | b'='))
}

pub fn hash_maquina(machine_id: &str) -> String {
    let h = Sha256::digest(machine_id.trim().as_bytes());
    h.iter().map(|b| format!("{b:02x}")).collect()
}

/// Un paquete de la base del repo.
#[derive(Debug, PartialEq, Eq)]
pub struct Paquete {
    pub nombre: String,
    pub archivo: String,
    pub sha256: String,
    pub tam: u64,
}

/// Lee los `desc` de la base (lo que da `bsdtar -xOf base`, todos pegados).
pub fn leer_base(texto: &str) -> Vec<Paquete> {
    let mut lista = Vec::new();
    let mut actual: Option<(String, String, String, u64)> = None;
    let mut campo = "";
    for l in texto.lines() {
        if l.starts_with('%') && l.ends_with('%') && l.len() > 2 {
            campo = match l {
                "%FILENAME%" => {
                    if let Some(p) = actual.take() {
                        lista.push(p);
                    }
                    actual = Some(Default::default());
                    "archivo"
                }
                "%NAME%" => "nombre",
                "%SHA256SUM%" => "sha",
                "%CSIZE%" => "tam",
                _ => "",
            };
            continue;
        }
        if l.is_empty() {
            campo = "";
            continue;
        }
        if let Some(p) = actual.as_mut() {
            match campo {
                "archivo" => p.1 = l.to_string(),
                "nombre" => p.0 = l.to_string(),
                "sha" => p.2 = l.to_string(),
                "tam" => p.3 = l.parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    if let Some(p) = actual {
        lista.push(p);
    }
    lista
        .into_iter()
        .filter(|(n, a, s, t)| !n.is_empty() && nombre_seguro(a) && s.len() == 64 && *t > 0 && *t <= 2 << 30)
        .map(|(nombre, archivo, sha256, tam)| Paquete {
            nombre,
            archivo,
            sha256,
            tam,
        })
        .collect()
}

fn nombre_seguro(a: &str) -> bool {
    !a.is_empty() && !a.starts_with('.') && !a.contains('/') && !a.contains("..")
}

pub fn conf() -> String {
    format!(
        "# Vortex Reimagined: el repo privado. Lo escribe «vortex-licencia preparar-pacman»; no lo edites.\n\
         # Los paquetes los baja «vortex-licencia bajar» con el token de esta PC (el token nunca va aquí).\n\
         [{REPO}]\n\
         SigLevel = Required DatabaseRequired\n\
         Server = file://{CARPETA_REPO}\n"
    )
}

// ---------------------------------------------------------------------------------------------------
// Las órdenes
// ---------------------------------------------------------------------------------------------------

pub fn principal(args: &[&str]) -> i32 {
    match args {
        ["activar"] => activar_usuario(),
        ["activar-raiz"] => activar_raiz(),
        _ => {
            eprintln!("Uso: echo CLAVE | vortex-utiles reimagined activar");
            codigo::USO
        }
    }
}

fn leer_clave() -> Option<String> {
    let mut t = String::new();
    io::stdin().take(4096).read_to_string(&mut t).ok()?;
    // Al copiarla a veces se cuelan espacios o saltos de línea: no son parte de la clave.
    let c: String = t.split_whitespace().collect();
    clave_valida(&c).then_some(c)
}

fn activar_usuario() -> i32 {
    let Some(clave) = leer_clave() else {
        eprintln!("Esa clave no es válida.");
        return codigo::CLAVE_MALA;
    };
    let yo = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/usr/bin/vortex-utiles"));
    let hijo = Command::new("pkexec")
        .arg(yo)
        .args(["reimagined", "activar-raiz"])
        .stdin(Stdio::piped())
        .spawn();
    let Ok(mut hijo) = hijo else {
        eprintln!("No encontré pkexec para pedir permiso de administrador.");
        return codigo::SIN_PERMISO;
    };
    if let Some(mut e) = hijo.stdin.take() {
        let _ = e.write_all(clave.as_bytes());
    }
    match hijo.wait().ok().and_then(|s| s.code()) {
        Some(126 | 127) => {
            eprintln!("No se dio permiso de administrador.");
            codigo::SIN_PERMISO
        }
        Some(c) => c,
        None => codigo::INSTALAR,
    }
}

fn activar_raiz() -> i32 {
    if !es_root() {
        eprintln!("Esto va como administrador: usa «vortex reimagined activar».");
        return codigo::USO;
    }
    let Some(clave) = leer_clave() else {
        eprintln!("Esa clave no es válida.");
        return codigo::CLAVE_MALA;
    };
    let usuario = std::env::var("PKEXEC_UID")
        .ok()
        .and_then(|u| u.parse::<u32>().ok());
    let maquina = match fs::read_to_string("/etc/machine-id") {
        Ok(m) if !m.trim().is_empty() => hash_maquina(&m),
        _ => {
            eprintln!("No pude leer /etc/machine-id.");
            return codigo::INSTALAR;
        }
    };

    println!("Revisando tu clave con el servidor…");
    let cuerpo = serde_json::json!({ "clave": clave, "maquina": maquina }).to_string();
    let (http, resp) = post_json(&format!("{SERVIDOR}/activar"), &cuerpo);
    let token = match leer_activar(http, &resp) {
        Activar::Token(t) => t,
        Activar::ClaveMala => {
            eprintln!("Esa clave no es válida.");
            return codigo::CLAVE_MALA;
        }
        Activar::Anulada => {
            eprintln!("Esa clave fue anulada.");
            return codigo::ANULADA;
        }
        Activar::OtraPc(m) => {
            eprintln!("Esa clave ya está activada en otra PC. {m}");
            return codigo::OTRA_PC;
        }
        Activar::Servidor(m) => {
            eprintln!("No pude hablar con el servidor: {m}.");
            return codigo::SIN_RED;
        }
    };
    if let Err(e) = guardar_token(&token) {
        eprintln!("No pude guardar el token: {e}.");
        return codigo::INSTALAR;
    }

    println!("Bajando Vortex Reimagined…");
    let paquete = match bajar_e_instalar_repo(&token) {
        Ok(p) => p,
        Err((c, m)) => {
            eprintln!("{m}");
            return c;
        }
    };
    println!("Instalando…");
    let ok = Command::new("pacman")
        .args(["-U", "--needed", "--noconfirm"])
        .arg(&paquete)
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        eprintln!("pacman no pudo instalar Vortex Reimagined (arriba dice por qué).");
        return codigo::INSTALAR;
    }

    // La activación local, como la persona (la licencia vive en su ~/.config).
    let mut orden = match usuario.and_then(nombre_de_usuario) {
        Some(nombre) => {
            let mut c = Command::new("runuser");
            c.args(["-u", &nombre, "--", "vortex-licencia", "activar-local"]);
            c
        }
        None => {
            let mut c = Command::new("vortex-licencia");
            c.arg("activar-local");
            c
        }
    };
    let hecho = orden
        .stdin(Stdio::piped())
        .spawn()
        .and_then(|mut h| {
            if let Some(mut e) = h.stdin.take() {
                e.write_all(clave.as_bytes())?;
            }
            h.wait()
        })
        .is_ok_and(|s| s.success());
    if !hecho {
        eprintln!("Se instaló, pero no se guardó la activación: corre «vortex-licencia activar TU-CLAVE».");
        return codigo::INSTALAR;
    }
    println!("¡Listo! Vortex Reimagined quedó instalado y activado.");
    codigo::BIEN
}

fn es_root() -> bool {
    use std::os::unix::fs::MetadataExt;
    fs::metadata("/proc/self").is_ok_and(|d| d.uid() == 0)
}

fn nombre_de_usuario(uid: u32) -> Option<String> {
    let passwd = fs::read_to_string("/etc/passwd").ok()?;
    passwd.lines().find_map(|l| {
        let c: Vec<&str> = l.split(':').collect();
        (c.len() > 2 && c[2] == uid.to_string()).then(|| c[0].to_string())
    })
}

/// POST con curl; devuelve (código HTTP, cuerpo). 0 = sin conexión.
fn post_json(url: &str, cuerpo: &str) -> (u16, String) {
    let hijo = Command::new("curl")
        .args([
            "-sS",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--connect-timeout",
            "15",
            "--max-time",
            "60",
            "-H",
            "content-type: application/json",
            "--data-binary",
            "@-",
            "-w",
            "\n%{http_code}",
        ])
        .arg(url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut hijo) = hijo else {
        return (0, String::new());
    };
    if let Some(mut e) = hijo.stdin.take() {
        let _ = e.write_all(cuerpo.as_bytes());
    }
    let Ok(salida) = hijo.wait_with_output() else {
        return (0, String::new());
    };
    let texto = String::from_utf8_lossy(&salida.stdout).into_owned();
    match texto.rsplit_once('\n') {
        Some((c, h)) => (h.trim().parse().unwrap_or(0), c.to_string()),
        None => (texto.trim().parse().unwrap_or(0), String::new()),
    }
}

/// Baja `/repo/ARCHIVO` con el token (por la entrada de curl, nunca como argumento).
fn bajar(token: &str, archivo: &str, destino: &Path, max: u64) -> bool {
    let config = format!("url = \"{SERVIDOR}/repo/{archivo}\"\nheader = \"Authorization: Bearer {token}\"\n");
    let hijo = Command::new("curl")
        .args([
            "-fsS",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--connect-timeout",
            "15",
            "--max-time",
            "3600",
            "--speed-limit",
            "1024",
            "--speed-time",
            "60",
            "--max-filesize",
        ])
        .arg(max.to_string())
        .arg("-o")
        .arg(destino)
        .args(["--config", "-"])
        .stdin(Stdio::piped())
        .spawn();
    let Ok(mut hijo) = hijo else {
        return false;
    };
    if let Some(mut e) = hijo.stdin.take() {
        let _ = e.write_all(config.as_bytes());
    }
    hijo.wait().is_ok_and(|s| s.success())
}

fn guardar_token(token: &str) -> io::Result<()> {
    let archivo = Path::new(ARCHIVO_TOKEN);
    let carpeta = archivo.parent().unwrap_or(Path::new("/"));
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(carpeta)?;
    fs::set_permissions(carpeta, fs::Permissions::from_mode(0o700))?;
    let temporal = carpeta.join(".token.parcial");
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temporal)?;
    f.write_all(token.as_bytes())?;
    f.write_all(b"\n")?;
    f.sync_all()?;
    fs::rename(&temporal, archivo)
}

type Fallo = (i32, String);

/// Pasos 3 y 4: la llave, pacman y el paquete. Devuelve la ruta del paquete bajado.
fn bajar_e_instalar_repo(token: &str) -> Result<PathBuf, Fallo> {
    let carpeta = Path::new(CARPETA_REPO);
    fs::create_dir_all(carpeta)
        .map_err(|e| (codigo::INSTALAR, format!("No pude crear {CARPETA_REPO}: {e}.")))?;
    let trabajo = carpeta.join(".primera");
    let _ = fs::remove_dir_all(&trabajo);
    fs::DirBuilder::new().mode(0o700).create(&trabajo).map_err(|e| {
        (
            codigo::INSTALAR,
            format!("No pude crear la carpeta de trabajo: {e}."),
        )
    })?;
    let resultado = (|| {
        let sin_red = |a: &str| {
            (
                codigo::SIN_RED,
                format!("No pude bajar {a}: revisa tu internet e intenta otra vez."),
            )
        };

        // La llave del repo, solo si es la nuestra.
        let asc = trabajo.join(format!("{REPO}.asc"));
        if !bajar(token, &format!("{REPO}.asc"), &asc, 64 * 1024) {
            return Err(sin_red("la llave del repo"));
        }
        let gpg = trabajo.join("gpg");
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&gpg)
            .map_err(|e| (codigo::INSTALAR, format!("{e}")))?;
        let huellas = huellas_de(&asc, &gpg);
        if huellas != [HUELLA_REPO] {
            return Err((
                codigo::INSTALAR,
                "La llave del repo no es la de Vortex Reimagined: no la uso.".into(),
            ));
        }
        let pk = |args: &[&str]| {
            Command::new("pacman-key")
                .args(args)
                .stdout(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        };
        if !pk(&["--add", asc.to_str().unwrap_or_default()]) || !pk(&["--lsign-key", HUELLA_REPO]) {
            return Err((codigo::INSTALAR, "pacman-key no aceptó la llave del repo.".into()));
        }
        escribir_conf().map_err(|e| (codigo::INSTALAR, format!("No pude preparar pacman: {e}.")))?;

        // La base y su firma.
        let base = trabajo.join(format!("{REPO}.db"));
        let firma = trabajo.join(format!("{REPO}.db.sig"));
        if !bajar(token, &format!("{REPO}.db"), &base, 16 << 20)
            || !bajar(token, &format!("{REPO}.db.sig"), &firma, 16 << 10)
        {
            return Err(sin_red("la lista de paquetes"));
        }
        if !firma_buena(&firma, &base) {
            return Err((
                codigo::INSTALAR,
                "La firma de la lista de paquetes no es válida.".into(),
            ));
        }
        let texto = Command::new("bsdtar")
            .arg("-xOf")
            .arg(&base)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .ok_or((codigo::INSTALAR, "No pude leer la lista de paquetes.".to_string()))?;
        let paquete = leer_base(&texto).into_iter().find(|p| p.nombre == REPO).ok_or((
            codigo::INSTALAR,
            "La lista de paquetes no trae Vortex Reimagined.".to_string(),
        ))?;

        // El paquete y su firma.
        let pkg = trabajo.join(&paquete.archivo);
        let sig = trabajo.join(format!("{}.sig", paquete.archivo));
        if !bajar(token, &paquete.archivo, &pkg, paquete.tam)
            || !bajar(token, &format!("{}.sig", paquete.archivo), &sig, 16 << 10)
        {
            return Err(sin_red("el paquete"));
        }
        if sha256_de(&pkg).as_deref() != Some(paquete.sha256.as_str()) {
            return Err((
                codigo::SIN_RED,
                "El paquete bajó incompleto: intenta otra vez.".into(),
            ));
        }
        // Todo bien: a la carpeta del repo (primero el paquete, al último la base).
        for (desde, nombre) in [
            (&pkg, paquete.archivo.clone()),
            (&sig, format!("{}.sig", paquete.archivo)),
            (&firma, format!("{REPO}.db.sig")),
            (&base, format!("{REPO}.db")),
        ] {
            fs::rename(desde, carpeta.join(&nombre))
                .map_err(|e| (codigo::INSTALAR, format!("No pude guardar {nombre}: {e}.")))?;
        }
        Ok(carpeta.join(&paquete.archivo))
    })();
    let _ = fs::remove_dir_all(&trabajo);
    resultado
}

fn huellas_de(asc: &Path, gpg_home: &Path) -> Vec<String> {
    let Ok(o) = Command::new("gpg")
        .args([
            "--batch",
            "--with-colons",
            "--import-options",
            "show-only",
            "--import",
        ])
        .arg(asc)
        .env("GNUPGHOME", gpg_home)
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    // Solo las huellas de las llaves principales (la línea fpr que sigue a cada pub).
    let mut huellas = Vec::new();
    let mut tras_pub = false;
    for l in String::from_utf8_lossy(&o.stdout).lines() {
        let c: Vec<&str> = l.split(':').collect();
        match c.first().copied() {
            Some("pub") => tras_pub = true,
            Some("fpr") if tras_pub => {
                huellas.push(c.get(9).unwrap_or(&"").to_string());
                tras_pub = false;
            }
            _ => {}
        }
    }
    huellas
}

fn firma_buena(firma: &Path, archivo: &Path) -> bool {
    let Ok(o) = Command::new("gpg")
        .args(["--batch", "--homedir", LLAVERO, "--status-fd", "1", "--verify"])
        .arg(firma)
        .arg(archivo)
        .stderr(Stdio::null())
        .output()
    else {
        return false;
    };
    o.status.success()
        && String::from_utf8_lossy(&o.stdout)
            .lines()
            .any(|l| l.starts_with("[GNUPG:] VALIDSIG ") && l.split(' ').nth(2) == Some(HUELLA_REPO))
}

fn sha256_de(p: &Path) -> Option<String> {
    let mut f = fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    io::copy(&mut f, &mut h).ok()?;
    Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn escribir_conf() -> io::Result<()> {
    fs::write(ARCHIVO_CONF, conf())?;
    let pacman = fs::read_to_string("/etc/pacman.conf")?;
    if !pacman.lines().any(|l| l.trim() == LINEA_INCLUDE) {
        let mut f = fs::OpenOptions::new().append(true).open("/etc/pacman.conf")?;
        let salto = if pacman.ends_with('\n') { "" } else { "\n" };
        write!(f, "{salto}\n{LINEA_INCLUDE}\n")?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn respuestas_de_activar() {
        let t = "a".repeat(64);
        assert_eq!(
            leer_activar(200, &format!(r#"{{"token":"{t}","serie":3,"como":"nueva"}}"#)),
            Activar::Token(t)
        );
        assert_eq!(
            leer_activar(200, r#"{"token":"corto"}"#),
            Activar::Servidor("respuesta rara del servidor".into())
        );
        assert_eq!(leer_activar(400, "{}"), Activar::ClaveMala);
        assert_eq!(leer_activar(403, "{}"), Activar::Anulada);
        assert_eq!(
            leer_activar(409, r#"{"error":"faltan 12 días"}"#),
            Activar::OtraPc("faltan 12 días".into())
        );
        assert!(matches!(leer_activar(0, ""), Activar::Servidor(_)));
        assert!(matches!(leer_activar(500, ""), Activar::Servidor(_)));
    }

    #[test]
    fn claves_y_tokens() {
        assert!(clave_valida("VRX-ABCD-EFGH-1234"));
        assert!(!clave_valida("corta"));
        assert!(!clave_valida("con espacio dentro y larga"));
        assert!(!clave_valida("comillas\"rompen-curl"));
        assert!(token_valido(&"Ab9_-.~".repeat(6)));
        assert!(!token_valido(&"a\"b".repeat(20)));
    }

    #[test]
    fn el_hash_de_la_maquina_ignora_el_salto() {
        assert_eq!(hash_maquina("abc\n"), hash_maquina("abc"));
        assert_eq!(hash_maquina("abc").len(), 64);
    }

    #[test]
    fn lee_la_base_del_repo() {
        let sha = "f".repeat(64);
        let texto = format!(
            "%FILENAME%\nvortex-reimagined-6.0.0-32-x86_64.pkg.tar.zst\n\n%NAME%\nvortex-reimagined\n\n\
             %CSIZE%\n1234\n\n%SHA256SUM%\n{sha}\n\n%FILENAME%\n../malo.pkg\n\n%NAME%\nmalo\n\n%CSIZE%\n1\n\n%SHA256SUM%\n{sha}\n"
        );
        let l = leer_base(&texto);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].nombre, "vortex-reimagined");
        assert_eq!(l[0].archivo, "vortex-reimagined-6.0.0-32-x86_64.pkg.tar.zst");
        assert_eq!(l[0].tam, 1234);
    }

    #[test]
    fn el_conf_es_el_mismo_que_el_de_vortex_licencia() {
        let c = conf();
        assert!(c.contains("[vortex-reimagined]"));
        assert!(c.contains("SigLevel = Required DatabaseRequired"));
        assert!(c.contains("Server = file:///var/cache/vortex-reimagined"));
    }
}

//! Los archivos de Claude (0.3): bajar a su carpeta (~/Descargas/Claude, 700, sin ejecutar, con tope y solo cuando
//! Claude lo pide), subir desde ahí (nunca de carpetas sensibles), leer CSV/JSON/PDF/imágenes y extraer zip/tar
//! sin «..» ni enlaces.

use crate::herramientas_nav::{de_pagina, elemento, nav_situacion, nodo_para_accion, salida};
use crate::json::{J, dumps};
use crate::navegador::{NAVEGADORES, SANDBOX, navegador, perfil_de};
use crate::url::{es_interna, es_local, ocultar_url, partir, privada, unir_url, unquote};
use crate::util::{
    Args, Error, MAX_TEXTO, Resultado, VERSION, avisar, avisar_lectura, cual, desde_caracter, dormir,
    ejecutar, entero, estado_vortex, home, numero, revisar_permiso, str_python, tamano, texto, texto_de,
    verdad,
};
use regex::Regex;
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;
use std::time::Instant;

pub fn max_archivo() -> u64 {
    std::env::var("VORTEX_CLAUDE_MAX_ARCHIVO")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(200 * 1024 * 1024)
}

pub fn max_carpeta() -> u64 {
    std::env::var("VORTEX_CLAUDE_MAX_CARPETA")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(2 * 1024 * 1024 * 1024)
}

const MAX_ARRASTRE: u64 = 20 * 1024 * 1024;

static EXT_PELIGROSAS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\.(sh|bash|zsh|fish|csh|ksh|run|bin|out|elf|appimage|exe|msi|msix|com|scr|bat|cmd|ps1|psm1|vbs|vbe|wsf|hta|jar|deb|rpm|apk|xapk|dmg|pkg|snap|flatpak|flatpakref|desktop|reg|lnk|py|pyw|pl|rb|php|lua|js|mjs|cjs|so|ko|pkg\.tar(\.\w+)?|pkg\.tar\.zst)$",
    )
    .unwrap()
});
const EXT_IMAGEN: [(&str, &str); 5] = [
    (".png", "image/png"),
    (".jpg", "image/jpeg"),
    (".jpeg", "image/jpeg"),
    (".gif", "image/gif"),
    (".webp", "image/webp"),
];
const EXT_TEXTO: [&str; 19] = [
    ".txt",
    ".md",
    ".markdown",
    ".csv",
    ".tsv",
    ".json",
    ".xml",
    ".html",
    ".htm",
    ".css",
    ".log",
    ".yaml",
    ".yml",
    ".toml",
    ".ini",
    ".srt",
    ".vtt",
    ".svg",
    "",
];
static NOMBRES_SENSIBLES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(^\.env|\.env$|\.pem$|\.key$|\.p12$|\.pfx$|\.kdbx?$|\.gpg$|\.asc$|id_(rsa|ed25519|ecdsa|dsa)|token|secret|credential|passw|contraseñ|sudo|\.netrc$|git-credentials|\.npmrc$|\.pypirc$|cookies|login data|key[34]\.db$|logins\.json$|wallet|keychain|keyring|\.ovpn$|shadow$|history$|^seed|\.kdbx$|\.age$|\.jks$|\.keystore$)",
    )
    .unwrap()
});

fn texto_extension(ext: &str) -> bool {
    EXT_TEXTO[..18].contains(&ext)
}

fn chmod(p: &Path, modo: u32) -> std::io::Result<()> {
    fs::set_permissions(p, fs::Permissions::from_mode(modo))
}

fn err_os(e: std::io::Error) -> Error {
    Error(crate::ws::texto_os(&e))
}

/// La carpeta de archivos de Claude (~/Descargas/Claude), creada con permisos 700.
pub fn carpeta_claude() -> Resultado<PathBuf> {
    let c = match std::env::var("VORTEX_CLAUDE_ARCHIVOS")
        .ok()
        .filter(|v| !v.is_empty())
    {
        Some(c) => PathBuf::from(c),
        None => {
            let h = home();
            let conf = std::env::var("XDG_CONFIG_HOME")
                .ok()
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| h.join(".config"));
            static LINEA: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r#"(?m)^XDG_DOWNLOAD_DIR="(.+)"$"#).unwrap());
            let base = fs::read_to_string(conf.join("user-dirs.dirs"))
                .ok()
                .and_then(|t| {
                    LINEA
                        .captures(&t)
                        .map(|m| PathBuf::from(m[1].replace("$HOME", &h.to_string_lossy())))
                });
            let base = base.unwrap_or_else(|| {
                ["Descargas", "Downloads"]
                    .iter()
                    .map(|d| h.join(d))
                    .find(|d| d.is_dir())
                    .unwrap_or_else(|| h.join("Descargas"))
            });
            base.join("Claude")
        }
    };
    fs::create_dir_all(&c).map_err(err_os)?;
    chmod(&c, 0o700).map_err(err_os)?;
    Ok(c)
}

fn resolver(p: &Path) -> PathBuf {
    // `Path.resolve()` de Python (strict=False): sigue los enlaces de lo que existe y deja el resto como está.
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    };
    let mut actual = PathBuf::from("/");
    let partes: Vec<Component> = abs.components().collect();
    for (i, c) in partes.iter().enumerate() {
        match c {
            Component::RootDir | Component::Prefix(_) | Component::CurDir => {}
            Component::ParentDir => {
                actual.pop();
            }
            Component::Normal(n) => {
                let sig = actual.join(n);
                match fs::canonicalize(&sig) {
                    Ok(r) => actual = r,
                    Err(_) => {
                        // Lo que no existe: el resto se arma a mano (normalizando «..»).
                        actual = sig;
                        for c in &partes[i + 1..] {
                            match c {
                                Component::ParentDir => {
                                    actual.pop();
                                }
                                Component::Normal(n) => actual.push(n),
                                _ => {}
                            }
                        }
                        return actual;
                    }
                }
            }
        }
    }
    actual
}

/// `os.path.abspath`: absoluta y sin «.» ni «..», sin seguir enlaces.
fn absoluta(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    };
    let mut r = PathBuf::from("/");
    for c in abs.components() {
        match c {
            Component::ParentDir => {
                r.pop();
            }
            Component::Normal(n) => r.push(n),
            _ => {}
        }
    }
    r
}

/// Una ruta dentro de la carpeta de Claude (nunca afuera, ni por «..» ni por enlaces).
pub fn dentro_de_carpeta(nombre: &str, debe_existir: bool) -> Resultado<PathBuf> {
    let carpeta = resolver(&carpeta_claude()?);
    let n = nombre.trim();
    if nombre.is_empty() || n == "." || n == "/" {
        return Err(Error::new(
            "Falta el nombre del archivo (relativo a la carpeta de Claude).",
        ));
    }
    let p = PathBuf::from(n);
    let p = if p.is_absolute() {
        resolver(&p)
    } else {
        resolver(&carpeta.join(p))
    };
    let fuera = p == carpeta
        || !p.starts_with(&carpeta)
        || p.strip_prefix(&carpeta)
            .is_ok_and(|r| r.components().any(|c| c.as_os_str() == ".entrando"));
    if fuera {
        return Err(Error::new(
            "Eso está fuera de la carpeta de Claude: aquí solo se trabaja con lo que hay dentro.",
        ));
    }
    if debe_existir && !p.exists() {
        return Err(Error(format!(
            "No existe «{nombre}» en la carpeta de Claude (míralo con archivos_listar)."
        )));
    }
    Ok(p)
}

fn recorrer(dir: &Path, f: &mut dyn FnMut(&Path, &fs::Metadata)) {
    let Ok(l) = fs::read_dir(dir) else { return };
    for e in l.flatten() {
        let p = e.path();
        let Ok(m) = fs::symlink_metadata(&p) else { continue };
        if m.is_dir() {
            recorrer(&p, f);
        } else {
            f(&p, &m);
        }
    }
}

pub fn uso_carpeta() -> Resultado<u64> {
    let mut total = 0;
    recorrer(&carpeta_claude()?, &mut |_, m| total += m.len());
    Ok(total)
}

/// Una línea en el registro de lo que Claude bajó, subió, movió o borró.
pub fn registrar(accion: &str, datos: Vec<(&str, J)>) {
    let dir = estado_vortex();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let mut pares: Vec<(String, J)> = vec![
        (
            "fecha".into(),
            J::V(json!(crate::util::fecha_completa(crate::util::ahora()))),
        ),
        ("accion".into(), J::V(json!(accion))),
    ];
    pares.extend(datos.into_iter().map(|(k, v)| (k.to_string(), v)));
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("claude-archivos.jsonl"))
    {
        let _ = writeln!(f, "{}", dumps(&J::Obj(pares), None));
    }
}

fn jv(x: impl Into<Value>) -> J {
    J::V(x.into())
}

pub fn nombre_seguro(nombre: &str) -> String {
    let n = unquote(nombre).replace('\\', "/");
    let n = n.rsplit('/').next().unwrap_or("").to_string();
    let n: String = n.chars().filter(|c| (*c as u32) > 0x1f).collect();
    let n = n.trim().trim_start_matches('.');
    let n = crate::util::cortar(n, 150);
    if n.is_empty() {
        "descarga".into()
    } else {
        n.to_string()
    }
}

pub fn nombre_libre(carpeta: &Path, nombre: &str) -> Resultado<PathBuf> {
    let destino = carpeta.join(nombre);
    if !existe(&destino) {
        return Ok(destino);
    }
    let (base, punto, ext) = match nombre.split_once('.') {
        Some((b, e)) => (b, ".", e),
        None => (nombre, "", ""),
    };
    for n in 2..1000 {
        let candidato = carpeta.join(format!("{base} ({n}){punto}{ext}"));
        if !existe(&candidato) {
            return Ok(candidato);
        }
    }
    Err(Error::new("Hay demasiados archivos con ese nombre."))
}

/// `Path.exists()`: sigue los enlaces (un enlace roto no «existe»).
fn existe(p: &Path) -> bool {
    p.exists()
}

pub fn peligroso(nombre: &str, ruta: Option<&Path>) -> bool {
    if EXT_PELIGROSAS.is_match(nombre) {
        return true;
    }
    if let Some(r) = ruta
        && r.is_file()
    {
        use std::io::Read;
        let mut inicio = [0u8; 4];
        let Ok(mut f) = fs::File::open(r) else {
            return false;
        };
        let n = f.read(&mut inicio).unwrap_or(0);
        let i = &inicio[..n];
        return i.starts_with(b"\x7fELF") || i.starts_with(b"#!") || i.starts_with(b"MZ");
    }
    false
}

pub fn zona_entrada() -> Resultado<PathBuf> {
    let z = carpeta_claude()?.join(".entrando").join(format!(
        "{}-{}",
        std::process::id(),
        crate::util::monotonic_ns()
    ));
    fs::create_dir_all(&z).map_err(err_os)?;
    if let Some(p) = z.parent() {
        chmod(p, 0o700).map_err(err_os)?;
    }
    chmod(&z, 0o700).map_err(err_os)?;
    Ok(z)
}

fn host_o(url: &str, otro: &str) -> String {
    partir(url).hostname().unwrap_or_else(|| otro.to_string())
}

/// Lo que llegó a la zona de entrada pasa a la carpeta: revisado, sin permiso de ejecución y avisado.
pub fn guardar_descarga(
    origen: &Path,
    nombre: &str,
    url: &str,
    args: &Args,
    ya_confirmado: bool,
) -> Resultado<String> {
    let r = (|| -> Resultado<(PathBuf, u64)> {
        let tam = fs::metadata(origen).map_err(err_os)?.len();
        let max = max_archivo();
        if tam > max {
            return Err(Error(format!(
                "El archivo pesa {}: el máximo es {}. No se guardó.",
                tamano(tam as f64),
                tamano(max as f64)
            )));
        }
        if uso_carpeta()? + tam > max_carpeta() {
            return Err(Error(format!(
                "La carpeta de Claude llegaría a más de {}: borra algo con archivos_borrar.",
                tamano(max_carpeta() as f64)
            )));
        }
        let nombre = nombre_seguro(nombre);
        if !ya_confirmado && peligroso(&nombre, Some(origen)) {
            crate::mcp::confirmar(
                args,
                &format!(
                    "«{nombre}» es un ejecutable, un paquete o un script ({}, de {}). ¿Lo guardo en la carpeta de Claude? No se va a ejecutar.",
                    tamano(tam as f64),
                    host_o(url, url)
                ),
            )?;
        }
        let destino = nombre_libre(&carpeta_claude()?, &nombre)?;
        chmod(origen, 0o600).map_err(err_os)?;
        mover(origen, &destino)?;
        chmod(&destino, 0o600).map_err(err_os)?;
        Ok((destino, tam))
    })();
    if let Some(z) = origen.parent() {
        let _ = fs::remove_dir_all(z);
    }
    let (destino, tam) = r?;
    let host = host_o(url, "?");
    let nombre = destino
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    avisar(&format!(
        "Claude bajó «{nombre}» ({}) de {host}",
        tamano(tam as f64)
    ));
    registrar(
        "descarga",
        vec![
            ("archivo", jv(nombre.clone())),
            ("bytes", jv(tam)),
            ("origen", jv(ocultar_url(url))),
        ],
    );
    Ok(format!(
        "Bajé «{nombre}» ({}) a la carpeta de Claude ({}). No tiene permiso de ejecución.",
        tamano(tam as f64),
        destino
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    ))
}

/// `shutil.move`: renombrar y, si es otro disco, copiar y borrar.
fn mover(origen: &Path, destino: &Path) -> Resultado<()> {
    if fs::rename(origen, destino).is_ok() {
        return Ok(());
    }
    if fs::symlink_metadata(origen).map(|m| m.is_dir()).unwrap_or(false) {
        copiar_arbol(origen, destino)?;
        fs::remove_dir_all(origen).map_err(err_os)
    } else {
        fs::copy(origen, destino).map_err(err_os)?;
        fs::remove_file(origen).map_err(err_os)
    }
}

fn copiar_arbol(de: &Path, a: &Path) -> Resultado<()> {
    fs::create_dir_all(a).map_err(err_os)?;
    for e in fs::read_dir(de).map_err(err_os)?.flatten() {
        let p = e.path();
        let d = a.join(e.file_name());
        if p.is_dir() {
            copiar_arbol(&p, &d)?;
        } else {
            fs::copy(&p, &d).map_err(err_os)?;
        }
    }
    Ok(())
}

fn nombre_de_cabecera(cd: Option<&str>) -> Option<String> {
    let cd = cd?;
    static ESTRELLA: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)filename\*\s*=\s*[^']*'[^']*'([^;]+)").unwrap());
    static NORMAL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)filename\s*=\s*"?([^";]+)"?"#).unwrap());
    if let Some(m) = ESTRELLA.captures(cd) {
        return Some(unquote(m[1].trim().trim_matches('"')));
    }
    NORMAL.captures(cd).map(|m| m[1].trim().to_string())
}

/// Lo que dijo el servidor en una respuesta (sin seguir redirecciones).
struct Respuesta {
    estado: u16,
    razon: String,
    cabeceras: Vec<(String, String)>,
}

impl Respuesta {
    fn cabecera(&self, nombre: &str) -> Option<&str> {
        self.cabeceras
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(nombre))
            .map(|(_, v)| v.as_str())
    }
}

fn leer_cabeceras(t: &str) -> Option<Respuesta> {
    // Con proxys, curl escribe más de un bloque: vale el último.
    let bloque = t.split("\r\n\r\n").filter(|b| b.starts_with("HTTP/")).last()?;
    let mut lineas = bloque.split("\r\n");
    let primera = lineas.next()?;
    let mut p = primera.splitn(3, ' ');
    p.next();
    let estado = p.next()?.parse().ok()?;
    let razon = p.next().unwrap_or("").to_string();
    let cabeceras = lineas
        .filter_map(|l| {
            l.split_once(':')
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        })
        .collect();
    Some(Respuesta {
        estado,
        razon,
        cabeceras,
    })
}

/// Un salto de la descarga con curl (sin seguir redirecciones): las cabeceras y, si no es redirección, el cuerpo
/// en `archivo`, cortando si pasa del tope.
fn un_salto(url: &str, archivo: &Path, max: u64) -> Resultado<Respuesta> {
    use std::io::{Read, Write};
    if cual("curl").is_none() {
        return Err(Error::new("No pude bajarlo: falta curl."));
    }
    let zona = archivo.parent().unwrap_or(Path::new("/tmp"));
    let cab = zona.join("cabeceras");
    let mut hijo = std::process::Command::new("curl")
        .args([
            "-sS",
            "--http1.1",
            "--globoff",
            "--proto",
            "=http,https",
            "--connect-timeout",
            "30",
        ])
        .args([
            "--speed-limit",
            "1",
            "--speed-time",
            "30",
            "-A",
            &format!("Vortexine-Claude/{VERSION}"),
        ])
        .arg("-D")
        .arg(&cab)
        .arg("--")
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| Error(format!("No pude bajarlo: {e}")))?;
    let mut salida = hijo.stdout.take().expect("stdout");
    let mut f = fs::File::create(archivo)
        .map_err(|e| Error(format!("No pude bajarlo: {}", crate::ws::texto_os(&e))))?;
    let _ = chmod(archivo, 0o600);
    let mut trozo = vec![0u8; 1 << 16];
    let mut leidos: u64 = 0;
    let mut revisado = false;
    let mut cortado = None;
    loop {
        let n = salida.read(&mut trozo).unwrap_or(0);
        if !revisado {
            // La primera vez que llega algo (o al final), las cabeceras ya están escritas.
            if let Some(r) = fs::read_to_string(&cab).ok().as_deref().and_then(leer_cabeceras) {
                revisado = true;
                if !(300..400).contains(&r.estado)
                    && let Some(l) = r
                        .cabecera("Content-Length")
                        .filter(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_digit()))
                    && l.parse::<u64>().unwrap_or(0) > max
                {
                    cortado = Some(Error(format!(
                        "El archivo pesa {}: el máximo es {}. No se bajó.",
                        tamano(l.parse::<u64>().unwrap_or(0) as f64),
                        tamano(max as f64)
                    )));
                    break;
                }
            }
        }
        if n == 0 {
            break;
        }
        leidos += n as u64;
        if leidos > max {
            cortado = Some(Error(format!(
                "El archivo pasa de {}: corté la descarga y no se guardó.",
                tamano(max as f64)
            )));
            break;
        }
        if f.write_all(&trozo[..n]).is_err() {
            break;
        }
    }
    if cortado.is_some() {
        let _ = hijo.kill();
    }
    let mut err = String::new();
    if let Some(mut e) = hijo.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    let st = hijo.wait().map_err(|e| Error(format!("No pude bajarlo: {e}")))?;
    if let Some(e) = cortado {
        return Err(e);
    }
    let r = fs::read_to_string(&cab).ok().as_deref().and_then(leer_cabeceras);
    let _ = fs::remove_file(&cab);
    match r {
        Some(r) if st.success() || (300..400).contains(&r.estado) => Ok(r),
        _ => {
            let e = err.trim();
            let e = e.strip_prefix("curl: ").unwrap_or(e);
            Err(Error(format!(
                "No pude bajarlo: <urlopen error {}>",
                if e.is_empty() { "falló" } else { e }
            )))
        }
    }
}

pub fn descargar_url(url: &str, args: &Args) -> Resultado<String> {
    let u = partir(url);
    if u.scheme != "http" && u.scheme != "https" {
        return Err(Error::new("Solo bajo de direcciones http o https."));
    }
    if privada(url) {
        return Err(Error::new("Correo y mensajes no: son privados."));
    }
    let mut confirmado = false;
    let previsto = nombre_seguro(
        Path::new(&u.path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
            .as_str(),
    );
    if peligroso(&previsto, None) {
        crate::mcp::confirmar(
            args,
            &format!(
                "«{previsto}» es un ejecutable, un paquete o un script (de {}). ¿Lo bajo a la carpeta de Claude? No se va a ejecutar.",
                u.hostname().unwrap_or_else(|| "None".into())
            ),
        )?;
        confirmado = true;
    }
    if uso_carpeta()? >= max_carpeta() {
        return Err(Error(format!(
            "La carpeta de Claude ya tiene {}: borra algo con archivos_borrar.",
            tamano(max_carpeta() as f64)
        )));
    }
    let zona = zona_entrada()?;
    let archivo = zona.join("descarga");
    let desde_internet = !es_interna(&u.hostname().unwrap_or_default());
    let max = max_archivo();
    let r = (|| -> Resultado<String> {
        let mut actual = url.to_string();
        for _ in 0..11 {
            let resp = un_salto(&actual, &archivo, max)?;
            if matches!(resp.estado, 301 | 302 | 303 | 307 | 308)
                && let Some(lugar) = resp.cabecera("Location")
            {
                // Cada salto se revisa igual que la URL de inicio: nada de correo, ni de otros esquemas, ni de
                // saltar de internet a este equipo o a la red local.
                let nueva = unir_url(&actual, lugar);
                let n = partir(&nueva);
                if n.scheme != "http" && n.scheme != "https" {
                    return Err(Error::new(
                        "La descarga redirigió a algo que no es http: no la sigo.",
                    ));
                }
                if privada(&nueva) {
                    return Err(Error::new(
                        "La descarga redirigió a correo o mensajes: no la sigo.",
                    ));
                }
                if desde_internet && es_interna(&n.hostname().unwrap_or_default()) {
                    return Err(Error::new(
                        "La descarga redirigió de internet a este equipo o a la red local: no la sigo.",
                    ));
                }
                actual = nueva;
                continue;
            }
            if resp.estado >= 400 {
                return Err(Error(format!(
                    "No pude bajarlo: HTTP Error {}: {}",
                    resp.estado, resp.razon
                )));
            }
            let nombre = nombre_de_cabecera(resp.cabecera("Content-Disposition"))
                .or_else(|| {
                    Path::new(&partir(&actual).path)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                })
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "descarga".into());
            return Ok(nombre);
        }
        Err(Error::new(
            "No pude bajarlo: HTTP Error 302: The HTTP server returned a redirect error that would lead to an infinite loop.",
        ))
    })();
    match r {
        Ok(nombre) => guardar_descarga(&archivo, &nombre, url, args, confirmado),
        Err(e) => {
            let _ = fs::remove_dir_all(&zona);
            Err(e)
        }
    }
}

pub fn navegador_descargar(args: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    let url = texto_de(args, "url").trim().to_string();
    if !url.is_empty() && !(verdad(args.get("selector")) || verdad(args.get("texto"))) {
        return Ok(vec![texto(descargar_url(&url, args)?)]);
    }
    let nav = navegador()?;
    let (sel, txt) = elemento(args)?;
    let r = nav.js(
        &format!(
            "(sel, txt) => {{ {}\n let e = buscar(sel, txt); const m = sensible(e); if (m) return m; e.scrollIntoView({{block: 'center'}}); return e; }}",
            crate::textos::JS_BUSCAR
        ),
        &[sel.clone(), txt.clone()],
        SANDBOX,
        30.0,
    )?;
    if r.get("type").and_then(Value::as_str) == Some("string") {
        return Err(Error(r.get("value").map(str_python).unwrap_or_default()));
    }
    let nodo = r.get("nodo").cloned().ok_or_else(|| Error("'nodo'".into()))?;
    let previsto = nav.js_json(
        "(sel, txt) => { const e = buscar(sel, txt); const a = e.closest('a'); return JSON.stringify(a ? [a.getAttribute('download') || '', a.href] : ['', '']); }",
        &[sel, txt],
    )?;
    let (p0, p1) = (
        previsto.get(0).map(str_python).unwrap_or_default(),
        previsto.get(1).map(str_python).unwrap_or_default(),
    );
    let nombre_previsto = if !p0.is_empty() || !p1.is_empty() {
        let base = if p0.is_empty() {
            Path::new(&partir(&p1).path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            p0
        };
        nombre_seguro(&base)
    } else {
        String::new()
    };
    let mut confirmado = false;
    if !nombre_previsto.is_empty() && peligroso(&nombre_previsto, None) {
        crate::mcp::confirmar(
            args,
            &format!(
                "«{nombre_previsto}» es un ejecutable, un paquete o un script. ¿Lo bajo a la carpeta de Claude? No se va a ejecutar."
            ),
        )?;
        confirmado = true;
    }
    if uso_carpeta()? >= max_carpeta() {
        return Err(Error(format!(
            "La carpeta de Claude ya tiene {}: borra algo con archivos_borrar.",
            tamano(max_carpeta() as f64)
        )));
    }
    let zona = zona_entrada()?;
    let desde = nav.seq();
    let max = max_archivo();
    let r = (|| -> Resultado<Vec<Value>> {
        nav.permitir_descargas(&zona)?;
        nav.clic(&nodo)?;
        let limite = Instant::now()
            + std::time::Duration::from_secs_f64(numero(args, "segundos", 60.0)?.clamp(2.0, 600.0));
        let mut descarga = None;
        while Instant::now() < limite {
            let nuevas: Vec<(String, serde_json::Map<String, Value>)> = nav
                .estado()
                .descargas
                .valores()
                .into_iter()
                .filter(|(_, d)| d.get("seq").and_then(Value::as_u64).unwrap_or(0) > desde)
                .collect();
            if let Some((k, d)) = nuevas.into_iter().next() {
                let n = |c: &str| d.get(c).and_then(Value::as_f64).unwrap_or(0.0);
                if n("total") > max as f64 || n("recibido") > max as f64 {
                    nav.cancelar_descarga(&k);
                    return Err(Error(format!(
                        "El archivo pasa de {}: corté la descarga.",
                        tamano(max as f64)
                    )));
                }
                let partes: u64 = fs::read_dir(&zona)
                    .map(|l| {
                        l.flatten()
                            .filter_map(|e| e.metadata().ok())
                            .filter(|m| m.is_file())
                            .map(|m| m.len())
                            .sum()
                    })
                    .unwrap_or(0);
                if partes > max {
                    nav.cancelar_descarga(&k);
                    return Err(Error(format!(
                        "El archivo pasa de {}: corté la descarga.",
                        tamano(max as f64)
                    )));
                }
                let estado = d.get("estado").map(str_python).unwrap_or_default();
                descarga = Some(d);
                if estado == "completa" || estado == "cancelada" {
                    break;
                }
            }
            dormir(0.2);
        }
        let Some(d) = descarga.filter(|d| {
            let e = d.get("estado").map(str_python).unwrap_or_default();
            e == "completa" || e == "cancelada"
        }) else {
            return Err(Error::new(
                "No empezó ninguna descarga (o no terminó a tiempo). ¿Ese elemento baja un archivo?",
            ));
        };
        if d.get("estado").map(str_python).as_deref() != Some("completa") {
            return Err(Error::new("La descarga se canceló."));
        }
        dormir(0.3);
        let mut archivos: Vec<PathBuf> = fs::read_dir(&zona)
            .map(|l| {
                l.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_file())
                    .filter(|p| {
                        let n = p.to_string_lossy();
                        !n.ends_with(".part") && !n.ends_with(".crdownload")
                    })
                    .collect()
            })
            .unwrap_or_default();
        archivos.sort();
        let Some(primero) = archivos.first() else {
            return Err(Error::new("La descarga terminó pero no encontré el archivo."));
        };
        let nombre = match d.get("nombre") {
            Some(n) if verdad(Some(n)) => str_python(n),
            _ => primero
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        let url = match d.get("url") {
            Some(u) if verdad(Some(u)) => str_python(u),
            _ => String::new(),
        };
        Ok(vec![texto(guardar_descarga(
            primero, &nombre, &url, args, confirmado,
        )?)])
    })();
    nav.negar_descargas();
    let _ = fs::remove_dir_all(&zona);
    r
}

/// Si la ruta es de las que nunca se suben (llaves, contraseñas, configuración, historiales, notas…), por qué.
/// Se revisa la ruta tal cual y ya resuelta (sin enlaces ni «..»): un atajo a ~/.ssh tampoco pasa.
pub fn ruta_prohibida(p: &Path) -> Option<String> {
    let h = home();
    let mut raices: Vec<PathBuf> = [
        ".ssh",
        ".gnupg",
        ".config",
        ".local/share",
        ".local/state",
        ".password-store",
        ".mozilla",
        ".librewolf",
        ".thunderbird",
        ".claude",
        ".claude.json",
        ".netrc",
        ".pki",
        ".aws",
        ".kube",
        ".docker",
        ".var",
        ".cache",
    ]
    .iter()
    .map(|r| h.join(r))
    .collect();
    raices.extend(NAVEGADORES.iter().map(|(n, _, _)| perfil_de(n)));
    raices.extend(
        ["/etc", "/root", "/proc", "/sys", "/dev", "/boot", "/var", "/run"]
            .iter()
            .map(PathBuf::from),
    );
    let mut candidatas = vec![p.to_path_buf()];
    let r = resolver(p);
    if r != p {
        candidatas.push(r);
    }
    for candidata in candidatas {
        for r in &raices {
            if candidata.starts_with(r) {
                return Some(format!(
                    "«{}» guarda configuración, llaves o datos privados",
                    r.display()
                ));
            }
        }
        // Todo lo oculto de la carpeta personal (~/.algo): configuración, historiales de la terminal, llaves…
        if let Ok(rel) = candidata.strip_prefix(&h)
            && let Some(oculta) = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .find(|x| x.starts_with('.'))
        {
            return Some(format!(
                "«{oculta}» es una carpeta o archivo oculto de la carpeta personal (configuración, historiales o llaves)"
            ));
        }
        for parte in candidata.components() {
            let parte = parte.as_os_str().to_string_lossy();
            if NOMBRES_SENSIBLES.is_match(&parte) {
                return Some(format!(
                    "el nombre «{parte}» parece de contraseñas, llaves, carteras o historiales"
                ));
            }
        }
        // Una bóveda de notas (Obsidian): ahí van notas privadas y hasta contraseñas.
        for padre in candidata.ancestors() {
            if padre.join(".obsidian").is_dir() {
                return Some(format!("«{}» es una bóveda de notas", padre.display()));
            }
        }
    }
    None
}

/// `mimetypes.guess_type(nombre)[0]` para lo más común.
fn tipo_mime(nombre: &str) -> &'static str {
    let ext = nombre
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "json" => "application/json",
        "xml" => "application/xml",
        "zip" => "application/zip",
        "tar" => "application/x-tar",
        "gz" | "tgz" => "application/gzip",
        "mp3" => "audio/mpeg",
        "wav" => "audio/x-wav",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "md" => "text/markdown",
        _ => "application/octet-stream",
    }
}

pub fn navegador_subir(args: &Args) -> Resultado<Vec<Value>> {
    let nav = navegador()?;
    let lista: Vec<Value> = match args
        .get("archivos")
        .filter(|v| verdad(Some(v)))
        .or_else(|| args.get("archivo"))
    {
        Some(Value::String(s)) if !s.is_empty() => vec![json!(s)],
        Some(Value::Array(a)) if !a.is_empty() => a.clone(),
        Some(v) if verdad(Some(v)) => vec![v.clone()],
        _ => Vec::new(),
    };
    if lista.is_empty() {
        return Err(Error::new(
            "Falta «archivos»: nombres de la carpeta de Claude o rutas que la persona pidió.",
        ));
    }
    let carpeta = resolver(&carpeta_claude()?);
    let (mut rutas, mut fuera): (Vec<PathBuf>, Vec<String>) = (Vec::new(), Vec::new());
    for a in lista.iter().take(20) {
        let a = str_python(a).trim().to_string();
        let expandida = if a == "~" {
            home()
        } else if let Some(r) = a.strip_prefix("~/") {
            home().join(r)
        } else {
            PathBuf::from(&a)
        };
        let p = if expandida.is_absolute() {
            expandida
        } else {
            carpeta.join(expandida)
        };
        let p = absoluta(&p);
        if let Some(motivo) = ruta_prohibida(&p) {
            return Err(Error(format!("No subo «{a}»: {motivo}. Eso nunca se sube.")));
        }
        let real = resolver(&p);
        if !real.is_file() {
            return Err(Error(format!("No existe el archivo «{a}».")));
        }
        let tam = fs::metadata(&real).map(|m| m.len()).unwrap_or(0);
        if tam > max_archivo() {
            return Err(Error(format!(
                "«{a}» pesa {}: el máximo es {}.",
                tamano(tam as f64),
                tamano(max_archivo() as f64)
            )));
        }
        if !real.starts_with(&carpeta) {
            fuera.push(real.display().to_string());
        }
        rutas.push(real);
    }
    let sitio = nav.resumen()?.get("url").map(str_python).unwrap_or_default();
    let host = partir(&sitio).hostname().unwrap_or_else(|| sitio.clone());
    let total = |rutas: &[PathBuf]| {
        rutas
            .iter()
            .map(|r| fs::metadata(r).map(|m| m.len()).unwrap_or(0))
            .sum::<u64>()
    };
    let nombres = rutas
        .iter()
        .map(|r| {
            r.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(", ");
    let mut motivos = Vec::new();
    if !fuera.is_empty() {
        motivos.push(format!(
            "están fuera de la carpeta de Claude: {}",
            fuera.join(", ")
        ));
    }
    if !es_local(&sitio) {
        motivos.push(format!("se suben a {host}, que no es este equipo"));
    }
    if !motivos.is_empty() {
        crate::mcp::confirmar(
            args,
            &format!(
                "¿Subo {nombres} ({})? Ojo: {}.",
                tamano(total(&rutas) as f64),
                motivos.join("; ")
            ),
        )?;
    }
    let arrastrar = verdad(args.get("arrastrar"));
    let extra = if arrastrar {
        String::new()
    } else {
        format!(
            "if (!(e.tagName === 'INPUT' && e.type === 'file')) {{ const f = [...(e.closest('form') || document).querySelectorAll('input[type=file]')]; \
             if (f.length !== 1) return 'Ese elemento no es un campo de archivo (input type=file); si la página recibe archivos arrastrándolos, usa «arrastrar».'; e = f[0]; }} \
             if ({} > 1 && !e.multiple) return 'Ese campo acepta un solo archivo.'; ",
            rutas.len()
        )
    };
    let nodo = nodo_para_accion(&nav, args, &extra)?;
    let desde = nav.seq();
    if arrastrar {
        if total(&rutas) > MAX_ARRASTRE {
            return Err(Error(format!(
                "Para arrastrar, máximo {} en total; usa el campo de archivo.",
                tamano(MAX_ARRASTRE as f64)
            )));
        }
        let mut datos = Vec::new();
        for r in &rutas {
            let n = r
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let b = fs::read(r).map_err(err_os)?;
            datos.push(json!([n, tipo_mime(&n), crate::base64::codificar(&b)]));
        }
        nav.js(
            crate::textos::JS_SOLTAR,
            &[nodo, json!(dumps(&J::V(Value::Array(datos)), None))],
            SANDBOX,
            30.0,
        )?;
    } else {
        nav.subir(
            &nodo,
            &rutas.iter().map(|r| r.display().to_string()).collect::<Vec<_>>(),
        )?;
    }
    for r in &rutas {
        registrar(
            "subida",
            vec![
                ("archivo", jv(r.display().to_string())),
                ("bytes", jv(fs::metadata(r).map(|m| m.len()).unwrap_or(0))),
                ("sitio", jv(ocultar_url(&sitio))),
            ],
        );
    }
    avisar(&format!(
        "Claude subió {nombres} ({}) a {host}",
        tamano(total(&rutas) as f64)
    ));
    dormir(0.3);
    Ok(salida(
        &nav,
        &format!(
            "Puse {nombres} en la página ({}). Todavía no se mandó: si hay que enviar el formulario, haz clic en su botón.\n{}",
            if arrastrar {
                "arrastrándolos"
            } else {
                "en el campo de archivo"
            },
            nav_situacion(&nav, desde)
        ),
        false,
    ))
}

pub fn archivos_listar(_: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    avisar_lectura("Claude miró su carpeta de archivos");
    let carpeta = carpeta_claude()?;
    let mut lineas = Vec::new();
    // os.walk: primero los archivos de cada carpeta (ordenados), luego sus subcarpetas (ordenadas).
    fn andar(carpeta: &Path, dir: &Path, lineas: &mut Vec<String>) {
        let Ok(l) = fs::read_dir(dir) else { return };
        let mut archivos = Vec::new();
        let mut dirs = Vec::new();
        for e in l.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            // os.walk cuenta como carpeta lo que lleva a una carpeta (sin entrar en enlaces).
            if e.path().is_dir() {
                if n != ".entrando" {
                    dirs.push((n, e.path()));
                }
            } else {
                archivos.push(n);
            }
        }
        archivos.sort();
        dirs.sort();
        let rel = dir.strip_prefix(carpeta).unwrap_or(Path::new(""));
        for a in archivos {
            if lineas.len() >= 500 {
                break;
            }
            let p = dir.join(&a);
            let Ok(st) = fs::symlink_metadata(&p) else {
                continue;
            };
            let nombre = if rel.as_os_str().is_empty() {
                a.clone()
            } else {
                rel.join(&a).display().to_string()
            };
            lineas.push(format!(
                "- {nombre} · {} · {}{}",
                tamano(st.len() as f64),
                crate::util::fecha_corta(st.mtime() as f64),
                if peligroso(&a, None) {
                    " · ejecutable/paquete (no se ejecuta)"
                } else {
                    ""
                }
            ));
        }
        for (_, d) in dirs {
            if fs::symlink_metadata(&d)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false)
            {
                continue;
            }
            andar(carpeta, &d, lineas);
        }
    }
    andar(&carpeta, &carpeta, &mut lineas);
    let cab = format!(
        "Carpeta de Claude: {} · {} de {}",
        carpeta.display(),
        tamano(uso_carpeta()? as f64),
        tamano(max_carpeta() as f64)
    );
    Ok(vec![texto(if lineas.is_empty() {
        format!("{cab}\n(vacía)")
    } else {
        format!("{cab}\n{}", lineas.join("\n"))
    })])
}

pub fn medidas_imagen(d: &[u8]) -> String {
    let be16 = |i: usize| d.get(i..i + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as u32);
    if d.starts_with(b"\x89PNG") {
        if let Some(b) = d.get(16..24) {
            let w = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
            let h = u32::from_be_bytes([b[4], b[5], b[6], b[7]]);
            return format!("{w}×{h} px, PNG");
        }
        return "imagen".into();
    }
    if d.len() >= 6 && (&d[..6] == b"GIF87a" || &d[..6] == b"GIF89a") {
        if let Some(b) = d.get(6..10) {
            return format!(
                "{}×{} px, GIF",
                u16::from_le_bytes([b[0], b[1]]),
                u16::from_le_bytes([b[2], b[3]])
            );
        }
        return "imagen".into();
    }
    if d.starts_with(b"RIFF") && d.get(8..12) == Some(b"WEBP") {
        if d.get(12..16) == Some(b"VP8X") {
            let le24 = |i: usize| {
                d.get(i..i + 3)
                    .map(|b| u32::from(b[0]) | u32::from(b[1]) << 8 | u32::from(b[2]) << 16)
                    .unwrap_or(0)
            };
            return format!("{}×{} px, WebP", le24(24) + 1, le24(27) + 1);
        }
        return "WebP".into();
    }
    if d.starts_with(b"\xff\xd8") {
        let mut i = 2;
        while i + 9 < d.len() {
            if d[i] != 0xFF {
                i += 1;
                continue;
            }
            let marca = d[i + 1];
            if (0xC0..=0xCF).contains(&marca) && ![0xC4, 0xC8, 0xCC].contains(&marca) {
                let (Some(h), Some(w)) = (be16(i + 5), be16(i + 7)) else {
                    return "imagen".into();
                };
                return format!("{w}×{h} px, JPEG");
            }
            let Some(l) = be16(i + 2) else {
                return "imagen".into();
            };
            i += 2 + l as usize;
        }
        return "JPEG".into();
    }
    "imagen".into()
}

/// La extensión como la ve la de Python: «.tar.gz» y compañía juntas; si no, la última.
fn extension(nombre: &str) -> String {
    let min = nombre.to_lowercase();
    if [".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst"]
        .iter()
        .any(|e| min.ends_with(e))
    {
        // "".join(p.suffixes[-2:])
        let sufijos: Vec<&str> = sufijos(nombre);
        return sufijos[sufijos.len().saturating_sub(2)..].concat().to_lowercase();
    }
    sufijos(nombre)
        .last()
        .map(|s| s.to_lowercase())
        .unwrap_or_default()
}

/// `PurePath.suffixes` (sin contar el punto del principio).
fn sufijos(nombre: &str) -> Vec<&str> {
    if nombre.ends_with('.') {
        return Vec::new();
    }
    let sin_puntos = nombre.trim_start_matches('.');
    let inicio = nombre.len() - sin_puntos.len();
    let mut out = Vec::new();
    let mut pos: Vec<usize> = sin_puntos.match_indices('.').map(|(i, _)| i + inicio).collect();
    pos.push(nombre.len());
    for w in pos.windows(2) {
        out.push(&nombre[w[0]..w[1]]);
    }
    out
}

pub fn archivos_leer(args: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    let p = dentro_de_carpeta(&texto_de(args, "nombre"), true)?;
    let nombre = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    avisar_lectura(&format!("Claude leyó «{nombre}» de su carpeta"));
    if p.is_dir() {
        let mut l: Vec<String> = fs::read_dir(&p)
            .map_err(err_os)?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        l.sort();
        l.truncate(200);
        return Ok(vec![texto(format!("Es una carpeta: {}", l.join(", ")))]);
    }
    let tam = fs::metadata(&p).map_err(err_os)?.len();
    let ext = extension(&nombre);
    let desde = entero(numero(args, "desde", 0.0)?).max(0) as usize;
    let origen = format!("del archivo «{nombre}»");
    let imagen = EXT_IMAGEN.iter().find(|(e, _)| *e == ext).map(|(_, m)| *m);
    if imagen.is_some() || ext == ".bmp" {
        let cabeza = leer_hasta(&p, 1 << 16)?;
        let info = format!("«{nombre}»: {}, {}.", medidas_imagen(&cabeza), tamano(tam as f64));
        if let Some(mime) = imagen
            && tam <= 5 * 1024 * 1024
        {
            let b = fs::read(&p).map_err(err_os)?;
            return Ok(vec![
                json!({"type": "image", "data": crate::base64::codificar(&b), "mimeType": mime}),
                texto(info),
            ]);
        }
        return Ok(vec![texto(format!(
            "{info} (sin vista previa: es muy grande o de un tipo que no se puede mostrar)"
        ))]);
    }
    if ext == ".pdf" {
        if cual("pdftotext").is_none() {
            return Ok(vec![texto(format!(
                "«{nombre}» es un PDF de {}, pero falta pdftotext (paquete poppler) para leerlo.",
                tamano(tam as f64)
            ))]);
        }
        let t = ejecutar(
            &["pdftotext", "-layout", "-l", "200", &p.to_string_lossy(), "-"],
            60,
        )?;
        let t = if desde > 0 {
            desde_caracter(&t, desde).to_string()
        } else {
            t
        };
        return Ok(vec![texto(de_pagina(&t, &origen))]);
    }
    if [
        ".zip", ".tar", ".tgz", ".tar.gz", ".tar.xz", ".tar.bz2", ".jar", ".apk",
    ]
    .contains(&ext.as_str())
    {
        let lista =
            crate::comprimidos::listar(&p).map_err(|e| Error(format!("No pude abrir el comprimido: {e}")))?;
        return Ok(vec![texto(format!(
            "{}\nPara sacar su contenido, usa archivos_extraer.",
            de_pagina(
                &format!("«{nombre}» ({}) trae:\n{}", tamano(tam as f64), lista.join("\n")),
                &origen
            )
        ))]);
    }
    let datos = leer_hasta(&p, (tam as usize).min(desde + MAX_TEXTO * 4 + 1))?;
    if datos[..datos.len().min(8192)].contains(&0) && !texto_extension(&ext) {
        let tipo = if peligroso(&nombre, Some(&p)) {
            "ejecutable o paquete (no se ejecuta)"
        } else {
            "binario"
        };
        return Ok(vec![texto(format!(
            "«{nombre}» es un archivo {tipo} de {}: no se puede leer como texto.",
            tamano(tam as f64)
        ))]);
    }
    let mut t = String::from_utf8_lossy(&datos).into_owned();
    if ext == ".json"
        && desde == 0
        && let Some(v) = crate::json::cargar(&t)
    {
        t = dumps(&v, Some(1));
    }
    if (ext == ".csv" || ext == ".tsv") && desde == 0 {
        let filas = crate::comprimidos::csv_filas(&t, if ext == ".tsv" { '\t' } else { ',' });
        let resumen = format!(
            "{} filas, {} columnas{}",
            filas.len(),
            filas.iter().map(Vec::len).max().unwrap_or(0),
            if tam as usize > datos.len() {
                " (al menos)"
            } else {
                ""
            }
        );
        t = format!("{resumen}\n{t}");
    }
    let mut t = desde_caracter(&t, desde).to_string();
    if desde + crate::util::largo(&t) < tam as usize {
        t.push_str(&format!(
            "\n… (sigue: vuelve a pedirlo con «desde»: {})",
            desde + MAX_TEXTO
        ));
    }
    Ok(vec![texto(de_pagina(&t, &origen))])
}

fn leer_hasta(p: &Path, n: usize) -> Resultado<Vec<u8>> {
    use std::io::Read;
    let f = fs::File::open(p).map_err(err_os)?;
    let mut b = Vec::new();
    f.take(n as u64).read_to_end(&mut b).map_err(err_os)?;
    Ok(b)
}

fn relativa(p: &Path) -> Resultado<String> {
    let c = resolver(&carpeta_claude()?);
    Ok(p.strip_prefix(&c)
        .map(|r| r.display().to_string())
        .unwrap_or_else(|_| p.display().to_string()))
}

pub fn archivos_mover(args: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    let origen = dentro_de_carpeta(&texto_de(args, "origen"), true)?;
    let mut destino = dentro_de_carpeta(&texto_de(args, "destino"), false)?;
    if destino.is_dir() {
        destino = destino.join(origen.file_name().unwrap_or_default());
    }
    if destino == origen {
        return Err(Error::new(
            "El origen y el destino son el mismo: no hay nada que mover.",
        ));
    }
    if destino.starts_with(&origen) {
        return Err(Error::new("No se puede meter una carpeta dentro de sí misma."));
    }
    if destino.exists() && !verdad(args.get("sobrescribir")) {
        return Err(Error(format!(
            "Ya existe «{}» (usa «sobrescribir»: true si quieres reemplazarlo).",
            destino
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        )));
    }
    if let Some(padre) = destino.parent() {
        fs::create_dir_all(padre).map_err(err_os)?;
        chmod(padre, 0o700).map_err(err_os)?;
    }
    // Un archivo sobre otro lo reemplaza el propio movimiento, de una vez: borrar antes lo perdía si luego
    // fallaba. Solo una carpeta necesita que el archivo ya no esté.
    if origen.is_dir() && destino.is_file() {
        let _ = fs::remove_file(&destino);
    }
    mover(&origen, &destino)?;
    let (de, a) = (relativa(&origen)?, relativa(&destino)?);
    registrar("mover", vec![("de", jv(de.clone())), ("a", jv(a.clone()))]);
    Ok(vec![texto(format!("Listo: «{de}» → «{a}»."))])
}

pub fn archivos_borrar(args: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    let p = dentro_de_carpeta(&texto_de(args, "nombre"), true)?;
    let rel = relativa(&p)?;
    let es_enlace = fs::symlink_metadata(&p)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false);
    if p.is_dir() && !es_enlace {
        fs::remove_dir_all(&p).map_err(err_os)?;
    } else {
        fs::remove_file(&p).map_err(err_os)?;
    }
    avisar(&format!("Claude borró «{rel}» de su carpeta"));
    registrar("borrar", vec![("archivo", jv(rel.clone()))]);
    Ok(vec![texto(format!("Borré «{rel}»."))])
}

pub fn archivos_extraer(args: &Args) -> Resultado<Vec<Value>> {
    revisar_permiso()?;
    let p = dentro_de_carpeta(&texto_de(args, "nombre"), true)?;
    let nombre = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    static QUITAR: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\.(zip|tar|tgz|tar\.gz|tar\.xz|tar\.bz2|tar\.zst)$").unwrap());
    let base = QUITAR.replace(&nombre, "").to_string();
    let base = if base.is_empty() {
        "extraido".to_string()
    } else {
        base
    };
    let destino = nombre_libre(p.parent().unwrap_or(Path::new("/")), &format!("{base}-extraido"))?;
    let limite = max_carpeta()
        .saturating_sub(uso_carpeta()?)
        .min(1024 * 1024 * 1024);
    let r = crate::comprimidos::extraer(&p, &destino, limite);
    let (n, total) = match r {
        Ok(x) => x,
        Err(e) => {
            let _ = fs::remove_dir_all(&destino);
            return Err(e);
        }
    };
    let rel = relativa(&destino)?;
    registrar(
        "extraer",
        vec![
            ("archivo", jv(nombre)),
            ("carpeta", jv(rel.clone())),
            ("archivos", jv(n)),
            ("bytes", jv(total)),
        ],
    );
    Ok(vec![texto(format!(
        "Saqué {n} archivos ({}) a «{rel}». Nada tiene permiso de ejecución.",
        tamano(total as f64)
    ))])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres() {
        assert_eq!(nombre_seguro("../../etc/passwd"), "passwd");
        assert_eq!(nombre_seguro("%2e%2e%2fhola.txt"), "hola.txt");
        assert_eq!(nombre_seguro(".oculto"), "oculto");
        assert_eq!(nombre_seguro(""), "descarga");
        assert_eq!(nombre_seguro("a\\b\\c.zip"), "c.zip");
        assert!(
            peligroso("instalar.SH", None)
                && peligroso("x.pkg.tar.zst", None)
                && peligroso("a.AppImage", None)
        );
        assert!(!peligroso("foto.png", None));
        assert_eq!(
            nombre_de_cabecera(Some("attachment; filename*=UTF-8''informe%20final.pdf")).as_deref(),
            Some("informe final.pdf")
        );
        assert_eq!(
            nombre_de_cabecera(Some("attachment; filename=\"datos.csv\"")).as_deref(),
            Some("datos.csv")
        );
        assert_eq!(extension("a.tar.gz"), ".tar.gz");
        assert_eq!(extension("a.b.TXT"), ".txt");
        assert_eq!(extension(".bashrc"), "");
    }

    #[test]
    fn medidas() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&640u32.to_be_bytes());
        png.extend_from_slice(&480u32.to_be_bytes());
        assert_eq!(medidas_imagen(&png), "640×480 px, PNG");
        assert_eq!(medidas_imagen(b"GIF89a\x10\x00\x20\x00"), "16×32 px, GIF");
        let jpeg = [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0, 0, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0xE0, 0x02, 0x80,
            0, 0, 0,
        ];
        assert_eq!(medidas_imagen(&jpeg), "640×480 px, JPEG");
        assert_eq!(medidas_imagen(b"cualquier"), "imagen");
    }
}

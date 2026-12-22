//! Lo que usan todas las herramientas: el error que ve Claude, correr programas, avisar, la pausa, leer
//! números de los argumentos y las rutas de siempre (las mismas variables de entorno que la de Python).

use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

/// El error de una herramienta: su texto es lo que Claude ve (con `isError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl Error {
    pub fn new(t: impl Into<String>) -> Self {
        Error(t.into())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

pub type Resultado<T> = Result<T, Error>;
/// Los argumentos de una herramienta (un objeto JSON).
pub type Args = Map<String, Value>;

pub const VERSION: &str = "0.3.1";
pub const MAX_TEXTO: usize = 20_000;

fn var(nombre: &str) -> Option<String> {
    std::env::var(nombre).ok().filter(|v| !v.is_empty())
}

pub fn home() -> PathBuf {
    var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// `$XDG_CONFIG_HOME/vortex` (o `~/.config/vortex`).
pub fn conf() -> PathBuf {
    var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
        .join("vortex")
}

pub fn pausa() -> PathBuf {
    conf().join("claude-pausa")
}

/// `$XDG_STATE_HOME/vortex` (o `~/.local/state/vortex`).
pub fn estado_vortex() -> PathBuf {
    var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/state"))
        .join("vortex")
}

pub fn datos_home() -> PathBuf {
    var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/share"))
}

pub fn uid() -> u32 {
    // getuid no falla nunca.
    #[allow(unsafe_code)]
    unsafe {
        libc::getuid()
    }
}

/// Los procesadores en línea (el `os.cpu_count()` de Python).
pub fn nucleos() -> i64 {
    #[allow(unsafe_code)]
    // SAFETY: sysconf solo lee una constante del sistema.
    let n = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
    n.max(1) as i64
}

/// `$XDG_RUNTIME_DIR/vortex` (o `/tmp/vortex-UID/vortex`).
pub fn runtime() -> PathBuf {
    var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/tmp/vortex-{}", uid())))
        .join("vortex")
}

/// Si un programa está en el PATH (el `shutil.which` de Python).
pub fn cual(programa: &str) -> Option<PathBuf> {
    if programa.contains('/') {
        let p = PathBuf::from(programa);
        return es_ejecutable(&p).then_some(p);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(programa))
        .find(|p| es_ejecutable(p))
}

fn es_ejecutable(p: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Corre un programa y devuelve lo que escribió; si falla, el error con su stderr (como `ejecutar` de Python).
pub fn ejecutar_bytes(cmd: &[&str], timeout: u64) -> Resultado<Vec<u8>> {
    if cual(cmd[0]).is_none() {
        return Err(Error(format!("Falta el programa «{}».", cmd[0])));
    }
    let hijo = Command::new(cmd[0])
        .args(&cmd[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error(format!("{} falló: {e}", cmd[0])))?;
    let salida = esperar_con_limite(hijo, Duration::from_secs(timeout)).ok_or_else(|| {
        Error(format!(
            "Command '{}' timed out after {timeout} seconds",
            cmd.join(" ")
        ))
    })?;
    if !salida.status.success() {
        let err = String::from_utf8_lossy(&salida.stderr).trim().to_string();
        return Err(Error(format!("{} falló: {}", cmd[0], cortar(&err, 500))));
    }
    Ok(salida.stdout)
}

pub fn ejecutar(cmd: &[&str], timeout: u64) -> Resultado<String> {
    ejecutar_bytes(cmd, timeout).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Espera a que termine (leyendo su salida en otros hilos para que no se tranque); si se pasa del tiempo, lo mata.
pub fn esperar_con_limite(mut hijo: std::process::Child, limite: Duration) -> Option<std::process::Output> {
    use std::io::Read;
    let mut so = hijo.stdout.take();
    let mut se = hijo.stderr.take();
    let h1 = std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(s) = so.as_mut() {
            let _ = s.read_to_end(&mut b);
        }
        b
    });
    let h2 = std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(s) = se.as_mut() {
            let _ = s.read_to_end(&mut b);
        }
        b
    });
    let fin = std::time::Instant::now() + limite;
    let status = loop {
        match hijo.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if std::time::Instant::now() < fin => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = hijo.kill();
                let _ = hijo.wait();
                return None;
            }
        }
    };
    Some(std::process::Output {
        status,
        stdout: h1.join().unwrap_or_default(),
        stderr: h2.join().unwrap_or_default(),
    })
}

/// Los primeros `n` caracteres (no bytes).
pub fn cortar(t: &str, n: usize) -> &str {
    match t.char_indices().nth(n) {
        Some((i, _)) => &t[..i],
        None => t,
    }
}

pub fn largo(t: &str) -> usize {
    t.chars().count()
}

/// Desde el carácter `n` (no byte).
pub fn desde_caracter(t: &str, n: usize) -> &str {
    match t.char_indices().nth(n) {
        Some((i, _)) => &t[i..],
        None => "",
    }
}

/// `hyprctl -j …` (con `-i 0` si no hay HYPRLAND_INSTANCE_SIGNATURE).
pub fn hyprctl(args: &[&str]) -> Resultado<Value> {
    let mut cmd = vec!["hyprctl"];
    if var("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        cmd.extend(["-i", "0"]);
    }
    cmd.push("-j");
    cmd.extend(args);
    let salida = ejecutar(&cmd, 15)?;
    serde_json::from_str(&salida).map_err(|e| Error(e.to_string()))
}

/// Una notificación corta de «Claude…» (sin esperar a que se cierre).
pub fn avisar(texto: &str) {
    if cual("notify-send").is_some() {
        let _ = Command::new("notify-send")
            .args([
                "-a",
                "Vortexine's OS",
                "-t",
                "2500",
                "-i",
                "dialog-information",
                "Claude",
                texto,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|mut h| std::thread::spawn(move || h.wait()));
    }
}

/// Lo que solo mira no avisa, salvo con «vortex claude avisos todo».
pub fn avisar_lectura(texto: &str) {
    if std::fs::read_to_string(conf().join("claude-avisos")).is_ok_and(|t| t.trim() == "todo") {
        avisar(texto);
    }
}

pub fn revisar_permiso() -> Resultado<()> {
    if pausa().exists() {
        return Err(Error::new(
            "El acceso de Claude está en pausa. El usuario puede reactivarlo con «vortex claude reanudar».",
        ));
    }
    Ok(())
}

/// El `float()` de Python para un valor de JSON.
pub fn a_numero(v: &Value) -> Resultado<f64> {
    match v {
        Value::Number(n) => Ok(n.as_f64().unwrap_or(f64::NAN)),
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        Value::String(s) => {
            let t = s.trim();
            let normal = t.to_ascii_lowercase();
            match normal.trim_start_matches(['+', '-']) {
                "inf" | "infinity" => Ok(if normal.starts_with('-') {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                }),
                "nan" => Ok(f64::NAN),
                _ => t
                    .replace('_', "")
                    .parse::<f64>()
                    .ok()
                    .filter(|_| !t.is_empty() && !t.starts_with('_') && !t.ends_with('_'))
                    .ok_or_else(|| Error(format!("could not convert string to float: {}", repr(s)))),
            }
        }
        otro => Err(Error(format!(
            "float() argument must be a string or a real number, not '{}'",
            tipo_python(otro)
        ))),
    }
}

/// `repr()` de un texto como en Python (comillas simples).
pub fn repr(s: &str) -> String {
    if s.contains('\'') && !s.contains('"') {
        format!("\"{s}\"")
    } else {
        format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

fn tipo_python(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
        Value::String(_) => "str",
        Value::Bool(_) => "bool",
        Value::Number(_) => "float",
    }
}

/// Un número de los argumentos; null o ausente = el valor por defecto.
pub fn numero(args: &Args, clave: &str, defecto: f64) -> Resultado<f64> {
    match args.get(clave) {
        None | Some(Value::Null) => Ok(defecto),
        Some(v) => {
            let n = a_numero(v)?;
            if !n.is_finite() {
                return Err(Error(format!("«{clave}» no es un número válido.")));
            }
            Ok(n)
        }
    }
}

/// `int()` de Python sobre un float: trunca hacia cero.
pub fn entero(n: f64) -> i64 {
    n.trunc() as i64
}

/// Lo «verdadero» de Python para un valor de JSON.
pub fn verdad(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// `str(args.get(clave) or "")` de Python.
pub fn texto_de(args: &Args, clave: &str) -> String {
    match args.get(clave) {
        Some(v) if verdad(Some(v)) => str_python(v),
        _ => String::new(),
    }
}

/// `str()` de Python para un valor de JSON.
pub fn str_python(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                flotante(n.as_f64().unwrap_or(0.0))
            }
        }
        otro => otro.to_string(),
    }
}

/// Un float como lo escribe `str()` de Python (`1.0`, `0.5`, `1e+20`).
pub fn flotante(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if x == x.trunc() && x.abs() < 1e16 {
        return format!("{x:.1}");
    }
    let t = format!("{x}");
    if t.contains('e') {
        t.replace("e", "e+").replace("e+-", "e-")
    } else {
        t
    }
}

/// `format(x, "g")` de Python (6 cifras significativas, sin ceros de más).
pub fn formato_g(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    if !x.is_finite() {
        return flotante(x);
    }
    let exp = x.abs().log10().floor() as i32;
    // Python redondea primero a 6 cifras y luego decide.
    let redondeado: f64 = format!("{:.5e}", x).parse().unwrap_or(x);
    let exp = if redondeado.abs() >= 10f64.powi(exp + 1) {
        exp + 1
    } else {
        exp
    };
    if !(-4..6).contains(&exp) {
        let t = format!("{:.5e}", x);
        let (m, e) = t.split_once('e').unwrap_or((&t, "0"));
        let m = m.trim_end_matches('0').trim_end_matches('.');
        let e: i32 = e.parse().unwrap_or(0);
        return format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
    }
    let decimales = (5 - exp).max(0) as usize;
    let t = format!("{:.*}", decimales, x);
    if t.contains('.') {
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        t
    }
}

/// `round()` de Python (al par más cercano) a entero.
pub fn redondear(x: f64) -> i64 {
    let r = x.round();
    if (x - x.trunc()).abs() == 0.5 {
        let t = x.trunc();
        if (t as i64) % 2 == 0 { t as i64 } else { r as i64 }
    } else {
        r as i64
    }
}

/// Un trozo de texto para MCP.
pub fn texto(t: impl Into<String>) -> Value {
    json!({"type": "text", "text": t.into()})
}

/// «1.5 MB», «300 B» (el `tamano` de Python).
pub fn tamano(n: f64) -> String {
    let mut n = n;
    for unidad in ["B", "KB", "MB", "GB"] {
        if n < 1024.0 || unidad == "GB" {
            return if unidad == "B" {
                format!("{} {unidad}", redondear_cero(n))
            } else {
                format!("{n:.1} {unidad}")
            };
        }
        n /= 1024.0;
    }
    format!("{n} B")
}

/// `f"{n:.0f}"`: redondea al par.
fn redondear_cero(n: f64) -> String {
    format!("{}", redondear(n))
}

/// Segundos desde 1970 (el `time.time()` de Python).
pub fn ahora() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Hora local (`localtime_r`, respeta TZ como Python): (año, mes, día, hora, minuto, segundo).
#[allow(unsafe_code)] // localtime_r de la libc: no hay otra forma sin crates de fechas
pub fn hora_local(epoch: f64) -> (i32, u32, u32, u32, u32, u32) {
    let t = epoch.floor() as libc::time_t;
    // SAFETY: `tm` es local y localtime_r lo llena entero.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm
    };
    (
        tm.tm_year + 1900,
        (tm.tm_mon + 1) as u32,
        tm.tm_mday as u32,
        tm.tm_hour as u32,
        tm.tm_min as u32,
        tm.tm_sec as u32,
    )
}

/// `time.strftime("%Y-%m-%d %H:%M:%S")`.
pub fn fecha_completa(epoch: f64) -> String {
    let (a, m, d, h, mi, s) = hora_local(epoch);
    format!("{a:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

/// `time.strftime("%d/%m %H:%M")`.
pub fn fecha_corta(epoch: f64) -> String {
    let (_, m, d, h, mi, _) = hora_local(epoch);
    format!("{d:02}/{m:02} {h:02}:{mi:02}")
}

/// Un número de nanosegundos que solo crece (el `time.monotonic_ns()` de Python).
pub fn monotonic_ns() -> u128 {
    use std::sync::OnceLock;
    static INICIO: OnceLock<std::time::Instant> = OnceLock::new();
    let inicio = *INICIO.get_or_init(std::time::Instant::now);
    // Se suma la hora de arranque para que dos procesos no repitan los números.
    static BASE: OnceLock<u128> = OnceLock::new();
    let base = *BASE.get_or_init(|| (ahora() * 1e9) as u128);
    base + inicio.elapsed().as_nanos()
}

pub fn dormir(segundos: f64) {
    if segundos > 0.0 && segundos.is_finite() {
        std::thread::sleep(Duration::from_secs_f64(segundos));
    }
}

/// Bytes al azar (para el WebSocket), de /dev/urandom.
pub fn azar(n: usize) -> Vec<u8> {
    use std::io::Read;
    let mut b = vec![0u8; n];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut b);
    }
    b
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn formato_g_como_python() {
        assert_eq!(formato_g(0.5), "0.5");
        assert_eq!(formato_g(1.0), "1");
        assert_eq!(formato_g(0.625), "0.625");
        assert_eq!(formato_g(1.3333), "1.3333");
        assert_eq!(formato_g(0.2), "0.2");
        assert_eq!(formato_g(1234567.0), "1.23457e+06");
        assert_eq!(formato_g(0.00001), "1e-05");
    }

    #[test]
    fn tamanos_y_redondeo() {
        assert_eq!(tamano(0.0), "0 B");
        assert_eq!(tamano(1023.0), "1023 B");
        assert_eq!(tamano(1536.0), "1.5 KB");
        assert_eq!(tamano(200.0 * 1024.0 * 1024.0), "200.0 MB");
        assert_eq!(tamano(2.0 * 1024.0 * 1024.0 * 1024.0), "2.0 GB");
        assert_eq!(redondear(2.5), 2);
        assert_eq!(redondear(3.5), 4);
        assert_eq!(redondear(-0.4), 0);
    }

    #[test]
    fn numeros_de_los_argumentos() {
        let a: Args =
            serde_json::from_str(r#"{"x": "3", "y": null, "z": [1], "w": "abc", "i": "inf"}"#).unwrap();
        assert_eq!(numero(&a, "x", 1.0), Ok(3.0));
        assert_eq!(numero(&a, "y", 1.0), Ok(1.0));
        assert_eq!(numero(&a, "nada", 7.0), Ok(7.0));
        assert!(numero(&a, "z", 1.0).unwrap_err().0.contains("not 'list'"));
        assert_eq!(
            numero(&a, "w", 1.0).unwrap_err().0,
            "could not convert string to float: 'abc'"
        );
        assert_eq!(numero(&a, "i", 1.0).unwrap_err().0, "«i» no es un número válido.");
    }
}

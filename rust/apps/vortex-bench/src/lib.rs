//! vortex-bench: mide qué tan ligero está el sistema, para comparar con CachyOS u otra distro (lo mismo que
//! hacía `bin/vortex-bench` de Python: las mismas medidas, el mismo JSON y los mismos textos).
//!
//! ```text
//! vortex-bench                    muestra las medidas
//! vortex-bench --guardar          y las guarda en ~/.local/state/vortex/bench/
//! vortex-bench --comparar A B     compara dos mediciones guardadas (A = antes, B = después)
//! ```
//!
//! Para que la comparación sea justa: mide recién arrancado, con la sesión abierta, sin programas abiertos, y
//! espera un minuto a que todo se asiente.

use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const AYUDA: &str =
    "vortex-bench: mide qué tan ligero está el sistema, para comparar con CachyOS u otra distro.

    vortex-bench                    muestra las medidas
    vortex-bench --guardar          y las guarda en ~/.local/state/vortex/bench/
    vortex-bench --comparar A B     compara dos mediciones guardadas (A = antes, B = después)

Para que la comparación sea justa: mide recién arrancado, con la sesión abierta,
sin programas abiertos, y espera un minuto a que todo se asiente.
";

/// Procesos que forman el escritorio (compositor + shell + ayudantes).
pub const ESCRITORIO: [&str; 23] = [
    "Hyprland",
    "qs",
    "quickshell",
    "caelestia",
    "plasmashell",
    "kwin_wayland",
    "kwin_x11",
    "gnome-shell",
    "Xwayland",
    "xdg-desktop-portal",
    "xdg-desktop-portal-hyprland",
    "xdg-desktop-portal-gtk",
    "xdg-desktop-portal-kde",
    "pipewire",
    "wireplumber",
    "pipewire-pulse",
    "sddm",
    "greetd",
    "kded6",
    "ksmserver",
    "polkit-gnome-au",
    "polkit-gnome-authentication-agent-1",
    "kwin_wayland_wrapper",
];

/// Qué es mejor en cada medida: (clave, nombre, unidad, «menos» o «mas»).
pub const MEDIDAS: [(&str, &str, &str, &str); 10] = [
    (
        "ram_usada_mb",
        "RAM usada en reposo (total − disponible)",
        "MB",
        "menos",
    ),
    (
        "ram_ocupada_mb",
        "RAM ocupada en reposo (como htop)",
        "MB",
        "menos",
    ),
    ("ram_escritorio_mb", "RAM del escritorio", "MB", "menos"),
    (
        "ram_sesion_mb",
        "RAM de toda la sesión del usuario",
        "MB",
        "menos",
    ),
    ("procesos", "Procesos", "", "menos"),
    ("servicios_sistema", "Servicios del sistema activos", "", "menos"),
    ("servicios_usuario", "Servicios de usuario activos", "", "menos"),
    ("paquetes", "Paquetes instalados", "", "menos"),
    ("arranque_s", "Arranque (kernel+initrd+usuario)", "s", "menos"),
    ("disco_usado_gb", "Disco usado en /", "GB", "menos"),
];

fn es_escritorio(n: &str) -> bool {
    ESCRITORIO.contains(&n)
}

/// La carpeta de /proc (VORTEX_BENCH_PROC para las pruebas).
fn proc_() -> PathBuf {
    PathBuf::from(std::env::var("VORTEX_BENCH_PROC").unwrap_or_else(|_| "/proc".into()))
}

fn sh(cmd: &[&str]) -> String {
    Command::new(cmd[0])
        .args(&cmd[1..])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// `round(x, n)` de Python (redondeo exacto, al par en los empates).
pub fn redondear(x: f64, n: usize) -> f64 {
    format!("{x:.n$}").parse().unwrap_or(x)
}

/// `round(x)` de Python, a entero.
pub fn entero(x: f64) -> i64 {
    redondear(x, 0) as i64
}

/// Un float como lo escribe Python (`12.0`, `0.5`).
pub fn flotante(x: f64) -> String {
    if x == x.trunc() && x.abs() < 1e16 {
        format!("{x:.1}")
    } else {
        format!("{x}")
    }
}

/// Un valor como lo escribe un f-string de Python.
pub fn texto(v: &Value) -> String {
    match v {
        Value::Number(n) if n.is_f64() => flotante(n.as_f64().unwrap_or(0.0)),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        otro => otro.to_string(),
    }
}

pub fn meminfo(proc: &Path) -> HashMap<String, i64> {
    let mut datos = HashMap::new();
    for linea in std::fs::read_to_string(proc.join("meminfo"))
        .unwrap_or_default()
        .lines()
    {
        if let Some((k, v)) = linea.split_once(':')
            && let Some(n) = v.split_whitespace().next().and_then(|x| x.parse().ok())
        {
            datos.insert(k.to_string(), n);
        }
    }
    datos
}

/// /proc/PID/comm se corta a 15 caracteres: si parece cortado se usa el ejecutable de cmdline.
fn nombre_proceso(proc: &Path, pid: &str) -> Option<String> {
    let nombre = std::fs::read_to_string(proc.join(pid).join("comm"))
        .ok()?
        .trim()
        .to_string();
    if nombre.chars().count() >= 15
        && let Ok(c) = std::fs::read(proc.join(pid).join("cmdline"))
    {
        let primero = c.split(|b| *b == 0).next().unwrap_or_default();
        let primero = String::from_utf8_lossy(primero);
        let completo = primero.rsplit('/').next().unwrap_or("").to_string();
        if completo.starts_with(&nombre) {
            return Some(completo);
        }
    }
    Some(nombre)
}

fn pids(proc: &Path) -> Vec<String> {
    let mut l: Vec<String> = std::fs::read_dir(proc)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
                .collect()
        })
        .unwrap_or_default();
    // os.listdir no ordena; aquí sí, para que el orden de los empates no dependa del sistema de archivos.
    l.sort_by_key(|p| p.parse::<u64>().unwrap_or(0));
    l
}

fn campo_kb(texto: &str, campo: &str) -> Option<i64> {
    let re = Regex::new(&format!(r"(?m)^{campo}:\s+(\d+)")).ok()?;
    re.captures(texto)?.get(1)?.as_str().parse().ok()
}

fn pss_kb(proc: &Path, pid: &str) -> Option<i64> {
    campo_kb(
        &std::fs::read_to_string(proc.join(pid).join("smaps_rollup")).ok()?,
        "Pss",
    )
}

/// Suma por nombre y ordena de mayor a menor (estable, como `sorted` de Python): (total, detalle).
fn sumar(por_proceso: Vec<(String, f64)>) -> (f64, Vec<(String, f64)>) {
    let total = redondear(por_proceso.iter().map(|(_, v)| v).fold(0.0, |a, b| a + b), 1);
    let mut d = por_proceso;
    d.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    (total, d.into_iter().map(|(k, v)| (k, redondear(v, 1))).collect())
}

fn agregar(l: &mut Vec<(String, f64)>, n: &str, mb: f64) {
    match l.iter_mut().find(|(k, _)| k == n) {
        Some(e) => e.1 += mb,
        None => l.push((n.to_string(), mb)),
    }
}

/// La memoria propia (PSS si se puede, si no RSS) de los procesos del escritorio.
pub fn ram_escritorio_mb(proc: &Path) -> (f64, Vec<(String, f64)>) {
    let mut por = Vec::new();
    for pid in pids(proc) {
        let Some(nombre) = nombre_proceso(proc, &pid) else {
            continue;
        };
        if !es_escritorio(&nombre) {
            continue;
        }
        let kb = match pss_kb(proc, &pid) {
            Some(k) => k,
            None => match std::fs::read_to_string(proc.join(&pid).join("status"))
                .ok()
                .and_then(|s| campo_kb(&s, "VmRSS"))
            {
                Some(k) => k,
                None => continue,
            },
        };
        agregar(&mut por, &nombre, kb as f64 / 1024.0);
    }
    sumar(por)
}

fn uid_de(p: &Path) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(p).ok().map(|m| m.uid())
}

#[allow(unsafe_code)] // getuid no falla nunca
fn uid() -> u32 {
    // SAFETY: getuid solo lee el uid del proceso.
    unsafe { libc::getuid() }
}

/// La memoria propia (PSS) de TODOS los procesos del usuario, menos lo que cuelga de una sesión SSH.
pub fn ram_sesion_mb(proc: &Path) -> (f64, Vec<(String, f64)>) {
    let yo = uid();
    let mut padre: HashMap<String, String> = HashMap::new();
    let mut nombres: HashMap<String, String> = HashMap::new();
    let mut propios = Vec::new();
    for pid in pids(proc) {
        let Ok(stat) = std::fs::read_to_string(proc.join(&pid).join("stat")) else {
            continue;
        };
        let (Some(a), Some(z)) = (stat.find('('), stat.rfind(')')) else {
            continue;
        };
        let Some(pp) = stat[z + 1..].split_whitespace().nth(1) else {
            continue;
        };
        padre.insert(pid.clone(), pp.to_string());
        nombres.insert(pid.clone(), stat[a + 1..z].to_string());
        if uid_de(&proc.join(&pid)) == Some(yo) {
            propios.push(pid);
        }
    }
    let bajo_ssh = |pid: &str| {
        let mut pid = pid.to_string();
        let mut vistos = 0;
        while padre.contains_key(&pid) && pid != "0" && pid != "1" && vistos < 64 {
            let n = nombres.get(&pid).map(String::as_str).unwrap_or("");
            if n == "sshd" || n.starts_with("sshd-") {
                return true;
            }
            pid = padre[&pid].clone();
            vistos += 1;
        }
        false
    };
    let mut por = Vec::new();
    for pid in propios {
        if bajo_ssh(&pid) {
            continue;
        }
        if let Some(kb) = pss_kb(proc, &pid).filter(|k| *k != 0) {
            agregar(&mut por, &nombres[&pid], kb as f64 / 1024.0);
        }
    }
    sumar(por)
}

fn contar_unidades(extra: &[&str]) -> i64 {
    let mut cmd = vec!["systemctl"];
    cmd.extend(extra);
    cmd.extend([
        "list-units",
        "--type=service",
        "--state=running",
        "--no-legend",
        "--plain",
    ]);
    sh(&cmd).lines().filter(|l| !l.trim().is_empty()).count() as i64
}

/// «1min 2.5s», «734ms» o «7.8s» a segundos.
pub fn a_segundos(texto: &str) -> f64 {
    let re = Regex::new(r"([\d.]+)(min|ms|s)").unwrap();
    re.captures_iter(texto)
        .map(|c| {
            let n: f64 = c[1].parse().unwrap_or(0.0);
            n * match &c[2] {
                "min" => 60.0,
                "s" => 1.0,
                _ => 0.001,
            }
        })
        .sum()
}

/// (kernel + initrd + userspace, firmware + gestor de arranque) de `systemd-analyze time`, en segundos.
pub fn arranque_de(salida: &str) -> (Option<f64>, Option<f64>) {
    let re = Regex::new(r"([\d.]+(?:min|ms|s)(?:\s+[\d.]+(?:ms|s))?)\s+\((\w+)\)").unwrap();
    let mut partes: HashMap<String, f64> = HashMap::new();
    for c in re.captures_iter(salida) {
        partes.insert(c[2].to_string(), a_segundos(&c[1]));
    }
    let sumar = |fases: &[&str]| {
        let v: Vec<f64> = fases.iter().filter_map(|f| partes.get(*f).copied()).collect();
        (!v.is_empty()).then(|| redondear(v.iter().sum(), 2))
    };
    (
        sumar(&["kernel", "initrd", "userspace"]),
        sumar(&["firmware", "loader"]),
    )
}

fn distro() -> String {
    let texto = std::fs::read_to_string(
        std::env::var("VORTEX_BENCH_OS_RELEASE").unwrap_or_else(|_| "/etc/os-release".into()),
    )
    .unwrap_or_default();
    Regex::new(r#"(?m)^PRETTY_NAME="?([^"\n]+)"#)
        .unwrap()
        .captures(&texto)
        .map(|c| c[1].to_string())
        .unwrap_or_else(|| "?".into())
}

/// Hora local: (año, mes, día, hora, minuto, segundo).
#[allow(unsafe_code)] // localtime_r de la libc (respeta TZ como Python)
pub fn ahora_local() -> (i32, u32, u32, u32, u32, u32) {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as libc::time_t)
        .unwrap_or(0);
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

#[allow(unsafe_code)] // statvfs de la libc
fn disco_usado_gb() -> f64 {
    let ruta = std::ffi::CString::new("/").unwrap();
    // SAFETY: `st` es local y statvfs lo llena; la ruta es una cadena C válida.
    unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(ruta.as_ptr(), &mut st) != 0 {
            return 0.0;
        }
        redondear(
            (st.f_blocks - st.f_bfree) as f64 * st.f_frsize as f64 / 1024f64.powi(3),
            1,
        )
    }
}

/// Las medidas, en el orden en que se guardan.
pub fn medir() -> Vec<(String, Value)> {
    let proc = proc_();
    let mem = meminfo(&proc);
    let m = |k: &str| *mem.get(k).unwrap_or(&0);
    let (escritorio, detalle) = ram_escritorio_mb(&proc);
    let (sesion, sesion_detalle) = ram_sesion_mb(&proc);
    let (propio, ajeno) = arranque_de(&sh(&["systemd-analyze", "time"]));
    let sched = std::fs::read_to_string("/sys/kernel/sched_ext/root/ops")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let (a, mes, d, h, mi, s) = ahora_local();
    // Los detalles van como [[nombre, MB], …] (de mayor a menor) hasta separar_detalles, que guarda el orden.
    let detalle_json = |l: &[(String, f64)]| Value::Array(l.iter().map(|(k, v)| json!([k, v])).collect());
    let procesos = pids(&proc).len() as i64;
    let opt = |x: Option<f64>| x.map_or(Value::Null, |v| json!(v));
    vec![
        (
            "fecha".into(),
            json!(format!("{a:04}-{mes:02}-{d:02}T{h:02}:{mi:02}:{s:02}")),
        ),
        ("distro".into(), json!(distro())),
        (
            "kernel".into(),
            json!(
                std::fs::read_to_string("/proc/sys/kernel/osrelease")
                    .unwrap_or_default()
                    .trim()
            ),
        ),
        (
            "planificador".into(),
            json!(if sched.is_empty() {
                "EEVDF/BORE (del kernel)".into()
            } else {
                sched
            }),
        ),
        (
            "escritorio".into(),
            json!(std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "?".into())),
        ),
        (
            "ram_total_mb".into(),
            json!(entero(m("MemTotal") as f64 / 1024.0)),
        ),
        (
            "ram_usada_mb".into(),
            json!(entero((m("MemTotal") - m("MemAvailable")) as f64 / 1024.0)),
        ),
        // Vortex: «disponible» descuenta el colchón libre que el kernel reserva; «ocupada» es lo que muestra htop.
        (
            "ram_ocupada_mb".into(),
            json!(entero(
                (m("MemTotal") - m("MemFree") - m("Buffers") - (m("Cached") - m("Shmem")) - m("SReclaimable"))
                    as f64
                    / 1024.0
            )),
        ),
        // Sin procesos, Python suma un 0 entero (sale «0», no «0.0»).
        (
            "ram_escritorio_mb".into(),
            if detalle.is_empty() {
                json!(0)
            } else {
                json!(escritorio)
            },
        ),
        (
            "ram_sesion_mb".into(),
            if sesion_detalle.is_empty() {
                json!(0)
            } else {
                json!(sesion)
            },
        ),
        ("ram_sesion_detalle".into(), detalle_json(&sesion_detalle)),
        ("ram_escritorio_detalle".into(), detalle_json(&detalle)),
        ("procesos".into(), json!(procesos)),
        ("servicios_sistema".into(), json!(contar_unidades(&[]))),
        ("servicios_usuario".into(), json!(contar_unidades(&["--user"]))),
        ("paquetes".into(), json!(sh(&["pacman", "-Qq"]).lines().count())),
        ("arranque_s".into(), opt(propio)),
        ("firmware_loader_s".into(), opt(ajeno)), // informativo: no entra en MEDIDAS ni en --comparar
        ("disco_usado_gb".into(), json!(disco_usado_gb())),
    ]
}

/// Las medidas, en orden (clave, valor).
pub type Datos = Vec<(String, Value)>;
/// El detalle de cada «_detalle», de mayor a menor (nombre, MB).
pub type Detalles = HashMap<String, Vec<(String, f64)>>;

/// [[nombre, MB], …] → [(nombre, MB)].
fn detalle(v: &Value) -> Vec<(String, f64)> {
    v.as_array()
        .map(|l| {
            l.iter()
                .filter_map(|p| Some((p.get(0)?.as_str()?.to_string(), p.get(1)?.as_f64()?)))
                .collect()
        })
        .unwrap_or_default()
}

/// `json.dumps(datos, ensure_ascii=False, indent=2)` con las claves en su orden.
pub fn json_python(datos: &[(String, Value)], orden_detalle: &HashMap<String, Vec<(String, f64)>>) -> String {
    let mut s = String::from("{");
    for (i, (k, v)) in datos.iter().enumerate() {
        s.push_str(if i == 0 { "\n  " } else { ",\n  " });
        s.push_str(&serde_json::to_string(k).unwrap_or_default());
        s.push_str(": ");
        match (v, orden_detalle.get(k)) {
            (_, Some(l)) => {
                if l.is_empty() {
                    s.push_str("{}");
                } else {
                    s.push('{');
                    for (j, (n, mb)) in l.iter().enumerate() {
                        s.push_str(if j == 0 { "\n    " } else { ",\n    " });
                        s.push_str(&serde_json::to_string(n).unwrap_or_default());
                        s.push_str(": ");
                        s.push_str(&flotante(*mb));
                    }
                    s.push_str("\n  }");
                }
            }
            (Value::Number(n), _) if n.is_f64() => s.push_str(&flotante(n.as_f64().unwrap_or(0.0))),
            (otro, _) => s.push_str(&serde_json::to_string(otro).unwrap_or_default()),
        }
    }
    s.push_str("\n}");
    s
}

/// Los detalles en su orden (para escribirlos) y los datos con los detalles como objetos.
pub fn separar_detalles(datos: Datos) -> (Datos, Detalles) {
    let mut orden = HashMap::new();
    let datos = datos
        .into_iter()
        .map(|(k, v)| {
            if k.ends_with("_detalle") {
                let d = detalle(&v);
                let obj = Value::Object(d.iter().map(|(n, mb)| (n.clone(), json!(mb))).collect());
                orden.insert(k.clone(), d);
                (k, obj)
            } else {
                (k, v)
            }
        })
        .collect();
    (datos, orden)
}

fn obtener<'a>(d: &'a [(String, Value)], k: &str) -> Option<&'a Value> {
    d.iter().find(|(x, _)| x == k).map(|(_, v)| v)
}

pub fn mostrar(d: &[(String, Value)], orden: &HashMap<String, Vec<(String, f64)>>) -> String {
    let t = |k: &str| obtener(d, k).map(texto).unwrap_or_default();
    let mut s = format!(
        "{} · kernel {} · {} · {}\n",
        t("distro"),
        t("kernel"),
        t("escritorio"),
        t("fecha")
    );
    s.push_str(&format!("Planificador de CPU: {}\n\n", t("planificador")));
    for (clave, nombre, unidad, _) in MEDIDAS {
        let texto_ = match obtener(d, clave) {
            None | Some(Value::Null) => "?".to_string(),
            Some(v) => format!("{} {unidad}", texto(v)).trim().to_string(),
        };
        s.push_str(&format!("  {nombre:<42} {texto_}\n"));
    }
    if let Some(v) = obtener(d, "firmware_loader_s").filter(|v| !v.is_null()) {
        s.push_str(&format!("  {:<32} {} s\n", "(firmware+gestor, ajenos)", texto(v)));
    }
    if let Some(l) = orden.get("ram_escritorio_detalle").filter(|l| !l.is_empty()) {
        s.push_str("\n  RAM del escritorio por proceso:\n");
        for (n, mb) in l {
            s.push_str(&format!("    {n:<30} {} MB\n", flotante(*mb)));
        }
    }
    s
}

pub fn comparar(a: &Map<String, Value>, b: &Map<String, Value>) -> String {
    let t = |m: &Map<String, Value>, k: &str| m.get(k).map(texto).unwrap_or_default();
    let mut s = format!("A: {} ({})\n", t(a, "distro"), t(a, "fecha"));
    s.push_str(&format!("B: {} ({})\n\n", t(b, "distro"), t(b, "fecha")));
    s.push_str(&format!("  {:<42} {:>10} {:>10}   B frente a A\n", "", "A", "B"));
    for (clave, nombre, _, mejor) in MEDIDAS {
        let (Some(va), Some(vb)) = (
            a.get(clave).filter(|v| !v.is_null()),
            b.get(clave).filter(|v| !v.is_null()),
        ) else {
            continue;
        };
        let (fa, fb) = (va.as_f64().unwrap_or(0.0), vb.as_f64().unwrap_or(0.0));
        let veredicto = if fa == 0.0 || fb == 0.0 {
            String::new()
        } else if mejor == "menos" {
            let veces = fa / fb;
            format!(
                "{veces:.2}x {}",
                if veces >= 1.0 {
                    "más ligero"
                } else {
                    "más pesado"
                }
            )
        } else {
            let veces = fb / fa;
            format!("{veces:.2}x {}", if veces >= 1.0 { "mejor" } else { "peor" })
        };
        s.push_str(&format!(
            "  {nombre:<42} {:>10} {:>10}   {veredicto}\n",
            texto(va),
            texto(vb)
        ));
    }
    s
}

/// El nombre del archivo guardado: «20261222-023000-vortexine-s-os.json».
pub fn nombre_guardado(distro: &str) -> String {
    let slug = Regex::new("[^a-z0-9]+")
        .unwrap()
        .replace_all(&distro.to_lowercase(), "-")
        .trim_matches('-')
        .to_string();
    let (a, m, d, h, mi, s) = ahora_local();
    format!("{a:04}{m:02}{d:02}-{h:02}{mi:02}{s:02}-{slug}.json")
}

pub fn carpeta() -> PathBuf {
    let estado = std::env::var("XDG_STATE_HOME")
        .ok()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/state"));
    estado.join("vortex").join("bench")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn segundos_y_arranque() {
        assert_eq!(a_segundos("1min 2.5s"), 62.5);
        assert_eq!(a_segundos("734ms"), 0.734);
        let salida = "Startup finished in 6.183s (firmware) + 2.018s (loader) + 1.204s (kernel) + 2.157s (initrd) + 1min 3.502s (userspace) = 1min 15.065s\n";
        assert_eq!(arranque_de(salida), (Some(66.86), Some(8.2)));
        assert_eq!(arranque_de("nada"), (None, None));
    }

    #[test]
    fn redondeo_y_numeros_como_python() {
        assert_eq!(redondear(2.675, 2), 2.67);
        assert_eq!(redondear(0.25, 1), 0.2);
        assert_eq!(entero(2.5), 2);
        assert_eq!(flotante(12.0), "12.0");
        assert_eq!(flotante(0.734), "0.734");
    }
}

//! Lo poco que pide `libc` o el sistema: el uid, permisos de archivos, el nombre de la persona y
//! comprobar que un programa existe. Aquí vive el único `unsafe` (libc) del motor.
#![allow(unsafe_code)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub fn uid() -> u32 {
    // SAFETY: getuid no falla ni toca memoria.
    unsafe { libc::getuid() }
}

pub fn permisos(ruta: &Path, modo: u32) -> std::io::Result<()> {
    std::fs::set_permissions(ruta, std::fs::Permissions::from_mode(modo))
}

/// Que el proceso hijo muera con nosotros (PR_SET_PDEATHSIG): para el `pre_exec` de los procesos aparte.
pub fn morir_con_el_padre() {
    // SAFETY: prctl con PR_SET_PDEATHSIG solo cambia una bandera del proceso.
    unsafe {
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
    }
}

pub fn matar(pid: u32, senal: i32) -> bool {
    // SAFETY: kill solo manda una señal.
    unsafe { libc::kill(pid as i32, senal) == 0 }
}

/// El primer nombre de la persona (el GECOS de /etc/passwd, sin llamar a nada más). Vacío si no hay.
pub fn nombre_persona() -> String {
    let uid = uid().to_string();
    let Ok(t) = std::fs::read_to_string("/etc/passwd") else {
        return String::new();
    };
    for l in t.lines() {
        let c: Vec<&str> = l.split(':').collect();
        if c.len() >= 5 && c[2] == uid {
            let gecos = c[4].split(',').next().unwrap_or("").trim();
            return gecos.split_whitespace().next().unwrap_or("").to_string();
        }
    }
    String::new()
}

/// Dónde está un programa en el PATH (como `shutil.which`).
pub fn cual(programa: &str) -> Option<PathBuf> {
    if programa.contains('/') {
        let p = PathBuf::from(programa);
        return es_ejecutable(&p).then_some(p);
    }
    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|d| d.join(programa))
            .find(|p| es_ejecutable(p))
    })
}

pub fn es_ejecutable(p: &Path) -> bool {
    p.is_file()
        && std::fs::metadata(p)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

/// Que el proceso hijo viva en su propia sesión (no se ata a Miku ni a su terminal): para lo que sigue
/// corriendo después (apps, instalaciones, la grabación).
pub fn nueva_sesion(cmd: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: `setsid` es async-signal-safe y solo se llama entre el fork y el exec.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
}

/// Lanza algo aparte (sesión propia, sin entrada ni salida).
pub fn lanzar_aparte(programa: &str, args: &[String]) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let mut c = Command::new(programa);
    c.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    nueva_sesion(&mut c);
    c.spawn().map(recoger)
}

/// Los segundos que se espera a un programa del sistema. `VORTEX_MIKU_LIMITE_MAX` los acorta (las pruebas).
pub fn limite(segundos: u64) -> std::time::Duration {
    let tope = std::env::var("VORTEX_MIKU_LIMITE_MAX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(u64::MAX);
    std::time::Duration::from_secs(segundos.min(tope))
}

/// Corre un programa y espera su salida como mucho `limite` (como `subprocess.run(..., timeout=)`). `entrada` va por
/// su entrada estándar. Si no termina a tiempo se cierra a la fuerza con todo lo que haya lanzado, y el error es
/// `TimedOut`: un programa colgado nunca cuelga a Miku.
pub fn correr(
    c: &mut std::process::Command,
    entrada: Option<&[u8]>,
    limite: std::time::Duration,
) -> std::io::Result<std::process::Output> {
    use std::io::{Error, ErrorKind, Read, Write};
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::{Duration, Instant};

    c.stdin(if entrada.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .process_group(0); // su propio grupo: así se cierra entero
    let mut hijo = c.spawn()?;
    let hasta = Instant::now() + limite;
    if let (Some(mut e), Some(datos)) = (hijo.stdin.take(), entrada) {
        let datos = datos.to_vec();
        std::thread::spawn(move || {
            let _ = e.write_all(&datos);
        });
    }
    // Un hilo por salida, para que un programa que escribe mucho no se atore con la tubería llena.
    let (tx, rx) = mpsc::channel();
    let leer = |mut r: Box<dyn Read + Send>| {
        let (junto, tx) = (Arc::new(Mutex::new(Vec::new())), tx.clone());
        let j = junto.clone();
        std::thread::spawn(move || {
            let mut b = [0u8; 8192];
            while let Ok(n) = r.read(&mut b) {
                if n == 0 {
                    break;
                }
                j.lock().unwrap().extend_from_slice(&b[..n]);
            }
            let _ = tx.send(());
        });
        junto
    };
    let fuera = leer(Box::new(hijo.stdout.take().expect("stdout")));
    let errores = leer(Box::new(hijo.stderr.take().expect("stderr")));
    let estado = loop {
        match hijo.try_wait() {
            Ok(Some(e)) => break e,
            Ok(None) if Instant::now() < hasta => std::thread::sleep(Duration::from_millis(5)),
            r => {
                matar_grupo(hijo.id(), libc::SIGKILL);
                let _ = hijo.wait();
                return Err(r
                    .err()
                    .unwrap_or_else(|| Error::new(ErrorKind::TimedOut, "tardó demasiado")));
            }
        }
    };
    // Lo que falte por leer. Si dejó algo corriendo que aún tiene la tubería, no se le espera.
    let hasta = Instant::now() + Duration::from_secs(2);
    for _ in 0..2 {
        if rx
            .recv_timeout(hasta.saturating_duration_since(Instant::now()))
            .is_err()
        {
            break;
        }
    }
    let tomar = |v: &Mutex<Vec<u8>>| std::mem::take(&mut *v.lock().unwrap());
    Ok(std::process::Output {
        status: estado,
        stdout: tomar(&fuera),
        stderr: tomar(&errores),
    })
}

/// Una señal a un proceso que es líder de su grupo y a todo su grupo.
pub fn matar_grupo(pid: u32, senal: i32) -> bool {
    // SAFETY: kill con el pid en negativo solo manda una señal al grupo.
    unsafe { libc::kill(-(pid as i32), senal) == 0 }
}

/// El mensaje del sistema sin el « (os error N)» que le pone Rust: «No such file or directory».
pub fn strerror(e: &std::io::Error) -> String {
    let t = e.to_string();
    match t.rfind(" (os error ") {
        Some(i) => t[..i].to_string(),
        None => t,
    }
}

/// Quita una variable del entorno y la devuelve (como `os.environ.pop`): los hijos ya no la heredan. Solo se puede
/// llamar al empezar `main`, antes de que haya otros hilos.
pub fn sacar_del_entorno(nombre: &str) -> Option<String> {
    let v = std::env::var(nombre).ok();
    // SAFETY: quien llama lo hace con un solo hilo (lo dice la documentación): nadie lee el entorno a la vez.
    unsafe { std::env::remove_var(nombre) };
    v
}

/// Espera al hijo en un hilo aparte, para que al terminar no quede zombi mientras Miku sigue abierta
/// (`let _ = c.spawn()` suelta el `Child` sin esperarlo nunca).
pub fn recoger(mut hijo: std::process::Child) {
    std::thread::spawn(move || {
        let _ = hijo.wait();
    });
}

/// ¿Está vivo el proceso con ese pid?
pub fn existe(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Una sola Miku por usuario: toma el candado exclusivo del archivo (se suelta al cerrar el proceso).
/// `None` si otra ya lo tiene.
pub fn candado(ruta: &Path) -> Option<std::fs::File> {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(ruta)
        .ok()?;
    // SAFETY: flock sobre un descriptor que acabamos de abrir.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return None;
    }
    let _ = f.set_len(0);
    let _ = write!(f, "{}", std::process::id());
    Some(f)
}

/// Como `candado`, pero espera su turno (el comando `vortex-miku`: dos pulsaciones seguidas no abren dos Mikus).
/// El candado se suelta al cerrar el archivo.
pub fn candado_esperando(ruta: &Path) -> Option<std::fs::File> {
    use std::os::fd::AsRawFd;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(ruta)
        .ok()?;
    // SAFETY: flock sobre un descriptor que acabamos de abrir.
    (unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } == 0).then_some(f)
}

/// ¿Son el mismo archivo (mismo dispositivo e inodo)? Como `os.path.samefile`.
pub fn mismo_archivo(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

static INTERRUMPIDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" fn al_sigint(_: libc::c_int) {
    INTERRUMPIDO.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Que Ctrl+C no mate el proceso: solo levanta la bandera que devuelve (para cortar una descarga con calma).
pub fn bandera_de_interrupcion() -> &'static std::sync::atomic::AtomicBool {
    // SAFETY: el manejador solo escribe un AtomicBool, que es seguro dentro de una señal.
    unsafe {
        libc::signal(libc::SIGINT, al_sigint as *const () as libc::sighandler_t);
    }
    &INTERRUMPIDO
}

pub use libc::SIGUSR1;

static OTRA_VEZ: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" fn al_sigusr1(_: libc::c_int) {
    OTRA_VEZ.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Que SIGUSR1 (el atajo de dictar, apretado otra vez) no mate el proceso: solo levanta la bandera que devuelve.
pub fn bandera_de_usr1() -> &'static std::sync::atomic::AtomicBool {
    // SAFETY: el manejador solo escribe un AtomicBool, que es seguro dentro de una señal.
    unsafe {
        libc::signal(libc::SIGUSR1, al_sigusr1 as *const () as libc::sighandler_t);
    }
    &OTRA_VEZ
}

/// Pide un texto sin mostrarlo al escribir (una clave), como `getpass`: del terminal (/dev/tty) y, si no hay,
/// de la entrada estándar. Vacío si no hay nada que leer.
pub fn leer_secreto(aviso: &str) -> String {
    use std::io::{BufRead, Write};
    use std::os::fd::AsRawFd;
    let Ok(tty) = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
    else {
        let mut l = String::new();
        let _ = std::io::stdin().lock().read_line(&mut l);
        return l.trim().to_string();
    };
    let fd = tty.as_raw_fd();
    // SAFETY: termios es una estructura de C que tcgetattr llena por completo antes de usarla.
    let antes = unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        (libc::tcgetattr(fd, &mut t) == 0).then_some(t)
    };
    if let Some(mut t) = antes {
        t.c_lflag &= !libc::ECHO;
        // SAFETY: `t` es la estructura que llenó tcgetattr, con un solo bit cambiado.
        unsafe {
            libc::tcsetattr(fd, libc::TCSAFLUSH, &t);
        }
    }
    let mut salida = &tty;
    let _ = write!(salida, "{aviso}");
    let _ = salida.flush();
    let mut l = String::new();
    let _ = std::io::BufReader::new(&tty).read_line(&mut l);
    if let Some(t) = antes {
        // SAFETY: devuelve el terminal a como estaba.
        unsafe {
            libc::tcsetattr(fd, libc::TCSAFLUSH, &t);
        }
        let _ = writeln!(salida);
    }
    l.trim().to_string()
}

#[cfg(test)]
mod pruebas_candado {
    #[test]
    fn solo_uno_toma_el_candado() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path().join("vivo");
        let a = super::candado(&r).expect("el primero lo toma");
        assert!(super::candado(&r).is_none(), "el segundo no");
        assert_eq!(
            std::fs::read_to_string(&r).unwrap(),
            std::process::id().to_string()
        );
        drop(a);
        // Otra prueba que abre un proceso en ese momento hereda el archivo entre su fork y su exec (y con él
        // el candado) por un instante: con la máquina cargada (al armar la ISO) se notaba. Se espera hasta 2 s.
        let otra_vez = (0..100).find_map(|_| {
            super::candado(&r).or_else(|| {
                std::thread::sleep(std::time::Duration::from_millis(20));
                None
            })
        });
        assert!(otra_vez.is_some(), "al soltarlo se puede tomar otra vez");
    }
}

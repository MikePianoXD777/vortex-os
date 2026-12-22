//! Lo que pide al sistema por libc: señales, el tamaño de un tubo, permisos y la hora local.
#![allow(unsafe_code)]

use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

static SALIR: AtomicBool = AtomicBool::new(false);
static HIJO: AtomicI32 = AtomicI32::new(0);

extern "C" fn anotar_salida(_: libc::c_int) {
    SALIR.store(true, Ordering::SeqCst);
}

extern "C" fn terminar_hijo_y_salir(_: libc::c_int) {
    let pid = HIJO.load(Ordering::SeqCst);
    // SAFETY: kill y _exit se pueden llamar desde un manejador de señales.
    unsafe {
        if pid > 0 {
            libc::kill(pid, libc::SIGTERM);
        }
        libc::_exit(0);
    }
}

fn manejar(senal: libc::c_int, f: extern "C" fn(libc::c_int)) {
    // SAFETY: los dos manejadores solo tocan átomos y llamadas seguras en señales.
    unsafe {
        libc::signal(senal, f as *const () as libc::sighandler_t);
    }
}

/// Con SIGTERM o Ctrl+C, `hay_que_salir()` pasa a ser cierto (y nada se corta a medias).
pub fn salir_con_calma() {
    manejar(libc::SIGTERM, anotar_salida);
    manejar(libc::SIGINT, anotar_salida);
}

pub fn hay_que_salir() -> bool {
    SALIR.load(Ordering::SeqCst)
}

/// Con SIGTERM, termina al hijo y sale con 0.
pub fn al_terminar_matar(pid: u32) {
    HIJO.store(pid as i32, Ordering::SeqCst);
    manejar(libc::SIGTERM, terminar_hijo_y_salir);
}

pub fn terminar(pid: u32) {
    // SAFETY: kill solo manda una señal a un hijo nuestro.
    unsafe {
        libc::kill(pid as i32, libc::SIGTERM);
    }
}

/// Si el shell se cae, que no se quede escuchando el micrófono (PR_SET_PDEATHSIG).
pub fn morir_con_el_padre() {
    // SAFETY: prctl con PR_SET_PDEATHSIG solo cambia una bandera del proceso.
    unsafe {
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
    }
}

pub fn hijo_muere_conmigo(c: &mut Command) -> &mut Command {
    // SAFETY: prctl se puede llamar entre fork y exec.
    unsafe {
        c.pre_exec(|| {
            morir_con_el_padre();
            Ok(())
        })
    }
}

/// El hijo en su propia sesión (`start_new_session=True`): sigue aunque este proceso termine.
pub fn en_otra_sesion(c: &mut Command) -> &mut Command {
    // SAFETY: setsid se puede llamar entre fork y exec.
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        })
    }
}

/// F_SETPIPE_SZ: el tubo chico, para que lo que se escribe suene ya.
pub fn tubo_de(f: &impl AsRawFd, bytes: i32) {
    // SAFETY: solo cambia el tamaño del búfer de un tubo nuestro.
    unsafe {
        libc::fcntl(f.as_raw_fd(), libc::F_SETPIPE_SZ, bytes);
    }
}

/// `os.access(ruta, os.W_OK)`.
pub fn se_puede_escribir(ruta: &Path) -> bool {
    let Ok(c) = std::ffi::CString::new(ruta.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: la cadena termina en nulo y vive durante la llamada.
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

/// La hora local como `%Y%m%d-%H%M%S`.
pub fn fecha_y_hora() -> String {
    // SAFETY: time y localtime_r solo escriben en las variables que se les dan.
    let t = unsafe {
        let ahora = libc::time(std::ptr::null_mut());
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&ahora, &mut t);
        t
    };
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.tm_year + 1900,
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min,
        t.tm_sec
    )
}

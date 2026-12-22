//! Lo poco que se le pide al sistema y la biblioteca estándar no da: señales por un descriptor (signalfd), `kill`,
//! la hora local y el espacio libre. Es el único módulo con `unsafe`.
#![allow(unsafe_code)]

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// Manda una señal. Nunca a un grupo de procesos (pid 0 o negativo).
pub fn matar(pid: i32, senal: i32) -> bool {
    // SAFETY: kill solo recibe enteros.
    pid > 0 && unsafe { libc::kill(pid, senal) } == 0
}

/// `kill -0 PID`
pub fn vivo(pid: i32) -> bool {
    matar(pid, 0)
}

/// Que el programa lanzado no herede las señales bloqueadas (el grabador no oiría el TERM ni el USR1).
pub fn sin_mascara(orden: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: entre el fork y el exec solo se llama a funciones async-signal-safe sobre un sigset_t local.
    unsafe {
        orden.pre_exec(|| {
            let mut s: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut s);
            libc::pthread_sigmask(libc::SIG_SETMASK, &s, std::ptr::null_mut());
            Ok(())
        });
    }
}

/// TERM, INT y CHLD por un descriptor. Hay que crearlo antes que cualquier otro hilo.
pub struct Senales(OwnedFd);

impl Senales {
    pub fn nuevas() -> io::Result<Self> {
        // SAFETY: el sigset_t se inicializa con sigemptyset; el descriptor es nuevo y solo lo tiene este OwnedFd.
        unsafe {
            let mut s: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut s);
            for x in [libc::SIGTERM, libc::SIGINT, libc::SIGCHLD] {
                libc::sigaddset(&mut s, x);
            }
            if libc::pthread_sigmask(libc::SIG_BLOCK, &s, std::ptr::null_mut()) != 0 {
                return Err(io::Error::last_os_error());
            }
            let fd = libc::signalfd(-1, &s, libc::SFD_CLOEXEC | libc::SFD_NONBLOCK);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self(OwnedFd::from_raw_fd(fd)))
        }
    }

    /// Duerme ese tiempo. `true` = llegó TERM o INT. Cada vez que termina un hijo llama a `al_terminar_hijo`.
    pub fn dormir(&self, cuanto: Duration, mut al_terminar_hijo: impl FnMut()) -> bool {
        let fin = Instant::now() + cuanto;
        loop {
            let falta = fin.saturating_duration_since(Instant::now());
            let mut p = libc::pollfd {
                fd: self.0.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            let ms = i32::try_from(falta.as_micros().div_ceil(1000)).unwrap_or(i32::MAX);
            // SAFETY: un solo pollfd válido durante la llamada.
            unsafe { libc::poll(&mut p, 1, ms) };
            while let Some(s) = self.siguiente() {
                if s != libc::SIGCHLD {
                    return true;
                }
                al_terminar_hijo();
            }
            if falta.is_zero() {
                return false;
            }
        }
    }

    fn siguiente(&self) -> Option<i32> {
        const T: usize = std::mem::size_of::<libc::signalfd_siginfo>();
        // SAFETY: se lee a un buffer del tamaño exacto de signalfd_siginfo.
        unsafe {
            let mut i: libc::signalfd_siginfo = std::mem::zeroed();
            let n = libc::read(self.0.as_raw_fd(), (&raw mut i).cast(), T);
            (usize::try_from(n) == Ok(T)).then_some(i.ssi_signo as i32)
        }
    }
}

/// La hora local: año, mes, día, hora, minuto y segundo.
pub fn hora_local(segundos: i64) -> [i32; 6] {
    // SAFETY: localtime_r solo lee `s` y escribe en `t`.
    let t = unsafe {
        let s: libc::time_t = segundos;
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&s, &mut t);
        t
    };
    [
        t.tm_year + 1900,
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min,
        t.tm_sec,
    ]
}

/// `date +%Y-%m-%d_%H-%M-%S`: el nombre de los clips y de las copias.
pub fn marca_de_hora() -> String {
    let [a, me, d, h, mi, s] = hora_local(crate::comun::ahora());
    format!("{a:04}-{me:02}-{d:02}_{h:02}-{mi:02}-{s:02}")
}

/// Los bytes libres (para tu usuario) del disco donde está esa ruta.
pub fn espacio_libre(ruta: &Path) -> Option<u64> {
    let c = std::ffi::CString::new(ruta.as_os_str().as_bytes()).ok()?;
    // SAFETY: la ruta termina en nulo y vive durante la llamada; statvfs solo escribe en `s`.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(c.as_ptr(), &mut s) == 0).then(|| s.f_bavail.saturating_mul(s.f_frsize))
    }
}

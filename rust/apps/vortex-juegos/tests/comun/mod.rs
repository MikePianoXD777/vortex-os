//! Un HOME temporal con programas falsos: cada uno anota en `log` cómo lo llamaron.
#![allow(dead_code)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct Pc(tempfile::TempDir);

impl Pc {
    pub fn nueva() -> Self {
        let t = tempfile::tempdir().unwrap();
        herramientas(
            &t.path().join("base"),
            &["sh", "cat", "sleep", "truncate", "tar", "gzip"],
        );
        Self(t)
    }

    pub fn ruta(&self, r: impl AsRef<Path>) -> PathBuf {
        self.0.path().join(r)
    }

    pub fn poner(&self, r: impl AsRef<Path>, t: &str) -> PathBuf {
        let r = self.ruta(r);
        std::fs::create_dir_all(r.parent().unwrap()).unwrap();
        std::fs::write(&r, t).unwrap();
        r
    }

    pub fn programa(&self, nombre: &str, cuerpo: &str) {
        let log = self.ruta("log");
        let t = format!(
            "#!/bin/sh\necho \"{nombre} $*\" >>'{}'\n{cuerpo}\n",
            log.display()
        );
        let r = self.poner(format!("bin/{nombre}"), &t);
        std::fs::set_permissions(r, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    pub fn log(&self) -> String {
        std::fs::read_to_string(self.ruta("log")).unwrap_or_default()
    }

    pub fn orden(&self, binario: &str, args: &[&str]) -> Command {
        let mut c = Command::new(binario);
        c.args(args)
            .env_clear()
            .env("HOME", self.ruta("home"))
            .env(
                "PATH",
                format!("{}:{}", self.ruta("bin").display(), self.ruta("base").display()),
            )
            .env("XDG_RUNTIME_DIR", self.ruta("run"))
            .env("TZ", "UTC")
            .stdin(Stdio::null());
        c
    }

    /// Código de salida, salida y errores.
    pub fn correr(&self, c: &mut Command) -> (i32, String, String) {
        let o = c.output().unwrap();
        let t = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        (o.status.code().unwrap_or(-1), t(&o.stdout), t(&o.stderr))
    }
}

/// Espera hasta 10 s a que se cumpla algo.
pub fn hasta(que: impl Fn() -> bool) -> bool {
    let fin = Instant::now() + Duration::from_secs(10);
    while Instant::now() < fin {
        if que() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

pub fn ahora() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Una carpeta con enlaces a las pocas herramientas que de verdad hacen falta: así ninguna prueba alcanza un
/// programa de la PC (un aviso, una ventana, nvidia-smi…) y dan igual en cualquier equipo.
fn herramientas(base: &Path, cuales: &[&str]) {
    std::fs::create_dir_all(base).unwrap();
    for n in cuales {
        let real = ["/usr/bin", "/bin"]
            .iter()
            .map(|d| Path::new(d).join(n))
            .find(|r| r.exists())
            .unwrap_or_else(|| panic!("falta {n}"));
        std::os::unix::fs::symlink(real, base.join(n)).unwrap();
    }
}

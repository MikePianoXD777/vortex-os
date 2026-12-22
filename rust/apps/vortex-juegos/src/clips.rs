//! vortex-clips (1.10): los últimos 30 s, como ShadowPlay. Mientras juegas, gpu-screen-recorder graba en segundo
//! plano con la GPU, en la RAM (no escribe nada al disco), y Alt+F10 guarda lo último en Vídeos/Clips con el nombre
//! del juego. Graba solo durante el modo juego; fuera de un juego, Alt+F10 empieza a grabar desde ese momento.
//!
//! El servicio sigue al monitor donde estás: si cambias espera 10 s (un Alt+Tab rápido a Discord no borra el clip),
//! salvo que la ventana esté en pantalla completa. Deja en `$XDG_RUNTIME_DIR/vortex-clips` su PID, el del grabador
//! y el monitor.

use crate::comun::{self, avisar, decir, existe, leer, numero_var, quejarse, var};
use crate::hypr;
use crate::sis::{self, Senales};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::Duration;

const AYUDA: &str = include_str!("ayuda-clips.txt");
const ICONO: [&str; 2] = ["-i", "video-x-generic"];

struct Clips {
    segundos: String,
    run: PathBuf,
    apagado: PathBuf,
}

pub fn principal(args: &[String]) -> i32 {
    let c = Clips {
        segundos: var("VORTEX_CLIPS_SEGUNDOS", "30"),
        run: PathBuf::from(var("XDG_RUNTIME_DIR", "/tmp")).join("vortex-clips"),
        apagado: comun::ruta_var("XDG_CONFIG_HOME")
            .unwrap_or_else(|| comun::home().join(".config"))
            .join("vortex/clips-apagado"),
    };
    let orden = args.first().map_or("", String::as_str);
    match orden {
        "guardar" => return c.guardar(),
        "servicio" => return c.servicio(),
        "estado" => c.estado(),
        "apagar" => {
            if let Some(d) = c.apagado.parent() {
                let _ = fs::create_dir_all(d);
            }
            let _ = File::options().create(true).append(true).open(&c.apagado);
            c.detener();
            decir("Clips apagados\n");
        }
        "encender" => {
            let _ = fs::remove_file(&c.apagado);
            if comun::estado().join("modo-juego").exists() {
                servicio_aparte();
            }
            decir(&format!(
                "Clips encendidos: en los juegos, Alt+F10 guarda los últimos {} s\n",
                c.segundos
            ));
        }
        "detener" => c.detener(),
        // gpu-screen-recorder: ARCHIVO replay
        _ if orden.starts_with('/') => {
            if args.get(1).map(String::as_str) != Some("replay") {
                return 1;
            }
            c.aviso(Path::new(orden));
        }
        _ => {
            decir(AYUDA);
            return i32::from(!orden.is_empty());
        }
    }
    0
}

/// El servicio en su propia sesión: no se cierra con quien lo pidió.
fn servicio_aparte() {
    if let Ok(yo) = std::env::current_exe() {
        let _ = comun::orden("setsid").arg(yo).arg("servicio").spawn();
    }
}

impl Clips {
    /// El PID que hay en un archivo, si es un número.
    fn pid(&self, archivo: &str) -> Option<i32> {
        let t = leer(&self.run.join(archivo));
        comun::solo_digitos(&t).then(|| t.parse().ok()).flatten()
    }

    fn grabador(&self) -> Option<i32> {
        self.pid("grabador.pid").filter(|p| sis::vivo(*p))
    }

    fn quitar(&self, archivo: &str) {
        let _ = fs::remove_file(self.run.join(archivo));
    }

    /// Para el grabador.
    fn parar(&self) {
        if let Some(p) = self.grabador() {
            sis::matar(p, libc::SIGTERM);
        }
        self.quitar("grabador.pid");
        self.quitar("monitor");
    }

    /// Para el servicio de esta sesión (por su PID) y su grabador.
    fn detener(&self) {
        if let Some(p) = self.pid("servicio.pid") {
            sis::matar(p, libc::SIGTERM);
        }
        self.quitar("servicio.pid");
        self.parar();
    }

    fn empezar(&self, yo: &Path, dir: &Path, monitor: &str) -> Option<Child> {
        let _ = fs::create_dir_all(dir);
        let _ = fs::create_dir_all(&self.run);
        let registro = File::create(self.run.join("grabador.log")).ok()?;
        let hijo = comun::orden("gpu-screen-recorder")
            .args(["-w", monitor])
            .args(["-f", "60", "-k", "h264", "-c", "mp4", "-q", "high"])
            .args(["-a", "default_output", "-ac", "aac", "-r", &self.segundos])
            .args(["-replay-storage", "ram", "-sc"])
            .arg(yo)
            .arg("-o")
            .arg(dir)
            .stdout(registro.try_clone().ok()?)
            .stderr(registro)
            .spawn()
            .ok()?;
        let _ = fs::write(self.run.join("grabador.pid"), format!("{}\n", hijo.id()));
        let _ = fs::write(self.run.join("monitor"), format!("{monitor}\n"));
        Some(hijo)
    }

    fn servicio(&self) -> i32 {
        if !existe("gpu-screen-recorder") {
            quejarse("vortex clips: falta gpu-screen-recorder (sudo pacman -S gpu-screen-recorder)");
            return 1;
        }
        if self.apagado.exists() {
            return 0;
        }
        let _ = fs::create_dir_all(&self.run);
        // Uno solo por sesión, aunque el shell lo pida otra vez al reiniciarse
        let Ok(candado) = File::create(self.run.join("servicio.lock")) else {
            return 0;
        };
        if candado.try_lock().is_err() || self.quedo_grabando() {
            return 0;
        }
        let (Ok(senales), Ok(yo)) = (Senales::nuevas(), std::env::current_exe()) else {
            return 1;
        };
        let _ = fs::write(self.run.join("servicio.pid"), format!("{}\n", std::process::id()));
        let codigo = self.vigilar(&senales, &yo);
        self.parar();
        self.quitar("servicio.pid");
        codigo
    }

    /// Un servicio que murió de golpe deja a su grabador trabajando (Alt+F10 sigue sirviendo): no se pone otro.
    fn quedo_grabando(&self) -> bool {
        self.grabador()
            .is_some_and(|p| leer(Path::new(&format!("/proc/{p}/comm"))).starts_with("gpu-screen-reco"))
    }

    fn vigilar(&self, senales: &Senales, yo: &Path) -> i32 {
        // Cada cuánto mira el monitor y cuánto espera antes de seguirte, en ms (las pruebas los achican)
        let paso = numero_var("VORTEX_CLIPS_PASO_MS", 2000).max(1);
        let espera = numero_var("VORTEX_CLIPS_ESPERA_MS", 10000);
        let pausa = Duration::from_millis(paso.unsigned_abs());
        let dir = comun::carpeta_clips();
        let (mut monitor, mut esperando, mut fallos) = (String::new(), 0, 0);
        let mut hijos: Vec<Child> = Vec::new();
        loop {
            if self.apagado.exists() {
                return 0;
            }
            match hypr::monitor() {
                // Sin Hyprland (se cerró la sesión) no hay nada que grabar
                None if !hypr::vive() => return 0,
                Some(quiere) if quiere != monitor => {
                    esperando += paso;
                    if monitor.is_empty() || esperando >= espera || hypr::ventana().completa() {
                        self.parar();
                        hijos.extend(self.empezar(yo, &dir, &quiere));
                        monitor = quiere;
                        esperando = 0;
                    }
                }
                _ => esperando = 0,
            }
            // Si el grabador se cayó, lo vuelve a levantar (y se rinde si se cae a cada rato)
            if !monitor.is_empty() && self.grabador().is_none() {
                fallos += 1;
                if fallos > 5 {
                    let registro = leer(&self.run.join("grabador.log"));
                    let lineas: Vec<&str> = registro.lines().collect();
                    let ultimas = lineas[lineas.len().saturating_sub(2)..].join(" ");
                    quejarse(&format!(
                        "vortex clips: gpu-screen-recorder se cae solo: {ultimas}"
                    ));
                    return 1;
                }
                hijos.extend(self.empezar(yo, &dir, &monitor));
            }
            // El grabador que termina se recoge al momento: si no, su PID parecería vivo.
            let recoger = || hijos.retain_mut(|h| matches!(h.try_wait(), Ok(None)));
            if senales.dormir(pausa, recoger) {
                return 0;
            }
        }
    }

    fn guardar(&self) -> i32 {
        if let Some(p) = self.grabador() {
            return i32::from(!sis::matar(p, libc::SIGUSR1));
        }
        let (titulo, cuerpo) = if self.apagado.exists() {
            (
                "Los clips están apagados",
                "Para grabar los últimos 30 s: vortex clips encender".to_string(),
            )
        } else {
            servicio_aparte();
            (
                "Los clips graban solo mientras juegas",
                format!(
                    "Ya empezaron: desde ahora Alt+F10 guarda los últimos {} s.",
                    self.segundos
                ),
            )
        };
        if existe("notify-send") {
            avisar(&[&ICONO[..], &[titulo, &cuerpo]].concat());
        }
        1
    }

    /// gpu-screen-recorder llama a este mismo binario con el archivo guardado: le pone el nombre del juego (la
    /// ventana activa) y avisa.
    fn aviso(&self, archivo: &Path) {
        if !archivo.is_file() {
            return;
        }
        let carpeta = archivo.parent().unwrap_or(Path::new("/"));
        let mut archivo = archivo.to_path_buf();
        let juego = para_archivo(hypr::ventana().texto(&["initialTitle", "class"]));
        let mut texto = format!("Los últimos {} s", self.segundos);
        if !juego.is_empty() {
            texto.push_str(&format!(" de {juego}"));
            let nuevo = carpeta.join(format!("{juego} {}.mp4", sis::marca_de_hora()));
            // Nunca encima de otro clip
            if nuevo.symlink_metadata().is_err() && fs::rename(&archivo, &nuevo).is_ok() {
                archivo = nuevo;
            }
        }
        let botones = ["--action=ver=Ver", "--action=carpeta=Abrir carpeta"];
        let abrir = match avisar(&[&ICONO[..], &botones, &["Clip guardado", &texto]].concat()).as_str() {
            "ver" => archivo.as_path(),
            "carpeta" => carpeta,
            _ => return,
        };
        let _ = comun::orden("xdg-open").arg(abrir).stdin(Stdio::null()).spawn();
    }

    fn estado(&self) {
        if self.apagado.exists() {
            decir("apagado (vortex clips encender)\n");
        } else if self.grabador().is_some() {
            decir(&format!(
                "grabando los últimos {} s de {} (Alt+F10 guarda) → {}\n",
                self.segundos,
                leer(&self.run.join("monitor")),
                comun::carpeta_clips().display()
            ));
        } else {
            decir("encendido, pero no está grabando ahora\n");
        }
    }
}

/// El título sin lo que no puede ir en el nombre de un archivo, de 40 letras como mucho.
fn para_archivo(titulo: &str) -> String {
    titulo
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'))
        .take(40)
        .collect::<String>()
        .trim_end_matches('\n')
        .to_string()
}

#[cfg(test)]
mod pruebas {
    use super::para_archivo;

    #[test]
    fn nombres_de_archivo() {
        assert_eq!(para_archivo("Minecraft* 1.21.1"), "Minecraft 1.21.1");
        assert_eq!(para_archivo("a/b\\c:d?\"<e>|"), "abcde");
        assert_eq!(para_archivo(&"é".repeat(60)).chars().count(), 40);
    }
}

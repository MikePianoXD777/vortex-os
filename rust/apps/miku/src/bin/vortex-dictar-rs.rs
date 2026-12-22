//! vortex-dictar (Vortex 2.7): hablas y se escribe en la ventana activa, con el oído de Miku. Ver USO.

use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use vortex_miku::descargas::{Descarga, paquete_listo};
use vortex_miku::oido::{ErrorOido, Oido, encontrar_whisper, transcribir};
use vortex_miku::rutas::Rutas;
use vortex_miku::sistema::{self, cual};

const USO: &str =
    "vortex-dictar (Vortex 2.7): hablas y se escribe donde estés. Super+Shift+D empieza a escuchar; se corta
solo cuando dejas de hablar (o al apretarlo otra vez) y el texto se escribe en la ventana activa.

Es el oído de Miku: whisper.cpp en tu equipo, en español, sin internet y sin guardar el
audio. El micrófono solo se abre mientras dictas. La primera vez baja el modelo (~181 MB) si Miku no
lo había bajado ya. Si no se puede escribir en la ventana, el texto queda en el portapapeles.
";

const SILENCIO: f64 = 2.0; // s: al dictar se piensa más que al platicar con Miku
const ESPERA: f64 = 10.0; // s: si no empiezas a hablar, se apaga el micrófono
const MAXIMO: f64 = 120.0; // s

/// Una sola notificación a la vez, en vez de una nueva por cada paso. Se cierra la anterior y se manda otra: el
/// panel del shell copia el texto al llegar y no vería el cambio con «notify-send -r».
#[derive(Default)]
struct Aviso(String);

impl Aviso {
    fn dar(&mut self, titulo: &str, cuerpo: &str, ms: u32) {
        if cual("notify-send").is_none() {
            return;
        }
        if !self.0.is_empty() && cual("gdbus").is_some() {
            let _ = Command::new("gdbus")
                .args(["call", "--session", "--dest", "org.freedesktop.Notifications"])
                .args(["--object-path", "/org/freedesktop/Notifications"])
                .args([
                    "--method",
                    "org.freedesktop.Notifications.CloseNotification",
                    &self.0,
                ])
                .output();
        }
        let r = Command::new("notify-send")
            .args(["-a", "Vortexine's OS", "-i", "audio-input-microphone", "-p", "-t"])
            .args([&ms.to_string(), titulo, cuerpo])
            .output();
        self.0 = r
            .map(|s| String::from_utf8_lossy(&s.stdout).trim().to_string())
            .unwrap_or_default();
    }
}

fn candado() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map_or_else(|| "/tmp".into(), PathBuf::from)
        .join("vortex-dictar.pid")
}

/// El PID del dictado que ya está corriendo, si hay.
fn ya_corre() -> Option<u32> {
    let pid: u32 = std::fs::read_to_string(candado()).ok()?.trim().parse().ok()?;
    let orden = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    String::from_utf8_lossy(&orden)
        .contains("vortex-dictar")
        .then_some(pid)
}

/// En la ventana activa con wtype; si no se puede, al portapapeles (devuelve false).
fn escribir(texto: &str) -> bool {
    let callado = |c: &mut Command| {
        c.stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    // wtype lee el texto según el idioma del entorno: sin UTF-8 falla con los acentos y la ñ.
    if callado(Command::new("wtype").args(["--", texto]).env("LC_ALL", "C.UTF-8")) {
        return true;
    }
    callado(Command::new("wl-copy").args(["--", texto]));
    false
}

/// Baja el modelo si falta. Apretar el atajo otra vez cancela (lo bajado se reanuda después).
fn preparar_modelo(rutas: &Rutas, avisar: &mut Aviso, otra_vez: &'static AtomicBool) -> bool {
    if paquete_listo(rutas, "oido") {
        return true;
    }
    let cuerpo = "Bajando el modelo de voz (~181 MB), solo esta vez…";
    avisar.dar("Preparando el dictado", cuerpo, 600_000);
    let cancelar = Arc::new(AtomicBool::new(false));
    let bandera = cancelar.clone();
    let mut d = Descarga::nueva(
        rutas,
        Some(vec!["oido".into()]),
        Arc::new(|_, _| {}),
        cancelar,
        Arc::new(|_| {}),
    );
    al_apretar(otra_vez, move || bandera.store(true, Ordering::SeqCst));
    if let Err(e) = d.correr() {
        avisar.dar("No se pudo bajar el modelo", &e.0, 5000);
        return false;
    }
    paquete_listo(rutas, "oido")
}

/// Hace algo cuando se vuelve a apretar el atajo (la señal solo levanta una bandera).
fn al_apretar(otra_vez: &'static AtomicBool, hacer: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        loop {
            if otra_vez.load(Ordering::SeqCst) {
                hacer();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
}

fn oir(rutas: &Rutas, avisar: &mut Aviso, otra_vez: &'static AtomicBool) -> Result<String, ErrorOido> {
    let mut o = Oido::nuevo(SILENCIO, ESPERA);
    o.maximo = MAXIMO;
    let o = Arc::new(o);
    encontrar_whisper(rutas)?;
    let ms = ((ESPERA + MAXIMO) * 1000.0) as u32;
    avisar.dar("Te escucho…", "Habla; se corta solo al terminar.", ms);
    let oido = o.clone();
    al_apretar(otra_vez, move || oido.cortar_ahora());
    match o.escuchar(&|_| {}, None)? {
        Some(pcm) if !pcm.is_empty() => {
            avisar.dar("Escribiendo…", "", 120_000);
            transcribir(rutas, &pcm)
        }
        _ => Ok(String::new()),
    }
}

fn dictar() -> u8 {
    let mut avisar = Aviso::default();
    let rutas = Rutas::real();
    let otra_vez = sistema::bandera_de_usr1();
    if !preparar_modelo(&rutas, &mut avisar, otra_vez) {
        return 1;
    }
    otra_vez.store(false, Ordering::SeqCst);
    match oir(&rutas, &mut avisar, otra_vez) {
        Err(e) => {
            avisar.dar("No se pudo dictar", &e.0, 5000);
            return 1;
        }
        Ok(t) if t.is_empty() => {
            avisar.dar("No te oí", "Revisa que tu micrófono esté prendido.", 5000);
        }
        Ok(t) if escribir(&t) => avisar.dar("Listo", &t, 1500),
        Ok(_) => avisar.dar(
            "Quedó en el portapapeles",
            "No pude escribir en esta ventana: pégalo con Ctrl+V.",
            5000,
        ),
    }
    0
}

fn main() -> ExitCode {
    if let Some(a) = std::env::args_os().nth(1) {
        println!("{USO}");
        return ExitCode::from(if a == "-h" || a == "--help" { 0 } else { 2 });
    }
    if let Some(pid) = ya_corre() {
        sistema::matar(pid, sistema::SIGUSR1);
        return ExitCode::SUCCESS;
    }
    // Antes de decir quiénes somos: una segunda pulsación no debe matar al dictado.
    sistema::bandera_de_usr1();
    if let Err(e) = std::fs::write(candado(), std::process::id().to_string()) {
        eprintln!("vortex-dictar: {}: {e}", candado().display());
        return ExitCode::FAILURE;
    }
    let codigo = dictar();
    let _ = std::fs::remove_file(candado());
    ExitCode::from(codigo)
}

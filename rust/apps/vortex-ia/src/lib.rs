//! vortex-ia (3.1): la IA local (Ollama) sin adivinar. Vortexine's trae Ollama con su motor Vulkan, que sirve en
//! cualquier gráfica; este comando lo acomoda a tu PC y te dice qué modelo te cabe. Hace lo mismo que hacía el
//! `bin/vortex-ia` de Python, con los mismos textos, el mismo JSON y los mismos archivos.
//!
//! ```text
//! vortex-ia motor            en una NVIDIA, cambia Ollama a CUDA (más palabras por segundo); pregunta antes
//! vortex-ia motor --ver      solo dice qué haría
//! vortex-ia motor --pendiente
//!                            lo que lee Vortexine's Local AI al abrirse (JSON): si hay que preguntar y qué.
//!                            Pregunta una sola vez por máquina. «vortex actualizar» nunca revisa esto
//! vortex-ia motor --si | --no
//!                            la respuesta desde Local AI: --si instala (pide la contraseña en una ventana)
//! vortex-ia modelos [--json] «¿qué modelo me cabe?»: mide tu gráfica y dice cuáles caben, cuáles solo en
//!                            parte (lentos) y cuál te recomiendo; marca los que ya tienes
//! vortex-ia modelos --medir MODELO
//!                            corre un prompt corto con un modelo que ya tienes y dice cuántos tokens por
//!                            segundo da (no baja nada)
//! vortex-ia vigilar          lo lanza vortex-gestor en el modo IA: mientras haya modelos cargados, avisa
//!                            una vez por modelo si quedó en parte en el procesador (va lento)
//! ```
//!
//! El motor: ollama-cuda NO choca con ollama-vulkan (son carpetas aparte en /usr/lib/ollama); se instala junto, y
//! Vulkan se queda de respaldo. Pesa porque arrastra el paquete «cuda» (~2.4 GB de descarga). En AMD se queda
//! Vulkan: ROCm ocupa 1.3 GB y casi no gana. El CUDA de Arch (13) ya no sirve para las NVIDIA de antes de la serie
//! 16/20 (Maxwell, Pascal, Volta): esas también se quedan en Vulkan.

pub mod maquina;
pub mod modelos;
pub mod motor;
pub mod vigilar;

use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

pub const USO: &str =
    "uso: vortex-ia motor [--ver|--pendiente|--si|--no] | modelos [--json] [--medir MODELO] | vigilar";

/// Lo que escribió un programa que terminó (stdout, stderr y si salió bien).
pub struct Salida {
    pub bien: bool,
    pub stdout: String,
    pub stderr: String,
}

impl From<Output> for Salida {
    fn from(o: Output) -> Self {
        Self {
            bien: o.status.success(),
            stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        }
    }
}

/// Corre una orden. Nada si no arranca o si se pasa del tiempo.
pub fn correr_con(orden: &[&str], segundos: u64, ingles: bool) -> Option<Salida> {
    let mut c = Command::new(orden[0]);
    c.args(&orden[1..]);
    if ingles {
        c.env("LC_ALL", "C");
    }
    vortex_core::procesos::correr(&mut c, Duration::from_secs(segundos)).map(Salida::from)
}

pub fn correr(orden: &[&str]) -> Option<Salida> {
    correr_con(orden, 10, false)
}

/// Lo que escribió, solo si salió bien.
pub fn correr_bien(orden: &[&str]) -> Option<String> {
    correr(orden).filter(|s| s.bien).map(|s| s.stdout)
}

/// Escribe en la salida de una sola vez; si quien lee ya cerró (`| head`), no pasa nada.
pub fn decir(texto: &str) {
    let mut s = std::io::stdout().lock();
    let _ = s.write_all(texto.as_bytes()).and_then(|()| s.flush());
}

/// 10.0 → «10 GB», 6.64 → «6.6 GB», 0.4 → «410 MB».
pub fn gbs(gb: f64) -> String {
    if gb < 1.0 {
        return format!("{:.0} MB", (gb * 1024.0 / 10.0).round_ties_even() * 10.0);
    }
    let r = gb.round_ties_even();
    if (gb - r).abs() < 0.05 {
        return format!("{r:.0} GB");
    }
    format!("{gb:.1} GB")
}

/// La primera orden que Hyprland entienda: la del Hyprland con config Lua o la de antes.
pub fn despachar(ordenes: &[&str]) {
    for orden in ordenes {
        match correr_con(&["hyprctl", "dispatch", orden], 3, false) {
            Some(s) if !s.bien => {}
            _ => return,
        }
    }
}

/// La notificación con botones (como vortex-memoria). Devuelve el botón elegido, o "" si nadie contesta.
pub fn avisar(titulo: &str, cuerpo: &str, botones: &[(&str, &str)], icono: &str) -> String {
    if vortex_core::procesos::cual("notify-send").is_none() {
        return String::new();
    }
    let botones: Vec<String> = botones.iter().map(|(k, t)| format!("{k}={t}")).collect();
    let mut orden = vec!["notify-send", "-a", "Vortexine's OS", "-i", icono];
    orden.extend(["-u", "normal", "-t", "30000"]);
    for b in &botones {
        orden.extend(["-A", b]);
    }
    orden.extend([titulo, cuerpo]);
    correr_con(&orden, 120, false)
        .map(|s| s.stdout.trim().to_string())
        .unwrap_or_default()
}

/// Corre algo dejándole la terminal (sudo pide ahí la contraseña). El código de salida, o 1 si no arranca.
pub fn correr_a_la_vista(orden: &[&str]) -> i32 {
    match Command::new(orden[0])
        .args(&orden[1..])
        .stdin(Stdio::inherit())
        .status()
    {
        Ok(s) => s.code().unwrap_or(-1),
        Err(_) => 1,
    }
}

pub fn principal(args: &[String]) -> i32 {
    let resto = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("motor") => motor::orden(resto),
        Some("modelos") => modelos::orden(resto),
        Some("vigilar") => vigilar::orden(),
        _ => {
            eprintln!("{USO}");
            2
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn gigas() {
        // Lo que daba gbs() de Python.
        for (v, t) in [
            (10.0, "10 GB"),
            (6.64, "6.6 GB"),
            (0.4, "410 MB"),
            (2.0, "2 GB"),
            (7.8125, "7.8 GB"),
            (0.0, "0 MB"),
            (9.96, "10 GB"),
        ] {
            assert_eq!(gbs(v), t, "{v}");
        }
    }
}

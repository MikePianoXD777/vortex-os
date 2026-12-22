//! El motor de Ollama: en una NVIDIA que lo soporte, cambiarlo a CUDA (ollama-cuda), preguntando antes.

use crate::maquina::{corto, graficas_lspci, nvidia_smi};
use crate::modelos::ollama_lista;
use crate::{correr_a_la_vista, correr_bien, correr_con, decir, gbs};
use std::io::IsTerminal;
use std::path::PathBuf;
use vortex_core::json::{J, dumps, obj, v};

/// CUDA 13 solo sirve de Turing (GTX 16xx, RTX 20xx) para arriba.
const CC_MINIMA: f64 = 7.5;
/// Si pacman no puede calcularlo: ollama-cuda (384 MB) + cuda (2.43 GB); en disco, 480 MB + 5.2 GB.
const DESCARGA_APROX_MB: f64 = 2870.0;
const DISCO_APROX_MB: f64 = 5800.0;
const GB: f64 = 1024.0 * 1024.0 * 1024.0;
/// Cerraste la ventana de la contraseña o no fue la correcta.
const PKEXEC_CANCELADO: [i32; 2] = [126, 127];

fn marca() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .filter(|x| !x.is_empty())
        .map_or_else(|| vortex_core::rutas::home().join(".local/state"), PathBuf::from)
        .join("vortex/ia-motor")
}

fn marcar(valor: &str) {
    let m = marca();
    if let Some(d) = m.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(m, format!("{valor}\n"));
}

fn instalado(paquete: &str) -> bool {
    correr_bien(&["pacman", "-Q", paquete]).is_some()
}

/// «5.20 GiB» → bytes.
fn tam_bytes(texto: &str) -> Option<f64> {
    let mut p = texto.split_whitespace();
    let n: f64 = p.next()?.parse().ok()?;
    let unidad = match p.next()? {
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => GB,
        _ => 1.0,
    };
    Some(n * unidad)
}

/// (GB a bajar, GB en disco) de ollama-cuda con lo que arrastra y aún no tienes. Lo calcula pacman sin root.
fn tamanos_cuda() -> (f64, f64) {
    let pacman = |args: &[&str]| {
        let orden: Vec<&str> = std::iter::once("pacman").chain(args.iter().copied()).collect();
        correr_con(&orden, 10, true).filter(|s| s.bien).map(|s| s.stdout)
    };
    let Some(t) = pacman(&["-Sp", "--print-format", "%n %s", "ollama-cuda"]) else {
        return (DESCARGA_APROX_MB / 1024.0, DISCO_APROX_MB / 1024.0);
    };
    let (mut args, mut baja) = (vec!["-Si"], 0.0);
    for l in t.lines() {
        let p: Vec<&str> = l.split_whitespace().collect();
        if let [nombre, bytes] = p[..]
            && let Ok(n) = bytes.parse::<u64>()
        {
            args.push(nombre);
            baja += n as f64;
        }
    }
    let disco: f64 = if args.len() > 1 { pacman(&args) } else { None }
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("Installed Size"))
        .filter_map(|l| tam_bytes(l.split_once(':')?.1))
        .sum();
    let disco = if disco > 0.0 {
        disco / GB
    } else {
        DISCO_APROX_MB / 1024.0
    };
    (baja / GB, disco)
}

fn libre_disco_gb() -> f64 {
    crate::correr(&["df", "-P", "-m", "/"])
        .and_then(|s| {
            s.stdout
                .lines()
                .nth(1)?
                .split_whitespace()
                .nth(3)?
                .parse::<i64>()
                .ok()
        })
        .map_or(1e9, |mb| mb as f64 / 1024.0) // sin df no se frena por eso
}

/// El cambio que se puede hacer: la gráfica y cuánto baja y ocupa (GB).
struct Cambio {
    gpu: String,
    baja: f64,
    disco: f64,
}

/// Qué haría «motor».
struct Decision {
    cambio: Option<Cambio>,
    /// Ya usa CUDA.
    ya: bool,
    texto: String,
}

fn decidir() -> Decision {
    let no = |texto: &str| Decision {
        cambio: None,
        ya: false,
        texto: texto.to_string(),
    };
    if !instalado("ollama") {
        return no("Ollama no está instalado: no hay nada que cambiar.");
    }
    if instalado("ollama-cuda") {
        return Decision {
            ya: true,
            ..no("Ollama ya usa CUDA (ollama-cuda): es lo más rápido en NVIDIA.")
        };
    }
    let Some(nv) = nvidia_smi() else {
        let pci = graficas_lspci();
        return no(if pci.iter().any(|g| g.marca == "nvidia") {
            "Tienes NVIDIA, pero su driver no contesta (nvidia-smi): CUDA lo necesita. Ollama se queda con Vulkan."
        } else if pci.iter().any(|g| g.marca == "amd") {
            "Tu gráfica es AMD: Ollama se queda con Vulkan (ROCm ocupa 1.3 GB y casi no es más rápido)."
        } else {
            "No hay NVIDIA: Ollama se queda con Vulkan."
        });
    };
    let gpu = corto(&nv.nombre);
    if nv.cc.is_some_and(|c| c < CC_MINIMA) {
        return no(&format!(
            "Tu {gpu} es de antes de la serie 16/20 y el CUDA de Arch ya no la soporta: Ollama se queda con Vulkan, \
             que sí le sirve."
        ));
    }
    let (baja, disco) = tamanos_cuda();
    if libre_disco_gb() < disco + 2.0 {
        return no(&format!(
            "CUDA haría más rápida la IA en tu {gpu}, pero ocupa {} y no te alcanza el disco. Libera espacio y \
             córrelo otra vez: vortex-ia motor",
            gbs(disco)
        ));
    }
    Decision {
        texto: format!(
            "Cambiaría Ollama a CUDA (ollama-cuda) en tu {gpu}: más palabras por segundo. Baja {} y ocupa {} en el \
             disco; Vulkan se queda de respaldo.",
            gbs(baja),
            gbs(disco)
        ),
        ya: false,
        cambio: Some(Cambio { gpu, baja, disco }),
    }
}

/// El código de salida de pacman. Con sudo en una terminal; con pkexec desde Local AI (no hay terminal).
fn instalar_cuda(lanzador: &str) -> i32 {
    decir("Instalando ollama-cuda (es grande: tarda un rato)…\n");
    let codigo = correr_a_la_vista(&[lanzador, "pacman", "-S", "--needed", "--noconfirm", "ollama-cuda"]);
    if codigo != 0 {
        eprintln!("No pude instalar ollama-cuda (a mano: sudo pacman -S ollama-cuda)");
        return codigo;
    }
    decir(if ollama_lista().is_some() {
        "Listo: Ollama usa CUDA la próxima vez que arranque.\n"
    } else {
        "Listo: Ollama usa CUDA.\n"
    });
    0
}

fn pregunta(c: &Cambio) -> String {
    format!(
        "Tu {} corre tus modelos más rápido con CUDA, el motor de NVIDIA. Hay que bajar {} (ocupa {}). ¿Lo cambio?",
        c.gpu,
        gbs(c.baja),
        gbs(c.disco)
    )
}

/// Para Local AI al abrirse: {"preguntar": bool, "texto": la pregunta}. Una sola vez por máquina.
fn pendiente() -> J {
    if !marca().exists() {
        let d = decidir();
        if d.ya {
            marcar("cuda");
        }
        if let Some(c) = &d.cambio {
            return obj([("preguntar", v(true)), ("texto", v(pregunta(c)))]);
        }
    }
    obj([("preguntar", v(false))])
}

pub fn orden(args: &[String]) -> i32 {
    let trae = |x: &str| args.iter().any(|a| a == x);
    if trae("--pendiente") {
        decir(&(dumps(&pendiente(), None) + "\n"));
        return 0;
    }
    if trae("--no") {
        marcar("no");
        return 0;
    }
    let d = decidir();
    let Some(cambio) = d.cambio.as_ref().filter(|_| !trae("--ver")) else {
        decir(&(d.texto + "\n"));
        return 0;
    };
    if trae("--si") {
        let codigo = instalar_cuda("pkexec");
        if PKEXEC_CANCELADO.contains(&codigo) {
            return 2; // sin marca: Local AI vuelve a preguntar la próxima vez
        }
        marcar(if codigo == 0 { "cuda" } else { "fallo" });
        return i32::from(codigo != 0);
    }
    if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
        decir(&format!("{} Córrelo en una terminal para cambiarlo.\n", d.texto));
        return 0;
    }
    decir(&format!("{} [s/N] ", pregunta(cambio)));
    let mut r = String::new();
    if !std::io::stdin().read_line(&mut r).is_ok_and(|n| n > 0) {
        return 0;
    }
    if matches!(&*r.trim().to_lowercase(), "s" | "si" | "sí" | "y" | "yes") {
        marcar(if instalar_cuda("sudo") == 0 {
            "cuda"
        } else {
            "fallo"
        });
    } else {
        marcar("no");
        decir("Se queda con Vulkan. Si cambias de idea: vortex-ia motor\n");
    }
    0
}

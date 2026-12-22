//! «vigilar»: mientras haya modelos cargados, avisa una vez por modelo si quedó en parte en el procesador.

use crate::maquina::Maquina;
use crate::modelos::{Evaluacion, de_la_tabla, evaluar, nombre_bonito, normal, recomendar, vram_util_gb};
use crate::{avisar, correr_bien, despachar};
use regex::Regex;
use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn segundos(variable: &str, defecto: f64) -> Duration {
    let s = std::env::var(variable)
        .ok()
        .and_then(|x| x.trim().parse::<f64>().ok())
        .unwrap_or(defecto);
    Duration::try_from_secs_f64(s).unwrap_or_default()
}

fn runtime() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|x| !x.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let uid = std::fs::metadata("/proc/self").map_or(0, |m| m.uid());
            PathBuf::from(format!("/run/user/{uid}"))
        })
}

/// (modelo, % en el procesador) de cada modelo cargado en «ollama ps».
pub fn cargados_de(texto: &str) -> Vec<(String, i64)> {
    let mezcla = Regex::new(r"(\d+)%/(\d+)%\s+CPU/GPU").unwrap();
    let todo = Regex::new(r"100%\s+CPU").unwrap();
    texto
        .lines()
        .skip(1)
        .filter_map(|l| {
            let nombre = l.split_whitespace().next()?;
            let cpu = match mezcla.captures(l) {
                Some(c) => c[1].parse().unwrap_or(0),
                None if todo.is_match(l) => 100,
                None => 0,
            };
            Some((nombre.to_string(), cpu))
        })
        .collect()
}

pub fn texto_lento(modelo: &str, cpu: i64, ev: &Evaluacion) -> String {
    let peso = de_la_tabla(modelo)
        .map(|x| x.gb)
        .or_else(|| ev.otros.iter().find(|x| x.modelo == modelo).map(|x| x.gb));
    let otro = recomendar(&ev.modelos, peso).filter(|x| normal(&x.modelo) != normal(modelo));
    let consejo = match otro {
        Some(x) => format!(
            "Cierra lo que use la gráfica o prueba uno más chico: {}",
            x.modelo
        ),
        None => "Cierra lo que use la gráfica".into(),
    };
    let bonito = nombre_bonito(modelo);
    if cpu >= 100 {
        return format!("{bonito} no cupo en tu gráfica y va todo en el procesador (muy lento). {consejo}.");
    }
    format!("{bonito} no cabe completo en tu gráfica y va lento ({cpu} % en el procesador). {consejo}.")
}

fn avisar_lento(texto: &str) {
    let botones = [("ver", "Ver qué usa la gráfica")];
    let accion = avisar("La IA va lenta", texto, &botones, "dialog-warning");
    if accion == "ver" || accion == "default" {
        despachar(&[
            "hl.dsp.exec_cmd(\"vortex-task-manager\")",
            "exec vortex-task-manager",
        ]);
    }
}

pub fn orden() -> i32 {
    let dir = runtime();
    let candado = std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::File::create(dir.join("vortex-ia-vigilar.lock")));
    let candado = match candado {
        Ok(c) => c,
        Err(e) => {
            eprintln!("vortex-ia: {}: {e}", dir.display());
            return 1;
        }
    };
    if candado.try_lock().is_err() {
        return 0; // ya hay uno vigilando
    }
    let intervalo = segundos("VORTEX_IA_INTERVALO", 15.0);
    // Al empezar el modo IA el modelo puede tardar en cargar: se espera este rato antes de rendirse.
    let gracia = segundos("VORTEX_IA_GRACIA", 60.0);
    let m = Maquina::medir();
    let sin_gpu = vram_util_gb(&m) == 0.0; // sin gráfica que sirva, todo va al procesador y avisar no ayuda
    let mut avisados = HashSet::new();
    let mut hilos = Vec::new();
    let inicio = Instant::now();
    let mut hubo = false;
    let mut ev: Option<Evaluacion> = None;
    loop {
        let lista = correr_bien(&["ollama", "ps"]).map_or_else(Vec::new, |t| cargados_de(&t));
        if lista.is_empty() {
            // Si ya hubo modelos, en cuanto se descarguen todos termina.
            if hubo || inicio.elapsed() >= gracia {
                break;
            }
        } else {
            hubo = true;
            for (modelo, cpu) in lista {
                if cpu <= 0 || sin_gpu || !avisados.insert(modelo.clone()) {
                    continue;
                }
                let ev = ev.get_or_insert_with(|| evaluar(m.clone(), None));
                let texto = texto_lento(&modelo, cpu, ev);
                hilos.push(std::thread::spawn(move || avisar_lento(&texto)));
            }
        }
        std::thread::sleep(intervalo);
    }
    for h in hilos {
        let _ = h.join(); // que el botón siga sirviendo aunque ya no haya modelos
    }
    drop(candado);
    0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_ollama_ps() {
        let t = "NAME ID SIZE PROCESSOR UNTIL\n\
                 llama3.1:8b 46e 6.9 GB 45%/55% CPU/GPU 8192 4 minutes\n\
                 qwen3.5:4b 2a6 3.4 GB 100% GPU 8192 4 minutes\n\
                 mio:1b 2a6 3.4 GB 100% CPU 8192 4 minutes\n\n";
        assert_eq!(
            cargados_de(t),
            [
                ("llama3.1:8b".to_string(), 45),
                ("qwen3.5:4b".into(), 0),
                ("mio:1b".into(), 100)
            ]
        );
    }
}

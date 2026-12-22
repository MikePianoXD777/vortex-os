//! «¿Qué modelo me cabe?»: la tabla de modelos, si caben en esta PC y cuál se recomienda.

use crate::maquina::Maquina;
use crate::{correr_bien, correr_con, decir, gbs};
use regex::Regex;
use std::collections::HashSet;
use vortex_core::json::{J, dumps, obj, v};

/// Un modelo de la tabla. El peso es el de su etiqueta en ollama.com/library (Q4, revisado el 07/11/2026; qwen3.5 da
/// un rango y va el menor, que es la Q4 que baja por defecto). «puntos» es qué tan bueno es para platicar en español:
/// se recomienda el de más puntos que quepa entero en la gráfica.
pub struct Modelo {
    pub nombre: &'static str,
    pub bonito: &'static str,
    pub gb: f64,
    pub puntos: i64,
    pub nota: &'static str,
}

const fn m(nombre: &'static str, bonito: &'static str, gb: f64, puntos: i64, nota: &'static str) -> Modelo {
    Modelo {
        nombre,
        bonito,
        gb,
        puntos,
        nota,
    }
}

const PIENSA: &str = "piensa antes de contestar: tarda más";

pub const MODELOS: [Modelo; 17] = [
    m("llama3.2:3b", "Llama 3.2 3B", 2.0, 2, "chico y rápido"),
    m("phi3:mini", "Phi-3 Mini", 2.2, 1, "chico; mejor en inglés"),
    m("qwen3.5:4b", "Qwen 3.5 4B", 3.3, 4, "el que usa Miku"),
    m("mistral:7b", "Mistral 7B", 4.4, 3, ""),
    m("qwen2.5:7b", "Qwen 2.5 7B", 4.7, 4, ""),
    m("deepseek-r1:7b", "DeepSeek R1 7B", 4.7, 3, PIENSA),
    m("llama3.1:8b", "Llama 3.1 8B", 4.9, 4, ""),
    m("gemma2:9b", "Gemma 2 9B", 5.4, 5, ""),
    m("qwen3.5:9b", "Qwen 3.5 9B", 6.6, 7, ""),
    m("phi3:medium", "Phi-3 Medium", 7.9, 3, "mejor en inglés"),
    m("qwen2.5:14b", "Qwen 2.5 14B", 9.0, 6, ""),
    m("deepseek-r1:14b", "DeepSeek R1 14B", 9.0, 5, PIENSA),
    m("phi4:14b", "Phi-4 14B", 9.1, 5, ""),
    m("gemma2:27b", "Gemma 2 27B", 16.0, 7, ""),
    m("qwen3.5:27b", "Qwen 3.5 27B", 17.0, 9, ""),
    m("qwen2.5:32b", "Qwen 2.5 32B", 20.0, 8, ""),
    m("deepseek-r1:32b", "DeepSeek R1 32B", 20.0, 7, PIENSA),
];

/// Otros nombres del mismo modelo («ollama pull llama3.1» baja el 8b).
const ALIAS: [(&str, &str); 10] = [
    ("llama3.2:latest", "llama3.2:3b"),
    ("phi3:latest", "phi3:mini"),
    ("phi3:3.8b", "phi3:mini"),
    ("phi3:14b", "phi3:medium"),
    ("mistral:latest", "mistral:7b"),
    ("qwen2.5:latest", "qwen2.5:7b"),
    ("llama3.1:latest", "llama3.1:8b"),
    ("gemma2:latest", "gemma2:9b"),
    ("qwen3.5:latest", "qwen3.5:9b"),
    ("phi4:latest", "phi4:14b"),
];

/// Lo que usa el escritorio en la gráfica.
const RESERVA_GPU_GB: f64 = 0.5;

pub fn normal(nombre: &str) -> String {
    let mut n = nombre.trim().to_string();
    if !n.contains(':') {
        n += ":latest";
    }
    ALIAS
        .iter()
        .find(|(a, _)| *a == n)
        .map_or(n, |(_, b)| (*b).to_string())
}

pub fn de_la_tabla(modelo: &str) -> Option<&'static Modelo> {
    let n = normal(modelo);
    MODELOS.iter().find(|x| x.nombre == n)
}

pub fn nombre_bonito(modelo: &str) -> String {
    de_la_tabla(modelo).map_or_else(|| modelo.to_string(), |x| x.bonito.to_string())
}

/// Lo que ocupa cargado: el archivo más el contexto (8K, como Miku) y los búferes de cálculo.
pub fn necesita_gb(peso: f64) -> f64 {
    peso * 1.1 + 0.6
}

/// La memoria de la gráfica que sirve para la IA: 0 si es de entrada o si ni el modelo más chico cabe entero.
pub fn vram_util_gb(m: &Maquina) -> f64 {
    let vram = (m.gpu.vram_gb - RESERVA_GPU_GB).max(0.0);
    let minimo = MODELOS
        .iter()
        .map(|x| necesita_gb(x.gb))
        .fold(f64::INFINITY, f64::min);
    if m.gpu.de_entrada || vram < minimo {
        0.0
    } else {
        vram
    }
}

/// («gpu», «parcial», «cpu» o «no», % que iría al procesador).
pub fn cabe(peso: f64, m: &Maquina) -> (&'static str, i64) {
    let falta = necesita_gb(peso);
    let ram = (m.ram_gb * 0.75 - 1.0).max(0.0); // la que se puede prestar sin ahogar al resto
    let vram = vram_util_gb(m);
    if vram > 0.0 {
        if falta <= vram {
            return ("gpu", 0);
        }
        if falta - vram <= ram {
            return (
                "parcial",
                ((falta - vram) / falta * 100.0).round_ties_even() as i64,
            );
        }
        return ("no", 100);
    }
    (if falta <= ram { "cpu" } else { "no" }, 100)
}

/// Los modelos que ya bajaste (nombre, GB), o nada si Ollama no contesta.
pub fn ollama_lista() -> Option<Vec<(String, f64)>> {
    let peso = Regex::new(r"(\d+(?:\.\d+)?)\s*(GB|MB|KB)").unwrap();
    let t = correr_bien(&["ollama", "list"])?;
    Some(
        t.lines()
            .skip(1)
            .filter_map(|l| {
                let nombre = l.split_whitespace().next()?;
                let gb = peso.captures(l).map_or(0.0, |c| {
                    c[1].parse::<f64>().unwrap_or(0.0)
                        / match &c[2] {
                            "GB" => 1.0,
                            "MB" => 1024.0,
                            _ => 1048576.0,
                        }
                });
                Some((nombre.to_string(), gb))
            })
            .collect(),
    )
}

/// Un modelo ya revisado contra esta PC. `tabla` es nada en los tuyos que no están en la tabla.
#[derive(Debug, Clone)]
pub struct Fila {
    pub modelo: String,
    pub nombre: String,
    pub gb: f64,
    pub cabe: &'static str,
    pub procesador_pct: i64,
    pub tienes: bool,
    pub recomendado: bool,
    /// Lo que solo traen los de la tabla: puntos y nota.
    pub tabla: Option<(i64, &'static str)>,
}

impl Fila {
    fn json(&self) -> J {
        let base = [
            ("modelo", v(self.modelo.clone())),
            ("nombre", v(self.nombre.clone())),
        ];
        let cabe = [("cabe", v(self.cabe)), ("procesador_pct", v(self.procesador_pct))];
        let mut o = obj(base);
        o.poner("gb", v(self.gb));
        if self.tabla.is_some() {
            o.poner("necesita_gb", v(redondo(necesita_gb(self.gb))));
        }
        for (k, x) in cabe {
            o.poner(k, x);
        }
        if let Some((puntos, nota)) = self.tabla {
            o.poner("puntos", v(puntos));
            o.poner("nota", v(nota));
        }
        o.poner("tienes", v(self.tienes));
        if self.tabla.is_some() {
            o.poner("recomendado", v(self.recomendado));
        }
        o
    }
}

/// `round(x, 1)` de Python.
fn redondo(x: f64) -> f64 {
    format!("{x:.1}").parse().unwrap_or(x)
}

pub struct Evaluacion {
    pub maquina: Maquina,
    pub modelos: Vec<Fila>,
    /// Los que tienes y no están en la tabla.
    pub otros: Vec<Fila>,
    /// Si Ollama contestó (y se sabe cuáles tienes).
    pub ollama: bool,
}

impl Evaluacion {
    pub fn recomendado(&self) -> Option<&Fila> {
        self.modelos.iter().find(|x| x.recomendado)
    }

    pub fn json(&self) -> J {
        let lista = |l: &[Fila]| J::Lista(l.iter().map(Fila::json).collect());
        obj([
            ("maquina", self.maquina.json()),
            ("modelos", lista(&self.modelos)),
            ("otros", lista(&self.otros)),
            ("recomendado", v(self.recomendado().map(|x| x.modelo.clone()))),
            ("ollama", v(self.ollama)),
        ])
    }
}

/// Cada modelo de la tabla con si cabe, y el recomendado. Los que tienes y no están en la tabla, aparte.
pub fn evaluar(m: Maquina, tienes: Option<&[(String, f64)]>) -> Evaluacion {
    let nombres: HashSet<String> = tienes
        .unwrap_or_default()
        .iter()
        .map(|(n, _)| normal(n))
        .collect();
    let mut modelos: Vec<Fila> = MODELOS
        .iter()
        .map(|x| {
            let (donde, pct) = cabe(x.gb, &m);
            Fila {
                modelo: x.nombre.into(),
                nombre: x.bonito.into(),
                gb: x.gb,
                cabe: donde,
                procesador_pct: pct,
                tienes: nombres.contains(x.nombre),
                recomendado: false,
                tabla: Some((x.puntos, x.nota)),
            }
        })
        .collect();
    let otros = tienes
        .unwrap_or_default()
        .iter()
        .filter(|(n, gb)| de_la_tabla(n).is_none() && *gb != 0.0)
        .map(|(n, gb)| {
            let (donde, pct) = cabe(*gb, &m);
            Fila {
                modelo: n.clone(),
                nombre: n.clone(),
                gb: redondo(*gb),
                cabe: donde,
                procesador_pct: pct,
                tienes: true,
                recomendado: false,
                tabla: None,
            }
        })
        .collect();
    let rec = recomendar(&modelos, None).map(|x| x.modelo.clone());
    for x in &mut modelos {
        x.recomendado = rec.as_ref() == Some(&x.modelo);
    }
    Evaluacion {
        maquina: m,
        modelos,
        otros,
        ollama: tienes.is_some(),
    }
}

/// El de más puntos que cabe entero en la gráfica (si empatan, el más grande); sin gráfica, el mejor que no pase de
/// 3.5 GB.
pub fn recomendar(lista: &[Fila], menor_que: Option<f64>) -> Option<&Fila> {
    let orden = |x: &Fila| (x.tabla.map_or(0, |t| t.0), x.gb);
    lista
        .iter()
        .filter(|x| menor_que.is_none_or(|t| x.gb < t))
        .filter(|x| x.cabe == "gpu" || (x.cabe == "cpu" && x.gb <= 3.5))
        .reduce(|a, b| if orden(b) > orden(a) { b } else { a })
}

pub fn texto_grafica(m: &Maquina) -> String {
    let g = &m.gpu;
    let ram = format!("{} de RAM", gbs(m.ram_gb));
    let (nombre, vram) = (&g.nombre, gbs(g.vram_gb));
    if g.vram_gb >= 1.0 && vram_util_gb(m) == 0.0 {
        return format!(
            "Tu gráfica: {nombre} con {vram}. Se queda corta para la IA: te conviene usar el procesador y tus {ram}."
        );
    }
    if g.vram_gb >= 1.0 {
        let libre = gbs(g.libre_gb);
        return format!("Tu gráfica: {nombre} con {vram} ({libre} libres ahora). Tienes {ram}.");
    }
    match g.tipo {
        "nvidia" => format!(
            "Tu gráfica: {nombre}, pero su driver de NVIDIA no contesta (nvidia-smi): la IA va con el procesador y \
             tus {ram}."
        ),
        "integrada" | "amd" => {
            format!("Tu gráfica viene en el procesador ({nombre}): la IA usa tus {ram}, y va lenta.")
        }
        _ => format!("No encontré gráfica: la IA usa el procesador y tus {ram}, y va lenta."),
    }
}

fn mostrar(ev: &Evaluacion) -> String {
    let mut s = texto_grafica(&ev.maquina) + "\n";
    if let Some(rec) = ev.recomendado() {
        let donde = if rec.cabe == "gpu" {
            "entero en la gráfica"
        } else {
            "en el procesador"
        };
        let ya = if rec.tienes {
            " Ya lo tienes.".to_string()
        } else {
            format!(" Para bajarlo: ollama pull {}", rec.modelo)
        };
        s += &format!(
            "Te recomiendo: {} ({}, {}): cabe {donde}.{ya}\n",
            rec.nombre,
            rec.modelo,
            gbs(rec.gb)
        );
    } else {
        s += "No te cabe ninguno bien: con tan poca memoria la IA local no vale la pena. Mejor una en internet.\n";
    }
    let grupos = [
        ("gpu", "Te caben enteros en la gráfica (rápidos):"),
        (
            "parcial",
            "Caben solo en parte: lo que no cabe va al procesador y van lentos:",
        ),
        ("cpu", "Caben en la RAM, sin gráfica (lentos):"),
        ("no", "No te caben:"),
    ];
    for (clave, titulo) in grupos {
        let filas: Vec<&Fila> = ev
            .modelos
            .iter()
            .chain(&ev.otros)
            .filter(|x| x.cabe == clave)
            .collect();
        if filas.is_empty() {
            continue;
        }
        s += &format!("\n{titulo}\n");
        for x in filas {
            let mut extra = Vec::new();
            if x.recomendado {
                extra.push("el que te recomiendo".to_string());
            }
            if clave == "parcial" {
                extra.push(format!("~{} % en el procesador", x.procesador_pct));
            }
            if x.tienes {
                extra.push("ya lo tienes".into());
            }
            if let Some((_, nota)) = x.tabla.filter(|t| !t.1.is_empty()) {
                extra.push(nota.into());
            }
            let marca = if x.recomendado { '*' } else { '-' };
            s += &format!("  {marca} {:<16} {:<16} {:>7}", x.nombre, x.modelo, gbs(x.gb));
            if !extra.is_empty() {
                s += &format!("   {}", extra.join("; "));
            }
            s.push('\n');
        }
    }
    if !ev.ollama {
        s += "\n(Ollama no está corriendo: no pude ver cuáles ya tienes.)\n";
    }
    s + "\nLos pesos son los de ollama.com/library; cargados ocupan un poco más (el contexto de la plática).\n"
}

pub fn orden(args: &[String]) -> i32 {
    if let Some(i) = args.iter().position(|a| a == "--medir") {
        return medir(args.get(i + 1).map_or("", String::as_str));
    }
    let ev = evaluar(Maquina::medir(), ollama_lista().as_deref());
    if args.iter().any(|a| a == "--json") {
        decir(&(dumps(&ev.json(), Some(2)) + "\n"));
    } else {
        decir(&mostrar(&ev));
    }
    0
}

/// Tokens por segundo con un prompt corto. Solo con un modelo que ya tienes: no baja nada.
fn medir(modelo: &str) -> i32 {
    if modelo.is_empty() {
        eprintln!("uso: vortex-ia modelos --medir MODELO");
        return 2;
    }
    let Some(tienes) = ollama_lista() else {
        eprintln!("Ollama no está corriendo (arráncalo, por ejemplo abriendo Miku con la IA local).");
        return 1;
    };
    if !tienes.iter().any(|(n, _)| normal(n) == normal(modelo)) {
        eprintln!("No tienes {modelo}. Bájalo primero con: ollama pull {modelo}");
        return 1;
    }
    let bonito = nombre_bonito(modelo);
    decir(&format!(
        "Midiendo {bonito} (la primera vez tarda en cargarlo)…\n"
    ));
    let pregunta = "Explica en dos frases qué es un arcoíris.";
    let Some(r) = correr_con(&["ollama", "run", modelo, "--verbose", pregunta], 600, false) else {
        eprintln!("Ollama tardó demasiado o no arrancó.");
        return 1;
    };
    let tps = Regex::new(r"(?m)^\s*eval rate:\s*([\d.]+)\s*tokens/s")
        .unwrap()
        .captures(&format!("{}{}", r.stderr, r.stdout))
        .and_then(|c| c[1].parse::<f64>().ok());
    let Some(tps) = tps.filter(|_| r.bien) else {
        let motivo = r.stderr.trim().lines().last().unwrap_or("Ollama no dijo nada");
        eprintln!("No pude medirlo: {motivo}");
        return 1;
    };
    let juicio = match tps {
        t if t >= 40.0 => "va volando",
        t if t >= 15.0 => "va bien",
        t if t >= 6.0 => "se puede usar",
        _ => "va lento",
    };
    decir(&format!("{bonito}: {tps:.1} tokens por segundo ({juicio}).\n"));
    0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres() {
        assert_eq!(normal(" llama3.1 "), "llama3.1:8b");
        assert_eq!(normal("otro"), "otro:latest");
        assert_eq!(nombre_bonito("phi3:14b"), "Phi-3 Medium");
        assert_eq!(nombre_bonito("mio:7b"), "mio:7b");
    }
}

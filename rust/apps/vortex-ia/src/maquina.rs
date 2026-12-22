//! Qué hay en la PC: la gráfica que sirve para la IA (o ninguna) y la RAM.

use crate::correr_bien;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use vortex_core::json::{J, obj, v};

fn carpeta(variable: &str, defecto: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| PathBuf::from(defecto), PathBuf::from)
}

/// Las pruebas ponen otro /proc y otro /sys/class/drm (VORTEX_IA_PROC, VORTEX_IA_DRM).
fn proc() -> PathBuf {
    carpeta("VORTEX_IA_PROC", "/proc")
}

fn drm() -> PathBuf {
    carpeta("VORTEX_IA_DRM", "/sys/class/drm")
}

/// Tarjetas de entrada (RX 550, GT 1030…): poca memoria y lenta. Solo les caben los modelos más flojos, y sin
/// ganarle con claridad a un procesador moderno, así que se recomienda como si no hubiera gráfica.
static DE_ENTRADA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bRX ?5[345]0X?\b|\bRadeon 5[345]0X?\b|\bLexa\b|\bGT ?(710|730|1030)\b").unwrap()
});
static LSPCI_GRAFICA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("VGA compatible controller|3D controller|Display controller").unwrap());
static LSPCI_IDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([0-9a-f]{4}):[0-9a-f]{4}\]").unwrap());
static CORCHETES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]+)\]").unwrap());
static MARCA_NVIDIA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(NVIDIA\s+)?(GeForce\s+)?").unwrap());

pub fn meminfo(clave: &str) -> i64 {
    let t = std::fs::read_to_string(proc().join("meminfo")).unwrap_or_default();
    t.lines()
        .find_map(|l| l.strip_prefix(clave)?.strip_prefix(':'))
        .and_then(|r| r.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

/// Una gráfica de las que ve lspci: fabricante (nvidia, amd, intel, otra) y su nombre comercial.
#[derive(Debug, Clone, PartialEq)]
pub struct Pci {
    pub marca: &'static str,
    pub nombre: String,
}

pub fn graficas_de(lspci: &str) -> Vec<Pci> {
    let mut salida = Vec::new();
    for linea in lspci.lines().filter(|l| LSPCI_GRAFICA.is_match(l)) {
        let Some(ids) = LSPCI_IDS.captures(linea) else {
            continue;
        };
        let marca = match &ids[1] {
            "10de" => "nvidia",
            "1002" => "amd",
            "8086" => "intel",
            _ => "otra",
        };
        let antes = &linea[..ids.get(0).map_or(0, |m| m.start())];
        let texto = antes.split_once(": ").map_or(antes, |(_, t)| t);
        let nombre = CORCHETES
            .captures_iter(texto)
            .last()
            .and_then(|c| c.get(1))
            .map(|m| m.as_str())
            .filter(|n| !matches!(*n, "AMD/ATI" | "AMD"))
            .unwrap_or(texto);
        salida.push(Pci {
            marca,
            nombre: nombre.trim().to_string(),
        });
    }
    salida
}

pub fn graficas_lspci() -> Vec<Pci> {
    graficas_de(&correr_bien(&["lspci", "-nn"]).unwrap_or_default())
}

#[derive(Debug, Clone)]
pub struct Nvidia {
    pub nombre: String,
    pub total_mb: i64,
    pub libre_mb: i64,
    /// Su capacidad CUDA (8.6…), si el driver la sabe.
    pub cc: Option<f64>,
}

/// `int(float(x))` de Python.
fn mb(t: &str) -> Option<i64> {
    t.trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .map(|x| x as i64)
}

/// La NVIDIA con más memoria, si el driver de NVIDIA contesta: nombre, VRAM total y libre, y su CUDA.
pub fn nvidia_smi() -> Option<Nvidia> {
    let formato = "--format=csv,noheader,nounits";
    let t = correr_bien(&["nvidia-smi", "--query-gpu=name,memory.total,memory.free", formato])?;
    let mut gpus: Vec<Nvidia> = t
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split(',').map(str::trim).collect();
            Some(Nvidia {
                nombre: p[0].to_string(),
                total_mb: mb(p.get(1)?)?,
                libre_mb: mb(p.get(2)?)?,
                cc: None,
            })
        })
        .collect();
    if gpus.is_empty() {
        return None;
    }
    // La capacidad CUDA va aparte: los drivers viejos no conocen el campo y fallaría todo.
    let capas = correr_bien(&["nvidia-smi", "--query-gpu=compute_cap", formato]).unwrap_or_default();
    for (g, c) in gpus.iter_mut().zip(capas.lines()) {
        g.cc = c.trim().parse().ok();
    }
    // Si empatan, la primera.
    gpus.into_iter()
        .reduce(|a, b| if b.total_mb > a.total_mb { b } else { a })
}

/// La AMD con más VRAM (total y libre en MB), de /sys/class/drm/card*/device/mem_info_vram_*.
pub fn amd_sysfs() -> Option<(i64, i64)> {
    let numero = |p: &Path| -> Option<i64> { std::fs::read_to_string(p).ok()?.trim().parse().ok() };
    let mut tarjetas: Vec<PathBuf> = std::fs::read_dir(drm())
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    tarjetas.sort();
    let mut mejor: Option<(i64, i64)> = None;
    for t in tarjetas {
        let nombre = t.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let es_tarjeta = nombre
            .strip_prefix("card")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        let d = t.join("device");
        let de_amd = || std::fs::read_to_string(d.join("vendor")).is_ok_and(|x| x.trim() == "0x1002");
        if !es_tarjeta || !de_amd() {
            continue;
        }
        let Some(total) = numero(&d.join("mem_info_vram_total")) else {
            continue;
        };
        let usado = d.join("mem_info_vram_used");
        let usado = if usado.exists() {
            match numero(&usado) {
                Some(u) => u,
                None => continue,
            }
        } else {
            0
        };
        let (total, usado) = (total / 1048576, usado / 1048576);
        if mejor.is_none_or(|m| total > m.0) {
            mejor = Some((total, (total - usado).max(0)));
        }
    }
    mejor
}

/// El nombre de una NVIDIA sin la marca: «NVIDIA GeForce RTX 3080» → «RTX 3080».
pub fn corto(nombre: &str) -> String {
    let r = MARCA_NVIDIA.replace(nombre, "").trim().to_string();
    if r.is_empty() { nombre.to_string() } else { r }
}

#[derive(Debug, Clone)]
pub struct Gpu {
    /// «nvidia», «amd», «integrada» o «ninguna».
    pub tipo: &'static str,
    pub nombre: String,
    pub vram_gb: f64,
    pub libre_gb: f64,
    pub cc: Option<f64>,
    pub driver: bool,
    pub de_entrada: bool,
}

#[derive(Debug, Clone)]
pub struct Maquina {
    pub gpu: Gpu,
    pub ram_gb: f64,
    pub ram_libre_gb: f64,
}

impl Maquina {
    pub fn medir() -> Self {
        let pci = graficas_lspci();
        let mut gpu = Gpu {
            tipo: "ninguna",
            nombre: String::new(),
            vram_gb: 0.0,
            libre_gb: 0.0,
            cc: None,
            driver: true,
            de_entrada: false,
        };
        let de = |marca: &str| pci.iter().find(|g| g.marca == marca).map(|g| g.nombre.clone());
        let nv = nvidia_smi();
        // Con menos de 2 GB es la de un procesador (APU): comparte la RAM.
        let amd = if nv.is_some() { None } else { amd_sysfs() }.filter(|a| a.0 >= 2048);
        if let Some(nv) = nv {
            gpu.tipo = "nvidia";
            gpu.nombre = corto(&nv.nombre);
            gpu.vram_gb = nv.total_mb as f64 / 1024.0;
            gpu.libre_gb = nv.libre_mb as f64 / 1024.0;
            gpu.cc = nv.cc;
        } else if let Some((total, libre)) = amd {
            gpu.tipo = "amd";
            gpu.nombre = de("amd").unwrap_or_else(|| "AMD".into());
            gpu.vram_gb = total as f64 / 1024.0;
            gpu.libre_gb = libre as f64 / 1024.0;
        } else if let Some(nombre) = de("nvidia") {
            // Hay NVIDIA pero su driver no contesta (nouveau o sin instalar): no se sabe su VRAM.
            gpu.tipo = "nvidia";
            gpu.nombre = corto(&nombre);
            gpu.driver = false;
        } else if let Some(g) = pci.first() {
            gpu.tipo = "integrada";
            gpu.nombre = g.nombre.clone();
        }
        gpu.de_entrada = gpu.vram_gb >= 1.0
            && pci
                .iter()
                .any(|g| g.marca == gpu.tipo && DE_ENTRADA.is_match(&g.nombre));
        Self {
            gpu,
            ram_gb: meminfo("MemTotal") as f64 / 1048576.0,
            ram_libre_gb: meminfo("MemAvailable") as f64 / 1048576.0,
        }
    }

    pub fn json(&self) -> J {
        let g = &self.gpu;
        obj([
            (
                "gpu",
                obj([
                    ("tipo", v(g.tipo)),
                    ("nombre", v(g.nombre.clone())),
                    ("vram_gb", v(g.vram_gb)),
                    ("libre_gb", v(g.libre_gb)),
                    ("cc", v(g.cc)),
                    ("driver", v(g.driver)),
                    ("de_entrada", v(g.de_entrada)),
                ]),
            ),
            ("ram_gb", v(self.ram_gb)),
            ("ram_libre_gb", v(self.ram_libre_gb)),
        ])
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_de_lspci() {
        let g = graficas_de(
            "01:00.0 VGA compatible controller [0300]: NVIDIA Corporation GA102 [GeForce RTX 3080] [10de:2216] (rev a1)\n\
             00:1f.3 Audio device [0403]: Intel Corporation Algo [8086:7ad0]\n\
             03:00.0 Display controller [0380]: Advanced Micro Devices, Inc. [AMD/ATI] [1002:73df]\n",
        );
        assert_eq!(g.len(), 2);
        assert_eq!((g[0].marca, &*g[0].nombre), ("nvidia", "GeForce RTX 3080"));
        assert_eq!(
            (g[1].marca, &*g[1].nombre),
            ("amd", "Advanced Micro Devices, Inc. [AMD/ATI]")
        );
    }

    #[test]
    fn nombre_corto() {
        assert_eq!(corto("NVIDIA GeForce RTX 3080"), "RTX 3080");
        assert_eq!(corto("Quadro P400"), "Quadro P400");
        assert_eq!(corto("NVIDIA "), "NVIDIA ");
    }

    #[test]
    fn de_entrada_no_confunde_la_rx_5500() {
        assert!(DE_ENTRADA.is_match("Radeon 540/540X/550/550X / RX 540X/550/550X"));
        assert!(DE_ENTRADA.is_match("GeForce GT 1030"));
        assert!(!DE_ENTRADA.is_match("Radeon RX 5500/5500M / Pro 5500M"));
    }
}

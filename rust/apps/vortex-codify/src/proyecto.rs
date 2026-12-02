//! La carpeta abierta (el árbol del explorador), leer y guardar archivos, y lo que Codify recuerda entre
//! sesiones (carpetas recientes, tamaño de letra, guías terminadas).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Carpetas que no se muestran: pesan mucho y nadie las edita a mano.
const IGNORADAS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
    ".cache",
    ".idea",
    ".mypy_cache",
    ".pytest_cache",
    "dist",
    "build",
    ".gradle",
    "zig-cache",
    ".zig-cache",
];

/// Lo más que se muestra en el árbol (una carpeta como `/` no debe trabar la ventana).
pub const MAXIMO_ARBOL: usize = 5000;

/// Una fila del explorador: el árbol ya aplanado, en el orden en que se dibuja.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Entrada {
    pub ruta: String,
    pub nombre: String,
    pub carpeta: bool,
    /// 0 = dentro de la carpeta abierta.
    pub nivel: usize,
}

/// El árbol de `raiz`: carpetas primero, luego archivos, en orden alfabético sin distinguir mayúsculas.
/// Los archivos ocultos se muestran (`.gitignore` es útil), las carpetas ocultas no.
pub fn arbol(raiz: &Path) -> Vec<Entrada> {
    let mut v = Vec::new();
    recorrer(raiz, 0, &mut v);
    v
}

fn recorrer(dir: &Path, nivel: usize, v: &mut Vec<Entrada>) {
    let Ok(lectura) = std::fs::read_dir(dir) else {
        return;
    };
    let mut hijos: Vec<(bool, String, PathBuf)> = lectura
        .filter_map(Result::ok)
        .filter_map(|e| {
            let nombre = e.file_name().to_string_lossy().into_owned();
            let ruta = e.path();
            // `metadata` sigue los enlaces: un enlace a carpeta se ve como carpeta.
            let carpeta = std::fs::metadata(&ruta).is_ok_and(|m| m.is_dir());
            if carpeta && (IGNORADAS.contains(&nombre.as_str()) || nombre.starts_with('.')) {
                return None;
            }
            Some((carpeta, nombre, ruta))
        })
        .collect();
    hijos.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
    });
    for (carpeta, nombre, ruta) in hijos {
        if v.len() >= MAXIMO_ARBOL {
            return;
        }
        v.push(Entrada {
            ruta: ruta.to_string_lossy().into_owned(),
            nombre,
            carpeta,
            nivel,
        });
        // Sin seguir enlaces de carpetas hacia arriba (un enlace a `..` daría vueltas para siempre).
        if carpeta && !std::fs::symlink_metadata(&ruta).is_ok_and(|m| m.file_type().is_symlink()) {
            recorrer(&ruta, nivel + 1, v);
        }
    }
}

/// Lo más grande que se abre en el editor (un archivo de 200 MB trabaría la ventana).
pub const MAXIMO_ARCHIVO: u64 = 8 * 1024 * 1024;

/// Lee un archivo de texto para el editor, con un mensaje claro si no se puede.
pub fn leer(ruta: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(ruta).map_err(|e| format!("No pude abrir {}: {e}", ruta.display()))?;
    if meta.len() > MAXIMO_ARCHIVO {
        return Err(format!(
            "{} pesa {} MB: es muy grande para el editor.",
            ruta.display(),
            meta.len() / (1024 * 1024)
        ));
    }
    let bytes = std::fs::read(ruta).map_err(|e| format!("No pude leer {}: {e}", ruta.display()))?;
    if bytes.iter().take(8000).any(|&b| b == 0) {
        return Err(format!(
            "{} no es de texto (es un archivo binario).",
            ruta.display()
        ));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Guarda sin dejar el archivo a medias: escribe uno temporal al lado y lo pone en su lugar.
pub fn guardar(ruta: &Path, texto: &str) -> Result<(), String> {
    let carpeta = ruta.parent().unwrap_or(Path::new("."));
    let nombre = ruta
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporal = carpeta.join(format!(".{nombre}.codify-{}", std::process::id()));
    let resultado = std::fs::write(&temporal, texto).and_then(|_| {
        // Se conservan los permisos del original (un script ejecutable sigue siéndolo).
        if let Ok(m) = std::fs::metadata(ruta) {
            let _ = std::fs::set_permissions(&temporal, m.permissions());
        }
        std::fs::rename(&temporal, ruta)
    });
    resultado.map_err(|e| {
        let _ = std::fs::remove_file(&temporal);
        format!("No pude guardar {}: {e}", ruta.display())
    })
}

/// Crea un archivo nuevo (vacío o con `contenido`); no pisa uno que ya exista.
pub fn crear_archivo(ruta: &Path, contenido: &str) -> Result<(), String> {
    if ruta.exists() {
        return Err(format!("Ya existe «{}».", nombre(ruta)));
    }
    if let Some(p) = ruta.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("No pude crear la carpeta: {e}"))?;
    }
    std::fs::write(ruta, contenido).map_err(|e| format!("No pude crear «{}»: {e}", nombre(ruta)))
}

pub fn crear_carpeta(ruta: &Path) -> Result<(), String> {
    if ruta.exists() {
        return Err(format!("Ya existe «{}».", nombre(ruta)));
    }
    std::fs::create_dir_all(ruta).map_err(|e| format!("No pude crear «{}»: {e}", nombre(ruta)))
}

pub fn renombrar(de: &Path, a: &Path) -> Result<(), String> {
    if a.exists() {
        return Err(format!("Ya existe «{}».", nombre(a)));
    }
    std::fs::rename(de, a).map_err(|e| format!("No pude renombrar «{}»: {e}", nombre(de)))
}

/// Manda a la papelera (con `gio trash`, que sigue la norma de freedesktop): nunca se borra de golpe.
pub fn a_la_papelera(ruta: &Path) -> Result<(), String> {
    let ok = std::process::Command::new("gio")
        .arg("trash")
        .arg(ruta)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err(format!("No pude mandar «{}» a la papelera.", nombre(ruta)))
    }
}

fn nombre(ruta: &Path) -> String {
    ruta.file_name().map_or_else(
        || ruta.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Lo que Codify recuerda entre sesiones (`~/.config/vortex-codify/estado.json`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Recuerdos {
    pub recientes: Vec<String>,
    pub tamano_letra: u32,
    pub guias_hechas: Vec<String>,
    /// Lo último que había en el lienzo de bloques (el JSON del árbol).
    pub bloques: String,
}

impl Default for Recuerdos {
    fn default() -> Self {
        Recuerdos {
            recientes: Vec::new(),
            tamano_letra: 15,
            guias_hechas: Vec::new(),
            bloques: String::new(),
        }
    }
}

pub fn archivo_recuerdos() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("vortex-codify").join("estado.json")
}

impl Recuerdos {
    pub fn cargar(archivo: &Path) -> Self {
        std::fs::read_to_string(archivo)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn guardar(&self, archivo: &Path) {
        if let Some(p) = archivo.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = guardar(archivo, &t);
        }
    }

    /// Pone la carpeta hasta arriba de las recientes (máximo 10, sin repetir).
    pub fn abrir_carpeta(&mut self, carpeta: &str) {
        self.recientes.retain(|c| c != carpeta);
        self.recientes.insert(0, carpeta.to_string());
        self.recientes.truncate(10);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("codify-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn arbol_ordenado_y_sin_basura() {
        let d = carpeta("arbol");
        std::fs::create_dir_all(d.join("src/util")).unwrap();
        std::fs::create_dir_all(d.join("target/debug")).unwrap();
        std::fs::create_dir_all(d.join(".git")).unwrap();
        std::fs::write(d.join("src/util/b.rs"), "").unwrap();
        std::fs::write(d.join("src/a.rs"), "").unwrap();
        std::fs::write(d.join("Zeta.md"), "").unwrap();
        std::fs::write(d.join("alfa.vx"), "").unwrap();
        std::fs::write(d.join(".gitignore"), "").unwrap();
        let a = arbol(&d);
        let vista: Vec<String> = a
            .iter()
            .map(|e| format!("{}{}", "  ".repeat(e.nivel), e.nombre))
            .collect();
        assert_eq!(
            vista,
            [
                "src",
                "  util",
                "    b.rs",
                "  a.rs",
                ".gitignore",
                "alfa.vx",
                "Zeta.md"
            ]
        );
        assert!(a[0].carpeta && !a[3].carpeta);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn guardar_y_leer() {
        let d = carpeta("guardar");
        let f = d.join("hola.vx");
        guardar(&f, "muestra(1)\n").unwrap();
        assert_eq!(leer(&f).unwrap(), "muestra(1)\n");
        guardar(&f, "muestra(2)\n").unwrap();
        assert_eq!(leer(&f).unwrap(), "muestra(2)\n");
        // No quedan temporales.
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        std::fs::write(d.join("bin"), [0u8, 1, 2, 3]).unwrap();
        assert!(leer(&d.join("bin")).unwrap_err().contains("binario"));
        assert!(crear_archivo(&f, "").unwrap_err().contains("Ya existe"));
        crear_archivo(&d.join("nueva/otra.py"), "print(1)").unwrap();
        assert!(d.join("nueva/otra.py").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn recuerdos_recientes() {
        let d = carpeta("recuerdos");
        let f = d.join("estado.json");
        let mut r = Recuerdos::cargar(&f);
        assert_eq!(r.tamano_letra, 15);
        for i in 0..12 {
            r.abrir_carpeta(&format!("/c{i}"));
        }
        r.abrir_carpeta("/c5");
        assert_eq!(r.recientes.len(), 10);
        assert_eq!(r.recientes[0], "/c5");
        r.guardar(&f);
        assert_eq!(Recuerdos::cargar(&f), r);
        let _ = std::fs::remove_dir_all(&d);
    }
}

//! Dónde está cada cosa: las carpetas de la persona, el catálogo, la paleta y el estado; y los programas instalados.

use super::archivos::normalizar;
use super::{Resultado, app};
use regex::{Captures, Regex};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::Duration;
use vortex_core::json::J;

/// Donde suele haber programas aunque no estén en el PATH del shell.
const MAS_CARPETAS: [&str; 11] = [
    "~/.local/bin",
    "~/.nix-profile/bin",
    "~/.cargo/bin",
    "/run/current-system/sw/bin",
    "/etc/profiles/per-user/{user}/bin",
    "/var/lib/flatpak/exports/bin",
    "~/.local/share/flatpak/exports/bin",
    "/usr/local/bin",
    "/usr/bin",
    "/bin",
    "/snap/bin",
];

static VARIABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{([A-Z_]+)\}|\$([A-Z_]+)").unwrap());
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)\.(\d+)(?:\.(\d+))?").unwrap());

type Version = (u64, u64, u64);
/// La versión que dijo cada programa con sus argumentos.
type Versiones = HashMap<(PathBuf, Vec<String>), Option<Version>>;

pub struct Contexto {
    pub home: PathBuf,
    pub config: PathBuf,
    pub datos: PathBuf,
    cache: PathBuf,
    estado: PathBuf,
    /// La carpeta de trabajo: paleta, estado y plantillas a medio pintar.
    pub trabajo: PathBuf,
    pub paleta: PathBuf,
    pub archivo_estado: PathBuf,
    pub ajustes: PathBuf,
    pub de_fabrica: PathBuf,
    pub tuyas: PathBuf,
    pub matugen: OsString,
    pub carpetas_datos: Vec<PathBuf>,
    pub carpetas_config: Vec<PathBuf>,
    path: OsString,
    versiones: RefCell<Versiones>,
}

fn var(nombre: &str) -> Option<OsString> {
    std::env::var_os(nombre).filter(|x| !x.is_empty())
}

fn absoluta(nombre: &str) -> Option<PathBuf> {
    var(nombre).map(PathBuf::from).filter(|p| p.is_absolute())
}

fn lista_de(nombre: &str, defecto: &str) -> Vec<PathBuf> {
    let t = var(nombre).unwrap_or_else(|| defecto.into());
    std::env::split_paths(&t).filter(|p| p.is_absolute()).collect()
}

/// El PATH más las carpetas de siempre, sin repetidas. SERPANTINUM_APPTHEME_BIN_DIRS cambia esas (las pruebas las
/// dejan vacías, para no ver los programas de verdad).
fn path_completo(home: &Path) -> OsString {
    let usuario = std::env::var("USER").unwrap_or_default();
    let mut dirs: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    match std::env::var_os("SERPANTINUM_APPTHEME_BIN_DIRS") {
        Some(otras) => dirs.extend(std::env::split_paths(&otras)),
        None => dirs.extend(MAS_CARPETAS.iter().map(|d| {
            let d = d.replace("{user}", &usuario);
            match d.strip_prefix("~/") {
                Some(r) => home.join(r),
                None => d.into(),
            }
        })),
    }
    let mut unicas: Vec<PathBuf> = Vec::new();
    for d in dirs {
        if !d.as_os_str().is_empty() && !unicas.contains(&d) {
            unicas.push(d);
        }
    }
    std::env::join_paths(unicas).unwrap_or_default()
}

fn version_de(t: &str) -> Option<Version> {
    let c = VERSION.captures(t)?;
    let n = |i: usize| c.get(i).map_or(Some(0), |m| m.as_str().parse().ok());
    Some((n(1)?, n(2)?, n(3)?))
}

impl Contexto {
    pub fn nuevo(src: &Path) -> Self {
        let home = vortex_core::rutas::home();
        let xdg = |nombre: &str, defecto: &str| absoluta(nombre).unwrap_or_else(|| home.join(defecto));
        let config = xdg("XDG_CONFIG_HOME", ".config");
        let estado = xdg("XDG_STATE_HOME", ".local/state");
        let trabajo = absoluta("QS_STATE_DIR")
            .unwrap_or_else(|| estado.join("serpantinum"))
            .join("matugen");
        let de_fabrica = var("SERPANTINUM_APPTHEME_BUILTIN").map_or_else(
            || {
                let src = std::fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
                src.join("assets/matugen/apps")
            },
            PathBuf::from,
        );
        Self {
            datos: xdg("XDG_DATA_HOME", ".local/share"),
            cache: xdg("XDG_CACHE_HOME", ".cache"),
            paleta: trabajo.join("palette.json"),
            archivo_estado: trabajo.join("apps-state.json"),
            trabajo,
            ajustes: absoluta("QS_SETTINGS").unwrap_or_else(|| config.join("serpantinum/settings.json")),
            de_fabrica,
            tuyas: config.join("serpantinum/matugen/apps"),
            matugen: std::env::var_os("SERPANTINUM_MATUGEN").unwrap_or_else(|| "matugen".into()),
            carpetas_datos: lista_de("XDG_DATA_DIRS", "/usr/local/share:/usr/share"),
            carpetas_config: lista_de("XDG_CONFIG_DIRS", "/etc/xdg"),
            path: path_completo(&home),
            versiones: RefCell::default(),
            config,
            estado,
            home,
        }
    }

    /// La ruta con «~/» si está en la carpeta personal.
    pub fn con_tilde(&self, ruta: &Path) -> String {
        match ruta.strip_prefix(&self.home) {
            Ok(r) if r.as_os_str().is_empty() => "~/.".into(),
            Ok(r) => format!("~/{}", r.to_string_lossy()),
            Err(_) => ruta.to_string_lossy().into_owned(),
        }
    }

    fn variable(&self, nombre: &str, modo: &str) -> Option<String> {
        let t = |p: &Path| p.to_string_lossy().into_owned();
        Some(match nombre {
            "XDG_CONFIG_HOME" => t(&self.config),
            "XDG_DATA_HOME" => t(&self.datos),
            "XDG_CACHE_HOME" => t(&self.cache),
            "XDG_STATE_HOME" => t(&self.estado),
            "HOME" => t(&self.home),
            "TILDE_CONFIG_HOME" => self.con_tilde(&self.config),
            "TILDE_DATA_HOME" => self.con_tilde(&self.datos),
            "TILDE_CACHE_HOME" => self.con_tilde(&self.cache),
            "MODE" => modo.into(),
            _ => return None,
        })
    }

    /// Cambia $VARIABLES y «~» de un texto de app.json.
    pub fn expandir(&self, texto: &str, modo: &str) -> Resultado<String> {
        let mut desconocida = None;
        let s = VARIABLE.replace_all(texto, |c: &Captures| {
            let nombre = c.get(1).or_else(|| c.get(2)).map_or("", |m| m.as_str());
            self.variable(nombre, modo).unwrap_or_else(|| {
                desconocida.get_or_insert_with(|| nombre.to_string());
                String::new()
            })
        });
        if let Some(n) = desconocida {
            return app(format!("unknown variable ${n}"));
        }
        if s == "~" || s.starts_with("~/") {
            return Ok(format!("{}{}", self.home.to_string_lossy(), &s[1..]));
        }
        Ok(s.into_owned())
    }

    /// Lo mismo con un valor de app.json, que tiene que ser texto.
    pub fn expandir_j(&self, j: &J, modo: &str) -> Resultado<String> {
        match j.texto() {
            Some(t) => self.expandir(t, modo),
            None => app("expected a string"),
        }
    }

    pub fn ruta(&self, j: &J, modo: &str) -> Resultado<PathBuf> {
        let s = self.expandir_j(j, modo)?;
        if !s.starts_with('/') {
            return app(format!(
                "path must be absolute: {}",
                j.texto().unwrap_or_default()
            ));
        }
        Ok(normalizar(Path::new(&s)))
    }

    pub fn path(&self) -> &OsString {
        &self.path
    }

    pub fn cual(&self, programa: &str) -> Option<PathBuf> {
        vortex_core::procesos::cual_en(programa, &self.path)
    }

    /// Corre un programa sin mostrar nada: si salió bien, lo que escribió.
    pub fn callado(&self, orden: &[&str]) -> Option<String> {
        let mut c = Command::new(self.cual(orden[0])?);
        c.args(&orden[1..]);
        let o = vortex_core::procesos::correr(&mut c, Duration::from_secs(10))?;
        o.status
            .success()
            .then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
    }

    fn version_sirve(&self, pide: &J) -> bool {
        let texto = |k: &str| pide.get(k).and_then(J::texto).filter(|x| !x.is_empty());
        let Some(programa) = self.cual(texto("bin").unwrap_or_default()) else {
            return false;
        };
        let args: Vec<String> = match pide.get("args") {
            Some(a) => super::archivos::textos(Some(a)),
            None => vec!["--version".into()],
        };
        let version = *self
            .versiones
            .borrow_mut()
            .entry((programa.clone(), args.clone()))
            .or_insert_with(|| {
                let mut c = Command::new(&programa);
                c.args(&args).stdin(Stdio::inherit());
                let o = vortex_core::procesos::correr(&mut c, Duration::from_secs(5))?;
                let t = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
                version_de(&(t(&o.stdout) + &t(&o.stderr)))
            });
        let Some(version) = version else {
            return pide.get("unknown").is_some_and(J::verdad);
        };
        let limite = |k: &str| texto(k).and_then(version_de);
        !(limite("min").is_some_and(|m| version < m) || limite("below").is_some_and(|b| version >= b))
    }

    /// Si se cumple un «when» o un «detect»: la versión que pide y alguno de sus programas, flatpaks o rutas.
    pub fn se_cumple(&self, condicion: Option<&J>, modo: &str) -> Resultado<bool> {
        let Some(c) = condicion.filter(|c| c.verdad()) else {
            return Ok(true);
        };
        if c.get("version").is_some_and(|x| !self.version_sirve(x)) {
            return Ok(false);
        }
        let lista = |k: &str| c.get(k).and_then(J::lista).unwrap_or_default();
        let (programas, flatpaks, rutas) = (lista("bin"), lista("flatpak"), lista("path"));
        if programas.is_empty() && flatpaks.is_empty() && rutas.is_empty() {
            return Ok(true);
        }
        if programas
            .iter()
            .filter_map(J::texto)
            .any(|p| self.cual(p).is_some())
        {
            return Ok(true);
        }
        let bases = [
            PathBuf::from("/var/lib/flatpak/app"),
            self.datos.join("flatpak/app"),
        ];
        if flatpaks
            .iter()
            .filter_map(J::texto)
            .any(|f| bases.iter().any(|b| b.join(f).is_dir()))
        {
            return Ok(true);
        }
        for r in rutas {
            if self.ruta(r, modo)?.exists() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// El «when» de una plantilla o integración (si está mal escrito, no se cumple).
    pub fn activa(&self, spec: &J, modo: &str) -> bool {
        self.se_cumple(spec.get("when"), modo).unwrap_or(false)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn versiones() {
        assert_eq!(version_de("foot version: 1.20.2 +pgo"), Some((1, 20, 2)));
        assert_eq!(version_de("v3.4"), Some((3, 4, 0)));
        assert_eq!(version_de("nada"), None);
    }
}

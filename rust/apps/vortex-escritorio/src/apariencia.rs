//! La apariencia de Vortex Shell (modo oscuro, íconos, letras, colores de las apps GTK y de las de KDE) se
//! guarda al salir a otro escritorio y se repone al volver.
//!
//! Plasma (con su módulo gtkconfig) y GNOME reescriben `org.gnome.desktop.interface`, `gtk.css`,
//! `settings.ini` y `kdeglobals` con lo suyo, y en Hyprland nadie lo regresaba: después de probar el estilo
//! Mac, todo el sistema se quedaba en modo claro (Claude, Firefox, Nautilus y Dolphin incluidos).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Las claves de `org.gnome.desktop.interface` que tocan Plasma y GNOME.
const CLAVES: &[&str] = &[
    "color-scheme",
    "gtk-theme",
    "icon-theme",
    "cursor-theme",
    "cursor-size",
    "font-name",
    "document-font-name",
    "monospace-font-name",
    "accent-color",
];
const RUTA: &str = "/org/gnome/desktop/interface/";

/// Los archivos (dentro de `~/.config`) que reescribe Plasma al entrar.
const ARCHIVOS: &[&str] = &[
    "gtk-3.0/gtk.css",
    "gtk-3.0/settings.ini",
    "gtk-3.0/colors.css",
    "gtk-4.0/gtk.css",
    "gtk-4.0/settings.ini",
    "gtk-4.0/colors.css",
    "kdeglobals",
];

/// Marca de un archivo que no existía: al volver se borra (Plasma crea `colors.css`, por ejemplo).
const NO_HABIA: &str = ".no-habia";

fn carpeta(config: &Path) -> PathBuf {
    config.join("vortex/apariencia-vortex")
}

fn copia(a: &str) -> String {
    a.replace('/', "__")
}

/// Las claves como texto: una por línea, `clave=valor`, con el valor como lo da `dconf read` (vacío = sin
/// poner, o sea el de fábrica).
pub fn texto_claves(pares: &[(String, String)]) -> String {
    pares.iter().map(|(k, v)| format!("{k}={v}\n")).collect()
}

pub fn leer_claves(texto: &str) -> Vec<(String, String)> {
    texto
        .lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(k, _)| CLAVES.contains(k))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Guarda la apariencia de ahora. `leer` da el valor de una ruta de dconf (vacío si no está puesta).
/// El archivo `claves` va al final: si existe, la copia está completa.
pub fn guardar(config: &Path, leer: impl Fn(&str) -> String) -> io::Result<()> {
    let d = carpeta(config);
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d)?;
    for a in ARCHIVOS {
        let f = config.join(a);
        if f.is_file() {
            fs::copy(&f, d.join(copia(a)))?;
        } else {
            fs::write(d.join(copia(a) + NO_HABIA), "")?;
        }
    }
    let pares: Vec<(String, String)> = CLAVES
        .iter()
        .map(|k| (k.to_string(), leer(&format!("{RUTA}{k}")).trim().to_string()))
        .collect();
    fs::write(d.join("claves"), texto_claves(&pares))
}

/// Regresa lo guardado y borra la copia. `escribir` pone una ruta de dconf (`None`: la deja de fábrica).
/// Da `false` si no había nada guardado.
pub fn reponer(config: &Path, mut escribir: impl FnMut(&str, Option<&str>)) -> bool {
    let d = carpeta(config);
    let Ok(claves) = fs::read_to_string(d.join("claves")) else {
        return false;
    };
    for a in ARCHIVOS {
        let f = config.join(a);
        let guardado = d.join(copia(a));
        if guardado.is_file() {
            if let Some(p) = f.parent() {
                let _ = fs::create_dir_all(p);
            }
            let _ = fs::read(&guardado).and_then(|t| vortex_core::config::escribir_seguro(&f, t));
        } else if d.join(copia(a) + NO_HABIA).exists() {
            let _ = fs::remove_file(&f);
        }
    }
    for (k, v) in leer_claves(&claves) {
        escribir(&format!("{RUTA}{k}"), (!v.is_empty()).then_some(v.as_str()));
    }
    let _ = fs::remove_dir_all(&d);
    true
}

fn dconf(args: &[&str]) -> Option<String> {
    Command::new("dconf")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Al salir de Vortex Shell: guarda su apariencia.
pub fn al_salir_de_vortex(config: &Path) {
    let _ = guardar(config, |r| dconf(&["read", r]).unwrap_or_default());
}

/// Antes de arrancar Vortex Shell: le regresa su apariencia (si se guardó al salir).
pub fn al_volver_a_vortex(config: &Path) {
    reponer(config, |r, v| {
        let _ = match v {
            Some(v) => dconf(&["write", r, v]),
            None => dconf(&["reset", r]),
        };
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn plasma_deja_todo_claro_y_al_volver_se_regresa() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path();
        fs::create_dir_all(c.join("gtk-3.0")).unwrap();
        fs::create_dir_all(c.join("gtk-4.0")).unwrap();
        let css = "@import url(\"serpantinum.css\");\n";
        fs::write(c.join("gtk-3.0/gtk.css"), css).unwrap();
        fs::write(
            c.join("gtk-3.0/settings.ini"),
            "[Settings]\ngtk-application-prefer-dark-theme=true\n",
        )
        .unwrap();
        fs::write(c.join("kdeglobals"), "[General]\nColorScheme=noctalia\n").unwrap();

        guardar(c, |r| match r.rsplit('/').next() {
            Some("color-scheme") => "'prefer-dark'\n".into(),
            Some("icon-theme") => "'Adwaita'\n".into(),
            _ => String::new(),
        })
        .unwrap();

        // Lo que hace Plasma con el estilo Mac.
        fs::write(c.join("gtk-3.0/gtk.css"), format!("{css}@import 'colors.css';")).unwrap();
        fs::write(c.join("gtk-3.0/colors.css"), "@define-color x #ffffff;").unwrap();
        fs::write(
            c.join("gtk-3.0/settings.ini"),
            "[Settings]\ngtk-application-prefer-dark-theme=false\n",
        )
        .unwrap();
        fs::write(c.join("gtk-4.0/gtk.css"), "@import 'colors.css';").unwrap();
        fs::write(c.join("kdeglobals"), "[General]\nColorScheme=VortexBlanco\n").unwrap();

        let puestos = RefCell::new(Vec::new());
        assert!(reponer(c, |r, v| puestos
            .borrow_mut()
            .push((r.to_string(), v.map(str::to_string)))));

        assert_eq!(fs::read_to_string(c.join("gtk-3.0/gtk.css")).unwrap(), css);
        assert!(
            fs::read_to_string(c.join("gtk-3.0/settings.ini"))
                .unwrap()
                .contains("dark-theme=true")
        );
        assert_eq!(
            fs::read_to_string(c.join("kdeglobals")).unwrap(),
            "[General]\nColorScheme=noctalia\n"
        );
        // Lo que Plasma creó y no había, se va.
        assert!(!c.join("gtk-3.0/colors.css").exists());
        assert!(!c.join("gtk-4.0/gtk.css").exists());

        let puestos = puestos.into_inner();
        assert_eq!(puestos.len(), CLAVES.len());
        assert!(puestos.contains(&(format!("{RUTA}color-scheme"), Some("'prefer-dark'".into()))));
        assert!(puestos.contains(&(format!("{RUTA}icon-theme"), Some("'Adwaita'".into()))));
        assert!(puestos.contains(&(format!("{RUTA}accent-color"), None)));

        // Se repone una sola vez: la copia se borra.
        assert!(!carpeta(c).exists());
        assert!(!reponer(c, |_, _| panic!("no había nada guardado")));
    }

    #[test]
    fn solo_lee_claves_conocidas() {
        let t = texto_claves(&[
            ("color-scheme".into(), "'prefer-dark'".into()),
            ("icon-theme".into(), String::new()),
        ]);
        assert_eq!(t, "color-scheme='prefer-dark'\nicon-theme=\n");
        let mut leidas = leer_claves(&t);
        leidas.extend(leer_claves("otra=1\nsin igual\n"));
        assert_eq!(leidas.len(), 2);
    }
}

//! `vortex-sesiones` (4.0): sesiones de trabajo. Guarda las apps que tienes abiertas y en qué escritorio está cada una
//! con un nombre («Escuela», «Programar») y las vuelve a abrir, cada una en su escritorio, con un clic. No hay nada
//! corriendo: guardar y abrir son comandos de una vez. Cada sesión guardada sale en el lanzador como «Sesión: Escuela»
//! (un `.desktop`), y «Guardar sesión de trabajo» también está ahí.
//!
//! ```text
//! vortex-sesiones guardar [NOMBRE]   guarda lo que tienes abierto (sin NOMBRE, lo pregunta con una ventana)
//! vortex-sesiones abrir NOMBRE       abre sus apps, cada una en su escritorio (lo que ya está abierto no se repite)
//! vortex-sesiones lista              las sesiones guardadas
//! vortex-sesiones ver NOMBRE         qué apps tiene una sesión
//! vortex-sesiones borrar NOMBRE      la olvida
//! vortex-sesiones accion             pone las entradas del lanzador (lo corren el primer inicio y vortex actualizar)
//! ```
//!
//! Cada app se vuelve a abrir con su lanzador (`.desktop`) y, si no lo tiene, con el mismo comando con que estaba
//! abierta. Las terminales vuelven a su carpeta. Los juegos de Steam no se guardan (se abren desde Steam).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::Value;
use vortex_core::json::{J, dumps, obj, v};
use vortex_core::procesos::cual;

use crate::apps::{carpetas_apps, desktop_exacto, valor};
use crate::decir;
use crate::estilos::Rutas;
use crate::hypr::{self, Fallo, hyprctl};

const USO: &str = "uso: vortex-sesiones guardar [NOMBRE] | abrir NOMBRE | lista | ver NOMBRE | borrar NOMBRE";
const SIN_VENTANAS: &str = "No pude ver tus ventanas (¿Hyprland no está corriendo?).";

/// Una app de la sesión.
#[derive(Debug, Clone, PartialEq, Eq)]
struct App {
    clase: String,
    comando: String,
    /// Solo las terminales: la de su shell.
    carpeta: String,
    escritorio: i64,
}

fn es_terminal(clase: &str) -> bool {
    matches!(
        clase,
        "kitty"
            | "foot"
            | "footclient"
            | "Alacritty"
            | "alacritty"
            | "org.wezfurlong.wezterm"
            | "com.mitchellh.ghostty"
            | "ghostty"
    )
}

/// El nombre sin cosas raras (es parte del nombre del archivo).
fn limpiar_nombre(palabras: &[String]) -> String {
    let n: String = palabras
        .join(" ")
        .chars()
        .filter(|c| !matches!(c, '"' | '`' | '$' | '%'))
        .map(|c| if matches!(c, '/' | '\\') { '-' } else { c })
        .collect();
    let n = n.trim();
    n.strip_prefix('.').unwrap_or(n).chars().take(40).collect()
}

/// «Diseño Gráfico» → «diseno-grafico».
fn slug(nombre: &str) -> String {
    let mut s = String::new();
    for c in nombre.chars() {
        let c = match c {
            'á' | 'Á' => 'a',
            'é' | 'É' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'Ó' => 'o',
            'ú' | 'ü' | 'Ú' | 'Ü' => 'u',
            'ñ' | 'Ñ' => 'n',
            otro => otro.to_ascii_lowercase(),
        };
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.is_empty() && !s.ends_with('-') {
            s.push('-');
        }
    }
    s.trim_end_matches('-').to_string()
}

/// Un argumento entrecomillado para la shell, como el `printf %q` de bash.
fn entrecomillar(t: &str) -> String {
    if t.is_empty() {
        return "''".into();
    }
    let mut s = String::new();
    if t.chars().any(char::is_control) {
        s.push_str("$'");
        for c in t.chars() {
            match c {
                '\x07' => s.push_str("\\a"),
                '\x08' => s.push_str("\\b"),
                '\t' => s.push_str("\\t"),
                '\n' => s.push_str("\\n"),
                '\x0b' => s.push_str("\\v"),
                '\x0c' => s.push_str("\\f"),
                '\r' => s.push_str("\\r"),
                '\x1b' => s.push_str("\\E"),
                '\\' | '\'' => s.extend(['\\', c]),
                c if c.is_control() => {
                    let mut b = [0; 4];
                    for b in c.encode_utf8(&mut b).bytes() {
                        s.push_str(&format!("\\{b:03o}"));
                    }
                }
                c => s.push(c),
            }
        }
        s.push('\'');
        return s;
    }
    let mut antes = None;
    for c in t.chars() {
        let especial = " !\"$&'()*,;<>?[\\]^`{|}".contains(c)
            || (c == '#' && antes.is_none())
            || (c == '~' && matches!(antes, None | Some(':' | '=')));
        if especial {
            s.push('\\');
        }
        s.push(c);
        antes = Some(c);
    }
    s
}

/// Un texto de Lua, sin que nada de lo que tenga lo rompa.
fn lua_cadena(t: &str) -> String {
    let t = t.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ");
    format!("\"{t}\"")
}

/// El comando de un `.desktop`, sin los «%U».
fn sin_codigos(exec: &str) -> String {
    let mut s = String::new();
    let mut resto = exec;
    while let Some(i) = resto.find('%') {
        let (antes, desde) = resto.split_at(i);
        if desde[1..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            s.push_str(antes.strip_suffix(' ').unwrap_or(antes));
            resto = &desde[2..];
        } else {
            s.push_str(antes);
            s.push('%');
            resto = &desde[1..];
        }
    }
    s + resto
}

/// «1 app», «3 apps»; «1 app nueva», «3 apps nuevas».
fn apps_de(n: usize, adjetivo: &str) -> String {
    let s = if n == 1 { "" } else { "s" };
    if adjetivo.is_empty() {
        format!("{n} app{s}")
    } else {
        format!("{n} app{s} {adjetivo}{s}")
    }
}

/// Una app que no es terminal se abre una vez por escritorio; las terminales, una por carpeta.
fn sin_repetir(mut apps: Vec<App>) -> Vec<App> {
    fn clave(a: &App) -> (&str, i64, &str) {
        let carpeta = if es_terminal(&a.clase) { &a.carpeta } else { "" };
        (&a.clase, a.escritorio, carpeta)
    }
    apps.sort_by(|a, b| clave(a).cmp(&clave(b)));
    apps.dedup_by(|b, a| clave(a) == clave(b));
    apps.sort_by_key(|a| a.escritorio);
    apps
}

/// Para listar los archivos en el orden de un diccionario (como los da la shell), no en el de sus bytes.
fn orden(p: &Path) -> (String, PathBuf) {
    let n = p.file_name().unwrap_or_default().to_string_lossy();
    (slug(&n), p.to_path_buf())
}

fn archivos(carpeta: &Path, principio: &str, fin: &str) -> Vec<PathBuf> {
    let mut a: Vec<PathBuf> = fs::read_dir(carpeta)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n.starts_with(principio) && n.ends_with(fin) && !n.starts_with('.')
        })
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    a.sort_by_cached_key(|p| orden(p));
    a
}

struct Sesiones {
    datos: PathBuf,
    apps: PathBuf,
    /// Dónde buscar los lanzadores, en orden.
    lanzadores: Vec<PathBuf>,
    proc: PathBuf,
    pausa: Duration,
}

fn dec(t: &str) {
    eprintln!("{t}");
}

fn avisar(titulo: &str, cuerpo: &str) {
    if cual("notify-send").is_some() {
        let _ = Command::new("notify-send")
            .args(["-a", "Vortexine's OS", "-i", "view-restore", titulo, cuerpo])
            .stderr(Stdio::null())
            .status();
    }
}

/// Una sesión guardada: su JSON, si se entiende.
fn leer(archivo: &Path) -> Option<Value> {
    let j = fs::read(archivo)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .filter(|j| j["ventanas"].is_array());
    if j.is_none() {
        dec(&format!("vortex-sesiones: no se entiende {}", archivo.display()));
    }
    j
}

fn ventanas_de(j: &Value) -> Vec<App> {
    let texto = |w: &Value, k: &str| w[k].as_str().unwrap_or_default().to_string();
    j["ventanas"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|w| App {
            clase: texto(w, "clase"),
            comando: texto(w, "comando"),
            carpeta: texto(w, "carpeta"),
            escritorio: w["escritorio"].as_i64().unwrap_or(1),
        })
        .collect()
}

impl Sesiones {
    fn del_entorno() -> Self {
        let r = Rutas::del_entorno();
        let var = |n: &str| std::env::var(n).ok().filter(|x| !x.is_empty());
        Sesiones {
            datos: r.datos.join("vortex/sesiones"),
            apps: r.datos.join("applications"),
            lanzadores: carpetas_apps(&r),
            proc: var("VORTEX_PROC").unwrap_or_else(|| "/proc".into()).into(),
            pausa: var("VORTEX_SESIONES_PAUSA")
                .and_then(|p| p.parse().ok())
                .and_then(|s| Duration::try_from_secs_f64(s).ok())
                .unwrap_or(Duration::from_millis(400)),
        }
    }

    fn archivo(&self, nombre: &str) -> PathBuf {
        self.datos.join(format!("{nombre}.json"))
    }

    /// El comando del proceso (para lo que no tiene `.desktop`), con cada argumento bien entrecomillado.
    fn comando_de_pid(&self, pid: u32) -> Option<String> {
        let b = fs::read(self.proc.join(format!("{pid}/cmdline"))).ok()?;
        let b = b.strip_suffix(b"\0").unwrap_or(&b);
        (!b.is_empty()).then(|| {
            b.split(|c| *c == 0)
                .map(|a| entrecomillar(&String::from_utf8_lossy(a)) + " ")
                .collect()
        })
    }

    fn comando(&self, clase: &str, pid: u32) -> Option<String> {
        self.lanzadores
            .iter()
            .find_map(|d| desktop_exacto(clase, std::slice::from_ref(d)))
            .and_then(|d| fs::read_to_string(d).ok())
            .and_then(|t| valor(&t, "Exec"))
            .map(|e| sin_codigos(&e))
            .filter(|c| !c.is_empty())
            .or_else(|| self.comando_de_pid(pid))
    }

    /// La carpeta de una terminal: la de su shell (un proceso hijo), no la de la terminal misma. El primer hijo no
    /// siempre es la shell: el de kitty es «kitten», su ayudante (probado en la VM, 17/11).
    fn carpeta_de(&self, pid: u32) -> String {
        let mut hijos = String::new();
        for t in fs::read_dir(self.proc.join(format!("{pid}/task")))
            .into_iter()
            .flatten()
            .flatten()
        {
            hijos += &fs::read_to_string(t.path().join("children")).unwrap_or_default();
            hijos.push(' ');
        }
        let es_shell = |h: &&str| {
            let c = fs::read_to_string(self.proc.join(h).join("comm")).unwrap_or_default();
            let c = c.trim_end();
            matches!(
                c,
                "bash" | "zsh" | "fish" | "sh" | "dash" | "nu" | "elvish" | "xonsh" | "zellij"
            ) || c.starts_with("tmux")
        };
        let hijo = hijos
            .split_whitespace()
            .find(es_shell)
            .or_else(|| hijos.split_whitespace().next())
            .map_or_else(|| pid.to_string(), str::to_string);
        fs::read_link(self.proc.join(hijo).join("cwd"))
            .map(|c| c.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn guardar(&self, args: &[String]) -> i32 {
        let mut nombre = limpiar_nombre(args);
        if nombre.is_empty() {
            if cual("zenity").is_none() {
                dec("Dime el nombre: vortex-sesiones guardar «Escuela»");
                return 2;
            }
            let o = Command::new("zenity")
                .args([
                    "--entry",
                    "--title=Guardar sesión de trabajo",
                    "--text=Ponle un nombre a lo que tienes abierto (por ejemplo: Escuela, Programar):",
                ])
                .stderr(Stdio::null())
                .output();
            nombre = o
                .map(|o| limpiar_nombre(&[String::from_utf8_lossy(&o.stdout).into_owned()]))
                .unwrap_or_default();
            if nombre.is_empty() {
                return 0;
            }
        }
        let Ok(ventanas) = hypr::ventanas() else {
            dec(SIN_VENTANAS);
            return 1;
        };
        let apps = ventanas
            .into_iter()
            .filter(|w| w.mapeada && w.escritorio > 0 && !w.clase.is_empty())
            .filter(|w| !w.clase.starts_with("steam_app_") && w.clase != "steam_proton")
            .filter_map(|w| {
                Some(App {
                    comando: self.comando(&w.clase, w.pid)?,
                    carpeta: if es_terminal(&w.clase) {
                        self.carpeta_de(w.pid)
                    } else {
                        String::new()
                    },
                    clase: w.clase,
                    escritorio: w.escritorio,
                })
            })
            .collect();
        let apps = sin_repetir(apps);
        if apps.is_empty() {
            dec("No tienes apps abiertas que guardar.");
            return 1;
        }
        let hoy = Command::new("date")
            .arg("+%F")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        let lista = apps
            .iter()
            .map(|a| {
                obj([
                    ("clase", v(a.clase.as_str())),
                    ("comando", v(a.comando.as_str())),
                    ("carpeta", v(a.carpeta.as_str())),
                    ("escritorio", v(a.escritorio)),
                ])
            })
            .collect();
        let j = obj([
            ("nombre", v(nombre.as_str())),
            ("guardada", v(hoy)),
            ("ventanas", J::Lista(lista)),
        ]);
        let archivo = self.archivo(&nombre);
        let escrito = fs::create_dir_all(&self.datos)
            .and_then(|()| vortex_core::config::escribir_seguro(&archivo, dumps(&j, Some(2)) + "\n"));
        if let Err(e) = escrito {
            dec(&format!(
                "No pude guardar «{nombre}» en {}: {e}",
                archivo.display()
            ));
            return 1;
        }
        self.accion();
        let n = apps_de(apps.len(), "");
        decir(&format!("Guardé «{nombre}»: {n}.\n"));
        avisar(
            &format!("Sesión «{nombre}» guardada"),
            &format!("{n} y su escritorio. Ábrela cuando quieras desde el lanzador: «Sesión: {nombre}»."),
        );
        0
    }

    fn abrir(&self, args: &[String]) -> i32 {
        let nombre = limpiar_nombre(args);
        let archivo = self.archivo(&nombre);
        if nombre.is_empty() || !archivo.is_file() {
            dec(&format!(
                "No tengo una sesión llamada «{nombre}». Las que hay: vortex-sesiones lista"
            ));
            return 1;
        }
        let abiertas = match hypr::ventanas() {
            Ok(v) => v,
            Err(Fallo::NoResponde) => Vec::new(),
            Err(Fallo::NoSeEntiende) => {
                dec(SIN_VENTANAS);
                return 1;
            }
        };
        let (mut lanzadas, mut ya) = (0, 0);
        for a in leer(&archivo).map(|j| ventanas_de(&j)).unwrap_or_default() {
            if a.clase.is_empty() {
                continue;
            }
            let abierta = abiertas
                .iter()
                .find(|w| w.clase == a.clase && !w.direccion.is_empty())
                .filter(|_| !es_terminal(&a.clase));
            if let Some(w) = abierta {
                // Ya está abierta: no se repite; se pasa a su escritorio.
                hyprctl(&[
                    "dispatch",
                    &format!(
                        "hl.dsp.window.move({{ window = \"address:{}\", workspace = {}, follow = false }})",
                        w.direccion, a.escritorio
                    ),
                ]);
                ya += 1;
                continue;
            }
            let orden = entrecomillar(&linea_de(&a));
            hyprctl(&[
                "eval",
                &format!(
                    "hl.dispatch(hl.dsp.exec_cmd({}, {{ workspace = \"{}\" }}))",
                    lua_cadena(&format!("sh -c {orden}")),
                    a.escritorio
                ),
            ]);
            lanzadas += 1;
            std::thread::sleep(self.pausa);
        }
        let extra = match ya {
            0 => String::new(),
            1 => " (1 ya estaba abierta y la pasé a su escritorio)".into(),
            _ => format!(" ({ya} ya estaban abiertas y las pasé a su escritorio)"),
        };
        decir(&format!(
            "Abrí «{nombre}»: {}{extra}.\n",
            apps_de(lanzadas, "nueva")
        ));
        avisar(
            &format!("Sesión «{nombre}»"),
            &format!("Abriendo {} en sus escritorios{extra}.", apps_de(lanzadas, "")),
        );
        0
    }

    fn lista(&self) -> i32 {
        if !self.datos.is_dir() {
            decir("No tienes sesiones guardadas. Abre tus apps y corre: vortex-sesiones guardar «Escuela»\n");
            return 0;
        }
        for j in archivos(&self.datos, "", ".json").iter().filter_map(|f| leer(f)) {
            decir(&format!(
                "{}  ({}, guardada {})\n",
                j["nombre"].as_str().unwrap_or_default(),
                apps_de(ventanas_de(&j).len(), ""),
                j["guardada"].as_str().unwrap_or_default()
            ));
        }
        0
    }

    fn ver(&self, args: &[String]) -> i32 {
        let archivo = self.archivo(&limpiar_nombre(args));
        if !archivo.is_file() {
            dec("No existe esa sesión.");
            return 1;
        }
        let Some(j) = leer(&archivo) else { return 1 };
        for a in ventanas_de(&j) {
            let en = if a.carpeta.is_empty() {
                String::new()
            } else {
                format!(" en {}", a.carpeta)
            };
            decir(&format!("Escritorio {}: {}{en}\n", a.escritorio, a.clase));
        }
        0
    }

    fn borrar(&self, args: &[String]) -> i32 {
        let nombre = limpiar_nombre(args);
        let archivo = self.archivo(&nombre);
        if nombre.is_empty() || !archivo.is_file() {
            dec("No existe esa sesión.");
            return 1;
        }
        if let Err(e) = fs::remove_file(&archivo) {
            dec(&format!("No pude borrar {}: {e}", archivo.display()));
            return 1;
        }
        let _ = fs::remove_file(self.apps.join(format!("vortex-sesion-{}.desktop", slug(&nombre))));
        decir(&format!("Olvidé «{nombre}».\n"));
        0
    }

    /// Las entradas del lanzador: «Guardar sesión de trabajo» y una «Sesión: X» por cada guardada. Las de sesiones
    /// borradas se quitan.
    fn accion(&self) -> i32 {
        let bin = cual("vortex-sesiones").unwrap_or_else(|| "/usr/local/bin/vortex-sesiones".into());
        let bin = bin.display();
        let _ = fs::create_dir_all(&self.apps);
        let guardar = self.apps.join("vortex-sesion-guardar.desktop");
        let poner = |archivo: &Path, texto: String| {
            if let Err(e) = fs::write(archivo, texto) {
                dec(&format!("vortex-sesiones: {}: {e}", archivo.display()));
            }
        };
        poner(
            &guardar,
            format!(
                "[Desktop Entry]
Type=Application
Name=Guardar sesión de trabajo
Comment=Guarda las apps que tienes abiertas y su escritorio, para abrirlas juntas después
Exec={bin} guardar
Icon=document-save
Categories=Utility;
Keywords=sesion;trabajo;guardar;escritorios;apps;
"
            ),
        );
        for f in archivos(&self.apps, "vortex-sesion-", ".desktop") {
            let t = fs::read_to_string(&f).unwrap_or_default();
            let sesion = t.lines().find_map(|l| l.strip_prefix("X-Vortex-Sesion="));
            if f != guardar && sesion.is_some_and(|s| !self.archivo(s).is_file()) {
                let _ = fs::remove_file(&f);
            }
        }
        for j in archivos(&self.datos, "", ".json").iter().filter_map(|f| leer(f)) {
            let nombre = j["nombre"].as_str().unwrap_or_default();
            let (n, s) = (ventanas_de(&j).len(), slug(nombre));
            if s.is_empty() {
                continue;
            }
            poner(
                &self.apps.join(format!("vortex-sesion-{s}.desktop")),
                format!(
                    "[Desktop Entry]
Type=Application
Name=Sesión: {nombre}
Comment=Abre tus {n} apps de «{nombre}», cada una en su escritorio
Exec={bin} abrir \"{nombre}\"
Icon=view-restore
Categories=Utility;
Keywords=sesion;trabajo;{s};
X-Vortex-Sesion={nombre}
"
                ),
            );
        }
        0
    }
}

/// Lo que corre la shell para volver a abrir una app (las terminales, en su carpeta).
fn linea_de(a: &App) -> String {
    let linea = format!("exec {}", a.comando);
    if a.carpeta.is_empty() || !Path::new(&a.carpeta).is_dir() {
        return linea;
    }
    let carpeta = entrecomillar(&a.carpeta);
    match a.clase.as_str() {
        "kitty" => format!("{linea} --directory {carpeta}"),
        "foot" | "footclient" => format!("{linea} -D {carpeta}"),
        "Alacritty" | "alacritty" => format!("{linea} --working-directory {carpeta}"),
        _ => format!("cd {carpeta} && {linea}"),
    }
}

pub fn principal(args: &[String]) -> i32 {
    let s = Sesiones::del_entorno();
    let resto = args.get(1..).unwrap_or_default();
    match args.first().map_or("", String::as_str) {
        "guardar" => s.guardar(resto),
        "abrir" => s.abrir(resto),
        "lista" | "" => s.lista(),
        "ver" => s.ver(resto),
        "borrar" => s.borrar(resto),
        "accion" => s.accion(),
        _ => {
            dec(USO);
            2
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn nombre(t: &str) -> String {
        limpiar_nombre(&[t.to_string()])
    }

    #[test]
    fn nombres() {
        assert_eq!(nombre("  Escuela \"x\"  "), "Escuela x");
        assert_eq!(nombre("../../etc/passwd"), ".-..-etc-passwd");
        assert_eq!(nombre("a\\b/$c%`"), "a-b-c");
        assert_eq!(nombre(&"ñ".repeat(60)).chars().count(), 40);
        assert_eq!(limpiar_nombre(&["Mi".into(), "tarea".into()]), "Mi tarea");
        assert_eq!(slug("Diseño  Gráfico (2)"), "diseno-grafico-2");
        assert_eq!(slug("¡¿?!"), "");
    }

    /// Lo mismo que `printf %q` de bash, con todo el ASCII y combinaciones.
    #[test]
    fn entrecomilla_como_bash() {
        let mut casos: Vec<String> = (1u8..128).map(|b| format!("a{}b", b as char)).collect();
        casos.extend((1u8..128).map(|b| (b as char).to_string()));
        casos.extend(
            [
                "",
                "con espacio",
                "a=~b",
                "a:~b",
                "a~",
                "x#y",
                "it's\n\\",
                "\u{1}\x1b[0m",
                "--a=b,c",
            ]
            .map(String::from),
        );
        let o = Command::new("bash")
            .args(["-c", "printf '%q\\0' \"$@\"", "x"])
            .args(&casos)
            .output()
            .unwrap();
        let bash = String::from_utf8_lossy(&o.stdout).into_owned();
        for (caso, esperado) in casos.iter().zip(bash.split('\0')) {
            assert_eq!(entrecomillar(caso), esperado, "{caso:?}");
        }
    }

    #[test]
    fn exec_sin_codigos() {
        assert_eq!(sin_codigos("editor --nueva %U"), "editor --nueva");
        assert_eq!(sin_codigos("a %f -b=%i c %% 100%"), "a -b= c %% 100%");
        assert_eq!(sin_codigos("a %ñ"), "a %ñ");
    }

    #[test]
    fn no_repite_apps_pero_si_terminales_en_otra_carpeta() {
        let a = |clase: &str, carpeta: &str, escritorio| App {
            clase: clase.into(),
            comando: "x".into(),
            carpeta: carpeta.into(),
            escritorio,
        };
        let r = sin_repetir(vec![
            a("web", "", 2),
            a("kitty", "/b", 1),
            a("web", "", 2),
            a("web", "", 1),
            a("kitty", "/a", 1),
            a("kitty", "/a", 1),
        ]);
        assert_eq!(
            r,
            [
                a("kitty", "/a", 1),
                a("kitty", "/b", 1),
                a("web", "", 1),
                a("web", "", 2)
            ]
        );
    }

    #[test]
    fn lineas() {
        let a = |clase: &str| App {
            clase: clase.into(),
            comando: "t".into(),
            carpeta: "/".into(),
            escritorio: 1,
        };
        assert_eq!(linea_de(&a("foot")), "exec t -D /");
        assert_eq!(linea_de(&a("ghostty")), "cd / && exec t");
        assert_eq!(lua_cadena("a \"b\" \\ c\nd"), "\"a \\\"b\\\" \\\\ c d\"");
    }
}

//! `vortex-otaku`: «Modo otaku» de Vortexine's OS (un easter egg para un amigo de Mike).
//!
//! «on» baja 10 fondos de las quintillizas («Go-Toubun no Hanayome»), pone uno y le da un toque suave al shell (fuente
//! y bordes más redondeados); mientras está encendido, el selector de fondos (Super+Shift+W, o «elegir») muestra esos
//! 10. «off» devuelve el fondo, la carpeta de fondos y los ajustes de antes.
//!
//! Derechos de autor: este repo NO lleva imágenes del personaje. Los fondos se bajan al encender, de la API pública de
//! Wallhaven (solo SFW), a la carpeta «Fondos otaku» de tus imágenes, y se quedan al apagar («borrar» los quita). De
//! cada uno se guarda su URL en `fuentes.json`. Sin red usa un fondo ORIGINAL de Vortex (`config/fondos/otaku/`):
//! audífonos estilizados, sin el personaje. Tampoco lleva audio (Mike quitó el sonido, 10/11/2026).
//!
//! - Estado: `~/.config/vortex/otaku` (existe = encendido; lo lee la app de Ajustes).
//! - Antes: `~/.config/vortex/otaku-antes.json` (fondo y ajustes previos, para «off»; si «off» no puede devolver los
//!   ajustes, se queda ahí y otro «off» lo reintenta).

use std::fs::{self, File, TryLockError};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

use vortex_core::json::{J, cargar, dumps, obj, v};
use vortex_core::procesos::cual;
use vortex_core::rutas;
use vortex_escritorio::hypr::hyprctl;
use vortex_gestor::procesos::shell_qml_activo;

use crate::decir;

const AYUDA: &str = include_str!("otaku_ayuda.txt");
const SHELL_QML: &str = "/usr/share/serpantinum/src/quickshell/Shell.qml";
/// Wallhaven: búsqueda pública, solo SFW (purity=100) y categoría anime (categories=010).
const API: &str = "https://wallhaven.cc/api/v1/search?q=Go-Toubun%20no%20Hanayome&categories=010&purity=100&sorting=favorites&atleast=1920x1080";
const UA: &str = "vortex-otaku (Vortexine's OS; https://github.com/MikePianoXD777/vortex-os)";

/// El toque de personalización: algo suave y que no rompa nada (la fuente viene en el paquete del shell, así que
/// siempre está). Ajustes > Tema los vuelve a cambiar cuando quieras.
const TEMA_FUENTE: &str = "Google Sans Flex";
const TEMA_RADIO: i64 = 24;
/// Si antes no había fuente o bordes en los ajustes, se vuelve a lo que el shell usa por defecto (ThemeBackend.qml):
/// borrar la clave no le diría nada a un shell que ya está corriendo.
const TEMA_FUENTE_DEFECTO: &str = "Adwaita Mono";
const TEMA_RADIO_DEFECTO: i64 = 18;

fn aviso(t: &str) {
    eprintln!("vortex-otaku: {t}");
}

fn notificar(titulo: &str, cuerpo: &str) {
    if cual("notify-send").is_some() {
        let _ = Command::new("notify-send")
            .args(["-a", "Vortexine's OS", "-t", "4000", titulo, cuerpo])
            .status();
    }
}

fn leer_json(p: &Path) -> Option<J> {
    cargar(&fs::read_to_string(p).ok()?)
}

fn texto<'a>(j: &'a J, clave: &str) -> &'a str {
    j.get(clave).and_then(J::texto).unwrap_or_default()
}

/// La clave, o `null` si no está (o es `false`, como `//` de jq).
fn o_nulo(j: Option<&J>, clave: &str) -> J {
    j.and_then(|j| j.get(clave))
        .filter(|x| !matches!(x, J::V(serde_json::Value::Bool(false))))
        .cloned()
        .unwrap_or_else(|| v(()))
}

/// Escribe en un archivo aparte y lo pone en su lugar: nunca queda a medias.
fn escribir(p: &Path, contenido: &str) -> io::Result<()> {
    let mut tmp = p.as_os_str().to_owned();
    tmp.push(format!(".{}", std::process::id()));
    fs::write(&tmp, contenido)?;
    fs::rename(&tmp, p)
}

/// Los archivos de una carpeta (sin entrar a otras), en orden.
fn archivos(dir: &Path) -> Vec<PathBuf> {
    let mut l: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .collect();
    l.sort();
    l
}

fn nombre_de(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn no_vacio(p: &Path) -> bool {
    fs::metadata(p).is_ok_and(|m| m.len() > 0)
}

/// Una imagen de Wallhaven o de un subdominio suyo, con el punto de por medio (evilwallhaven.cc no vale): la respuesta
/// no puede mandarnos a otro servidor.
fn es_de_wallhaven(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|r| r.split_once('/'))
        .is_some_and(|(servidor, _)| {
            servidor == "wallhaven.cc"
                || servidor.strip_suffix(".wallhaven.cc").is_some_and(|s| {
                    s.split('.').all(|p| {
                        !p.is_empty()
                            && p.bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    })
                })
        })
}

/// `wallhaven-ID.jpg` o `.png`, y nada más.
fn nombre_wallhaven(n: &str) -> bool {
    n.strip_prefix("wallhaven-")
        .and_then(|r| r.strip_suffix(".jpg").or(r.strip_suffix(".png")))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// Del JSON de Wallhaven: id, página y archivo de las imágenes horizontales (jpg o png).
fn lista_wallhaven(j: &J) -> Vec<(String, String, String)> {
    let medida = |x: &J, clave: &str, falta: f64| match x.get(clave) {
        Some(J::V(n)) => n.as_f64().unwrap_or(falta),
        _ => falta,
    };
    j.get("data")
        .and_then(J::lista)
        .unwrap_or_default()
        .iter()
        .filter(|x| matches!(texto(x, "file_type"), "image/jpeg" | "image/png"))
        .filter(|x| es_de_wallhaven(texto(x, "path")))
        .filter(|x| {
            let alto = medida(x, "dimension_y", 1.0);
            medida(x, "dimension_x", 0.0) >= 1.5 * if alto == 0.0 { 1.0 } else { alto }
        })
        .map(|x| {
            let (id, url) = (texto(x, "id"), texto(x, "url"));
            let pagina = if url.is_empty() {
                format!("https://wallhaven.cc/w/{id}")
            } else {
                url.to_string()
            };
            (id.to_string(), pagina, texto(x, "path").to_string())
        })
        .collect()
}

fn curl(args: &[&str]) -> Command {
    let mut c = Command::new("curl");
    c.args(["-fsSL", "--proto", "=https", "--proto-redir", "=https"])
        .args(args)
        .stdin(Stdio::null());
    c
}

/// Un jpg o un png de verdad, no una página de error.
fn es_imagen(p: &Path) -> bool {
    let mut cab = [0; 4];
    fs::metadata(p).is_ok_and(|m| m.len() >= 50_000)
        && File::open(p).and_then(|mut f| f.read_exact(&mut cab)).is_ok()
        && (cab.starts_with(&[0xff, 0xd8, 0xff]) || cab == [0x89, 0x50, 0x4e, 0x47])
}

/// Los ajustes del shell, si son un objeto con un `theme` que se puede cambiar.
fn ajustes_validos(p: &Path) -> Option<J> {
    let j = leer_json(p).filter(|j| j.objeto().is_some())?;
    let tema = o_nulo(Some(&j), "theme");
    (tema.nulo() || tema.objeto().is_some()).then_some(j)
}

/// Cambia la fuente y los bordes, sin tocar lo demás del tema.
fn poner_tema(ajustes: &mut J, fuente: J, radio: J) {
    let mut tema = o_nulo(Some(ajustes), "theme");
    if tema.nulo() {
        tema = J::Obj(Vec::new());
    }
    tema.poner("fontFamily", fuente);
    tema.poner("borderRadius", radio);
    ajustes.poner("theme", tema);
}

/// Escribe en el mismo archivo (no con un renombrado): el shell vigila `settings.json` y, si se reemplaza por otro, deja
/// de enterarse de los cambios (el selector de fondos se quedaba con la carpeta vieja). Antes se escribe entero en un
/// temporal de al lado; si luego falla el de verdad (disco lleno), se intenta dejar el de antes y el temporal se queda.
fn guardar_ajustes(p: &Path, j: &J) -> io::Result<()> {
    let contenido = dumps(j, Some(2)) + "\n";
    let antes = fs::read(p)?;
    let tmp = p.with_file_name(format!(".settings_vortex_{}", std::process::id()));
    let escrito = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut f| f.write_all(contenido.as_bytes()).and_then(|()| f.sync_all()));
    if let Err(e) = escrito {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = fs::write(p, &contenido) {
        if fs::write(p, antes).is_ok() {
            let _ = fs::remove_file(&tmp);
        }
        return Err(e);
    }
    let _ = fs::remove_file(&tmp);
    Ok(())
}

/// Lo que ya se dijo o falta decir antes de salir con 1.
type Paso = Result<(), String>;

fn con<T>(r: io::Result<T>, que: &Path) -> Result<T, String> {
    r.map_err(|e| format!("no pude escribir {}: {e}", que.display()))
}

struct Otaku {
    /// El repo de Vortex (o su copia), donde está el fondo de respaldo.
    repo: PathBuf,
    conf: PathBuf,
    marca: PathBuf,
    antes: PathBuf,
    ajustes: PathBuf,
    cache_fondo: PathBuf,
    fondos: PathBuf,
    /// Fuera de Fondos, en su propia carpeta: así no salen en el selector en el modo normal (se usan eligiéndola en
    /// Ajustes > Tema > Carpeta de fondos), y no se borran al apagar.
    destino: PathBuf,
    cuantos: usize,
}

/// El lanzador dice de dónde cuelga (`VORTEX_DIR`). Copiado en /usr/local/bin, eso no es el repo: el instalador deja su
/// ruta en /etc/vortex-release.
fn repo() -> PathBuf {
    let var = |n: &str| std::env::var(n).ok().filter(|x| !x.is_empty());
    let dir = PathBuf::from(var("VORTEX_DIR").unwrap_or_else(|| "/usr/local".into()));
    if dir.join("install.sh").is_file() {
        return dir;
    }
    let release = var("VORTEX_RELEASE").unwrap_or_else(|| "/etc/vortex-release".into());
    fs::read_to_string(release)
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("VORTEX_REPO=\"")?.strip_suffix('"'))
        .map(PathBuf::from)
        .filter(|r| r.join("install.sh").is_file())
        .unwrap_or(dir)
}

impl Otaku {
    fn del_entorno() -> Self {
        let conf = rutas::config();
        let serpantinum = |p: PathBuf| p.with_file_name("serpantinum");
        let imagenes = Command::new("xdg-user-dir")
            .arg("PICTURES")
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim_end_matches('\n')))
            .unwrap_or_else(|| rutas::home().join("Pictures"));
        Otaku {
            repo: repo(),
            marca: conf.join("otaku"),
            antes: conf.join("otaku-antes.json"),
            ajustes: serpantinum(conf.clone()).join("settings.json"),
            cache_fondo: serpantinum(rutas::cache()).join("wallpaper"),
            conf,
            fondos: imagenes.join("Fondos"),
            destino: imagenes.join("Fondos otaku"),
            // Para pruebas.
            cuantos: std::env::var("VORTEX_OTAKU_CUANTOS")
                .ok()
                .and_then(|n| n.parse().ok())
                .unwrap_or(10),
        }
    }

    // --- El shell y Hyprland ---

    /// Monitores conectados (nombres de Hyprland); nada si Hyprland no responde.
    fn monitores(&self) -> Vec<String> {
        hyprctl(&["-j", "monitors"])
            .and_then(|t| cargar(&t))
            .and_then(|j| {
                let l = j.lista()?.iter().map(|m| texto(m, "name").to_string());
                Some(l.filter(|n| !n.is_empty()).collect())
            })
            .unwrap_or_default()
    }

    /// Pone un fondo en un monitor («all» = todos) con la IPC del shell. `false` si no responde.
    fn fondo_en(&self, monitor: &str, archivo: &str) -> bool {
        let fijo = std::env::var("VORTEX_SHELL_QML").ok().filter(|x| !x.is_empty());
        let uid = vortex_gestor::sis::euid();
        let qml = shell_qml_activo(Path::new("/proc"), uid, fijo.as_deref(), SHELL_QML);
        Command::new("quickshell")
            .args(["ipc", "-p", &qml, "call", "wallpaper", "setWallpaper"])
            .args([monitor, archivo, "fade"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// Pone cada fondo en su monitor. Bien si el shell respondió al menos una vez.
    fn poner<'a>(&self, l: impl IntoIterator<Item = (&'a str, &'a str)>) -> bool {
        l.into_iter()
            .fold(false, |bien, (m, a)| self.fondo_en(m, a) || bien)
    }

    fn fondo_en_todos(&self, archivo: &str) -> bool {
        let mut mons = self.monitores();
        if mons.is_empty() {
            mons.push("all".into());
        }
        self.poner(mons.iter().map(|m| (m.as_str(), archivo)))
    }

    /// Carpeta de fondos de Vortex (la de los ajustes del shell o la de Imágenes), como «vortex fondo».
    fn carpeta_fondos(&self) -> PathBuf {
        let mut dir = leer_json(&self.ajustes)
            .map(|j| texto(&j, "wallpaperDir").to_string())
            .unwrap_or_default();
        // Con el modo encendido la carpeta es la de los fondos otaku: la de verdad es la que había antes.
        if Path::new(&dir) == self.destino {
            dir = leer_json(&self.antes)
                .and_then(|j| Some(texto(j.get("tema")?, "wallpaperDir").to_string()))
                .unwrap_or_default();
        }
        if dir.is_empty() {
            self.fondos.clone()
        } else {
            dir.into()
        }
    }

    /// Lo mismo que «vortex fondo» sin argumentos: el de Vortex y, si no está, el primero de la carpeta.
    fn fondo_por_defecto(&self) -> bool {
        let dir = self.carpeta_fondos();
        let azul = dir.join("vortex-azul.jpg");
        let archivo = if azul.is_file() {
            Some(azul)
        } else {
            archivos(&dir).into_iter().find(|p| {
                let n = nombre_de(p).to_lowercase();
                [".jpg", ".png", ".webp"].iter().any(|x| n.ends_with(x))
            })
        };
        archivo.is_some_and(|a| self.fondo_en_todos(&a.to_string_lossy()))
    }

    /// Fondo actual de cada monitor. Lo guarda el shell en su caché.
    fn fondos_actuales(&self) -> Vec<(String, J)> {
        archivos(&self.cache_fondo)
            .iter()
            .filter_map(|f| {
                let n = nombre_de(f);
                let monitor = n.strip_prefix("current_")?;
                if monitor.is_empty()
                    || monitor.ends_with("_name")
                    || monitor.starts_with("wallpaper")
                    || monitor.starts_with("index")
                {
                    return None;
                }
                let t = fs::read_to_string(f).ok()?;
                let ruta = t.trim_end_matches('\n');
                (ruta.starts_with('/') && Path::new(ruta).is_file()).then(|| (monitor.to_string(), v(ruta)))
            })
            .collect()
    }

    // --- Los fondos ---

    fn fuentes(&self) -> PathBuf {
        self.destino.join("fuentes.json")
    }

    /// Los nombres que lista fuentes.json.
    fn listados(&self) -> Vec<String> {
        leer_json(&self.fuentes())
            .and_then(|j| {
                let l = j.get("fondos")?.lista()?.iter();
                Some(l.map(|f| texto(f, "archivo").to_string()).collect::<Vec<_>>())
            })
            .unwrap_or_default()
            .into_iter()
            .filter(|n| !n.is_empty())
            .collect()
    }

    fn escribir_fuentes(&self, fuente: &str, nota: &str, fondos: Vec<J>) -> bool {
        let j = obj([
            ("fuente", v(fuente)),
            ("aviso", v(nota)),
            ("fondos", J::Lista(fondos)),
        ]);
        fs::write(self.fuentes(), dumps(&j, Some(2)) + "\n").is_ok()
    }

    /// Baja los fondos de Wallhaven y escribe fuentes.json. Falla si no baja ninguno.
    fn descargar_wallhaven(&self) -> bool {
        let r = curl(&["--max-time", "25", "--retry", "1", "-A", UA, API])
            .stderr(Stdio::inherit())
            .output();
        let Some(j) = r
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| cargar(&String::from_utf8_lossy(&o.stdout)))
        else {
            return false;
        };
        let (mut fondos, mut fallos) = (Vec::new(), 0);
        for (id, pagina, imagen) in lista_wallhaven(&j) {
            if fondos.len() >= self.cuantos || fallos >= 3 {
                break;
            }
            let nombre = imagen.rsplit('/').next().unwrap_or_default();
            if !nombre_wallhaven(nombre) {
                continue;
            }
            let archivo = self.destino.join(nombre);
            if !no_vacio(&archivo) {
                let tmp = self.destino.join(format!(".{nombre}.parcial"));
                let bajo = curl(&["--max-time", "120", "--max-filesize", "30000000", "-A", UA, "-o"])
                    .arg(&tmp)
                    .arg(&imagen)
                    .status()
                    .is_ok_and(|s| s.success());
                if !(bajo && es_imagen(&tmp) && fs::rename(&tmp, &archivo).is_ok()) {
                    let _ = fs::remove_file(&tmp);
                    fallos += 1;
                    continue;
                }
            }
            fondos.push(obj([("archivo", v(nombre)), ("id", v(id)), ("url", v(pagina))]));
        }
        !fondos.is_empty()
            && self.escribir_fuentes(
                "Wallhaven (https://wallhaven.cc), búsqueda: Go-Toubun no Hanayome (las quintillizas), solo SFW",
                "Imágenes bajadas a tu equipo por el modo otaku; no forman parte de Vortexine’s OS y sus derechos son de sus autores. Se quedan al apagar el modo; «vortex otaku borrar» los quita.",
                fondos,
            )
    }

    /// Sin red: el fondo original de Vortex (jpg del repo; si falta, se genera al momento).
    fn poner_respaldo(&self) -> bool {
        let origen = self.repo.join("config/fondos/otaku/otaku-respaldo.jpg");
        let salida = self.destino.join("otaku-respaldo.jpg");
        let listo = if no_vacio(&origen) {
            fs::copy(&origen, &salida).is_ok()
        } else {
            Command::new("python3")
                .arg(self.repo.join("config/fondos/otaku/generar.py"))
                .arg("--salida")
                .arg(&salida)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        };
        listo
            && self.escribir_fuentes(
                "Fondo original de Vortexine’s OS, generado por código (config/fondos/otaku/generar.py)",
                "Sin imágenes de terceros ni del personaje.",
                vec![obj([
                    ("archivo", v("otaku-respaldo.jpg")),
                    ("id", v(())),
                    ("url", v(())),
                ])],
            )
    }

    /// Quita lo que dejó una pasada anterior y la fuentes.json nueva ya no lista. Solo toca lo que este comando crea
    /// (wallhaven-*.jpg|png y otaku-respaldo.jpg), nunca otros archivos de la carpeta.
    fn podar_sobras(&self) {
        let vigentes = self.listados();
        if vigentes.is_empty() {
            return;
        }
        for f in archivos(&self.destino) {
            let n = nombre_de(&f);
            let nuestro = n == "otaku-respaldo.jpg"
                || (n.starts_with("wallhaven-") && (n.ends_with(".jpg") || n.ends_with(".png")));
            if nuestro && !vigentes.contains(&n) {
                let _ = fs::remove_file(f);
            }
        }
    }

    fn borrar_parciales(&self) {
        for f in archivos(&self.destino) {
            let n = nombre_de(&f);
            if n.starts_with('.') && n.ends_with(".parcial") {
                let _ = fs::remove_file(f);
            }
        }
        // Solo si quedó vacía.
        let _ = fs::remove_dir(&self.destino);
    }

    /// Borra lo que bajó el modo otaku (solo los archivos de fuentes.json) y la carpeta si queda vacía.
    fn borrar_descargas(&self) {
        for n in self.listados() {
            let normal = n
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
            if normal {
                let _ = fs::remove_file(self.destino.join(n));
            }
        }
        let _ = fs::remove_file(self.fuentes());
        self.borrar_parciales();
    }

    fn imagenes(&self) -> Vec<String> {
        archivos(&self.destino)
            .iter()
            .filter(|p| {
                let n = nombre_de(p);
                !n.starts_with('.') && (n.ends_with(".jpg") || n.ends_with(".png"))
            })
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }

    // --- Lo de antes ---

    fn destino_j(&self) -> J {
        v(self.destino.to_string_lossy().into_owned())
    }

    fn fondos_j(&self) -> J {
        v(self.fondos.to_string_lossy().into_owned())
    }

    /// La huella del toque: la carpeta de los fondos otaku con la fuente y los bordes del modo, las tres a la vez. Unos
    /// ajustes así no son los del usuario: los dejó un «on» que se cortó o una versión vieja que no los devolvió.
    /// Elegir a mano la carpeta otaku en el modo normal no deja la huella completa, y se respeta.
    fn tiene_huella(&self, carpeta: &J, fuente: &J, radio: &J) -> bool {
        *carpeta == self.destino_j() && *fuente == v(TEMA_FUENTE) && *radio == v(TEMA_RADIO)
    }

    /// Unos «ajustes de antes», cambiados por los normales si traen la huella.
    fn limpio(&self, tema: J) -> J {
        let de = |clave: &str| o_nulo(Some(&tema), clave);
        if self.tiene_huella(&de("wallpaperDir"), &de("fontFamily"), &de("borderRadius")) {
            return obj([
                ("fontFamily", v(())),
                ("borderRadius", v(())),
                ("wallpaperDir", self.fondos_j()),
            ]);
        }
        tema
    }

    /// Guarda cómo estaba todo (fondo de cada monitor y los ajustes que se van a tocar). Si ya existe (una pasada
    /// anterior se cortó a medias), vale ese: es lo de antes de verdad. Si no se entiende, no sirve para volver.
    fn guardar_antes(&self) -> Paso {
        if self.antes.is_file() && leer_json(&self.antes).is_some_and(|j| j.objeto().is_some()) {
            return Ok(());
        }
        let tema = ajustes_validos(&self.ajustes).map_or_else(
            || v(()),
            |a| {
                self.limpio(obj([
                    ("fontFamily", o_nulo(a.get("theme"), "fontFamily")),
                    ("borderRadius", o_nulo(a.get("theme"), "borderRadius")),
                    ("wallpaperDir", o_nulo(Some(&a), "wallpaperDir")),
                ]))
            },
        );
        let j = obj([("fondos", J::Obj(self.fondos_actuales())), ("tema", tema)]);
        con(escribir(&self.antes, &(dumps(&j, Some(2)) + "\n")), &self.antes)
    }

    /// Los ajustes de antes, si se guardaron.
    fn tema_de_antes(&self) -> Option<J> {
        leer_json(&self.antes)?.get("tema").filter(|t| !t.nulo()).cloned()
    }

    fn aplicar_toque(&self) {
        if self.tema_de_antes().is_none() {
            return;
        }
        // La carpeta del selector de fondos (Super+Shift+W) pasa a la de los fondos otaku: ahí se elige entre ellos.
        let hecho = ajustes_validos(&self.ajustes).is_some_and(|mut a| {
            poner_tema(&mut a, v(TEMA_FUENTE), v(TEMA_RADIO));
            a.poner("wallpaperDir", self.destino_j());
            guardar_ajustes(&self.ajustes, &a).is_ok()
        });
        if !hecho {
            aviso("no pude cambiar los ajustes del shell; sigo sin ese toque");
        }
    }

    fn restaurar_ajustes(&self) -> bool {
        let (Some(tema), Some(mut a)) = (self.tema_de_antes(), ajustes_validos(&self.ajustes)) else {
            return true;
        };
        let tema = self.limpio(tema);
        let o = |clave: &str, defecto: J| match o_nulo(Some(&tema), clave) {
            x if x.nulo() => defecto,
            x => x,
        };
        poner_tema(
            &mut a,
            o("fontFamily", v(TEMA_FUENTE_DEFECTO)),
            o("borderRadius", v(TEMA_RADIO_DEFECTO)),
        );
        match tema.get("wallpaperDir") {
            Some(d) if d.nulo() => {
                a.quitar("wallpaperDir");
            }
            Some(d) => a.poner("wallpaperDir", d.clone()),
            None => {}
        }
        if guardar_ajustes(&self.ajustes, &a).is_err() {
            aviso(&format!(
                "no pude devolver los ajustes del shell a como estaban; los de antes quedan guardados en {}",
                self.antes.display()
            ));
            return false;
        }
        true
    }

    /// Con el modo apagado, los ajustes del shell que se quedaron con la huella del toque vuelven a los normales. Lo
    /// corren «off» y «vortex actualizar». `Ok(false)`: no había nada que reparar.
    fn reparar_restos(&self) -> io::Result<bool> {
        if self.marca.is_file() || self.antes.is_file() {
            return Ok(false);
        }
        let Some(mut a) = ajustes_validos(&self.ajustes) else {
            return Ok(false);
        };
        let tema = a.get("theme");
        let huella = self.tiene_huella(
            &o_nulo(Some(&a), "wallpaperDir"),
            &o_nulo(tema, "fontFamily"),
            &o_nulo(tema, "borderRadius"),
        );
        if huella {
            poner_tema(&mut a, v(TEMA_FUENTE_DEFECTO), v(TEMA_RADIO_DEFECTO));
            a.poner("wallpaperDir", self.fondos_j());
            guardar_ajustes(&self.ajustes, &a)?;
        }
        Ok(huella)
    }

    /// Devuelve el fondo de antes en cada monitor (o el de Vortex si no había). `false` si el shell no responde.
    fn restaurar_fondos(&self) -> bool {
        let previo: Vec<(String, String)> = leer_json(&self.antes)
            .and_then(|j| {
                let l = j.get("fondos")?.objeto()?.iter();
                Some(
                    l.filter_map(|(m, p)| Some((m.clone(), p.texto()?.to_string())))
                        .collect::<Vec<_>>(),
                )
            })
            .unwrap_or_default()
            .into_iter()
            .filter(|(m, p)| !m.is_empty() && Path::new(p).is_file())
            .collect();
        let Some((_, primero)) = previo.first() else {
            return self.fondo_por_defecto();
        };
        let mons = self.monitores();
        if mons.is_empty() {
            return self.poner(previo.iter().map(|(m, p)| (m.as_str(), p.as_str())));
        }
        self.poner(mons.iter().map(|m| {
            let suyo = previo.iter().find(|(n, _)| n == m).map_or(primero, |(_, p)| p);
            (m.as_str(), suyo.as_str())
        }))
    }

    // --- La marca ---

    fn escribir_marca(&self, fuente: &str, fondo: &str, desde: &str) -> Paso {
        let t = format!("fuente={fuente}\nfondo={fondo}\ndesde={desde}\n");
        con(escribir(&self.marca, &t), &self.marca)
    }

    fn leer_marca(&self, clave: &str) -> String {
        fs::read_to_string(&self.marca)
            .unwrap_or_default()
            .lines()
            .find_map(|l| l.strip_prefix(clave)?.strip_prefix('='))
            .unwrap_or_default()
            .to_string()
    }

    /// Un solo vortex-otaku a la vez (un doble clic en el interruptor no debe bajar dos veces). El candado va en
    /// /run/user (se borra solo); si no se puede, se sigue sin él. Dura lo que el valor que devuelve.
    fn un_solo_proceso(&self) -> Result<Option<File>, String> {
        con(fs::create_dir_all(&self.conf), &self.conf)?;
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|d| !d.is_empty())
            .map_or_else(|| self.conf.clone(), PathBuf::from);
        let Ok(f) = File::create(dir.join("vortex-otaku.lock")) else {
            return Ok(None);
        };
        match f.try_lock() {
            Err(TryLockError::WouldBlock) => {
                Err("otro vortex-otaku está trabajando; espera a que termine".into())
            }
            _ => Ok(Some(f)),
        }
    }

    // --- Las órdenes ---

    fn encender(&self) -> Paso {
        let _candado = self.un_solo_proceso()?;
        if self.marca.is_file() {
            decir(
                "El modo otaku ya está encendido (otro fondo: vortex otaku otro; apagarlo: vortex otaku off).\n",
            );
            return Ok(());
        }
        con(fs::create_dir_all(&self.destino), &self.destino)?;
        decir("Trayendo fondos de Wallhaven...\n");
        let mut fuente = "wallhaven";
        if !self.descargar_wallhaven() {
            if self.listados().iter().any(|n| n.starts_with("wallhaven-")) {
                // Sin red, pero ya había fondos de Wallhaven de otra vez (se guardan al apagar): se usan esos.
                aviso("no pude traer fondos nuevos de Wallhaven (¿sin red?); uso los que ya tenías");
            } else {
                fuente = "respaldo";
                aviso("no pude traer fondos de Wallhaven (¿sin red?); uso el fondo original de Vortex");
                if !self.poner_respaldo() {
                    self.borrar_parciales();
                    return Err("tampoco pude preparar el fondo de respaldo; no cambio nada".into());
                }
            }
        }
        self.podar_sobras();
        self.guardar_antes()?;
        self.aplicar_toque();
        let l = self.imagenes();
        if l.is_empty() {
            return Err(format!("no quedó ningún fondo en {}", self.destino.display()));
        }
        // Una al azar (la semilla de RandomState cambia en cada corrida).
        let elegido = &l[RandomState::new().hash_one(0) as usize % l.len()];
        // Los ajustes van primero: el fondo, al final, es lo que fija los colores (matugen).
        if !self.fondo_en_todos(elegido) {
            aviso(
                "el shell no responde; el fondo no se cambió. Con el escritorio abierto: vortex otaku otro",
            );
        }
        let ahora = SystemTime::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
        self.escribir_marca(fuente, elegido, &ahora.to_string())?;
        notificar(
            "Modo otaku activado",
            &format!(
                "Elige entre {} fondos con Super+Shift+W (o vortex otaku elegir). Para apagarlo: Ajustes > Tema, o vortex otaku off",
                l.len()
            ),
        );
        decir(&format!("Modo otaku encendido ({fuente}): {elegido}\n"));
        Ok(())
    }

    fn apagar(&self) -> Paso {
        let _candado = self.un_solo_proceso()?;
        if !self.marca.is_file() && !self.antes.is_file() {
            self.reparar(true);
            decir("El modo otaku ya está apagado.\n");
            return Ok(());
        }
        let anterior = leer_json(&self.antes)
            .and_then(|j| Some(j.get("fondos")?.objeto()?.first()?.1.texto()?.to_string()));
        let fondo_ok = self.restaurar_fondos();
        let ajustes_ok = self.restaurar_ajustes();
        // Los fondos otaku se quedan en su carpeta (para usarlos en el modo normal); «vortex otaku borrar» los quita.
        if !fondo_ok {
            aviso("no pude devolver el fondo (¿el shell no está abierto?)");
            if let Some(a) = anterior {
                aviso(&format!("con el escritorio abierto: vortex fondo '{a}'"));
            }
        }
        // Si los ajustes no volvieron, lo de antes se queda guardado (otro «off» lo reintenta, y un «on» nuevo lo
        // respeta); la marca sí se quita: el modo ya está apagado.
        let _ = fs::remove_file(&self.marca);
        if ajustes_ok {
            let _ = fs::remove_file(&self.antes);
            let _ = self.reparar_restos();
        }
        let destino = self.destino.display();
        decir(&if !ajustes_ok {
            format!(
                "Modo otaku apagado, pero los ajustes del shell no volvieron: lo de antes sigue en {} (reintenta con vortex otaku off).\n",
                self.antes.display()
            )
        } else if fondo_ok {
            notificar(
                "Modo otaku apagado",
                &format!(
                    "Tu fondo y tus ajustes volvieron como estaban. Los fondos otaku siguen en {destino}"
                ),
            );
            format!(
                "Modo otaku apagado: todo volvió a como estaba. Los fondos otaku se quedan en {destino}\n(para usarlos: Ajustes > Tema > Carpeta de fondos; para borrarlos: vortex otaku borrar)\n"
            )
        } else {
            "Modo otaku apagado: los ajustes volvieron, pero el fondo no se pudo cambiar.\n".into()
        });
        Ok(())
    }

    /// `reparar_restos`, diciendo lo que pasó.
    fn reparar(&self, avisar: bool) -> bool {
        match self.reparar_restos() {
            Ok(true) => decir(&format!(
                "Los ajustes del shell se habían quedado con los del modo otaku: volvieron a los normales (fondos de {}).\n",
                self.fondos.display()
            )),
            Ok(false) => {}
            Err(_) => {
                if avisar {
                    aviso("no pude devolver los ajustes del shell a los normales");
                }
                return false;
            }
        }
        true
    }

    fn encendido(&self) -> Paso {
        if self.marca.is_file() {
            return Ok(());
        }
        Err("el modo otaku está apagado (vortex otaku on)".into())
    }

    fn otro(&self) -> Paso {
        let _candado = self.un_solo_proceso()?;
        self.encendido()?;
        let (l, actual) = (self.imagenes(), self.leer_marca("fondo"));
        let siguiente = l
            .iter()
            .position(|f| *f == actual)
            .and_then(|i| l.get(i + 1))
            .or(l.first())
            .ok_or_else(|| format!("no hay fondos en {}", self.destino.display()))?;
        if !self.fondo_en_todos(siguiente) {
            return Err("el shell no responde; el fondo no se cambió".into());
        }
        let mut fuente = self.leer_marca("fuente");
        if fuente.is_empty() {
            fuente = "wallhaven".into();
        }
        self.escribir_marca(&fuente, siguiente, &self.leer_marca("desde"))?;
        decir(&format!("Fondo: {siguiente}\n"));
        Ok(())
    }

    /// Baja los fondos otaku sin encender el modo: para usarlos en el modo normal.
    fn bajar(&self) -> Paso {
        let _candado = self.un_solo_proceso()?;
        con(fs::create_dir_all(&self.destino), &self.destino)?;
        decir("Trayendo fondos de Wallhaven...\n");
        if !self.descargar_wallhaven() {
            return Err("no pude traer fondos de Wallhaven (¿sin red?)".into());
        }
        self.podar_sobras();
        decir(&format!(
            "Listo: {} fondos en {} (elige esa carpeta en Ajustes > Tema > Carpeta de fondos).\n",
            self.imagenes().len(),
            self.destino.display()
        ));
        Ok(())
    }

    /// Borra los fondos otaku bajados (solo con el modo apagado).
    fn borrar(&self) -> Paso {
        let _candado = self.un_solo_proceso()?;
        if self.marca.is_file() {
            return Err("el modo otaku está encendido: apágalo antes (vortex otaku off)".into());
        }
        self.borrar_descargas();
        decir(&format!(
            "Listo: borré los fondos otaku de {}.\n",
            self.destino.display()
        ));
        Ok(())
    }

    /// Abre el selector de fondos del shell, que con el modo encendido muestra los fondos otaku.
    fn elegir(&self) -> Paso {
        self.encendido()?;
        let abierto = Command::new("serpantinum")
            .args(["msg", "toggle", "wallpaper"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if abierto {
            return Ok(());
        }
        Err("no pude abrir el selector de fondos; ábrelo con Super+Shift+W".into())
    }

    fn estado(&self) {
        if !self.marca.is_file() {
            decir("Modo otaku: apagado\n");
            return;
        }
        let origen = if self.leer_marca("fuente") == "respaldo" {
            "fondo original de Vortex (no había red al encender)".into()
        } else {
            format!("Wallhaven (las páginas están en {})", self.fuentes().display())
        };
        decir(&format!(
            "Modo otaku: encendido\n  Fondo: {}\n  Origen: {origen}\n  Tu fondo y tus ajustes de antes: {}\n",
            self.leer_marca("fondo"),
            self.antes.display()
        ));
    }
}

pub fn principal(args: &[String]) -> i32 {
    let o = Otaku::del_entorno();
    let r = match args.first().map_or("ayuda", String::as_str) {
        "on" | "encender" => o.encender(),
        "off" | "apagar" => o.apagar(),
        "alternar" if o.marca.is_file() => o.apagar(),
        "alternar" => o.encender(),
        "estado" => {
            o.estado();
            Ok(())
        }
        "otro" | "siguiente" => o.otro(),
        "elegir" => o.elegir(),
        "borrar" => o.borrar(),
        "bajar" => o.bajar(),
        "reparar" => match o.un_solo_proceso() {
            Ok(_candado) => return i32::from(!o.reparar(false)),
            Err(e) => Err(e),
        },
        "ayuda" | "-h" | "--help" | "" => {
            decir(AYUDA);
            Ok(())
        }
        otra => {
            aviso(&format!("comando desconocido: {otra}"));
            decir(AYUDA);
            return 1;
        }
    };
    match r {
        Ok(()) => 0,
        Err(e) => {
            aviso(&e);
            1
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_wallhaven() {
        for bueno in [
            "https://wallhaven.cc/x.jpg",
            "https://w.wallhaven.cc/full/aa/x.jpg",
        ] {
            assert!(es_de_wallhaven(bueno), "{bueno}");
        }
        for malo in [
            "http://w.wallhaven.cc/x.jpg",
            "https://evilwallhaven.cc/x.jpg",
            "https://wallhaven.cc.evil.com/x.jpg",
            "https://.wallhaven.cc/x.jpg",
            "https://a@evil.com/.wallhaven.cc/x.jpg",
            "https://evil.com#.wallhaven.cc/x.jpg",
            "https://wallhaven.cc",
            "",
        ] {
            assert!(!es_de_wallhaven(malo), "{malo}");
        }
        assert!(nombre_wallhaven("wallhaven-ab12.png"));
        for malo in [
            "wallhaven-.jpg",
            "wallhaven-a.gif",
            "..%2fx.jpg",
            "wallhaven-a/b.jpg",
        ] {
            assert!(!nombre_wallhaven(malo), "{malo}");
        }
    }

    fn otaku(t: &Path) -> Otaku {
        fs::create_dir_all(t.join("vortex")).unwrap();
        Otaku {
            repo: t.into(),
            conf: t.join("vortex"),
            marca: t.join("vortex/otaku"),
            antes: t.join("vortex/otaku-antes.json"),
            ajustes: t.join("settings.json"),
            cache_fondo: t.join("cache"),
            fondos: t.join("Fondos"),
            destino: t.join("Fondos otaku"),
            cuantos: 5,
        }
    }

    /// Lo que se toca vuelve igual, letra por letra, y lo demás ni se mueve.
    #[test]
    fn devuelve_los_ajustes_exactos() {
        let t = tempfile::tempdir().unwrap();
        let o = otaku(t.path());
        for original in [
            r#"{"z": 1, "theme": {"b": [], "fontFamily": "Ñandú \"x\"", "borderRadius": 7.5, "a": null}, "wallpaperDir": "/mis fondos", "grande": 12345678901234567890123, "lista": [1, {"x": 2.0}]}"#,
            r#"{"wallpaperDir": "/x", "theme": {"borderRadius": 0, "fontFamily": ""}}"#,
            r#"{"theme": {"fontFamily": "Adwaita Mono", "borderRadius": 18}, "sin": "carpeta"}"#,
        ] {
            let original = dumps(&cargar(original).unwrap(), Some(2)) + "\n";
            fs::write(&o.ajustes, &original).unwrap();
            o.guardar_antes().unwrap();
            o.aplicar_toque();
            let puesto = leer_json(&o.ajustes).unwrap();
            assert_eq!(puesto.get("wallpaperDir"), Some(&o.destino_j()));
            // Un segundo «on» sobre uno cortado no pisa lo de antes.
            o.guardar_antes().unwrap();
            assert!(o.restaurar_ajustes());
            assert_eq!(fs::read_to_string(&o.ajustes).unwrap(), original);
            fs::remove_file(&o.antes).unwrap();
        }
    }

    #[test]
    fn un_antes_roto_se_vuelve_a_guardar() {
        let t = tempfile::tempdir().unwrap();
        let o = otaku(t.path());
        fs::write(&o.ajustes, r#"{"theme": {"borderRadius": 3}}"#).unwrap();
        fs::write(&o.antes, "{ a medias").unwrap();
        o.guardar_antes().unwrap();
        assert_eq!(o.tema_de_antes().unwrap().get("borderRadius"), Some(&v(3)));
    }

    #[test]
    fn si_no_se_puede_escribir_no_se_pierden_los_ajustes() {
        let t = tempfile::tempdir().unwrap();
        let o = otaku(t.path());
        fs::write(&o.ajustes, "{\"a\":1}").unwrap();
        // El temporal no se puede crear: su nombre ya es una carpeta (sirve también como root).
        fs::create_dir(t.path().join(format!(".settings_vortex_{}", std::process::id()))).unwrap();
        o.guardar_antes().unwrap();
        o.aplicar_toque();
        assert!(!o.restaurar_ajustes());
        assert_eq!(fs::read_to_string(&o.ajustes).unwrap(), "{\"a\":1}");
        assert!(o.antes.is_file());
    }
}

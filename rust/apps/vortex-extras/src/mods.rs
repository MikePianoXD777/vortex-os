//! `vortex mods` (1.10): mods de Minecraft desde el calendario (botones Modrinth y CurseForge) o desde la terminal.
//! Primero eliges a qué Minecraft van, porque cada launcher tiene sus instancias (Prism, TLauncher, MultiMC, la app de
//! Modrinth…) y cualquier otra carpeta se agrega a mano. Las órdenes están en `mods_ayuda.txt`.
//!
//! Modrinth tiene una API abierta, así que se busca e instala desde el panel. La de CurseForge pide una llave de
//! desarrollador: su botón abre la página y lo que bajes de ahí se pasa con «mover».
//!
//! Lo que se baja cae siempre dentro de la instancia (un nombre con `/`, `..` o vacío se rechaza) y solo se queda si su
//! SHA-512 es el que dice Modrinth.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, SystemTime};

use regex::Regex;
use vortex_core::json::{J, cargar, dumps, obj, v};
use vortex_core::procesos::cual;
use vortex_core::rutas;

use crate::decir;

const AYUDA: &str = include_str!("mods_ayuda.txt");
const AGENTE: &str = "MikePianoXD777/vortex-os (Vortexine's OS)";

fn aviso(t: &str) {
    eprintln!("vortex mods: {t}");
}

fn mostrar(j: &J) {
    decir(&(dumps(j, Some(2)) + "\n"));
}

// --- La API de Modrinth ------------------------------------------------------------------------------

/// Pide algo a la API. Si falla, el código de curl (que ya dijo por qué).
fn api(ruta: &str, enviar: Option<&str>) -> Result<J, i32> {
    let base = std::env::var("VORTEX_MODS_API")
        .ok()
        .filter(|a| !a.is_empty())
        .unwrap_or_else(|| "https://api.modrinth.com/v2".into());
    let mut c = Command::new("curl");
    c.args(["-fsS", "--max-time", "20", "-A", AGENTE]);
    if enviar.is_some() {
        c.args([
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "--data",
            "@-",
        ]);
    }
    c.arg(format!("{base}{ruta}")).stdout(Stdio::piped());
    c.stdin(if enviar.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut hijo = c.spawn().map_err(|e| {
        aviso(&format!("no pude correr curl: {e}"));
        127
    })?;
    if let (Some(mut e), Some(t)) = (hijo.stdin.take(), enviar) {
        let _ = e.write_all(t.as_bytes());
    }
    let o = hijo.wait_with_output().map_err(|_| 1)?;
    if !o.status.success() {
        return Err(o.status.code().unwrap_or(1));
    }
    cargar(&String::from_utf8_lossy(&o.stdout)).ok_or_else(|| {
        aviso("Modrinth contestó algo que no se entiende");
        5
    })
}

/// Un valor para una URL (como `@uri` de jq).
fn urlcod(t: &str) -> String {
    t.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `["a","b"]`, sin espacios.
fn lista_json(l: &[&str]) -> String {
    serde_json::to_string(l).unwrap_or_default()
}

fn texto<'a>(j: &'a J, clave: &str) -> &'a str {
    j.get(clave).and_then(J::texto).unwrap_or_default()
}

/// La clave tal cual, o `null` si no está.
fn campo(j: &J, clave: &str) -> J {
    j.get(clave).cloned().unwrap_or_else(|| v(()))
}

/// La clave, o un texto vacío si no está o es nula.
fn o_vacio(j: &J, clave: &str) -> J {
    j.get(clave)
        .filter(|x| !x.nulo())
        .cloned()
        .unwrap_or_else(|| v(""))
}

// --- Opciones ----------------------------------------------------------------------------------------

struct Opciones {
    version: String,
    loader: String,
    tipo: String,
    categorias: Vec<String>,
    resto: Vec<String>,
}

impl Opciones {
    fn leer(args: &[String]) -> Self {
        let mut o = Opciones {
            version: String::new(),
            loader: String::new(),
            tipo: "mod".into(),
            categorias: Vec::new(),
            resto: Vec::new(),
        };
        let mut args = args.iter();
        while let Some(a) = args.next() {
            let mut valor = || args.next().cloned().unwrap_or_default();
            match a.as_str() {
                "--categoria" => o.categorias.extend(Some(valor()).filter(|c| !c.is_empty())),
                "--version" => o.version = valor(),
                "--loader" => o.loader = valor(),
                "--tipo" => o.tipo = Some(valor()).filter(|t| !t.is_empty()).unwrap_or("mod".into()),
                _ => o.resto.push(a.clone()),
            }
        }
        o
    }

    fn resto(&self, i: usize) -> &str {
        self.resto.get(i).map_or("", String::as_str)
    }

    /// Carpeta dentro de la instancia según el tipo de proyecto.
    fn subcarpeta(&self) -> &'static str {
        match self.tipo.as_str() {
            "resourcepack" => "resourcepacks",
            "shader" => "shaderpacks",
            _ => "mods",
        }
    }
}

// --- Instancias --------------------------------------------------------------------------------------

struct Instancia {
    nombre: String,
    launcher: &'static str,
    ruta: String,
    version: String,
    loader: &'static str,
}

fn nombre_de(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Las carpetas de dentro (también las que son enlaces), menos las ocultas.
fn carpetas(raiz: &Path) -> Vec<PathBuf> {
    fs::read_dir(raiz)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && !nombre_de(p).starts_with('.'))
        .collect()
}

/// Versión y loader por el nombre de una versión instalada («fabric-loader-0.19.5-1.21.3», «1.21.1-forge-52.0.1»,
/// «neoforge-21.1.77», «1.21.4»…).
fn version_y_loader(instalada: &str) -> (String, &'static str) {
    // «1.21.3» suelto: no el «1.4» de dentro de un «21.4» ni de un «0.1.4»
    static MINECRAFT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:^|[^0-9.])(1\.[0-9]+(?:\.[0-9]+)?)").unwrap());
    static DOS_NUMEROS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]+\.[0-9]+").unwrap());
    let nombre = instalada.to_lowercase();
    let loader = ["fabric", "quilt", "neoforge", "forge"]
        .into_iter()
        .find(|l| nombre.contains(l))
        .unwrap_or("");
    let mut version = MINECRAFT
        .captures_iter(&nombre)
        .last()
        .map(|c| c[1].to_string())
        .unwrap_or_default();
    // NeoForge 21.1.x es la 1.21.1 (desde la 1.20.2 su número es el de Minecraft sin el «1.»)
    if version.is_empty() && loader == "neoforge" {
        let n = nombre.split_once("neoforge-").map_or(nombre.as_str(), |(_, r)| r);
        if let Some(m) = DOS_NUMEROS.find(n) {
            let m = m.as_str();
            version = format!("1.{}", m.strip_suffix(".0").unwrap_or(m));
        }
    }
    (version, loader)
}

/// Lo mismo, de una carpeta tipo .minecraft: la versión instalada más reciente de versions/.
fn adivinar_version(juego: &Path) -> (String, &'static str) {
    let ultima = fs::read_dir(juego.join("versions"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, nombre_de(&e.path()))))
        .max();
    version_y_loader(&ultima.map(|(_, n)| n).unwrap_or_default())
}

fn suelta(nombre: String, launcher: &'static str, ruta: &Path) -> Instancia {
    let (version, loader) = adivinar_version(ruta);
    Instancia {
        nombre,
        launcher,
        ruta: ruta.to_string_lossy().into_owned(),
        version,
        loader,
    }
}

/// Instancias con mmc-pack.json (Prism, MultiMC, PolyMC).
fn instancias_mmc(raiz: &Path, launcher: &'static str) -> Vec<Instancia> {
    let una = |dir: PathBuf| {
        let paquete = fs::read_to_string(dir.join("mmc-pack.json")).ok()?;
        let juego = ["minecraft", ".minecraft"]
            .iter()
            .map(|n| dir.join(n))
            .find(|j| j.is_dir())?;
        let nombre = fs::read(dir.join("instance.cfg")).ok().and_then(|b| {
            String::from_utf8_lossy(&b)
                .lines()
                .find_map(|l| l.strip_prefix("name=").map(str::to_string))
        });
        let paquete = cargar(&paquete);
        let partes = paquete
            .as_ref()
            .and_then(|p| p.get("components"))
            .and_then(J::lista)
            .unwrap_or_default();
        let hay = |uid: &str| partes.iter().any(|c| texto(c, "uid") == uid);
        Some(Instancia {
            nombre: nombre
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| nombre_de(&dir)),
            launcher,
            ruta: juego.to_string_lossy().into_owned(),
            version: partes
                .iter()
                .find(|c| texto(c, "uid") == "net.minecraft")
                .map(|c| texto(c, "version").to_string())
                .unwrap_or_default(),
            loader: [
                ("net.fabricmc.fabric-loader", "fabric"),
                ("org.quiltmc.quilt-loader", "quilt"),
                ("net.neoforged", "neoforge"),
                ("net.minecraftforge", "forge"),
            ]
            .iter()
            .find(|(uid, _)| hay(uid))
            .map_or("", |(_, l)| l),
        })
    };
    carpetas(raiz).into_iter().filter_map(una).collect()
}

fn datos() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map_or_else(|| rutas::home().join(".local/share"), PathBuf::from)
}

/// Las carpetas que agregaste a mano, una por línea.
fn archivo_carpetas() -> PathBuf {
    rutas::config().join("minecraft-carpetas")
}

fn cmd_instancias() -> i32 {
    let (home, datos) = (rutas::home(), datos());
    let flat = home.join(".var/app");
    let mut l = Vec::new();
    for (raiz, launcher) in [
        (datos.join("PrismLauncher/instances"), "Prism"),
        (
            flat.join("org.prismlauncher.PrismLauncher/data/PrismLauncher/instances"),
            "Prism",
        ),
        (datos.join("multimc/instances"), "MultiMC"),
        (datos.join("PolyMC/instances"), "PolyMC"),
    ] {
        l.extend(instancias_mmc(&raiz, launcher));
    }
    // La app de Modrinth guarda la versión en su base de datos: solo se ve el perfil
    for (raiz, launcher) in [
        (datos.join("ModrinthApp/profiles"), "Modrinth App"),
        (
            flat.join("com.modrinth.ModrinthApp/data/ModrinthApp/profiles"),
            "Modrinth App",
        ),
        (datos.join("ATLauncher/instances"), "ATLauncher"),
        (home.join("ATLauncher/instances"), "ATLauncher"),
    ] {
        l.extend(carpetas(&raiz).iter().map(|d| suelta(nombre_de(d), launcher, d)));
    }
    // El .minecraft de siempre: el launcher oficial y TLauncher usan esa misma carpeta
    let clasica = home.join(".minecraft");
    if clasica.is_dir() {
        let launcher = if home.join(".tlauncher").is_dir() {
            "TLauncher"
        } else {
            "Minecraft"
        };
        l.push(suelta(".minecraft".into(), launcher, &clasica));
    }
    // Las que agregaste a mano (otros launchers)
    for dir in fs::read_to_string(archivo_carpetas()).unwrap_or_default().lines() {
        let dir = Path::new(dir);
        if dir.is_dir() {
            l.push(suelta(nombre_de(dir), "Tuya", dir));
        }
    }
    l.sort_by(|a, b| a.ruta.cmp(&b.ruta));
    l.dedup_by(|b, a| a.ruta == b.ruta);
    l.sort_by(|a, b| {
        let clave = |i: &Instancia| (i.launcher == "Tuya", i.launcher, i.nombre.clone());
        clave(a).cmp(&clave(b))
    });
    let l = l
        .into_iter()
        .map(|i| {
            obj([
                ("nombre", v(i.nombre)),
                ("launcher", v(i.launcher)),
                ("ruta", v(i.ruta)),
                ("version", v(i.version)),
                ("loader", v(i.loader)),
            ])
        })
        .collect();
    mostrar(&J::Lista(l));
    0
}

/// Lo que escribió un programa que salió bien, sin el salto de línea final.
fn salida(programa: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(programa)
        .args(args)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    o.status.success().then(|| {
        String::from_utf8_lossy(&o.stdout)
            .trim_end_matches('\n')
            .to_string()
    })
}

fn cmd_agregar(args: &[String]) -> i32 {
    let mut dir = args.first().cloned().unwrap_or_default();
    if dir.is_empty() {
        if cual("zenity").is_none() {
            aviso("falta zenity para elegir la carpeta");
            return 1;
        }
        let elegida = salida(
            "zenity",
            &[
                "--file-selection",
                "--directory",
                "--title=La carpeta de tu Minecraft (la que tiene mods/)",
                &format!("--filename={}/", rutas::home().display()),
            ],
        );
        let Some(d) = elegida else { return 1 };
        dir = d;
    }
    let dir = salida("realpath", &["-m", "--", &dir]).unwrap_or(dir);
    if !Path::new(&dir).is_dir() {
        aviso(&format!("no existe la carpeta: {dir}"));
        return 1;
    }
    let archivo = archivo_carpetas();
    let mut lista = fs::read_to_string(&archivo).unwrap_or_default();
    if !lista.lines().any(|l| l == dir) {
        if !lista.is_empty() && !lista.ends_with('\n') {
            lista.push('\n');
        }
        lista += &format!("{dir}\n");
        if let Err(e) = guardar_lista(&archivo, &lista) {
            aviso(&format!("no pude guardar {}: {e}", archivo.display()));
            return 1;
        }
    }
    decir(&format!("{dir}\n"));
    0
}

fn guardar_lista(archivo: &Path, texto: &str) -> std::io::Result<()> {
    let nuevo = archivo.with_file_name("minecraft-carpetas.nuevo");
    fs::create_dir_all(archivo.parent().unwrap_or(Path::new(".")))?;
    fs::write(&nuevo, texto)?;
    fs::rename(nuevo, archivo)
}

fn cmd_quitar(args: &[String]) -> i32 {
    let Some(dir) = args.first().filter(|d| !d.is_empty()) else {
        aviso("falta la carpeta");
        return 1;
    };
    let archivo = archivo_carpetas();
    if !archivo.is_file() {
        return 0;
    }
    let quedan = fs::read_to_string(&archivo).map(|t| {
        t.lines()
            .filter(|l| l != dir)
            .map(|l| format!("{l}\n"))
            .collect::<String>()
    });
    match quedan.and_then(|t| guardar_lista(&archivo, &t)) {
        Ok(()) => 0,
        Err(e) => {
            aviso(&format!("no pude guardar {}: {e}", archivo.display()));
            1
        }
    }
}

// --- Modrinth ----------------------------------------------------------------------------------------

fn cmd_buscar(args: &[String]) -> i32 {
    let o = Opciones::leer(args);
    let texto = o.resto.join(" ");
    let mut facetas = vec![format!("project_type:{}", o.tipo)];
    facetas.extend(o.categorias.iter().map(|c| format!("categories:{c}")));
    if !o.version.is_empty() {
        facetas.push(format!("versions:{}", o.version));
    }
    if !o.loader.is_empty() && o.tipo == "mod" {
        facetas.push(format!("categories:{}", o.loader));
    }
    let facetas: Vec<String> = facetas.iter().map(|f| lista_json(&[f])).collect();
    let r = api(
        &format!(
            "/search?limit=30&index={}&query={}&facets={}",
            if texto.is_empty() {
                "downloads"
            } else {
                "relevance"
            },
            urlcod(&texto),
            urlcod(&format!("[{}]", facetas.join(",")))
        ),
        None,
    );
    let r = match r {
        Ok(r) => r,
        Err(codigo) => return codigo,
    };
    let Some(hits) = r.get("hits").and_then(J::lista) else {
        aviso("Modrinth contestó algo que no se entiende");
        return 5;
    };
    let l = hits
        .iter()
        .map(|h| {
            obj([
                ("id", campo(h, "project_id")),
                ("slug", campo(h, "slug")),
                ("titulo", campo(h, "title")),
                ("descripcion", campo(h, "description")),
                ("icono", o_vacio(h, "icon_url")),
                ("descargas", campo(h, "downloads")),
                ("autor", campo(h, "author")),
                ("tipo", campo(h, "project_type")),
            ])
        })
        .collect();
    mostrar(&J::Lista(l));
    0
}

/// Los filtros de la columna izquierda, como en la página de Modrinth: primero las categorías y luego
/// características, resolución y rendimiento. El ícono es el SVG de Modrinth (con «currentColor»).
fn cmd_categorias(args: &[String]) -> i32 {
    const ORDEN: [&str; 4] = ["categories", "features", "resolutions", "performance impact"];
    let o = Opciones::leer(args);
    let r = match api("/tag/category", None) {
        Ok(r) => r,
        Err(codigo) => return codigo,
    };
    let mut l: Vec<&J> = r
        .lista()
        .unwrap_or_default()
        .iter()
        .filter(|c| texto(c, "project_type") == o.tipo)
        .collect();
    l.sort_by_key(|c| {
        let grupo = texto(c, "header");
        let i = ORDEN.iter().position(|g| *g == grupo).unwrap_or(9);
        (i, texto(c, "name"))
    });
    let l = l
        .into_iter()
        .map(|c| {
            obj([
                ("nombre", campo(c, "name")),
                ("grupo", campo(c, "header")),
                ("icono", o_vacio(c, "icon")),
            ])
        })
        .collect();
    mostrar(&J::Lista(l));
    0
}

/// La versión estable más nueva que sirve para esa versión de Minecraft y ese loader (una beta solo si no hay
/// estable). `Ok(None)`: no hay ninguna.
fn version_compatible(proyecto: &str, o: &Opciones) -> Result<Option<J>, i32> {
    let mut consulta = Vec::new();
    if !o.version.is_empty() {
        consulta.push(format!("game_versions={}", urlcod(&lista_json(&[&o.version]))));
    }
    // Los paquetes de texturas y los shaders no dependen del loader
    if !o.loader.is_empty() && o.tipo == "mod" {
        consulta.push(format!("loaders={}", urlcod(&lista_json(&[&o.loader]))));
    }
    let ruta = format!("/project/{}/version?{}", urlcod(proyecto), consulta.join("&"));
    let r = api(&ruta, None)?;
    let l = r.lista().ok_or(5)?;
    let estable = l.iter().find(|x| texto(x, "version_type") == "release");
    Ok(estable.or(l.first()).cloned())
}

/// Un nombre de archivo que cae dentro de la carpeta donde se pone: ni rutas, ni «..», ni caracteres de control.
fn nombre_seguro(nombre: &str) -> bool {
    !matches!(nombre, "" | "." | "..") && !nombre.contains(|c: char| c == '/' || c.is_control())
}

/// La huella de un archivo con `sha512sum`, en hexadecimal.
fn sha512(archivo: &Path) -> Option<String> {
    let o = Command::new("sha512sum")
        .stdin(fs::File::open(archivo).ok()?)
        .output()
        .ok()?;
    let t = String::from_utf8_lossy(&o.stdout);
    let h = t.split_whitespace().next()?;
    (o.status.success() && h.len() == 128).then(|| h.to_string())
}

/// Baja el archivo a un `.parcial` y lo deja en su lugar solo si llegó entero.
fn bajar(url: &str, sha: &str, destino: &Path, nombre: &str) -> Result<(), String> {
    let parcial = destino.join(format!(".{nombre}.parcial"));
    // Un resto de antes (o un enlace a otra parte): se empieza de cero.
    let _ = fs::remove_file(&parcial);
    let bajo = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=http,https",
            "--max-time",
            "300",
            "-A",
            AGENTE,
            "-o",
        ])
        .arg(&parcial)
        .args(["--", url])
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let r = if !bajo {
        Err(format!("no se pudo bajar {nombre}"))
    } else if sha512(&parcial).is_none_or(|h| h != sha) {
        Err(format!("{nombre} llegó dañado (la huella no coincide)"))
    } else {
        fs::rename(&parcial, destino.join(nombre)).map_err(|e| format!("no se pudo guardar {nombre}: {e}"))
    };
    if r.is_err() {
        let _ = fs::remove_file(&parcial);
    }
    r
}

/// Baja un proyecto (y, si es mod, sus dependencias obligatorias) a CARPETA/mods (o resourcepacks…).
fn instalar_uno(proyecto: &str, destino: &Path, o: &Opciones, nivel: u8) -> Result<(), String> {
    let version = version_compatible(proyecto, o)
        .map_err(|_| "no se pudo consultar Modrinth".to_string())?
        .ok_or_else(|| {
            let con = if o.loader.is_empty() {
                String::new()
            } else {
                format!(" con {}", o.loader)
            };
            let para = if o.version.is_empty() {
                "esa versión"
            } else {
                &o.version
            };
            format!("no hay una versión de «{proyecto}» para {para}{con}")
        })?;
    let archivos = version.get("files").and_then(J::lista).unwrap_or_default();
    let archivo = archivos
        .iter()
        .find(|a| a.get("primary").is_some_and(J::verdad))
        .or(archivos.first());
    let nombre = archivo.map_or("", |a| texto(a, "filename"));
    let Some(archivo) = archivo.filter(|_| nombre_seguro(nombre)) else {
        return Err(format!("nombre de archivo raro: {nombre}"));
    };
    fs::create_dir_all(destino).map_err(|e| format!("no se pudo crear {}: {e}", destino.display()))?;
    if destino.join(nombre).is_file() {
        decir(&format!("ya estaba: {nombre}\n"));
    } else {
        let sha = archivo.get("hashes").map_or("", |h| texto(h, "sha512"));
        bajar(texto(archivo, "url"), sha, destino, nombre)?;
        decir(&format!("instalado: {nombre}\n"));
    }
    // Dependencias obligatorias (Fabric API y compañía), dos niveles hacia abajo para no dar vueltas
    if nivel < 2 {
        for d in version.get("dependencies").and_then(J::lista).unwrap_or_default() {
            let id = texto(d, "project_id");
            if texto(d, "dependency_type") == "required"
                && !id.is_empty()
                && let Err(e) = instalar_uno(id, destino, o, nivel + 1)
            {
                aviso(&e);
            }
        }
    }
    Ok(())
}

fn cmd_instalar(args: &[String]) -> i32 {
    let o = Opciones::leer(args);
    let (proyecto, carpeta) = (o.resto(0), o.resto(1));
    if proyecto.is_empty() || carpeta.is_empty() {
        aviso("uso: vortex mods instalar PROYECTO CARPETA [--version V] [--loader L] [--tipo T]");
        return 2;
    }
    if !Path::new(carpeta).is_dir() {
        aviso(&format!("no existe la carpeta: {carpeta}"));
        return 1;
    }
    match instalar_uno(proyecto, &Path::new(carpeta).join(o.subcarpeta()), &o, 0) {
        Ok(()) => 0,
        Err(e) => {
            aviso(&e);
            1
        }
    }
}

/// Los archivos de una carpeta (sin entrar a otras ni seguir enlaces) que terminan así.
fn archivos_con(dir: &Path, mayusculas_igual: bool) -> Vec<fs::DirEntry> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| {
            let mut n = e.file_name().to_string_lossy().into_owned();
            if mayusculas_igual {
                n = n.to_lowercase();
            }
            n.ends_with(".jar") || n.ends_with(".zip")
        })
        .collect()
}

/// Qué proyectos de Modrinth ya están en la instancia (por la huella de cada archivo).
fn cmd_instalados(args: &[String]) -> i32 {
    let o = Opciones::leer(args);
    let dir = PathBuf::from(format!("{}/{}", o.resto(0), o.subcarpeta()));
    let archivos: Vec<PathBuf> = archivos_con(&dir, false).iter().map(|e| e.path()).collect();
    if archivos.is_empty() {
        decir("[]\n");
        return 0;
    }
    let sumas = Command::new("sha1sum")
        .arg("--")
        .args(&archivos)
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    // Con un nombre raro, sha1sum pone una «\» delante de la huella.
    let huellas: Vec<&str> = sumas
        .lines()
        .filter_map(|l| l.trim_start_matches('\\').split(' ').next())
        .filter(|h| h.len() == 40)
        .collect();
    if huellas.is_empty() {
        decir("[]\n");
        return 0;
    }
    let pedido = format!("{{\"hashes\":{},\"algorithm\":\"sha1\"}}\n", lista_json(&huellas));
    match api("/version_files", Some(&pedido)) {
        Ok(r) => {
            let mut l: Vec<&str> = r
                .objeto()
                .unwrap_or_default()
                .iter()
                .map(|(_, x)| texto(x, "project_id"))
                .filter(|id| !id.is_empty())
                .collect();
            l.sort_unstable();
            l.dedup();
            mostrar(&J::Lista(l.into_iter().map(v).collect()));
            0
        }
        Err(codigo) => codigo,
    }
}

// --- CurseForge (a mano) -----------------------------------------------------------------------------

fn cmd_descargas() -> i32 {
    let dir =
        salida("xdg-user-dir", &["DOWNLOAD"]).map_or_else(|| rutas::home().join("Descargas"), PathBuf::from);
    let hace_tres_dias = SystemTime::now() - Duration::from_secs(3 * 24 * 3600);
    let mut l: Vec<(SystemTime, PathBuf)> = archivos_con(&dir, true)
        .iter()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(t, _)| *t > hace_tres_dias)
        .collect();
    l.sort();
    let l = l
        .iter()
        .rev()
        .map(|(_, p)| {
            obj([
                ("nombre", v(nombre_de(p))),
                ("ruta", v(p.to_string_lossy().into_owned())),
            ])
        })
        .collect();
    mostrar(&J::Lista(l));
    0
}

fn cmd_mover(args: &[String]) -> i32 {
    let mut o = Opciones::leer(args);
    let (archivo, carpeta) = (o.resto(0).to_string(), o.resto(1).to_string());
    let ruta = Path::new(&archivo);
    if !ruta.is_file() {
        aviso(&format!("no existe el archivo: {archivo}"));
        return 1;
    }
    if !Path::new(&carpeta).is_dir() {
        aviso(&format!("no existe la carpeta: {carpeta}"));
        return 1;
    }
    // Un .zip de shaders o de texturas no va en mods/ (los .jar sí)
    if o.tipo == "mod" && archivo.to_lowercase().ends_with(".zip") {
        let contenido = Command::new("bsdtar")
            .args(["-tf", &archivo])
            .stderr(Stdio::null())
            .output()
            .map(|s| String::from_utf8_lossy(&s.stdout).into_owned())
            .unwrap_or_default();
        if contenido.lines().any(|l| l.starts_with("shaders/")) {
            o.tipo = "shader".into();
        } else if contenido.lines().any(|l| l == "pack.mcmeta") {
            o.tipo = "resourcepack".into();
        }
    }
    let destino = format!("{carpeta}/{}", o.subcarpeta());
    let _ = fs::create_dir_all(&destino);
    // «mv -n» no pisa lo que ya haya y también sirve entre discos distintos.
    let movido = Command::new("mv")
        .args(["-n", "--", &archivo, &format!("{destino}/")])
        .status()
        .is_ok_and(|s| s.success());
    if !movido || ruta.symlink_metadata().is_ok() {
        aviso(&format!("ya hay uno con ese nombre en {destino}"));
        return 1;
    }
    decir(&format!("{destino}/{}\n", nombre_de(ruta)));
    0
}

pub fn principal(args: &[String]) -> i32 {
    let resto = args.get(1..).unwrap_or_default();
    match args.first().map_or("", String::as_str) {
        "instancias" => cmd_instancias(),
        "buscar" => cmd_buscar(resto),
        "categorias" => cmd_categorias(resto),
        "instalar" => cmd_instalar(resto),
        "instalados" => cmd_instalados(resto),
        "descargas" => cmd_descargas(),
        "mover" => cmd_mover(resto),
        "agregar" => cmd_agregar(resto),
        "quitar" => cmd_quitar(resto),
        otra => {
            decir(AYUDA);
            i32::from(!otra.is_empty())
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn versiones_y_loaders() {
        for (n, version, loader) in [
            ("fabric-loader-0.19.5-1.21.3", "1.21.3", "fabric"),
            ("1.21.1-forge-52.0.1", "1.21.1", "forge"),
            ("neoforge-21.1.77", "1.21.1", "neoforge"),
            ("neoforge-21.0.10", "1.21", "neoforge"),
            ("quilt-loader-0.1.4-1.20", "1.20", "quilt"),
            ("Fabric 0.16", "", "fabric"),
            ("1.21.4", "1.21.4", ""),
            ("26w03a", "", ""),
            ("", "", ""),
        ] {
            assert_eq!(version_y_loader(n), (version.to_string(), loader), "{n}");
        }
    }

    #[test]
    fn nombres_que_se_salen_de_la_carpeta() {
        for malo in ["", ".", "..", "../x.jar", "/etc/x", "a/b.jar", "a\0b", "a\nb"] {
            assert!(!nombre_seguro(malo), "{malo:?}");
        }
        for bueno in [
            "sodium-fabric-0.5.jar",
            "..raro.jar",
            "Mi pack [1.21].zip",
            "ñ.jar",
        ] {
            assert!(nombre_seguro(bueno), "{bueno}");
        }
    }

    #[test]
    fn opciones() {
        let a = |t: &str| Opciones::leer(&t.split(' ').map(String::from).collect::<Vec<_>>());
        let o = a("--tipo shader a --categoria x --categoria y b --version 1.2 --loader");
        assert_eq!(
            (o.subcarpeta(), o.version.as_str(), o.loader.as_str()),
            ("shaderpacks", "1.2", "")
        );
        assert_eq!((o.resto(0), o.resto(1), o.resto(2)), ("a", "b", ""));
        assert_eq!(o.categorias, ["x", "y"]);
        // Un tipo inventado no da una carpeta inventada.
        assert_eq!(a("--tipo ../..").subcarpeta(), "mods");
        assert_eq!(urlcod("[\"1 ñ\"]"), "%5B%221%20%C3%B1%22%5D");
    }
}

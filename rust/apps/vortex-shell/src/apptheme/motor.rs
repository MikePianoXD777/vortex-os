//! Las órdenes: listar, aplicar, deshacer, personalizar y restaurar.

use super::archivos::{como_lista, es_enlace, escribir, huella, huella_de, leer_estado, leer_json, textos};
use super::catalogo::{App, cargar_apps, concretas, id_valido, pone};
use super::contexto::Contexto;
use super::{Fallo, Pedido, Resultado, app, integrar, motivo};
use crate::sistema;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use vortex_core::json::{J, cargar, dumps, obj, ordenado, solo_ascii, v};

const CATEGORIAS: [&str; 5] = ["system", "terminals", "editors", "tools", "apps"];
const MATUGEN_MAX: Duration = Duration::from_secs(60);

// ---- estado ------------------------------------------------------------------------------------

/// apps-state.json: qué se le puso a cada app y cómo salió la última vez.
struct Estado(J);

impl Estado {
    fn cargar(cx: &Contexto) -> Self {
        let mut j = leer_estado(&cx.archivo_estado)
            .filter(|j| j.objeto().is_some() && j.get("version") == Some(&v(1)))
            .unwrap_or_else(|| obj([("version", v(1))]));
        for k in ["applied", "results"] {
            if j.get(k).and_then(J::objeto).is_none() {
                j.poner(k, J::Obj(vec![]));
            }
        }
        Self(j)
    }

    fn guardar(&self, cx: &Contexto) -> Resultado<()> {
        let t = solo_ascii(&dumps(&ordenado(&self.0), Some(2))) + "\n";
        escribir(&cx.archivo_estado, t.as_bytes())
    }

    fn de(&self, parte: &str, id: &str) -> Option<&J> {
        self.0.get(parte)?.get(id)
    }

    fn ids(&self, parte: &str) -> Vec<String> {
        let o = self.0.get(parte).and_then(J::objeto).unwrap_or_default();
        o.iter().map(|(k, _)| k.clone()).collect()
    }

    fn cambiar<T>(&mut self, parte: &str, f: impl FnOnce(&mut J) -> T) -> T {
        let mut p = self.0.get(parte).cloned().unwrap_or(J::Obj(vec![]));
        let r = f(&mut p);
        self.0.poner(parte, p);
        r
    }

    fn poner(&mut self, parte: &str, id: &str, j: J) {
        self.cambiar(parte, |p| p.poner(id, j));
    }

    fn sacar(&mut self, parte: &str, id: &str) -> Option<J> {
        self.cambiar(parte, |p| p.quitar(id))
    }
}

/// Un solo «apply» a la vez.
fn candado(cx: &Contexto) -> Resultado<File> {
    std::fs::create_dir_all(&cx.trabajo).map_err(Fallo::en(&cx.trabajo))?;
    let ruta = cx.trabajo.join("apptheme.lock");
    let f = File::create(&ruta).map_err(Fallo::en(&ruta))?;
    f.lock().map_err(Fallo::en(&ruta))?;
    Ok(f)
}

/// Las apps encendidas: las que se piden, las de los ajustes o las de fábrica.
fn encendidas(cx: &Contexto, apps: &BTreeMap<String, App>, pedidas: Option<&[String]>) -> BTreeSet<String> {
    if let Some(p) = pedidas {
        return p.iter().cloned().collect();
    }
    let ajustes = leer_json(&cx.ajustes);
    let elegidas = ajustes
        .as_ref()
        .and_then(|a| a.get("theme")?.get("apps")?.lista());
    if let Some(l) = elegidas {
        return l.iter().filter_map(J::texto).map(String::from).collect();
    }
    apps.values()
        .filter(|a| a.datos.get("default") == Some(&v(true)))
        .map(|a| a.id.clone())
        .collect()
}

fn modo_de(cx: &Contexto, pedido: Option<&str>) -> String {
    let vale = |m: &str| m == "dark" || m == "light";
    let de_paleta = || Some(leer_json(&cx.paleta)?.get("mode")?.texto()?.to_lowercase());
    let de_ajustes = || {
        let a = leer_json(&cx.ajustes)?;
        Some(a.get("theme")?.get("mode")?.texto()?.to_string())
    };
    pedido
        .map(String::from)
        .or_else(|| de_paleta().filter(|m| vale(m)))
        .or_else(|| de_ajustes().filter(|m| vale(m)))
        .unwrap_or_else(|| "dark".into())
}

/// Lo que hay que correr para que la app tome los colores ya, sin esperar a que termine.
fn recargar(cx: &Contexto, ordenes: &[J]) {
    for o in ordenes.iter().filter_map(J::texto) {
        let mut c = Command::new("bash");
        c.args(["-c", o])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .env("PATH", cx.path());
        let _ = sistema::en_otra_sesion(&mut c).spawn();
    }
}

// ---- pintar las plantillas con matugen ---------------------------------------------------------

#[derive(Clone)]
struct Trabajo {
    app: String,
    clave: String,
    plantilla: PathBuf,
    pintada: PathBuf,
    destino: PathBuf,
}

/// Lo que escribió matugen (las dos salidas juntas) y si salió bien.
fn correr_matugen(cx: &Contexto, config: &Path, carpeta: &Path) -> Resultado<(bool, String)> {
    let nombre = PathBuf::from(&cx.matugen);
    let (mut lee, escribe) = std::io::pipe().map_err(Fallo::en(&nombre))?;
    let copia = escribe.try_clone().map_err(Fallo::en(&nombre))?;
    let hijo = Command::new(&cx.matugen)
        .arg("-c")
        .arg(config)
        .arg("json")
        .arg(&cx.paleta)
        .stdout(escribe)
        .stderr(copia)
        .current_dir(carpeta)
        .spawn();
    let mut hijo = match hijo {
        Ok(h) => h,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return app("matugen is not installed"),
        Err(e) => return Err(Fallo::en(&nombre)(e)),
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = lee.read_to_end(&mut b);
        let _ = tx.send(b);
    });
    let fin = Instant::now() + MATUGEN_MAX;
    if let Ok(b) = rx.recv_timeout(MATUGEN_MAX) {
        while Instant::now() < fin {
            if let Ok(Some(st)) = hijo.try_wait() {
                let t = String::from_utf8_lossy(&b);
                let t = Regex::new("\x1b\\[[0-9;]*m").unwrap().replace_all(&t, "");
                return Ok((st.success(), t.trim().to_string()));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    let _ = hijo.kill();
    let _ = hijo.wait();
    Ok((false, "matugen timed out".into()))
}

/// Pinta las plantillas en `carpeta`. Devuelve los errores por app; si falla con varias, las prueba una por una.
fn pintar(cx: &Contexto, trabajos: &[Trabajo], carpeta: &Path) -> Resultado<BTreeMap<String, String>> {
    let mut errores = BTreeMap::new();
    if trabajos.is_empty() {
        return Ok(errores);
    }
    if carpeta.exists() {
        std::fs::remove_dir_all(carpeta).map_err(Fallo::en(carpeta))?;
    }
    std::fs::create_dir_all(carpeta).map_err(Fallo::en(carpeta))?;
    let toml = |p: &str| dumps(&v(p), None);
    let mut config = vec!["[config]".to_string(), String::new()];
    for t in trabajos {
        config.push(format!("[templates.{}]", toml(&t.clave)));
        config.push(format!("input_path = {}", toml(&t.plantilla.to_string_lossy())));
        config.push(format!("output_path = {}", toml(&t.pintada.to_string_lossy())));
        config.push(String::new());
    }
    let ruta = carpeta.join("render.toml");
    std::fs::write(&ruta, config.join("\n")).map_err(Fallo::en(&ruta))?;
    let (bien, mensaje) = correr_matugen(cx, &ruta, carpeta)?;
    if !bien {
        let ids: BTreeSet<&str> = trabajos.iter().map(|t| t.app.as_str()).collect();
        if ids.len() > 1 {
            for id in ids {
                let suyos: Vec<Trabajo> = trabajos.iter().filter(|t| t.app == id).cloned().collect();
                errores.extend(pintar(cx, &suyos, &carpeta.join(format!("isolate-{id}")))?);
            }
            return Ok(errores);
        }
        errores.insert(trabajos[0].app.clone(), resumir(&mensaje));
    }
    for t in trabajos {
        if !errores.contains_key(&t.app) && !t.pintada.exists() {
            let r = resumir(&mensaje);
            let r = if r.is_empty() {
                "template was not rendered".into()
            } else {
                r
            };
            errores.insert(t.app.clone(), r);
        }
    }
    Ok(errores)
}

/// El error de matugen en una línea.
fn resumir(mensaje: &str) -> String {
    let cajas = Regex::new("[│╭╰─┬┤├╯╮]+").unwrap();
    let espacios = Regex::new(r"\s+").unwrap();
    let importa = Regex::new("(?i)error|does not exist|not found|failed|invalid").unwrap();
    let lineas: Vec<String> = mensaje
        .lines()
        .map(|l| {
            espacios
                .replace_all(cajas.replace_all(l, " ").trim(), " ")
                .into_owned()
        })
        .filter(|l| !l.is_empty())
        .collect();
    let mut utiles: Vec<&String> = lineas
        .iter()
        .filter(|l| importa.is_match(l) && !l.starts_with("Backtrace"))
        .collect();
    if utiles.is_empty() {
        utiles = lineas[lineas.len().saturating_sub(2)..].iter().collect();
    }
    let mut unicas: Vec<&str> = Vec::new();
    for l in utiles {
        if !unicas.contains(&l.as_str()) {
            unicas.push(l);
        }
    }
    unicas.join("; ").chars().take(400).collect()
}

// ---- aplicar -----------------------------------------------------------------------------------

fn mal(error: &str, detalle: &str) -> J {
    obj([("ok", v(false)), ("error", v(error)), ("detail", v(detalle))])
}

/// Lo que se va a hacer con una app.
struct Plan {
    huella: String,
    trabajos: Vec<Trabajo>,
}

fn planear(
    cx: &Contexto,
    a: &App,
    modo: &str,
    paleta: &str,
    previo: Option<&J>,
    forzar: bool,
) -> Resultado<Plan> {
    let mut salidas = Vec::new();
    for (i, p) in concretas(cx, a.lista("templates"), modo)?.iter().enumerate() {
        if cx.activa(p, modo) {
            let entrada = p.get("input").and_then(J::texto).unwrap_or_default();
            let destino = cx.ruta(p.get("output").unwrap_or(&v("")), modo)?;
            salidas.push((i, a.dir.join(entrada), destino));
        }
    }
    let txt = |p: &Path| p.to_string_lossy().into_owned();
    let destinos = J::Lista(salidas.iter().map(|s| v(txt(&s.2))).collect());
    let destinos = solo_ascii(&dumps(&destinos, None));
    let huella_nueva = huella(format!("{paleta}{}{destinos}", a.huella()).as_bytes());
    let campo = |k: &str| previo.and_then(|p| p.get(k));
    let al_dia = !forzar
        && campo("fingerprint").and_then(J::texto) == Some(&huella_nueva)
        && salidas.iter().all(|s| {
            let anotada = campo("hashes").and_then(|h| h.get(&txt(&s.2))?.texto());
            huella_de(&s.2).as_deref() == anotada
        });
    let escena = cx.trabajo.join("stage").join(&a.id);
    let trabajos = if al_dia { Vec::new() } else { salidas }
        .into_iter()
        .map(|(i, plantilla, destino)| Trabajo {
            app: a.id.clone(),
            clave: format!("{}--{i}", a.id),
            plantilla,
            pintada: escena.join(i.to_string()),
            destino,
        })
        .collect();
    Ok(Plan {
        huella: huella_nueva,
        trabajos,
    })
}

/// Copia lo pintado a su lugar y lo anota. Devuelve si cambió algo y, si no se pudo escribir, por qué.
fn copiar(cx: &Contexto, plan: &Plan, registro: &mut J) -> Resultado<(bool, Option<String>)> {
    let mut cambio = false;
    let mut error = None;
    let mut salidas: BTreeSet<String> = textos(registro.get("outputs")).into_iter().collect();
    let mut huellas = registro.get("hashes").cloned().unwrap_or(J::Obj(vec![]));
    for t in &plan.trabajos {
        let datos = std::fs::read(&t.pintada).map_err(Fallo::en(&t.pintada))?;
        let nueva = huella(&datos);
        if es_enlace(&t.destino) || huella_de(&t.destino).as_ref() != Some(&nueva) {
            if let Err(e) = escribir(&t.destino, &datos) {
                let porque = match &e {
                    Fallo::Sistema { error, .. } => motivo(error),
                    Fallo::App(t) => t.clone(),
                };
                error = Some(format!("{}: {porque}", cx.con_tilde(&t.destino)));
                break;
            }
            cambio = true;
        }
        let destino = t.destino.to_string_lossy().into_owned();
        huellas.poner(&destino, v(nueva));
        salidas.insert(destino);
    }
    registro.poner("outputs", J::Lista(salidas.into_iter().map(v).collect()));
    registro.poner("hashes", huellas);
    Ok((cambio, error))
}

fn conectar(cx: &Contexto, a: &App, modo: &str, registro: &mut J, cambio: &mut bool) -> Vec<J> {
    let specs = match concretas(cx, a.lista("integrate"), modo) {
        Ok(s) => s,
        Err(e) => return vec![integrar::fallo(&e)],
    };
    let mut quejas = Vec::new();
    for s in specs.iter().filter(|s| cx.activa(s, modo)) {
        let hecho = match s.get("type").and_then(J::texto) {
            Some("line") => integrar::linea(cx, s, modo, registro),
            Some("ini") => integrar::ini(cx, s, modo, registro),
            Some("json") => integrar::json(cx, s, modo, registro),
            _ => integrar::gsettings(cx, s, modo, registro),
        };
        let (hizo, queja) = hecho.unwrap_or_else(|e| (false, Some(integrar::fallo(&e))));
        *cambio |= hizo;
        quejas.extend(queja);
    }
    quejas
}

pub fn aplicar(cx: &Contexto, p: &Pedido) -> Resultado<J> {
    let _candado = candado(cx)?;
    let apps = cargar_apps(cx);
    let activas = encendidas(cx, &apps, p.activas.as_deref());
    let mut estado = Estado::cargar(cx);
    let modo = modo_de(cx, p.modo.as_deref());
    let fuera = |id: &str| p.solo.as_ref().is_some_and(|s| !s.iter().any(|x| x == id));
    let mut resultados = J::Obj(vec![]);
    for id in estado.ids("applied") {
        if activas.contains(&id) || fuera(&id) {
            continue;
        }
        if let Some(registro) = estado.sacar("applied", &id)
            && integrar::deshacer(cx, &registro)
        {
            recargar(cx, &como_lista(registro.get("reload")));
        }
        estado.sacar("results", &id);
    }
    let bytes = if cx.paleta.is_file() {
        Some(std::fs::read(&cx.paleta).map_err(Fallo::en(&cx.paleta))?)
    } else {
        None
    };
    let paleta = bytes
        .as_deref()
        .and_then(|b| cargar(std::str::from_utf8(b).ok()?.trim_start_matches('\u{feff}')));
    let sirve = paleta.as_ref().and_then(|x| x.get("colors")?.objeto()).is_some();
    let Some(bytes) = bytes.as_ref().filter(|_| sirve) else {
        estado.guardar(cx)?;
        let error = if bytes.is_none() {
            "no_palette"
        } else {
            "bad_palette"
        };
        return Ok(obj([("ok", v(false)), ("error", v(error)), ("apps", resultados)]));
    };
    let huella_paleta = huella(&[bytes, modo.as_bytes()].concat());
    let mut metas: Vec<&App> = Vec::new();
    for id in &activas {
        let Some(a) = apps.get(id).filter(|_| !fuera(id)) else {
            continue;
        };
        if let Some(e) = &a.error {
            resultados.poner(id, mal("invalid", e));
        } else if a.instalada(cx) {
            metas.push(a);
        }
    }
    if p.esquema_de_color && !metas.iter().any(|a| a.id == "gtk") {
        integrar::esquema_de_color(cx, &modo);
    }
    let mut planes: Vec<(&App, Plan)> = Vec::new();
    for a in metas {
        match planear(
            cx,
            a,
            &modo,
            &huella_paleta,
            estado.de("applied", &a.id),
            p.forzar,
        ) {
            Ok(plan) => planes.push((a, plan)),
            Err(e) => resultados.poner(&a.id, mal("invalid", &e.to_string())),
        }
    }
    let trabajos: Vec<Trabajo> = planes.iter().flat_map(|x| x.1.trabajos.clone()).collect();
    let errores = match pintar(cx, &trabajos, &cx.trabajo.join("stage")) {
        Ok(e) => e,
        Err(Fallo::App(t)) => trabajos.iter().map(|x| (x.app.clone(), t.clone())).collect(),
        Err(e) => return Err(e),
    };
    for (a, plan) in &planes {
        if let Some(e) = errores.get(&a.id) {
            resultados.poner(&a.id, mal("render", e));
            continue;
        }
        let previo = estado.de("applied", &a.id).cloned();
        let ya_estaba = previo.is_some();
        let mut registro = previo.unwrap_or(J::Obj(vec![]));
        let (mut cambio, error) = copiar(cx, plan, &mut registro)?;
        let recarga = como_lista(a.datos.get("reload"));
        if let Some(e) = error {
            registro.quitar("fingerprint");
            registro.poner("reload", J::Lista(recarga));
            let algo = ["outputs", "lines", "ini", "gsettings", "json"];
            if ya_estaba || algo.iter().any(|k| pone(&registro, k).is_some()) {
                estado.poner("applied", &a.id, registro);
            }
            resultados.poner(&a.id, mal("write", &e));
            continue;
        }
        let quejas = conectar(cx, a, &modo, &mut registro, &mut cambio);
        registro.poner("fingerprint", v(plan.huella.clone()));
        registro.poner("reload", J::Lista(recarga.clone()));
        estado.poner("applied", &a.id, registro);
        if cambio {
            recargar(cx, &recarga);
        }
        resultados.poner(
            &a.id,
            obj([
                ("ok", v(true)),
                ("changed", v(cambio)),
                ("issues", J::Lista(quejas)),
            ]),
        );
    }
    for id in estado.ids("results") {
        if !activas.contains(&id) && !fuera(&id) {
            estado.sacar("results", &id);
        }
    }
    let todos = resultados.objeto().unwrap_or_default();
    for (id, r) in todos {
        estado.poner("results", id, r.clone());
    }
    let bien = todos.iter().all(|(_, r)| r.get("ok").is_some_and(J::verdad));
    estado.guardar(cx)?;
    Ok(obj([("ok", v(bien)), ("mode", v(modo)), ("apps", resultados)]))
}

pub fn deshacer(cx: &Contexto, ids: &[String]) -> Resultado<J> {
    let _candado = candado(cx)?;
    let mut estado = Estado::cargar(cx);
    let apps = cargar_apps(cx);
    let mut hechas = Vec::new();
    for id in ids {
        let Some(registro) = estado.sacar("applied", id) else {
            continue;
        };
        if integrar::deshacer(cx, &registro) {
            let de_la_app = apps.get(id).filter(|a| a.error.is_none());
            let recarga = de_la_app.map_or(registro.get("reload"), |a| a.datos.get("reload"));
            recargar(cx, &como_lista(recarga));
        }
        estado.sacar("results", id);
        hechas.push(v(id.clone()));
    }
    estado.guardar(cx)?;
    Ok(obj([("ok", v(true)), ("undone", J::Lista(hechas))]))
}

// ---- listar ------------------------------------------------------------------------------------

/// Los avisos de una app para el panel: los de la última vez y lo que le falta.
fn avisos(cx: &Contexto, a: &App, resultado: Option<&J>) -> Resultado<Vec<J>> {
    let mut l: Vec<J> = resultado
        .and_then(|r| r.get("issues")?.lista())
        .unwrap_or_default()
        .to_vec();
    let aviso = |codigo: &str, archivo: &str, linea: String| {
        obj([("code", v(codigo)), ("file", v(archivo)), ("line", v(linea))])
    };
    if let Some(r) = pone(&a.datos, "requires").filter(|_| a.error.is_none()) {
        let programas = r.get("bin").cloned().unwrap_or(J::Lista(vec![]));
        if !cx.se_cumple(Some(&obj([("bin", programas)])), "dark")? {
            let nombre = r.get("name").and_then(J::texto).unwrap_or_default();
            l.push(aviso("requires", "", nombre.into()));
        }
    }
    let entorno = a.datos.get("require_env").and_then(J::objeto);
    for (var, valen) in entorno.unwrap_or_default() {
        let valen = textos(Some(valen));
        let actual = std::env::var(var).unwrap_or_default();
        if !valen.is_empty() && !valen.contains(&actual) {
            l.push(aviso("env", var, format!("{var}={}", valen[0])));
        }
    }
    for q in &mut l {
        let ruta = q.get("file").and_then(J::texto).unwrap_or_default().to_string();
        let visible = if ruta.starts_with('/') {
            cx.con_tilde(Path::new(&ruta))
        } else {
            ruta
        };
        q.poner("display", v(visible));
    }
    Ok(l)
}

/// Los archivos que pinta una app, con «~/».
fn salidas(cx: &Contexto, a: &App) -> Vec<J> {
    if a.error.is_some() {
        return Vec::new();
    }
    concretas(cx, a.lista("templates"), "dark")
        .unwrap_or_default()
        .iter()
        .filter(|p| cx.activa(p, "dark"))
        .filter_map(|p| cx.ruta(p.get("output")?, "dark").ok())
        .map(|r| v(cx.con_tilde(&r)))
        .collect()
}

pub fn listar(cx: &Contexto) -> Resultado<J> {
    let apps = cargar_apps(cx);
    let activas = encendidas(cx, &apps, None);
    let estado = Estado::cargar(cx);
    let categoria = |a: &App| {
        let c = a.datos.get("category").and_then(J::texto);
        CATEGORIAS.iter().position(|x| Some(*x) == c)
    };
    let mut orden: Vec<&App> = apps.values().collect();
    orden.sort_by_key(|a| {
        (
            categoria(a).unwrap_or(CATEGORIAS.len()),
            a.nombre().to_lowercase(),
        )
    });
    let mut lista = Vec::new();
    for a in orden {
        let activa = activas.contains(&a.id);
        let resultado = estado.de("results", &a.id).filter(|r| r.verdad());
        let detalle = || {
            let r = resultado.filter(|r| !r.get("ok").is_some_and(J::verdad))?;
            pone(r, "detail").or_else(|| pone(r, "error"))?.texto()
        };
        let error = a.error.as_deref().or_else(detalle).unwrap_or_default();
        let dato = |k: &str| a.datos.get(k).cloned().unwrap_or_else(|| v(""));
        lista.push(obj([
            ("id", v(a.id.clone())),
            ("name", v(a.nombre())),
            ("category", v(categoria(a).map_or("apps", |i| CATEGORIAS[i]))),
            ("icon", dato("icon")),
            ("hint", dato("hint")),
            ("installed", v(a.error.is_some() || a.instalada(cx))),
            ("enabled", v(activa)),
            ("default", v(pone(&a.datos, "default").is_some())),
            ("applied", v(estado.de("applied", &a.id).is_some())),
            ("builtin", v(true)),
            ("custom", v(a.tuya)),
            ("dir", v(a.dir.to_string_lossy().into_owned())),
            ("outputs", J::Lista(salidas(cx, a))),
            ("error", v(error)),
            ("issues", J::Lista(avisos(cx, a, resultado.filter(|_| activa))?)),
        ]));
    }
    Ok(obj([
        ("ok", v(true)),
        ("userDir", v(cx.tuyas.to_string_lossy().into_owned())),
        ("apps", J::Lista(lista)),
    ]))
}

// ---- personalizar ------------------------------------------------------------------------------

/// Copia una carpeta entera, con permisos normales (los de /usr/share pueden ser de solo lectura).
fn copiar_carpeta(de: &Path, a: &Path) -> Resultado<()> {
    std::fs::create_dir_all(a).map_err(Fallo::en(a))?;
    for e in std::fs::read_dir(de).map_err(Fallo::en(de))?.flatten() {
        let (origen, destino) = (e.path(), a.join(e.file_name()));
        if origen.is_dir() {
            copiar_carpeta(&origen, &destino)?;
        } else {
            std::fs::copy(&origen, &destino).map_err(Fallo::en(&origen))?;
            permisos(&destino, 0o644)?;
        }
    }
    permisos(a, 0o755)
}

fn permisos(ruta: &Path, modo: u32) -> Resultado<()> {
    std::fs::set_permissions(ruta, std::fs::Permissions::from_mode(modo)).map_err(Fallo::en(ruta))
}

pub fn personalizar(cx: &Contexto, id: &str) -> Resultado<J> {
    if !id_valido(id) {
        return app("invalid id");
    }
    let destino = cx.tuyas.join(id);
    if !destino.exists() {
        let origen = cx.de_fabrica.join(id);
        if !origen.is_dir() {
            return app("unknown app");
        }
        std::fs::create_dir_all(&cx.tuyas).map_err(Fallo::en(&cx.tuyas))?;
        let tmp = cx.tuyas.join(format!(".{id}.tmp"));
        if tmp.exists() {
            std::fs::remove_dir_all(&tmp).map_err(Fallo::en(&tmp))?;
        }
        copiar_carpeta(&origen, &tmp)?;
        std::fs::rename(&tmp, &destino).map_err(Fallo::en(&tmp))?;
    }
    Ok(obj([
        ("ok", v(true)),
        ("dir", v(destino.to_string_lossy().into_owned())),
    ]))
}

pub fn restaurar(cx: &Contexto, id: &str) -> Resultado<J> {
    if !id_valido(id) {
        return app("invalid id");
    }
    let tuya = cx.tuyas.join(id);
    let mut respaldo = String::new();
    if tuya.is_dir() {
        let raiz = cx.trabajo.join("backup");
        std::fs::create_dir_all(&raiz).map_err(Fallo::en(&raiz))?;
        let base = format!("{id}-{}", sistema::fecha_y_hora());
        let mut r = raiz.join(&base);
        let mut n = 1;
        while r.exists() {
            r = raiz.join(format!("{base}-{n}"));
            n += 1;
        }
        // En otro disco no se puede renombrar: se copia y se borra.
        if std::fs::rename(&tuya, &r).is_err() {
            copiar_carpeta(&tuya, &r)?;
            std::fs::remove_dir_all(&tuya).map_err(Fallo::en(&tuya))?;
        }
        respaldo = r.to_string_lossy().into_owned();
    }
    Ok(obj([("ok", v(true)), ("backup", v(respaldo))]))
}

//! El catálogo: leer y revisar cada app.json, y repetir lo que va por perfil («each»).

use super::archivos::{buscar, como_lista, huella, leer_json, normalizar, real};
use super::contexto::Contexto;
use super::{Fallo, Resultado, app};
use regex::Regex;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use vortex_core::json::{J, dumps, ordenado, solo_ascii};

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new("^[a-z0-9][a-z0-9_-]{0,63}$").unwrap());

pub fn id_valido(id: &str) -> bool {
    ID.is_match(id)
}

/// Una expresión regular de app.json; si está mal escrita, el motivo en una línea.
pub fn expresion(t: &str) -> Resultado<Regex> {
    Regex::new(t).map_err(|e| {
        let t = e.to_string();
        let motivo = t.lines().last().unwrap_or_default();
        Fallo::App(motivo.trim_start_matches("error: ").to_string())
    })
}

/// El valor de una clave si es verdadero para Python.
pub fn pone<'a>(j: &'a J, clave: &str) -> Option<&'a J> {
    j.get(clave).filter(|x| x.verdad())
}

fn revisar(id: &str, datos: &J, dir: &Path) -> Resultado<()> {
    if !id_valido(id) {
        return app("invalid id");
    }
    if datos.objeto().is_none() {
        return app("app.json must be an object");
    }
    if datos
        .get("name")
        .and_then(J::texto)
        .is_none_or(|n| n.trim().is_empty())
    {
        return app("missing name");
    }
    let plantillas = datos.get("templates").and_then(J::lista).unwrap_or_default();
    if plantillas.is_empty() {
        return app("templates must be a non-empty list");
    }
    for p in plantillas {
        let (Some(entrada), Some(_)) = (
            p.get("input").and_then(J::texto),
            p.get("output").and_then(J::texto),
        ) else {
            return app("each template needs input and output");
        };
        let origen = real(&dir.join(entrada));
        let raiz = real(dir);
        if origen == raiz || !origen.starts_with(&raiz) {
            return app("template input must stay inside the app folder");
        }
        if !origen.is_file() {
            return app(format!("missing template file {entrada}"));
        }
    }
    for s in datos.get("integrate").and_then(J::lista).unwrap_or_default() {
        let tipo = s.get("type").and_then(J::texto).unwrap_or_default();
        if !["line", "ini", "gsettings", "json"].contains(&tipo) {
            return app("unknown integration type");
        }
        if tipo == "line" && como_lista(s.get("line")).is_empty() && pone(s, "lines_from").is_none() {
            return app("line integration needs line");
        }
        let valores = ["values", "values_from", "values_by_mode", "append"];
        if tipo == "json" && valores.iter().all(|k| pone(s, k).is_none()) {
            return app("json integration needs values");
        }
        if tipo != "gsettings" && como_lista(s.get("file")).is_empty() {
            return app("integration needs file");
        }
        for e in como_lista(s.get("each")) {
            if e.texto().is_none() && e.get("json").and_then(J::texto).is_none() {
                return app("each entries must be globs or json sources");
            }
        }
        for k in ["disable", "skip_if"] {
            if let Some(t) = pone(s, k).and_then(J::texto) {
                expresion(t)?;
            }
        }
        if let Some(t) = s.get("position").and_then(|p| p.get("before")).and_then(J::texto) {
            expresion(t)?;
        }
    }
    if como_lista(datos.get("reload"))
        .iter()
        .any(|x| x.texto().is_none())
    {
        return app("reload entries must be strings");
    }
    Ok(())
}

pub struct App {
    pub id: String,
    pub dir: PathBuf,
    pub datos: J,
    /// Es una copia de la persona («customize»).
    pub tuya: bool,
    pub error: Option<String>,
}

impl App {
    fn cargar(id: &str, dir: PathBuf, tuya: bool) -> Self {
        let datos = leer_json(&dir.join("app.json"));
        let error = match &datos {
            None => Some("app.json is missing or not valid JSON".to_string()),
            Some(d) => revisar(id, d, &dir).err().map(|e| e.to_string()),
        };
        Self {
            id: id.into(),
            dir,
            datos: datos.filter(|d| d.objeto().is_some()).unwrap_or(J::Obj(vec![])),
            tuya,
            error,
        }
    }

    pub fn nombre(&self) -> &str {
        self.datos
            .get("name")
            .and_then(J::texto)
            .filter(|n| !n.is_empty())
            .unwrap_or(&self.id)
    }

    pub fn lista(&self, clave: &str) -> &[J] {
        self.datos.get(clave).and_then(J::lista).unwrap_or_default()
    }

    /// Lo que cambia si cambia la app: su app.json y sus plantillas (la misma huella que el de Python).
    pub fn huella(&self) -> String {
        let mut b = solo_ascii(&dumps(&ordenado(&self.datos), None)).into_bytes();
        for entrada in self
            .lista("templates")
            .iter()
            .filter_map(|p| p.get("input")?.texto())
        {
            b.extend_from_slice(entrada.as_bytes());
            b.extend(std::fs::read(self.dir.join(entrada)).unwrap_or_default());
        }
        huella(&b)
    }

    pub fn instalada(&self, cx: &Contexto) -> bool {
        cx.se_cumple(self.datos.get("detect"), "dark").unwrap_or(false)
    }
}

/// Las apps de fábrica, cada una en la versión de la persona si la personalizó.
pub fn cargar_apps(cx: &Contexto) -> BTreeMap<String, App> {
    let carpetas = |dir: &Path| -> Vec<(String, PathBuf)> {
        std::fs::read_dir(dir)
            .into_iter()
            .flat_map(|d| d.flatten())
            .map(|e| {
                (
                    e.file_name().to_string_lossy().into_owned(),
                    dir.join(e.file_name()),
                )
            })
            .filter(|(_, p)| p.is_dir())
            .collect()
    };
    let mut apps: BTreeMap<String, App> = carpetas(&cx.de_fabrica)
        .into_iter()
        .filter(|(id, _)| id_valido(id))
        .map(|(id, p)| (id.clone(), App::cargar(&id, p, false)))
        .collect();
    for (id, p) in carpetas(&cx.tuyas) {
        if apps.contains_key(&id) && p.join("app.json").is_file() {
            apps.insert(id.clone(), App::cargar(&id, p, true));
        }
    }
    apps
}

/// Los valores de un JSON por un camino «a.*.b».
fn caminar(j: &J, claves: &[&str], salida: &mut Vec<J>) {
    let Some((primera, resto)) = claves.split_first() else {
        salida.push(j.clone());
        return;
    };
    if *primera != "*" {
        if let Some(x) = j.get(primera) {
            caminar(x, resto, salida);
        }
        return;
    }
    match j {
        J::Obj(o) => o.iter().for_each(|(_, x)| caminar(x, resto, salida)),
        J::Lista(l) => l.iter().for_each(|x| caminar(x, resto, salida)),
        _ => {}
    }
}

fn carpetas_de_each(cx: &Contexto, spec: &J, modo: &str) -> Resultado<Vec<String>> {
    let mut l: Vec<String> = Vec::new();
    let mut agregar = |p: &Path| {
        let t = p.to_string_lossy().into_owned();
        if !l.contains(&t) {
            l.push(t);
        }
    };
    for fuente in como_lista(spec.get("each")) {
        if fuente.texto().is_some() {
            for p in buscar(&cx.ruta(&fuente, modo)?) {
                agregar(p.parent().unwrap_or(Path::new("/")));
            }
        } else if let Some(json) = fuente.get("json") {
            let datos = leer_json(&cx.ruta(json, modo)?).unwrap_or(J::Obj(vec![]));
            let claves = fuente.get("key").and_then(J::texto).unwrap_or("");
            let mut valores = Vec::new();
            caminar(&datos, &claves.split('.').collect::<Vec<_>>(), &mut valores);
            for p in valores.iter().filter_map(J::texto).map(Path::new) {
                if p.is_absolute() && p.is_dir() {
                    agregar(&normalizar(p));
                }
            }
        }
    }
    Ok(l)
}

fn sustituir(j: &J, carpeta: &str) -> J {
    match j {
        J::Lista(l) => J::Lista(l.iter().map(|x| sustituir(x, carpeta)).collect()),
        J::Obj(o) => J::Obj(
            o.iter()
                .map(|(k, x)| (k.clone(), sustituir(x, carpeta)))
                .collect(),
        ),
        otro => match otro.texto() {
            Some(t) => J::V(t.replace("${EACH}", carpeta).replace("$EACH", carpeta).into()),
            None => otro.clone(),
        },
    }
}

/// Las plantillas o integraciones con cada «each» repetido por cada carpeta que encontró.
pub fn concretas(cx: &Contexto, specs: &[J], modo: &str) -> Resultado<Vec<J>> {
    let mut l = Vec::new();
    for s in specs {
        if pone(s, "each").is_none() {
            l.push(s.clone());
            continue;
        }
        let mut resto = s.clone();
        resto.quitar("each");
        l.extend(
            carpetas_de_each(cx, s, modo)?
                .iter()
                .map(|d| sustituir(&resto, d)),
        );
    }
    Ok(l)
}

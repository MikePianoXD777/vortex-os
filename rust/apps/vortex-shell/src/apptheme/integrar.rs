//! Conectar los colores con la configuración de cada app (una línea, un .ini, un JSON o gsettings), y deshacerlo.
//! `registro` es lo que se anota de cada app en apps-state.json para poder dejar todo como estaba.

use super::archivos::{borrar, como_lista, escribir_texto, leer, leer_json, se_puede_escribir, textos};
use super::catalogo::{expresion, pone};
use super::contexto::Contexto;
use super::{Fallo, Resultado, app};
use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use vortex_core::json::{J, cargar, dumps, dumps_con, flotante, obj, solo_ascii, v};

const MARCA_INICIO: &str = ">>> serpantinum theme >>>";
const MARCA_FIN: &str = "<<< serpantinum theme <<<";
const MARCA_APAGADA: &str = "serpantinum-disabled: ";
/// Separa sección y clave (o esquema y clave) en lo anotado.
const SEPARADOR: char = '\u{1f}';

static SECCION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[(.*)\]\s*(?:[#;].*)?$").unwrap());
static SANGRIA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?m)^([ \t]+)""#).unwrap());

/// Si cambió algo, y el aviso para la persona si no se pudo del todo.
pub type Hecho = (bool, Option<J>);

fn aviso(codigo: &str, archivo: &str, linea: &str) -> J {
    obj([("code", v(codigo)), ("file", v(archivo)), ("line", v(linea))])
}

pub fn fallo(e: &Fallo) -> J {
    aviso("failed", "", &e.to_string())
}

fn txt(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// `registro.setdefault(clave, {})`.
fn anotado<'a>(registro: &'a mut J, clave: &str, vacio: J) -> &'a mut J {
    if registro.get(clave).is_none() {
        registro.poner(clave, vacio);
    }
    match registro {
        J::Obj(o) => {
            let i = o.iter().position(|(k, _)| k == clave).unwrap_or(0);
            &mut o[i].1
        }
        otro => otro,
    }
}

fn vacio() -> J {
    J::Obj(Vec::new())
}

/// Anota un texto en una lista del registro, una sola vez.
fn anotar_en(registro: &mut J, clave: &str, texto: &str) {
    if let J::Lista(l) = anotado(registro, clave, J::Lista(Vec::new()))
        && !l.iter().any(|x| x.texto() == Some(texto))
    {
        l.push(v(texto));
    }
}

// ---- líneas ------------------------------------------------------------------------------------

/// Las líneas y si el texto terminaba en salto de línea.
fn a_lineas(t: &str) -> (Vec<String>, bool) {
    let mut l: Vec<String> = t.split('\n').map(String::from).collect();
    let final_ = l.len() > 1 && l.last().is_some_and(String::is_empty);
    if final_ {
        l.pop();
    }
    if l.len() == 1 && l[0].is_empty() {
        l.clear();
    }
    (l, final_)
}

fn de_lineas(l: &[String], final_: bool) -> String {
    if l.is_empty() {
        return String::new();
    }
    l.join("\n") + if final_ { "\n" } else { "" }
}

/// Un archivo de texto en líneas, que se vuelve a escribir con sus mismos saltos (\n o \r\n).
struct Hoja {
    original: String,
    lineas: Vec<String>,
    final_: bool,
}

impl Hoja {
    fn de(original: String) -> Self {
        let (lineas, final_) = a_lineas(&original.replace("\r\n", "\n"));
        Self {
            original,
            lineas,
            final_,
        }
    }

    fn texto(&self, final_: bool) -> String {
        let t = de_lineas(&self.lineas, final_);
        if self.original.contains("\r\n") {
            t.replace('\n', "\r\n")
        } else {
            t
        }
    }

    fn sin_salto_final(&self) -> bool {
        !self.original.is_empty() && !self.original.ends_with('\n')
    }
}

/// Cómo se comenta en ese archivo: lo de antes y lo de después («/*», « */»).
fn comentario(estilo: Option<&J>) -> (String, String) {
    match estilo {
        Some(J::Lista(l)) => {
            let t = |i: usize| l.get(i).and_then(J::texto).unwrap_or_default();
            let despues = if t(1).is_empty() {
                String::new()
            } else {
                format!(" {}", t(1))
            };
            (t(0).into(), despues)
        }
        Some(j) => (j.texto().unwrap_or("#").into(), String::new()),
        None => ("#".into(), String::new()),
    }
}

/// Reconoce una línea que se apagó aquí, y saca la original.
struct Apagadas(Regex);

impl Apagadas {
    fn nuevas(antes: &str, despues: &str) -> Resultado<Self> {
        let e = regex::escape;
        expresion(&format!(
            r"^(\s*){} {}(.*?){}$",
            e(antes),
            e(MARCA_APAGADA),
            e(despues)
        ))
        .map(Self)
    }

    fn es(&self, l: &str) -> bool {
        self.0.is_match(l)
    }

    fn encender(&self, lineas: &mut [String]) {
        for l in lineas {
            if let Some(c) = self.0.captures(l) {
                *l = format!("{}{}", &c[1], &c[2]);
            }
        }
    }
}

/// Quita los bloques entre marcas y dice dónde estaba el primero.
fn sin_bloques(lineas: &[String]) -> (Vec<String>, Option<usize>) {
    let (mut l, mut primero, mut i) = (Vec::new(), None, 0);
    while i < lineas.len() {
        if lineas[i].contains(MARCA_INICIO)
            && let Some(fin) = lineas[i + 1..].iter().position(|x| x.contains(MARCA_FIN))
        {
            primero.get_or_insert(l.len());
            i += fin + 2;
            continue;
        }
        l.push(lineas[i].clone());
        i += 1;
    }
    (l, primero)
}

fn nombre_seccion(l: &str) -> Option<String> {
    SECCION.captures(l).map(|c| c[1].trim().to_string())
}

/// De dónde a dónde va una sección. «» es lo de antes de la primera; sin sección, todo el archivo.
fn tramo(lineas: &[String], seccion: Option<&str>) -> Option<(usize, usize)> {
    let Some(seccion) = seccion else {
        return Some((0, lineas.len()));
    };
    let titulos: Vec<(usize, String)> = lineas
        .iter()
        .enumerate()
        .filter_map(|(i, l)| Some((i, nombre_seccion(l)?)))
        .collect();
    if seccion.is_empty() {
        return Some((0, titulos.first().map_or(lineas.len(), |t| t.0)));
    }
    let i = titulos.iter().position(|t| t.1 == seccion)?;
    Some((titulos[i].0 + 1, titulos.get(i + 1).map_or(lineas.len(), |t| t.0)))
}

/// El archivo de configuración que existe (de los que puede usar la app), o el que se crearía.
fn archivo_de(cx: &Contexto, spec: &J, modo: &str) -> Resultado<(PathBuf, bool)> {
    let candidatos = como_lista(spec.get("file"))
        .iter()
        .map(|f| cx.ruta(f, modo))
        .collect::<Resultado<Vec<_>>>()?;
    if let Some(p) = candidatos.iter().find(|p| p.exists()) {
        return Ok((p.clone(), true));
    }
    match pone(spec, "create_at") {
        Some(c) => Ok((cx.ruta(c, modo)?, false)),
        None => match candidatos.into_iter().next() {
            Some(p) => Ok((p, false)),
            None => app("integration needs file"),
        },
    }
}

/// El archivo de todo el sistema (/etc/xdg) que dejaría de leerse si se crea el de la persona.
fn del_sistema(cx: &Contexto, ruta: &Path) -> Option<PathBuf> {
    let r = ruta.strip_prefix(&cx.config).ok()?;
    cx.carpetas_config.iter().map(|b| b.join(r)).find(|p| p.is_file())
}

pub fn linea(cx: &Contexto, spec: &J, modo: &str, registro: &mut J) -> Resultado<Hecho> {
    let (antes, despues) = comentario(spec.get("comment"));
    let mut quiere = como_lista(spec.get("line"))
        .iter()
        .map(|l| cx.expandir_j(l, modo))
        .collect::<Resultado<Vec<_>>>()?;
    if let Some(de) = pone(spec, "lines_from") {
        let origen = cx.ruta(de, modo)?;
        let Ok(t) = leer(&origen) else {
            return app(format!("missing {}", cx.con_tilde(&origen)));
        };
        let t = t.replace("\r\n", "\n");
        quiere.extend(t.trim_end_matches('\n').split('\n').map(String::from));
    }
    let (ruta, existe) = archivo_de(cx, spec, modo)?;
    let archivo = txt(&ruta);
    let pista = |codigo: &str, archivo: &str| aviso(codigo, archivo, &quiere.join("\n"));
    if !existe {
        if pone(spec, "create").is_none() {
            return Ok((false, Some(pista("missing_config", &archivo))));
        }
        if let Some(s) = del_sistema(cx, &ruta) {
            return Ok((false, Some(pista("system_config", &txt(&s)))));
        }
    }
    if !se_puede_escribir(&ruta) {
        return Ok((false, Some(pista("read_only", &archivo))));
    }
    let mut hoja = Hoja::de(if existe { leer(&ruta)? } else { String::new() });
    let (mut lineas, bloque_en) = sin_bloques(&hoja.lineas);
    let apagadas = Apagadas::nuevas(&antes, &despues)?;
    let seccion = spec.get("section").and_then(J::texto);
    let ambito = tramo(&lineas, seccion);
    let es_una_mia = |l: &str| quiere.iter().any(|w| w.trim() == l.trim());
    let mut queja = None;
    let mut poner = true;
    if let Some((a, b)) = ambito {
        let vivas: Vec<&String> = lineas[a..b].iter().filter(|l| !apagadas.es(l)).collect();
        let salta = pone(spec, "skip_if")
            .and_then(J::texto)
            .map(expresion)
            .transpose()?;
        if salta.is_some_and(|r| vivas.iter().any(|l| r.is_match(l))) {
            queja = Some(pista("manual", &archivo));
            poner = false;
        } else if quiere.iter().all(|w| vivas.iter().any(|l| l.trim() == w.trim())) {
            poner = false; // ya estaba puesta a mano
        }
    }
    let mut donde = 0;
    let mut aire = false; // una línea en blanco antes del bloque
    if poner {
        let posicion = spec.get("position");
        match (bloque_en, ambito) {
            (Some(b), None) => donde = b,
            (Some(b), Some((a, z))) if a <= b && b <= z => donde = b,
            (_, None) => {
                donde = lineas.len();
                aire = true;
            }
            (_, Some((a, z))) => match (
                posicion.and_then(|p| p.get("before")),
                posicion.and_then(J::texto),
            ) {
                (Some(antes_de), _) => {
                    let r = expresion(antes_de.texto().unwrap_or_default())?;
                    match lineas[a..z].iter().position(|l| r.is_match(l)) {
                        Some(i) => donde = a + i,
                        None => {
                            queja = Some(pista("manual", &archivo));
                            poner = false;
                        }
                    }
                }
                (None, Some("start")) => donde = a,
                (None, p) if seccion.is_some() && p != Some("end") => donde = a,
                _ => {
                    donde = z;
                    while donde > a && lineas[donde - 1].trim().is_empty() {
                        donde -= 1;
                    }
                    aire = true;
                }
            },
        }
    }
    if poner {
        if let (Some(d), Some((a, b))) = (pone(spec, "disable").and_then(J::texto), ambito) {
            let d = expresion(d)?;
            for l in &mut lineas[a..b] {
                if apagadas.es(l) || !d.is_match(l) || es_una_mia(l) {
                    continue;
                }
                let texto = l.trim_start();
                let sangria = &l[..l.len() - texto.len()];
                *l = format!("{sangria}{antes} {MARCA_APAGADA}{texto}{despues}");
            }
        }
        let mut bloque = Vec::new();
        if aire && donde > 0 && !lineas[donde - 1].trim().is_empty() {
            bloque.push(String::new());
            anotar_en(registro, "padded", &archivo);
        }
        bloque.push(format!("{antes} {MARCA_INICIO}{despues}"));
        if ambito.is_none() {
            bloque.push(format!("[{}]", seccion.unwrap_or_default()));
        }
        bloque.extend(quiere.iter().cloned());
        bloque.push(format!("{antes} {MARCA_FIN}{despues}"));
        lineas.splice(donde..donde, bloque);
        hoja.final_ = true;
    } else {
        apagadas.encender(&mut lineas);
    }
    hoja.lineas = lineas;
    let nuevo = hoja.texto(hoja.final_);
    let estilo = spec.get("comment").cloned().unwrap_or_else(|| v("#"));
    anotado(registro, "lines", vacio()).poner(&archivo, estilo);
    if poner && existe && hoja.sin_salto_final() && bloque_en.is_none() {
        anotar_en(registro, "no_eol", &archivo);
    }
    if !existe && poner {
        anotar_en(registro, "created", &archivo);
    }
    if nuevo == hoja.original {
        return Ok((false, queja));
    }
    escribir_texto(&ruta, &nuevo)?;
    Ok((true, queja))
}

/// Lo que se anotó de cada archivo y hace falta para dejarlo como estaba.
#[derive(Clone, Copy)]
struct Antes {
    creado: bool,
    sin_salto: bool,
    con_aire: bool,
}

/// Escribe el texto deshecho (o borra el archivo si lo creamos y quedó vacío). Cierto si cambió algo.
fn terminar(ruta: &Path, original: &str, mut nuevo: String, antes: Antes) -> Resultado<bool> {
    if antes.sin_salto {
        let n = if nuevo.ends_with("\r\n") {
            2
        } else {
            usize::from(nuevo.ends_with('\n'))
        };
        nuevo.truncate(nuevo.len() - n);
    }
    if antes.creado && nuevo.trim().is_empty() {
        borrar(ruta)?;
        return Ok(true);
    }
    if nuevo == original {
        return Ok(false);
    }
    escribir_texto(ruta, &nuevo)?;
    Ok(true)
}

fn deshacer_linea(estilo: &J, ruta: &Path, antes: Antes) -> Resultado<bool> {
    if !ruta.exists() || !se_puede_escribir(ruta) {
        return Ok(false);
    }
    let (pre, post) = comentario(Some(estilo));
    let mut hoja = Hoja::de(leer(ruta)?);
    let (mut lineas, bloque_en) = sin_bloques(&hoja.lineas);
    Apagadas::nuevas(&pre, &post)?.encender(&mut lineas);
    if let Some(b) = bloque_en
        && 0 < b
        && b <= lineas.len()
        && lineas[b - 1].trim().is_empty()
        && (antes.con_aire || b == lineas.len() || lineas[b].trim().is_empty())
    {
        lineas.remove(b - 1);
    }
    hoja.lineas = lineas;
    let nuevo = hoja.texto(hoja.final_);
    terminar(ruta, &hoja.original, nuevo, antes)
}

// ---- .ini --------------------------------------------------------------------------------------

/// Secciones con sus claves, en el orden en que se encontraron.
type Secciones = Vec<(String, Vec<(String, String)>)>;

/// Pone un valor en una sección (la crea si no está), como un dict de dicts.
fn asignar(s: &mut Secciones, seccion: &str, par: Option<(String, String)>) {
    let i = s.iter().position(|x| x.0 == seccion).unwrap_or_else(|| {
        s.push((seccion.into(), Vec::new()));
        s.len() - 1
    });
    if let Some((k, x)) = par {
        match s[i].1.iter_mut().find(|p| p.0 == k) {
            Some(p) => p.1 = x,
            None => s[i].1.push((k, x)),
        }
    }
}

fn leer_ini(texto: &str) -> Secciones {
    let mut s = Vec::new();
    let mut actual = String::new();
    for l in texto.replace("\r\n", "\n").split('\n') {
        let t = l.trim();
        if t.is_empty() || t.starts_with(['#', ';']) {
            continue;
        }
        if let Some(n) = nombre_seccion(l) {
            asignar(&mut s, &n, None);
            actual = n;
        } else if let Some((k, x)) = l.split_once('=') {
            asignar(&mut s, &actual, Some((k.trim().into(), x.trim().into())));
        }
    }
    s
}

/// La línea de una clave y su valor.
fn ini_buscar(lineas: &[String], seccion: &str, clave: &str) -> Option<(usize, String)> {
    let (a, b) = tramo(lineas, Some(seccion))?;
    (a..b).find_map(|i| {
        let r = lineas[i].trim_start().strip_prefix(clave)?.trim_start();
        r.starts_with('=').then(|| {
            (
                i,
                lineas[i].split_once('=').map_or("", |x| x.1).trim().to_string(),
            )
        })
    })
}

fn ini_poner(lineas: &mut Vec<String>, seccion: &str, clave: &str, valor: &str, sep: &str) {
    let nueva = format!("{clave}{sep}{valor}");
    if let Some((i, _)) = ini_buscar(lineas, seccion, clave) {
        lineas[i] = nueva;
        return;
    }
    let Some((a, mut i)) = tramo(lineas, Some(seccion)) else {
        if lineas.last().is_some_and(|l| !l.trim().is_empty()) {
            lineas.push(String::new());
        }
        lineas.push(format!("[{seccion}]"));
        lineas.push(nueva);
        return;
    };
    while i > a && lineas[i - 1].trim().is_empty() {
        i -= 1;
    }
    lineas.insert(i, nueva);
}

/// `str(x)` de Python.
fn como_str(j: &J) -> String {
    match j {
        J::V(Value::String(s)) => s.clone(),
        J::V(Value::Bool(b)) => (if *b { "True" } else { "False" }).into(),
        J::V(Value::Null) => "None".into(),
        J::V(Value::Number(n)) if n.is_f64() => flotante(n.as_f64().unwrap_or_default()),
        otro => dumps(otro, None),
    }
}

fn valores_ini(cx: &Contexto, spec: &J, modo: &str) -> Resultado<Secciones> {
    let mut s = Vec::new();
    if let Some(de) = pone(spec, "values_from") {
        let t = leer(&cx.ruta(de, modo)?).unwrap_or_default();
        let solo = pone(spec, "sections")
            .and_then(J::texto)
            .map(expresion)
            .transpose()?;
        for (seccion, pares) in leer_ini(&t) {
            if solo.as_ref().is_none_or(|r| r.is_match(&seccion)) {
                asignar(&mut s, &seccion, None);
                pares.into_iter().for_each(|p| asignar(&mut s, &seccion, Some(p)));
            }
        }
    }
    for (seccion, pares) in spec.get("values").and_then(J::objeto).unwrap_or_default() {
        for (k, x) in pares.objeto().unwrap_or_default() {
            let x = cx.expandir(&como_str(x), modo)?;
            asignar(&mut s, seccion, Some((k.clone(), x)));
        }
    }
    Ok(s)
}

pub fn ini(cx: &Contexto, spec: &J, modo: &str, registro: &mut J) -> Resultado<Hecho> {
    let (ruta, existe) = archivo_de(cx, spec, modo)?;
    let archivo = txt(&ruta);
    let valores = valores_ini(cx, spec, modo)?;
    let sep = spec.get("sep").and_then(J::texto).unwrap_or("=");
    let mut quiere = Vec::new();
    for (seccion, pares) in &valores {
        if !seccion.is_empty() && !pares.is_empty() {
            quiere.push(format!("[{seccion}]"));
        }
        quiere.extend(pares.iter().map(|(k, x)| format!("{k}{sep}{x}")));
    }
    let pista = if quiere.len() <= 6 {
        quiere.join("\n")
    } else {
        String::new()
    };
    if !existe && pone(spec, "create").is_none() {
        return Ok((false, Some(aviso("missing_config", &archivo, &pista))));
    }
    if !se_puede_escribir(&ruta) {
        return Ok((false, Some(aviso("read_only", &archivo, &pista))));
    }
    let mut hoja = Hoja::de(if existe { leer(&ruta)? } else { String::new() });
    let mut guardados = anotado(anotado(registro, "ini", vacio()), &archivo, vacio()).clone();
    if existe && hoja.sin_salto_final() && !guardados.verdad() {
        anotar_en(registro, "no_eol", &archivo);
    }
    for (seccion, pares) in &valores {
        if !seccion.is_empty() && tramo(&hoja.lineas, Some(seccion)).is_none() {
            anotar_en(anotado(registro, "ini_sections", vacio()), &archivo, seccion);
        }
        for (k, x) in pares {
            let ranura = format!("{seccion}{SEPARADOR}{k}");
            let actual = ini_buscar(&hoja.lineas, seccion, k).map(|a| a.1);
            let mut g = guardados
                .get(&ranura)
                .cloned()
                .unwrap_or_else(|| obj([("prev", v(actual.clone()))]));
            g.poner("ours", v(x.clone()));
            guardados.poner(&ranura, g);
            if actual.as_deref() != Some(x.trim()) {
                ini_poner(&mut hoja.lineas, seccion, k, x, sep);
            }
        }
    }
    anotado(registro, "ini", vacio()).poner(&archivo, guardados);
    anotado(registro, "ini_sep", vacio()).poner(&archivo, v(sep));
    if !existe && valores.iter().any(|s| !s.1.is_empty()) {
        anotar_en(registro, "created", &archivo);
    }
    let nuevo = hoja.texto(true);
    if nuevo == hoja.original {
        return Ok((false, None));
    }
    escribir_texto(&ruta, &nuevo)?;
    Ok((true, None))
}

/// Quita una sección que se quedó sin nada (y el renglón en blanco que la separaba).
fn quitar_seccion_vacia(lineas: &mut Vec<String>, seccion: &str) {
    let Some(i) = lineas
        .iter()
        .position(|l| nombre_seccion(l).as_deref() == Some(seccion))
    else {
        return;
    };
    let fin = lineas[i + 1..]
        .iter()
        .position(|l| SECCION.is_match(l))
        .map_or(lineas.len(), |n| i + 1 + n);
    if lineas[i + 1..fin].iter().any(|l| !l.trim().is_empty()) {
        return;
    }
    lineas.drain(i..fin);
    let mut i = i;
    if i > 0 && lineas[i - 1].trim().is_empty() && lineas.get(i).is_none_or(|l| SECCION.is_match(l)) {
        lineas.remove(i - 1);
        // El de Python compara después con el lugar de antes: así se limpia también el final.
        i = i.min(lineas.len());
    }
    if i >= lineas.len() {
        while lineas.last().is_some_and(|l| l.trim().is_empty()) {
            lineas.pop();
        }
    }
}

fn deshacer_ini(
    ruta: &Path,
    guardados: &J,
    sep: &str,
    secciones: &[String],
    antes: Antes,
) -> Resultado<bool> {
    if !ruta.exists() || !se_puede_escribir(ruta) {
        return Ok(false);
    }
    let mut hoja = Hoja::de(leer(ruta)?);
    let limpio = |g: &J, k: &str| g.get(k).and_then(J::texto).map(|t| t.trim().to_string());
    for (ranura, g) in guardados.objeto().unwrap_or_default() {
        let Some((seccion, clave)) = ranura.split_once(SEPARADOR) else {
            continue;
        };
        let actual = ini_buscar(&hoja.lineas, seccion, clave);
        if actual.as_ref().map(|a| a.1.clone()) != limpio(g, "ours") {
            continue; // la persona lo cambió después: se respeta
        }
        match (g.get("prev").and_then(J::texto), actual) {
            (Some(previo), _) => ini_poner(&mut hoja.lineas, seccion, clave, previo, sep),
            (None, Some((i, _))) => {
                hoja.lineas.remove(i);
            }
            (None, None) => {}
        }
    }
    for s in secciones {
        quitar_seccion_vacia(&mut hoja.lineas, s);
    }
    let nuevo = hoja.texto(hoja.final_);
    terminar(ruta, &hoja.original, nuevo, antes)
}

// ---- JSON --------------------------------------------------------------------------------------

fn expandir_si_es_texto(cx: &Contexto, j: &J, modo: &str) -> Resultado<J> {
    match j.texto() {
        Some(t) => cx.expandir(t, modo).map(v),
        None => Ok(j.clone()),
    }
}

fn valores_json(cx: &Contexto, spec: &J, modo: &str) -> Resultado<J> {
    let mut s = vacio();
    if let Some(de) = pone(spec, "values_from") {
        match leer_json(&cx.ruta(de, modo)?) {
            Some(j @ J::Obj(_)) => s = j,
            _ => return app("rendered values are not a JSON object"),
        }
    }
    let por_modo = spec
        .get("values_by_mode")
        .and_then(|m| pone(m, modo).or_else(|| pone(m, "dark")));
    for fuente in [spec.get("values"), por_modo] {
        for (k, x) in fuente.and_then(J::objeto).unwrap_or_default() {
            s.poner(k, expandir_si_es_texto(cx, x, modo)?);
        }
    }
    Ok(s)
}

fn sangria(texto: &str) -> String {
    SANGRIA
        .captures(texto)
        .map_or_else(|| "    ".into(), |c| c[1].to_string())
}

/// Un JSON con el sangrado que tenía el archivo.
fn escribir_como(datos: &J, original: &str) -> String {
    dumps_con(datos, &sangria(original)) + "\n"
}

pub fn json(cx: &Contexto, spec: &J, modo: &str, registro: &mut J) -> Resultado<Hecho> {
    let (ruta, existe) = archivo_de(cx, spec, modo)?;
    let archivo = txt(&ruta);
    let valores = valores_json(cx, spec, modo)?;
    let agregar = spec
        .get("append")
        .and_then(J::objeto)
        .unwrap_or_default()
        .iter()
        .map(|(k, x)| Ok((k.clone(), expandir_si_es_texto(cx, x, modo)?)))
        .collect::<Resultado<Vec<_>>>()?;
    let mut muestra = valores.clone();
    for (k, x) in &agregar {
        muestra.poner(k, J::Lista(vec![x.clone()]));
    }
    let mut pista = dumps(&muestra, None);
    if pista.chars().count() > 300 {
        let claves: Vec<String> = muestra
            .objeto()
            .unwrap_or_default()
            .iter()
            .map(|(k, _)| solo_ascii(&dumps(&v(k.clone()), None)))
            .collect();
        pista = claves.join(", ");
    }
    if !existe {
        if pone(spec, "create").is_none() {
            return Ok((false, Some(aviso("missing_config", &archivo, &pista))));
        }
        if let Some(s) = del_sistema(cx, &ruta) {
            return Ok((false, Some(aviso("system_config", &txt(&s), &pista))));
        }
    }
    if !se_puede_escribir(&ruta) {
        return Ok((false, Some(aviso("read_only", &archivo, &pista))));
    }
    let original = if existe { leer(&ruta)? } else { String::new() };
    let datos = if original.trim().is_empty() {
        Some(vacio())
    } else {
        cargar(&original)
    };
    let Some(mut datos @ J::Obj(_)) = datos else {
        return Ok((false, Some(aviso("manual", &archivo, &pista)))); // con comentarios, por ejemplo
    };
    let antes = datos.clone();
    if existe {
        let textos = anotado(registro, "json_text", vacio());
        if textos.get(&archivo).is_none() {
            textos.poner(&archivo, v(original.clone()));
        }
    }
    let guardados = anotado(anotado(registro, "json", vacio()), &archivo, vacio());
    for (k, x) in valores.objeto().unwrap_or_default() {
        let mut g = guardados.get(k).cloned().unwrap_or_else(|| match datos.get(k) {
            Some(previo) => obj([("prev", previo.clone())]),
            None => vacio(),
        });
        g.poner("ours", x.clone());
        guardados.poner(k, g);
        datos.poner(k, x.clone());
    }
    for (k, x) in &agregar {
        let actual = datos.get(k).cloned();
        let esta = |l: &J| l.lista().is_some_and(|l| l.contains(x));
        let ranura = format!("+{k}");
        if guardados.get(&ranura).is_none() {
            guardados.poner(
                &ranura,
                obj([
                    ("item", x.clone()),
                    ("had", v(actual.as_ref().is_some_and(esta))),
                    ("missing", v(actual.is_none())),
                ]),
            );
        }
        match actual {
            Some(J::Lista(mut l)) if !l.contains(x) => {
                l.push(x.clone());
                datos.poner(k, J::Lista(l));
            }
            Some(a) if !a.nulo() => {}
            _ => datos.poner(k, J::Lista(vec![x.clone()])),
        }
    }
    if !existe {
        anotar_en(registro, "created", &archivo);
    }
    if datos == antes && existe {
        return Ok((false, None));
    }
    escribir_texto(&ruta, &escribir_como(&datos, &original))?;
    Ok((true, None))
}

fn deshacer_json(ruta: &Path, guardados: &J, creado: bool, texto: Option<&str>) -> Resultado<bool> {
    if !ruta.exists() || !se_puede_escribir(ruta) {
        return Ok(false);
    }
    let original = leer(ruta)?;
    let a_datos = |t: &str| {
        if t.trim().is_empty() {
            Some(vacio())
        } else {
            cargar(t)
        }
    };
    let Some(mut datos @ J::Obj(_)) = a_datos(&original) else {
        return Ok(false);
    };
    let antes = datos.clone();
    for (k, g) in guardados.objeto().unwrap_or_default() {
        if let Some(nombre) = k.strip_prefix('+') {
            let (Some(J::Lista(l)), Some(x)) = (datos.get(nombre), g.get("item")) else {
                continue;
            };
            let Some(i) = l
                .iter()
                .position(|y| y == x)
                .filter(|_| !g.get("had").is_some_and(J::verdad))
            else {
                continue;
            };
            let mut l = l.clone();
            l.remove(i);
            if l.is_empty() && g.get("missing").is_some_and(J::verdad) {
                datos.quitar(nombre);
            } else {
                datos.poner(nombre, J::Lista(l));
            }
            continue;
        }
        if datos.get(k).is_none() || datos.get(k) != g.get("ours") {
            continue; // la persona lo cambió después: se respeta
        }
        match g.get("prev") {
            Some(p) => datos.poner(k, p.clone()),
            None => {
                datos.quitar(k);
            }
        }
    }
    if creado && !datos.verdad() {
        borrar(ruta)?;
        return Ok(true);
    }
    if datos == antes {
        return Ok(false);
    }
    // Si quedó igual que al principio, el texto de entonces tal cual (con su sangrado y sus saltos).
    let nuevo = match texto {
        Some(t) if a_datos(t).as_ref() == Some(&datos) => t.to_string(),
        _ => escribir_como(&datos, &original),
    };
    escribir_texto(ruta, &nuevo)?;
    Ok(true)
}

// ---- gsettings ---------------------------------------------------------------------------------

fn tema_instalado(cx: &Contexto, nombre: &str) -> bool {
    let mut bases = vec![cx.home.join(".themes"), cx.datos.join("themes")];
    bases.extend(cx.carpetas_datos.iter().map(|d| d.join("themes")));
    bases.push("/usr/share/themes".into());
    bases.iter().any(|b| b.join(nombre).is_dir())
}

pub fn gsettings(cx: &Contexto, spec: &J, modo: &str, registro: &mut J) -> Resultado<Hecho> {
    if cx.cual("gsettings").is_none() {
        return Ok((false, None));
    }
    let campo = |k: &str| match spec.get(k).and_then(J::texto) {
        Some(t) => Ok(t),
        None => app(format!("'{k}'")),
    };
    let (esquema, clave) = (campo("schema")?, campo("key")?);
    let valor = match spec.get("value") {
        Some(m @ J::Obj(_)) => m.get(modo).or_else(|| m.get("dark")),
        otro => otro,
    };
    let valor = cx.expandir(&valor.map_or_else(|| "None".into(), como_str), modo)?;
    if pone(spec, "requires_theme").is_some() {
        let nombre = valor.trim_matches(['\'', '"']);
        if !tema_instalado(cx, nombre) {
            return Ok((false, Some(aviso("no_theme", "", nombre))));
        }
    }
    let Some(actual) = cx.callado(&["gsettings", "get", esquema, clave]) else {
        return Ok((false, None));
    };
    let guardados = anotado(registro, "gsettings", vacio());
    let ranura = format!("{esquema}{SEPARADOR}{clave}");
    let mut g = guardados
        .get(&ranura)
        .cloned()
        .unwrap_or_else(|| obj([("prev", v(actual.clone()))]));
    g.poner("ours", v(valor.clone()));
    guardados.poner(&ranura, g);
    if actual == valor {
        return Ok((false, None));
    }
    let bien = cx
        .callado(&["gsettings", "set", esquema, clave, &valor])
        .is_some();
    Ok((bien, None))
}

/// El modo claro u oscuro para las apps que preguntan por él (cuando «gtk» no lo pone).
pub fn esquema_de_color(cx: &Contexto, modo: &str) {
    let valor = if modo == "dark" {
        "'prefer-dark'"
    } else {
        "'default'"
    };
    let base = ["org.gnome.desktop.interface", "color-scheme"];
    if cx
        .callado(&["gsettings", "get", base[0], base[1]])
        .is_some_and(|a| a != valor)
    {
        cx.callado(&["gsettings", "set", base[0], base[1], valor]);
    }
}

fn deshacer_gsettings(cx: &Contexto, guardados: &J) -> bool {
    let mut cambio = false;
    for (ranura, g) in guardados.objeto().unwrap_or_default() {
        let (Some((esquema, clave)), Some(previo)) =
            (ranura.split_once(SEPARADOR), g.get("prev").and_then(J::texto))
        else {
            continue;
        };
        let actual = cx.callado(&["gsettings", "get", esquema, clave]);
        if actual.is_some() && actual.as_deref() == g.get("ours").and_then(J::texto) {
            cambio |= cx
                .callado(&["gsettings", "set", esquema, clave, previo])
                .is_some();
        }
    }
    cambio
}

/// Deja todo lo de una app como estaba antes de ponerle los colores. Cierto si cambió algo.
pub fn deshacer(cx: &Contexto, registro: &J) -> bool {
    let trae = |clave: &str, ruta: &str| textos(registro.get(clave)).iter().any(|x| x == ruta);
    let antes = |ruta: &str| Antes {
        creado: trae("created", ruta),
        sin_salto: trae("no_eol", ruta),
        con_aire: trae("padded", ruta),
    };
    let de = |clave: &str| registro.get(clave).and_then(J::objeto).unwrap_or_default();
    let dato = |clave: &str, ruta: &str| registro.get(clave).and_then(|x| x.get(ruta));
    let mut cambio = false;
    for (ruta, estilo) in de("lines") {
        cambio |= deshacer_linea(estilo, Path::new(ruta), antes(ruta)).unwrap_or(false);
    }
    for (ruta, guardados) in de("ini") {
        let sep = dato("ini_sep", ruta).and_then(J::texto).unwrap_or("=");
        let secciones = textos(dato("ini_sections", ruta));
        cambio |= deshacer_ini(Path::new(ruta), guardados, sep, &secciones, antes(ruta)).unwrap_or(false);
    }
    for (ruta, guardados) in de("json") {
        let texto = dato("json_text", ruta).and_then(J::texto);
        cambio |= deshacer_json(Path::new(ruta), guardados, antes(ruta).creado, texto).unwrap_or(false);
    }
    if let Some(g) = pone(registro, "gsettings") {
        cambio |= deshacer_gsettings(cx, g);
    }
    for salida in textos(registro.get("outputs")) {
        let p = Path::new(&salida);
        if p.is_file() || super::archivos::es_enlace(p) {
            cambio |= borrar(p).is_ok();
        }
    }
    cambio
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn l(t: &str) -> Vec<String> {
        a_lineas(t).0
    }

    #[test]
    fn lineas() {
        for (t, n, f) in [
            ("", 0, false),
            ("\n", 0, true),
            ("a", 1, false),
            ("a\n\n", 2, true),
        ] {
            let (x, y) = a_lineas(t);
            assert_eq!((x.len(), y), (n, f), "{t:?}");
        }
    }

    #[test]
    fn secciones() {
        let t = l("a=1\n[B] ; nota\nx = 2\n\n[C][D]\ny=3\n");
        assert_eq!(tramo(&t, Some("")), Some((0, 1)));
        assert_eq!(tramo(&t, Some("B")), Some((2, 4)));
        assert_eq!(ini_buscar(&t, "C][D", "y"), Some((5, "3".into())));
        assert_eq!(ini_buscar(&t, "B", "y"), None);
    }

    #[test]
    fn bloques() {
        let t = l(
            "a\n# >>> serpantinum theme >>>\nx\n# <<< serpantinum theme <<<\nb\n# >>> serpantinum theme >>>\nc\n",
        );
        let (r, p) = sin_bloques(&t);
        assert_eq!(r, ["a", "b", "# >>> serpantinum theme >>>", "c"]); // el que no cierra se queda
        assert_eq!(p, Some(1));
    }
}

//! Vortex Scanner (núcleo, sin interfaz): de una página ya leída por el navegador saca una copia que se
//! ve igual sin internet y un resumen de su diseño para replicarla.
//!
//! La página (`escaner.js` en la ventana) entrega el HTML ya armado, con las direcciones de sus imágenes,
//! estilos e íconos en absoluto, y un análisis de lo que se ve (colores, letras, medidas, tecnologías).
//! Aquí se bajan los recursos con curl (en paralelo), se buscan dentro de las hojas de estilo sus
//! fuentes e imágenes, se cambian las direcciones por las copias locales y se escribe todo en una
//! carpeta: `index.html`, `original.html`, `recursos/`, `estilos-completos.css`, `diseno.md`.

use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Hasta cuántos archivos se bajan (una página normal trae de 30 a 200).
pub const MAX_RECURSOS: usize = 600;

/// Lo que manda la página.
#[derive(Debug, Default, Deserialize)]
pub struct Lectura {
    pub html: String,
    /// (dirección absoluta, tipo: «css», «img», «recurso»)
    #[serde(default)]
    pub recursos: Vec<(String, String)>,
    #[serde(default)]
    pub analisis: Analisis,
}

/// Lo que se ve de la página, contado en sus elementos visibles.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Analisis {
    pub titulo: String,
    pub descripcion: String,
    pub idioma: String,
    pub imagen_social: String,
    pub color_tema: String,
    pub ancho: u32,
    pub alto: u32,
    /// (valor, veces)
    pub colores: Vec<(String, u32)>,
    pub fondos: Vec<(String, u32)>,
    pub bordes: Vec<(String, u32)>,
    pub familias: Vec<(String, u32)>,
    pub tamanos: Vec<(String, u32)>,
    pub pesos: Vec<(String, u32)>,
    pub alturas: Vec<(String, u32)>,
    pub radios: Vec<(String, u32)>,
    pub sombras: Vec<(String, u32)>,
    pub espacios: Vec<(String, u32)>,
    pub degradados: Vec<(String, u32)>,
    pub transiciones: Vec<(String, u32)>,
    /// Las fuentes que la página cargó (`document.fonts`).
    pub fuentes_cargadas: Vec<String>,
    pub tecnologias: Vec<String>,
    /// (nivel, texto)
    pub encabezados: Vec<(u8, String)>,
    /// (etiqueta, cuántos): header, nav, main, section, footer, img, a, button…
    pub piezas: Vec<(String, u32)>,
    pub flex: u32,
    pub grid: u32,
    pub animaciones: u32,
    pub variables: Vec<(String, String)>,
}

/// Lo que quedó en la carpeta.
#[derive(Debug, Default)]
pub struct Resultado {
    pub carpeta: PathBuf,
    pub archivos: usize,
    pub fallidos: usize,
    pub bytes: u64,
    pub medias: Vec<String>,
    pub resumen: String,
}

/// `rel` visto desde `base` → dirección absoluta http(s), sin `#…`. `None` para data:, blob:, anclas…
pub fn resolver(base: &str, rel: &str) -> Option<String> {
    let rel = rel.trim();
    let minus = rel.to_ascii_lowercase();
    if rel.is_empty()
        || rel.starts_with('#')
        || ["data:", "blob:", "javascript:", "mailto:", "tel:", "about:"]
            .iter()
            .any(|p| minus.starts_with(p))
    {
        return None;
    }
    let sin_ancla = |s: &str| s.split('#').next().unwrap_or(s).to_string();
    if minus.starts_with("http://") || minus.starts_with("https://") {
        return Some(sin_ancla(rel));
    }
    let (esquema, resto) = base.split_once("://")?;
    if !(esquema == "http" || esquema == "https") {
        return None;
    }
    if let Some(r) = rel.strip_prefix("//") {
        return Some(sin_ancla(&format!("{esquema}://{r}")));
    }
    let fin_host = resto.find(['/', '?', '#']).unwrap_or(resto.len());
    let origen = format!("{esquema}://{}", &resto[..fin_host]);
    let ruta_base = resto[fin_host..].split(['?', '#']).next().unwrap_or("");
    let junta = if rel.starts_with('/') {
        rel.to_string()
    } else if rel.starts_with('?') {
        format!("{}{rel}", if ruta_base.is_empty() { "/" } else { ruta_base })
    } else {
        let dir = match ruta_base.rfind('/') {
            Some(i) => &ruta_base[..=i],
            None => "/",
        };
        format!("{dir}{rel}")
    };
    // Quita los «.» y «..» de la ruta (la parte antes de «?»).
    let (ruta, consulta) = match junta.split_once('?') {
        Some((r, q)) => (r.to_string(), Some(q.to_string())),
        None => (junta, None),
    };
    let mut partes: Vec<&str> = Vec::new();
    let termina_en_barra = ruta.ends_with('/') || ruta.ends_with("/.") || ruta.ends_with("/..");
    for p in ruta.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                partes.pop();
            }
            _ => partes.push(p),
        }
    }
    let mut limpia = format!("/{}", partes.join("/"));
    if termina_en_barra && !limpia.ends_with('/') {
        limpia.push('/');
    }
    let mut url = format!("{origen}{limpia}");
    if let Some(q) = consulta {
        url.push('?');
        url.push_str(&q);
    }
    Some(sin_ancla(&url))
}

/// Las direcciones dentro de una hoja de estilo (`url(…)` y `@import "…"`), tal como están escritas.
pub fn urls_css(css: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut resto = css;
    while let Some(i) = resto.find("url(") {
        let tras = &resto[i + 4..];
        let Some(fin) = tras.find(')') else { break };
        let valor = tras[..fin].trim().trim_matches(['"', '\'']).trim();
        if !valor.is_empty() {
            out.push(valor.to_string());
        }
        resto = &tras[fin..];
    }
    // @import "a.css"; (sin url())
    for linea in css.split("@import").skip(1) {
        let l = linea.trim_start();
        if let Some(c) = l.chars().next()
            && (c == '"' || c == '\'')
            && let Some(fin) = l[1..].find(c)
        {
            out.push(l[1..1 + fin].to_string());
        }
    }
    out
}

/// Cambia cada `url(…)` (y `@import "…"`) que apunte a algo de `mapa` (dirección absoluta → ruta local).
pub fn reescribir_css(css: &str, base: &str, mapa: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(css.len());
    let mut resto = css;
    while let Some(i) = resto.find("url(") {
        out.push_str(&resto[..i + 4]);
        let tras = &resto[i + 4..];
        let Some(fin) = tras.find(')') else {
            resto = tras;
            break;
        };
        let crudo = &tras[..fin];
        let valor = crudo.trim().trim_matches(['"', '\'']).trim();
        match resolver(base, valor).and_then(|a| mapa.get(&a)) {
            Some(local) => {
                out.push('"');
                out.push_str(local);
                out.push('"');
            }
            None => out.push_str(crudo),
        }
        resto = &tras[fin..];
    }
    out.push_str(resto);
    // @import "x.css"
    let mut final_ = String::with_capacity(out.len());
    let mut partes = out.split("@import");
    if let Some(p) = partes.next() {
        final_.push_str(p);
    }
    for p in partes {
        final_.push_str("@import");
        let sin_esp = p.trim_start();
        let espacios = &p[..p.len() - sin_esp.len()];
        if let Some(c) = sin_esp.chars().next()
            && (c == '"' || c == '\'')
            && let Some(fin) = sin_esp[1..].find(c)
            && let Some(local) = resolver(base, &sin_esp[1..1 + fin]).and_then(|a| mapa.get(&a))
        {
            final_.push_str(espacios);
            final_.push('"');
            final_.push_str(local);
            final_.push('"');
            final_.push_str(&sin_esp[1 + fin + 1..]);
        } else {
            final_.push_str(p);
        }
    }
    final_
}

/// Las media queries de una hoja (para «Diseño adaptable»).
pub fn media_queries(css: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut resto = css;
    while let Some(i) = resto.find("@media") {
        let tras = &resto[i + 6..];
        let fin = tras.find('{').unwrap_or(tras.len());
        let q = tras[..fin].split_whitespace().collect::<Vec<_>>().join(" ");
        if !q.is_empty() && q.len() < 160 && !out.contains(&q) {
            out.push(q);
        }
        resto = &tras[fin..];
    }
    out
}

/// Un nombre de archivo para la copia local de `url` (único en `usados`).
pub fn nombre_local(url: &str, tipo: &str, usados: &mut HashSet<String>) -> String {
    let sin_consulta = url.split(['?', '#']).next().unwrap_or(url);
    // Solo la ruta (sin «https://sitio.com»): su último pedazo.
    let ruta = sin_consulta
        .split_once("://")
        .map(|(_, r)| r.find('/').map_or("", |i| &r[i..]))
        .unwrap_or(sin_consulta);
    let ultimo = ruta
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_string();
    let mut base: String = ultimo
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    base = base.trim_matches(['-', '.']).to_string();
    if base.is_empty() {
        base = if tipo == "css" {
            "estilos".into()
        } else {
            "archivo".into()
        };
    }
    let (mut tronco, mut ext) = match base.rsplit_once('.') {
        Some((t, e)) if !t.is_empty() && e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()) => {
            (t.to_string(), e.to_ascii_lowercase())
        }
        _ => (base.clone(), String::new()),
    };
    if tipo == "css" && ext != "css" {
        if !ext.is_empty() {
            tronco = format!("{tronco}-{ext}");
        }
        ext = "css".into();
    }
    tronco.truncate(60);
    let armar = |n: usize| {
        let t = if n == 1 {
            tronco.clone()
        } else {
            format!("{tronco}-{n}")
        };
        if ext.is_empty() { t } else { format!("{t}.{ext}") }
    };
    let mut n = 1;
    let mut nombre = armar(n);
    while usados.contains(&nombre.to_ascii_lowercase()) {
        n += 1;
        nombre = armar(n);
    }
    usados.insert(nombre.to_ascii_lowercase());
    nombre
}

/// Un valor para el archivo de configuración de curl (entre comillas, escapado).
fn para_curl(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' | '\r' => {}
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Baja `pares` (dirección, destino) con un solo curl en paralelo. Devuelve los que sí llegaron.
pub fn bajar(pares: &[(String, PathBuf)], referer: &str, agente: &str) -> Vec<bool> {
    if pares.is_empty() {
        return Vec::new();
    }
    let mut cfg = String::new();
    for (url, destino) in pares {
        cfg.push_str(&format!(
            "url = {}\noutput = {}\n",
            para_curl(url),
            para_curl(&destino.to_string_lossy())
        ));
    }
    let lista = std::env::temp_dir().join(format!("vortex-scanner-{}.txt", std::process::id()));
    if std::fs::write(&lista, cfg).is_err() {
        return vec![false; pares.len()];
    }
    let _ = std::process::Command::new("curl")
        .args([
            "--parallel",
            "--parallel-max",
            "10",
            "-fsSL",
            "--compressed",
            "--max-time",
            "60",
            "--max-filesize",
            "40000000",
            "--retry",
            "1",
            "-A",
            agente,
            "-e",
            referer,
            "-K",
        ])
        .arg(&lista)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    let _ = std::fs::remove_file(&lista);
    pares
        .iter()
        .map(|(_, d)| std::fs::metadata(d).is_ok_and(|m| m.len() > 0))
        .collect()
}

/// «rgb(12, 34, 56)» → «#0c2238»; con transparencia, «#0c223880». Lo demás, igual.
pub fn color_hex(c: &str) -> String {
    let t = c.trim();
    let Some(dentro) = t
        .strip_prefix("rgba(")
        .or_else(|| t.strip_prefix("rgb("))
        .and_then(|r| r.strip_suffix(')'))
    else {
        return t.to_string();
    };
    let nums: Vec<f64> = dentro
        .split([',', ' ', '/'])
        .filter(|x| !x.is_empty())
        .filter_map(|x| x.trim().parse::<f64>().ok())
        .collect();
    if nums.len() < 3 {
        return t.to_string();
    }
    let b = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    let mut s = format!("#{:02x}{:02x}{:02x}", b(nums[0]), b(nums[1]), b(nums[2]));
    if let Some(a) = nums.get(3)
        && *a < 1.0
    {
        s.push_str(&format!("{:02x}", b(a * 255.0)));
    }
    s
}

/// Guarda la copia: baja los recursos, cambia las direcciones y escribe la carpeta.
/// `original`: el HTML tal como lo mandó el sitio. `captura`: el PNG de la página completa.
pub fn guardar(
    carpeta: &Path,
    url: &str,
    lectura: &Lectura,
    original: Option<&str>,
    captura: Option<&[u8]>,
    agente: &str,
    fecha: &str,
) -> std::io::Result<Resultado> {
    let recursos_dir = carpeta.join("recursos");
    std::fs::create_dir_all(&recursos_dir)?;
    let mut usados = HashSet::new();
    // dirección absoluta → nombre local (solo los que llegaron)
    let mut locales: HashMap<String, String> = HashMap::new();
    let mut tipos: HashMap<String, String> = HashMap::new();
    let mut fallidos = 0;
    let mut pendientes: Vec<(String, String)> = Vec::new();
    let mut vistos: HashSet<String> = HashSet::new();
    for (u, t) in &lectura.recursos {
        if vistos.insert(u.clone()) && pendientes.len() < MAX_RECURSOS {
            pendientes.push((u.clone(), t.clone()));
        }
    }
    let mut hojas: Vec<(String, String)> = Vec::new(); // (dirección, nombre) de las CSS bajadas
    // Hasta tres rondas: la página, lo que piden sus hojas y lo que piden las hojas importadas.
    for _ in 0..3 {
        if pendientes.is_empty() {
            break;
        }
        let pares: Vec<(String, PathBuf)> = pendientes
            .iter()
            .map(|(u, t)| (u.clone(), recursos_dir.join(nombre_local(u, t, &mut usados))))
            .collect();
        let llegaron = bajar(&pares, url, agente);
        let mut nuevos = Vec::new();
        for (((u, t), (_, destino)), ok) in pendientes.iter().zip(&pares).zip(llegaron) {
            if !ok {
                fallidos += 1;
                continue;
            }
            let nombre = destino
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            locales.insert(u.clone(), nombre.clone());
            tipos.insert(u.clone(), t.clone());
            let es_css = t == "css" || nombre.ends_with(".css");
            if es_css && let Ok(texto) = std::fs::read_to_string(destino) {
                hojas.push((u.clone(), nombre.clone()));
                for r in urls_css(&texto) {
                    if let Some(a) = resolver(u, &r)
                        && vistos.len() < MAX_RECURSOS
                        && vistos.insert(a.clone())
                    {
                        let tipo = if a.split('?').next().unwrap_or("").ends_with(".css") {
                            "css"
                        } else {
                            "recurso"
                        };
                        nuevos.push((a, tipo.to_string()));
                    }
                }
            }
        }
        pendientes = nuevos;
    }
    // Las hojas: sus direcciones a las copias (todo vive en la misma carpeta «recursos»).
    let mut todo_css = String::new();
    let mut medias = Vec::new();
    for (u, nombre) in &hojas {
        let ruta = recursos_dir.join(nombre);
        if let Ok(texto) = std::fs::read_to_string(&ruta) {
            let nuevo = reescribir_css(&texto, u, &locales);
            let _ = std::fs::write(&ruta, &nuevo);
            for m in media_queries(&texto) {
                if !medias.contains(&m) {
                    medias.push(m);
                }
            }
            todo_css.push_str(&format!("/* ==== {u} ==== */\n"));
            let con_ruta: HashMap<String, String> = locales
                .iter()
                .map(|(k, v)| (k.clone(), format!("recursos/{v}")))
                .collect();
            todo_css.push_str(&reescribir_css(&texto, u, &con_ruta));
            todo_css.push_str("\n\n");
        }
    }
    // El HTML: cada dirección bajada por su copia (las más largas primero, para no partir otras).
    let mut html = lectura.html.clone();
    let mut orden: Vec<(&String, &String)> = locales.iter().collect();
    orden.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
    for (abs, nombre) in orden {
        let local = format!("recursos/{nombre}");
        html = html.replace(abs.as_str(), &local);
        if abs.contains('&') {
            html = html.replace(&abs.replace('&', "&amp;"), &local);
        }
    }
    for m in media_queries(&html) {
        if !medias.contains(&m) {
            medias.push(m);
        }
    }
    let aviso = format!(
        "<!-- Copia hecha con Vortex Scanner (Vortex Web) de {} el {fecha}. Sin JavaScript: se ve como estaba. -->\n",
        url.replace("--", "%2D%2D")
    );
    std::fs::write(carpeta.join("index.html"), format!("{aviso}{html}"))?;
    if let Some(o) = original {
        std::fs::write(carpeta.join("original.html"), o)?;
    }
    if !todo_css.is_empty() {
        std::fs::write(carpeta.join("estilos-completos.css"), &todo_css)?;
    }
    if let Some(png) = captura {
        std::fs::write(carpeta.join("captura.png"), png)?;
    }
    let bytes = carpeta_bytes(carpeta);
    let archivos = locales.len();
    let resumen = resumen_md(
        url,
        fecha,
        &lectura.analisis,
        archivos,
        fallidos,
        &medias,
        captura.is_some(),
    );
    std::fs::write(carpeta.join("diseno.md"), &resumen)?;
    Ok(Resultado {
        carpeta: carpeta.to_path_buf(),
        archivos,
        fallidos,
        bytes,
        medias,
        resumen,
    })
}

fn carpeta_bytes(p: &Path) -> u64 {
    let Ok(dir) = std::fs::read_dir(p) else {
        return 0;
    };
    dir.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => carpeta_bytes(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn tabla(titulo: &str, filas: &[(String, u32)], n: usize, hex: bool) -> String {
    if filas.is_empty() {
        return String::new();
    }
    let mut s = format!("### {titulo}\n\n| Valor | Veces |\n|---|---|\n");
    for (v, c) in filas.iter().take(n) {
        let v = if hex { color_hex(v) } else { v.clone() };
        s.push_str(&format!("| `{}` | {c} |\n", v.replace('|', "\\|")));
    }
    s.push('\n');
    s
}

/// El resumen del diseño, en Markdown: para replicar la página (a mano o dándoselo a una IA).
pub fn resumen_md(
    url: &str,
    fecha: &str,
    a: &Analisis,
    archivos: usize,
    fallidos: usize,
    medias: &[String],
    con_captura: bool,
) -> String {
    let mut s = String::new();
    let titulo = if a.titulo.trim().is_empty() {
        url
    } else {
        a.titulo.trim()
    };
    s.push_str(&format!(
        "# {titulo}\n\nEscaneado con **Vortex Scanner** (Vortex Web) el {fecha}.\n\n"
    ));
    s.push_str(&format!("- Dirección: {url}\n"));
    if !a.descripcion.is_empty() {
        s.push_str(&format!("- Descripción: {}\n", a.descripcion));
    }
    if !a.idioma.is_empty() {
        s.push_str(&format!("- Idioma: `{}`\n", a.idioma));
    }
    if !a.color_tema.is_empty() {
        s.push_str(&format!("- Color del tema: `{}`\n", a.color_tema));
    }
    if a.ancho > 0 {
        s.push_str(&format!(
            "- Medida de la página al escanear: {} × {} px\n",
            a.ancho, a.alto
        ));
    }
    s.push_str("\n## Qué hay en esta carpeta\n\n");
    s.push_str("- `index.html`: la copia. Se abre sin internet y se ve como estaba (sin su JavaScript: los menús o animaciones que dependen de él no se mueven).\n");
    s.push_str("- `original.html`: el HTML tal como lo mandó el sitio, antes de correr su JavaScript.\n");
    s.push_str(&format!(
        "- `recursos/`: {archivos} archivos (imágenes, estilos, fuentes, íconos){}.\n",
        if fallidos > 0 {
            format!("; {fallidos} no se pudieron bajar y se quedaron con su dirección de internet")
        } else {
            String::new()
        }
    ));
    s.push_str("- `estilos-completos.css`: todas sus hojas de estilo juntas, en orden.\n");
    if con_captura {
        s.push_str("- `captura.png`: la página completa como se veía.\n");
    }
    if !a.tecnologias.is_empty() {
        s.push_str("\n## Con qué está hecha\n\n");
        for t in &a.tecnologias {
            s.push_str(&format!("- {t}\n"));
        }
    }
    s.push_str("\n## Colores\n\n");
    s.push_str(&tabla("Texto", &a.colores, 10, true));
    s.push_str(&tabla("Fondos", &a.fondos, 10, true));
    s.push_str(&tabla("Bordes", &a.bordes, 6, true));
    s.push_str(&tabla("Degradados", &a.degradados, 5, false));
    if !a.variables.is_empty() {
        s.push_str("### Variables CSS de la raíz\n\n```css\n:root {\n");
        for (k, v) in a.variables.iter().take(60) {
            s.push_str(&format!("  {k}: {v};\n"));
        }
        s.push_str("}\n```\n\n");
    }
    s.push_str("## Tipografía\n\n");
    s.push_str(&tabla("Familias", &a.familias, 6, false));
    if !a.fuentes_cargadas.is_empty() {
        s.push_str("### Fuentes que carga\n\n");
        for f in a.fuentes_cargadas.iter().take(20) {
            s.push_str(&format!("- {f}\n"));
        }
        s.push('\n');
    }
    s.push_str(&tabla("Tamaños", &a.tamanos, 12, false));
    s.push_str(&tabla("Pesos", &a.pesos, 8, false));
    s.push_str(&tabla("Alto de línea", &a.alturas, 8, false));
    s.push_str("## Formas y espacios\n\n");
    s.push_str(&tabla("Esquinas redondeadas", &a.radios, 8, false));
    s.push_str(&tabla("Sombras", &a.sombras, 6, false));
    s.push_str(&tabla(
        "Espacios más usados (relleno, margen, separación)",
        &a.espacios,
        12,
        false,
    ));
    s.push_str(&tabla("Transiciones", &a.transiciones, 6, false));
    s.push_str("## Maquetación\n\n");
    s.push_str(&format!(
        "- Cajas con flex: {}; con grid: {}; con animación: {}.\n",
        a.flex, a.grid, a.animaciones
    ));
    if !medias.is_empty() {
        s.push_str("\n### Diseño adaptable (media queries)\n\n");
        for m in medias.iter().take(30) {
            s.push_str(&format!("- `@media {m}`\n"));
        }
    }
    if !a.piezas.is_empty() {
        s.push_str("\n## Estructura\n\n");
        let p: Vec<String> = a.piezas.iter().map(|(k, n)| format!("`<{k}>` {n}")).collect();
        s.push_str(&format!("{}\n", p.join(" · ")));
    }
    if !a.encabezados.is_empty() {
        s.push_str("\n### Títulos, en orden\n\n");
        for (n, t) in a.encabezados.iter().take(50) {
            let sangria = "  ".repeat((*n as usize).saturating_sub(1));
            s.push_str(&format!("{sangria}- h{n}: {t}\n"));
        }
    }
    if !a.imagen_social.is_empty() {
        s.push_str(&format!("\nImagen para redes: {}\n", a.imagen_social));
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn resolver_direcciones() {
        let b = "https://a.mx/blog/nota.html?x=1#arriba";
        assert_eq!(
            resolver(b, "img/a.png").as_deref(),
            Some("https://a.mx/blog/img/a.png")
        );
        assert_eq!(resolver(b, "../c.css").as_deref(), Some("https://a.mx/c.css"));
        assert_eq!(
            resolver(b, "/f.woff2?v=2#x").as_deref(),
            Some("https://a.mx/f.woff2?v=2")
        );
        assert_eq!(
            resolver(b, "//cdn.mx/a.js").as_deref(),
            Some("https://cdn.mx/a.js")
        );
        assert_eq!(resolver(b, "https://b.mx/z").as_deref(), Some("https://b.mx/z"));
        assert_eq!(resolver(b, "./../../d/e").as_deref(), Some("https://a.mx/d/e"));
        assert_eq!(
            resolver("https://a.mx", "x.png").as_deref(),
            Some("https://a.mx/x.png")
        );
        for no in [
            "data:image/png;base64,AA",
            "#id",
            "javascript:void(0)",
            "blob:https://a.mx/1",
            "",
        ] {
            assert_eq!(resolver(b, no), None);
        }
    }

    #[test]
    fn css_se_lee_y_se_reescribe() {
        let css = r#"@import "base.css"; @font-face { src: url('../f/i.woff2') format("woff2"), url(data:font/woff;base64,AA); }
.a { background: url( "img/fondo.jpg" ) }"#;
        assert_eq!(
            urls_css(css),
            vec![
                "../f/i.woff2",
                "data:font/woff;base64,AA",
                "img/fondo.jpg",
                "base.css"
            ]
        );
        let base = "https://a.mx/css/main.css";
        let mut mapa = HashMap::new();
        mapa.insert("https://a.mx/f/i.woff2".to_string(), "i.woff2".to_string());
        mapa.insert(
            "https://a.mx/css/img/fondo.jpg".to_string(),
            "fondo.jpg".to_string(),
        );
        mapa.insert("https://a.mx/css/base.css".to_string(), "base.css".to_string());
        let r = reescribir_css(css, base, &mapa);
        assert!(r.contains(r#"url("i.woff2")"#));
        assert!(r.contains(r#"url("fondo.jpg")"#));
        assert!(r.contains("url(data:font/woff;base64,AA)"));
        assert!(r.contains(r#"@import "base.css";"#));
    }

    #[test]
    fn nombres_unicos_y_con_extension() {
        let mut u = HashSet::new();
        assert_eq!(
            nombre_local("https://a.mx/img/Logo Final.PNG?v=3", "img", &mut u),
            "Logo-Final.png"
        );
        assert_eq!(
            nombre_local("https://b.mx/x/Logo Final.png", "img", &mut u),
            "Logo-Final-2.png"
        );
        assert_eq!(
            nombre_local("https://fonts.googleapis.com/css2?family=Inter", "css", &mut u),
            "css2.css"
        );
        assert_eq!(nombre_local("https://a.mx/", "css", &mut u), "estilos.css");
        assert_eq!(
            nombre_local("https://a.mx/estilo.php", "css", &mut u),
            "estilo-php.css"
        );
        assert_eq!(nombre_local("https://a.mx/foto", "img", &mut u), "foto");
    }

    #[test]
    fn colores_a_hex() {
        assert_eq!(color_hex("rgb(255, 0, 16)"), "#ff0010");
        assert_eq!(color_hex("rgba(0, 0, 0, 0.5)"), "#00000080");
        assert_eq!(color_hex("rgb(10 20 30 / 1)"), "#0a141e");
        assert_eq!(color_hex("transparent"), "transparent");
    }

    #[test]
    fn media_queries_sin_repetir() {
        let m = media_queries(
            "@media (max-width: 768px) {a{}} @media   (max-width:768px){} @media (max-width: 768px) {b{}}",
        );
        assert_eq!(m, vec!["(max-width: 768px)", "(max-width:768px)"]);
    }

    #[test]
    fn resumen_tiene_lo_importante() {
        let a = Analisis {
            titulo: "Neusco".into(),
            colores: vec![("rgb(255, 255, 255)".into(), 40)],
            tecnologias: vec!["Next.js (React)".into()],
            encabezados: vec![(1, "Hola".into()), (2, "Precios".into())],
            ..Default::default()
        };
        let md = resumen_md(
            "https://neusco.mx/",
            "30/11/2026",
            &a,
            12,
            1,
            &["(max-width: 600px)".into()],
            true,
        );
        assert!(md.starts_with("# Neusco"));
        assert!(md.contains("`#ffffff` | 40"));
        assert!(md.contains("Next.js (React)"));
        assert!(md.contains("  - h2: Precios"));
        assert!(md.contains("1 no se pudieron bajar"));
        assert!(md.contains("`@media (max-width: 600px)`"));
    }

    #[test]
    fn guardar_sin_internet() {
        // Sin recursos no se llama a curl: se escriben los archivos y el resumen.
        let d = tempfile::tempdir().unwrap();
        let l = Lectura {
            html:
                "<!DOCTYPE html><html><body><p>hola</p><style>@media (min-width: 1px){}</style></body></html>"
                    .into(),
            ..Default::default()
        };
        let r = guardar(
            d.path(),
            "https://a.mx/",
            &l,
            Some("<p>orig</p>"),
            Some(b"png"),
            "UA",
            "hoy",
        )
        .unwrap();
        assert_eq!(r.archivos, 0);
        assert!(d.path().join("index.html").exists());
        assert_eq!(
            std::fs::read_to_string(d.path().join("original.html")).unwrap(),
            "<p>orig</p>"
        );
        assert!(d.path().join("diseno.md").exists());
        assert_eq!(r.medias, vec!["(min-width: 1px)"]);
    }
}

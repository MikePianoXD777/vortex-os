//! El catálogo de YouTube Music: la página de un artista (foto, populares, álbumes, sencillos) y la de un álbum
//! (portada, año, canciones), con `browse`. Reutiliza `descargas` (`pedir_json`, `cliente`, `artista_id`…).
//!
//! Todo se guarda un día en la caché (`<cache>/catalogo/<hash>.json`): sin internet se da lo que haya
//! guardado, aunque sea viejo. Las pruebas pasan un `pedir` de mentira (respuestas JSON guardadas).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::descargas::{
    self, Fallo, Pedir, RE_ANIO, RE_OLAK, RE_SINGLE, cliente, runs, texto_de, todos, ultima_foto,
};

/// Cuánto vale lo guardado: un día.
pub const VIGENCIA: f64 = 86_400.0;
const URL_BROWSE: &str = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false";

/// Por qué no hay página: sin conexión (y nada guardado) o YouTube contestó algo que no se entiende.
#[derive(Debug, Clone, PartialEq)]
pub enum ErrorCatalogo {
    SinConexion(String),
    NoExiste,
}

impl std::fmt::Display for ErrorCatalogo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SinConexion(m) => write!(f, "Sin conexión: {m}"),
            Self::NoExiste => write!(f, "No se encontró en YouTube Music"),
        }
    }
}

impl std::error::Error for ErrorCatalogo {}

/// La página de un artista.
///
/// `populares`: canciones `{id, url, titulo, artistas, album, album_id, reproducciones, duracion: 0, portada}`
/// (la misma forma que `descargas::leer_ytmusic`, para tocarlas y bajarlas igual).
/// `albumes` y `sencillos`: `{id, titulo, artista, tipo, anio, portada}` (como `descargas::lanzamientos`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PaginaArtista {
    pub id: String,
    pub nombre: String,
    /// La foto grande (https).
    pub foto: String,
    pub descripcion: String,
    /// «1,2 M oyentes mensuales» (como lo da YouTube Music; puede ir vacío).
    pub oyentes: String,
    pub populares: Vec<Value>,
    pub albumes: Vec<Value>,
    pub sencillos: Vec<Value>,
    /// Un video de sus populares para iniciar la radio del artista (vacío si no hay).
    pub radio_de: String,
}

/// La página de un álbum, single o EP.
///
/// `canciones`: `{id, url, titulo, artistas, album, pista, duracion, portada}`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PaginaAlbum {
    pub id: String,
    pub titulo: String,
    pub artista: String,
    /// El canal «UC…» del artista (para abrir su página); vacío si no lo trae.
    pub artista_id: String,
    /// «Álbum», «Single» o «EP».
    pub tipo: String,
    pub anio: i64,
    pub portada: String,
    /// La playlist «OLAK…» para bajarlo entero (vacía si no la trae).
    pub lista: String,
    pub canciones: Vec<Value>,
}

fn foto_de(fotos: Option<&Value>, tamano: &str) -> String {
    ultima_foto(fotos, tamano)
}

fn anio_de(texto: &str) -> i64 {
    RE_ANIO
        .find(texto)
        .and_then(|m| m.as_str().parse().ok())
        .unwrap_or(0)
}

fn tipo_de_subtitulo(sub: &str) -> &'static str {
    if !RE_SINGLE.is_match(sub) {
        "Álbum"
    } else if sub.contains("EP") {
        "EP"
    } else {
        "Single"
    }
}

fn id_navegacion(x: Option<&Value>) -> String {
    x.and_then(|x| x.pointer("/navigationEndpoint/browseEndpoint/browseId"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Las canciones de la estantería «Canciones más escuchadas» de un artista.
fn leer_populares(r: &Value) -> Vec<Value> {
    let mut v = Vec::new();
    let Some(estante) = todos(r, "musicShelfRenderer").into_iter().next() else {
        return v;
    };
    for it in estante
        .get("contents")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| x.get("musicResponsiveListItemRenderer"))
    {
        let vid = it
            .pointer("/playlistItemData/videoId")
            .and_then(Value::as_str)
            .unwrap_or("");
        let cols: Vec<&Value> = it
            .get("flexColumns")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"))
            .collect();
        let titulo = runs(cols.first().copied());
        if vid.is_empty() || titulo.is_empty() {
            continue;
        }
        let album = cols.get(3).copied();
        v.push(json!({
            "id": vid, "url": format!("https://music.youtube.com/watch?v={vid}"), "titulo": titulo,
            "artistas": runs(cols.get(1).copied()), "album": runs(album), "album_id": id_navegacion(
                album.and_then(|a| a.pointer("/runs/0"))),
            "reproducciones": runs(cols.get(2).copied()), "duracion": 0,
            "portada": foto_de(it.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"), "=w226-h226"),
        }));
    }
    v
}

/// Los álbumes y los sencillos de las estanterías de la página del artista (por el título de la estantería).
fn leer_lanzamientos(r: &Value, artista: &str) -> (Vec<Value>, Vec<Value>) {
    let (mut albumes, mut sencillos) = (Vec::new(), Vec::new());
    for estante in todos(r, "musicCarouselShelfRenderer") {
        let titulo =
            runs(estante.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title")).to_lowercase();
        let es_sencillos = titulo.contains("single") || titulo.contains("sencillo") || titulo.contains(" ep");
        let es_albumes = titulo.contains("álbum") || titulo.contains("album");
        if !es_sencillos && !es_albumes {
            continue;
        }
        for it in estante
            .get("contents")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|x| x.get("musicTwoRowItemRenderer"))
        {
            let bid = it
                .pointer("/navigationEndpoint/browseEndpoint/browseId")
                .and_then(Value::as_str)
                .unwrap_or("");
            if !bid.starts_with("MPREb") {
                continue;
            }
            let sub = runs(it.get("subtitle"));
            let tipo = if es_sencillos {
                if sub.contains("EP") { "EP" } else { "Single" }
            } else {
                tipo_de_subtitulo(&sub)
            };
            let item = json!({
                "id": bid, "titulo": runs(it.get("title")), "artista": artista, "tipo": tipo, "anio": anio_de(&sub),
                "portada": foto_de(it.pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails"),
                    "=w320-h320"),
            });
            if es_sencillos {
                &mut sencillos
            } else {
                &mut albumes
            }
            .push(item);
        }
    }
    // estable: los más nuevos primero
    albumes.sort_by_key(|c| std::cmp::Reverse(c["anio"].as_i64().unwrap_or(0)));
    sencillos.sort_by_key(|c| std::cmp::Reverse(c["anio"].as_i64().unwrap_or(0)));
    (albumes, sencillos)
}

/// De la respuesta de `browse` de un canal «UC…» a su página.
pub fn leer_artista(canal: &str, r: &Value) -> PaginaArtista {
    let cab = r
        .pointer("/header/musicImmersiveHeaderRenderer")
        .or_else(|| r.pointer("/header/musicVisualHeaderRenderer"))
        .or_else(|| r.pointer("/header/musicHeaderRenderer"));
    let nombre = runs(cab.and_then(|c| c.get("title")));
    let populares = leer_populares(r);
    let (albumes, sencillos) = leer_lanzamientos(r, &nombre);
    let radio_de = populares.first().map(|c| texto_de(c, "id")).unwrap_or_default();
    PaginaArtista {
        id: canal.to_string(),
        foto: foto_de(
            cab.and_then(|c| c.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")),
            "=w720-h720",
        ),
        descripcion: runs(cab.and_then(|c| c.get("description"))),
        oyentes: runs(cab.and_then(|c| c.get("monthlyListenerCount"))),
        nombre,
        populares,
        albumes,
        sencillos,
        radio_de,
    }
}

/// De la respuesta de `browse` de un álbum («MPREb_…») a su página.
pub fn leer_album(id: &str, r: &Value) -> PaginaAlbum {
    let cab = todos(r, "musicResponsiveHeaderRenderer")
        .into_iter()
        .next()
        .or_else(|| todos(r, "musicDetailHeaderRenderer").into_iter().next());
    let titulo = runs(cab.and_then(|c| c.get("title")));
    let sub = runs(cab.and_then(|c| c.get("subtitle")));
    let artista_run = cab.and_then(|c| c.pointer("/straplineTextOne/runs/0"));
    let mut artista = artista_run.map(|a| texto_de(a, "text")).unwrap_or_default();
    let mut artista_id = id_navegacion(artista_run);
    if artista.is_empty() {
        // el diseño viejo: «Álbum • Artista • 2020» en el subtítulo, con el artista como enlace
        if let Some(a) = cab
            .and_then(|c| c.pointer("/subtitle/runs"))
            .and_then(Value::as_array)
            .and_then(|rs| rs.iter().find(|x| id_navegacion(Some(x)).starts_with("UC")))
        {
            artista = texto_de(a, "text");
            artista_id = id_navegacion(Some(a));
        }
    }
    let portada = foto_de(
        cab.and_then(|c| c.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")),
        "=w544-h544",
    );
    let mut canciones = Vec::new();
    for it in todos(r, "musicResponsiveListItemRenderer") {
        let Some(vid) = it.pointer("/playlistItemData/videoId").and_then(Value::as_str) else {
            continue;
        };
        let titulo_c = runs(it.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text"));
        if titulo_c.is_empty() {
            continue;
        }
        let de_quien = runs(it.pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text"));
        let pista = runs(it.pointer("/index"))
            .trim()
            .parse::<i64>()
            .unwrap_or(canciones.len() as i64 + 1);
        canciones.push(json!({
            "id": vid, "url": format!("https://music.youtube.com/watch?v={vid}"), "titulo": titulo_c,
            "artistas": if de_quien.is_empty() { artista.clone() } else { de_quien }, "album": titulo,
            "pista": pista,
            "duracion": descargas::segundos(&runs(it.pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text"))),
            "portada": portada,
        }));
    }
    PaginaAlbum {
        id: id.to_string(),
        tipo: tipo_de_subtitulo(&sub).to_string(),
        anio: anio_de(&sub),
        lista: RE_OLAK
            .captures(&r.to_string())
            .map(|m| m[1].to_string())
            .unwrap_or_default(),
        titulo,
        artista,
        artista_id,
        portada,
        canciones,
    }
}

// --- caché de un día ------------------------------------------------------------------------------------------

fn archivo_cache(carpeta: &Path, clave: &str) -> PathBuf {
    let h = crate::cripto::hex(&crate::cripto::sha1(clave.as_bytes()));
    carpeta.join("catalogo").join(format!("{}.json", &h[..20]))
}

fn leer_cache(f: &Path) -> Option<(f64, Value)> {
    let o: Value = serde_json::from_str(&std::fs::read_to_string(f).ok()?).ok()?;
    Some((o.get("cuando")?.as_f64()?, o.get("datos")?.clone()))
}

/// Lo guardado si es de hoy; si no, lo pide (`pedir`); y si no hay conexión, lo viejo (si hay).
fn con_cache<T: Clone + Serialize + for<'a> Deserialize<'a>>(
    carpeta: &Path,
    clave: &str,
    ahora: f64,
    pedir_y_leer: impl FnOnce() -> Result<Option<T>, Fallo>,
) -> Result<T, ErrorCatalogo> {
    let f = archivo_cache(carpeta, clave);
    let guardada = leer_cache(&f).and_then(|(c, d)| serde_json::from_value::<T>(d).ok().map(|t| (c, t)));
    if let Some((cuando, t)) = &guardada
        && ahora - cuando < VIGENCIA
        && *cuando <= ahora + 3600.0
    {
        return Ok(t.clone());
    }
    match pedir_y_leer() {
        Ok(Some(t)) => {
            let _ = std::fs::create_dir_all(f.parent().unwrap_or(carpeta));
            let _ =
                vortex_core::config::escribir_atomico(&f, &json!({"cuando": ahora, "datos": t}).to_string());
            Ok(t)
        }
        Ok(None) | Err(Fallo::Rara) => guardada.map(|(_, t)| t).ok_or(ErrorCatalogo::NoExiste),
        Err(Fallo::Red(m)) => guardada.map(|(_, t)| t).ok_or(ErrorCatalogo::SinConexion(m)),
    }
}

/// La página de un artista (canal «UC…»), con la caché de un día en `carpeta` (la caché del Player).
pub fn artista(
    canal: &str,
    carpeta: &Path,
    ahora: f64,
    pedir: Pedir<'_>,
) -> Result<PaginaArtista, ErrorCatalogo> {
    con_cache(carpeta, &format!("artista|{canal}"), ahora, || {
        let r = pedir(
            URL_BROWSE,
            &json!({"context": {"client": cliente()}, "browseId": canal}),
        )?;
        let p = leer_artista(canal, &r);
        Ok((!p.nombre.is_empty()).then_some(p))
    })
}

/// La página de un álbum, single o EP («MPREb_…»), con la caché de un día.
pub fn album(id: &str, carpeta: &Path, ahora: f64, pedir: Pedir<'_>) -> Result<PaginaAlbum, ErrorCatalogo> {
    con_cache(carpeta, &format!("album|{id}"), ahora, || {
        let r = pedir(
            URL_BROWSE,
            &json!({"context": {"client": cliente()}, "browseId": id}),
        )?;
        let p = leer_album(id, &r);
        Ok((!p.titulo.is_empty() || !p.canciones.is_empty()).then_some(p))
    })
}

/// El canal «UC…» de un artista por su nombre (también guardado un día). `Ok("")`: no lo encontró.
pub fn id_de_artista(
    nombre: &str,
    carpeta: &Path,
    ahora: f64,
    pedir: Pedir<'_>,
) -> Result<String, ErrorCatalogo> {
    let clave = format!("id|{}", nombre.trim().to_lowercase());
    let r = con_cache(carpeta, &clave, ahora, || {
        match descargas::artista_id(nombre.trim(), pedir) {
            Ok(id) if id.is_empty() => Ok(None),
            Ok(id) => Ok(Some(id)),
            Err(m) => Err(Fallo::Red(m)),
        }
    });
    match r {
        Err(ErrorCatalogo::NoExiste) => Ok(String::new()),
        otro => otro,
    }
}

/// Atajo: busca el artista por nombre y trae su página.
pub fn artista_por_nombre(
    nombre: &str,
    carpeta: &Path,
    ahora: f64,
    pedir: Pedir<'_>,
) -> Result<PaginaArtista, ErrorCatalogo> {
    let id = id_de_artista(nombre, carpeta, ahora, pedir)?;
    if id.is_empty() {
        return Err(ErrorCatalogo::NoExiste);
    }
    artista(&id, carpeta, ahora, pedir)
}

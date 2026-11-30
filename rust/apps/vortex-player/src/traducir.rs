//! Letras traducidas y con pronunciación (romaji): «Original» · «Traducción» · «Pronunciación».
//!
//! Usa el endpoint `gtx` de Google Translate por POST (`q=<líneas>`, sin llave), en tandas de hasta 4 000
//! caracteres, y empareja el resultado línea por línea con la letra. Lo traducido se guarda junto a la caché de
//! letras (`<mismo nombre>.trad.json`); sin internet solo sale lo que ya esté guardado.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::descargas::AGENTE;
use crate::red::{self, Peticion};

pub const URL: &str =
    "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={destino}&dt=t&dt=rm";
/// Caracteres máximos por petición.
pub const MAX_TANDA: usize = 4000;
/// El idioma al que se traduce de fábrica.
pub const DESTINO: &str = "es";
/// Separador para volver a emparejar cuando Google junta las líneas (sobrevive a la traducción y al romaji).
const MARCA: &str = " ¶ ";

/// Una letra traducida: una entrada por línea de la letra original (las vacías, vacías).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Traduccion {
    /// El idioma detectado de la letra («ja», «en», «es»…).
    pub idioma: String,
    /// Al idioma que se tradujo («es»).
    #[serde(default)]
    pub destino: String,
    /// La traducción de cada línea (vacía si ya estaba en el idioma de destino o no hubo).
    pub traduccion: Vec<String>,
    /// La pronunciación (romaji, romanización) de cada línea; vacía si el idioma no tiene.
    pub romaji: Vec<String>,
    /// Para saber si la letra cambió desde que se tradujo.
    #[serde(default)]
    pub huella: String,
}

impl Traduccion {
    /// Si sale el botón «Traducción»: la letra no estaba ya en español y hay algo traducido.
    pub fn hay_traduccion(&self) -> bool {
        self.idioma != self.destino_o_defecto() && self.traduccion.iter().any(|l| !l.trim().is_empty())
    }

    /// Si sale el botón «Pronunciación»: el idioma tiene romanización y la hubo.
    pub fn hay_romaji(&self) -> bool {
        tiene_romaji(&self.idioma) && self.romaji.iter().any(|l| !l.trim().is_empty())
    }

    fn destino_o_defecto(&self) -> &str {
        if self.destino.is_empty() {
            DESTINO
        } else {
            &self.destino
        }
    }
}

/// Si el idioma se escribe con otro alfabeto y Google le da pronunciación (ja, ko, zh, ru…).
pub fn tiene_romaji(idioma: &str) -> bool {
    let base = idioma.split(['-', '_']).next().unwrap_or("");
    matches!(
        base,
        "ja" | "ko"
            | "zh"
            | "ru"
            | "uk"
            | "bg"
            | "be"
            | "sr"
            | "mk"
            | "el"
            | "ar"
            | "fa"
            | "he"
            | "iw"
            | "hi"
            | "bn"
            | "th"
            | "ka"
            | "hy"
            | "ta"
            | "te"
            | "ur"
            | "ml"
            | "kn"
            | "mr"
            | "gu"
            | "pa"
            | "ne"
            | "si"
            | "my"
            | "km"
            | "lo"
            | "mn"
            | "kk"
            | "ky"
            | "tg"
            | "uz"
            | "yi"
            | "am"
    )
}

/// Lo que se saca de una respuesta de `gtx`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Respuesta {
    /// La traducción, con los saltos de línea que traiga.
    pub traduccion: String,
    /// La pronunciación del original (vacía si no hay); Google la manda sin saltos de línea.
    pub romaji: String,
    /// El idioma detectado (`[2]`).
    pub idioma: String,
}

/// Parte una respuesta: `[0]` son segmentos `[traducido, original, …]`; el que lleva texto en `[3]` es la
/// romanización; `[2]` es el idioma detectado.
pub fn leer_respuesta(v: &Value) -> Option<Respuesta> {
    let segmentos = v.get(0)?.as_array()?;
    let mut r = Respuesta {
        idioma: v.get(2).and_then(Value::as_str).unwrap_or("").to_string(),
        ..Respuesta::default()
    };
    let mut romajis: Vec<&str> = Vec::new();
    for s in segmentos {
        if let Some(t) = s.get(0).and_then(Value::as_str) {
            r.traduccion.push_str(t);
        }
        if let Some(rm) = s.get(3).and_then(Value::as_str).filter(|x| !x.is_empty()) {
            romajis.push(rm);
        }
    }
    r.romaji = romajis.join(" ");
    Some(r)
}

/// Reparte los índices de las líneas con texto en tandas de a lo más `max` caracteres (contando el salto de
/// línea que las une). Una línea que sola pasa de `max` va en su propia tanda.
pub fn tandas(lineas: &[String], max: usize) -> Vec<Vec<usize>> {
    let mut salida: Vec<Vec<usize>> = Vec::new();
    let mut actual: Vec<usize> = Vec::new();
    let mut largo = 0usize;
    for (i, l) in lineas.iter().enumerate() {
        if l.trim().is_empty() {
            continue;
        }
        let n = l.chars().count() + 1;
        if !actual.is_empty() && largo + n > max {
            salida.push(std::mem::take(&mut actual));
            largo = 0;
        }
        actual.push(i);
        largo += n;
    }
    if !actual.is_empty() {
        salida.push(actual);
    }
    salida
}

/// Hace una petición a `gtx`: recibe el texto `q` y da la respuesta JSON. Las pruebas pasan una falsa.
pub type Pedir<'a> = &'a dyn Fn(&str) -> Result<Value, String>;

/// La de verdad: POST con `q=` en el cuerpo, `application/x-www-form-urlencoded`.
pub fn pedir_gtx(destino: &str) -> impl Fn(&str) -> Result<Value, String> {
    let url = URL.replace("{destino}", destino);
    move |q: &str| {
        let cuerpo = red::formulario(&[("q", q)]).into_bytes();
        let p = Peticion::post(&url, cuerpo)
            .cabecera("Content-Type: application/x-www-form-urlencoded")
            .cabecera(format!("User-Agent: {AGENTE}"))
            .espera(20);
        red::json(&p).map_err(|e| e.to_string())
    }
}

fn partir(texto: &str, sep: &str, n: usize) -> Option<Vec<String>> {
    let v: Vec<String> = texto
        .trim_end_matches('\n')
        .split(sep)
        .map(|x| x.trim().to_string())
        .collect();
    (v.len() == n).then_some(v)
}

/// Traduce una tanda de líneas (todas con texto): `(traducción, romaji, idioma)`, cada una con una entrada por línea.
fn tanda(pedir: Pedir<'_>, textos: &[&str]) -> Result<(Vec<String>, Vec<String>, String), String> {
    let n = textos.len();
    let r1 = leer_respuesta(&pedir(&textos.join("\n"))?).ok_or("Respuesta rara de Google Translate")?;
    let mut tr = partir(&r1.traduccion, "\n", n);
    let mut rm = partir(&r1.romaji, "\n", n);
    let quiere_romaji = !r1.romaji.trim().is_empty();
    if tr.is_none() || (quiere_romaji && rm.is_none()) {
        // Google juntó o partió líneas: otra vez, con una marca entre ellas que sí se conserva
        if let Ok(Some(r2)) = pedir(&textos.join(MARCA)).map(|v| leer_respuesta(&v)) {
            tr = tr.or_else(|| partir(&r2.traduccion, "¶", n));
            if quiere_romaji {
                rm = rm.or_else(|| partir(&r2.romaji, "¶", n));
            }
        }
    }
    if tr.is_none() {
        // última salida: línea por línea (tope de 60 para no pasarse de peticiones)
        let mut v = Vec::with_capacity(n);
        for (k, t) in textos.iter().enumerate() {
            if k < 60
                && let Ok(Some(r)) = pedir(t).map(|x| leer_respuesta(&x))
            {
                v.push(r.traduccion.trim().to_string());
            } else {
                v.push(String::new());
            }
        }
        tr = Some(v);
    }
    Ok((tr.unwrap_or_default(), rm.unwrap_or_default(), r1.idioma))
}

/// Traduce una letra (una cadena por línea; las vacías se quedan vacías). El idioma detectado es el de la
/// primera tanda. Si la letra ya está en el idioma de destino no se manda nada de traducción.
pub fn traducir_lineas(pedir: Pedir<'_>, lineas: &[String], destino: &str) -> Result<Traduccion, String> {
    let mut t = Traduccion {
        destino: destino.to_string(),
        traduccion: vec![String::new(); lineas.len()],
        romaji: vec![String::new(); lineas.len()],
        huella: huella(lineas),
        ..Traduccion::default()
    };
    for indices in tandas(lineas, MAX_TANDA) {
        let textos: Vec<&str> = indices.iter().map(|i| lineas[*i].trim()).collect();
        let (tr, rm, idioma) = tanda(pedir, &textos)?;
        if t.idioma.is_empty() {
            t.idioma = idioma;
        }
        for (k, i) in indices.iter().enumerate() {
            if let Some(x) = tr.get(k) {
                // si Google la dejó igual (ya estaba en español), no es una traducción
                t.traduccion[*i] = if x.trim() == lineas[*i].trim() {
                    String::new()
                } else {
                    x.clone()
                };
            }
            if let Some(x) = rm.get(k) {
                t.romaji[*i] = x.clone();
            }
        }
        if t.idioma == destino {
            // ya está en el idioma de destino: no hay nada más que traducir
            t.traduccion = vec![String::new(); lineas.len()];
            t.romaji = vec![String::new(); lineas.len()];
            break;
        }
    }
    Ok(t)
}

/// Para saber si la letra cambió.
pub fn huella(lineas: &[String]) -> String {
    let h = crate::cripto::hex(&crate::cripto::sha1(lineas.join("\n").as_bytes()));
    h[..16].to_string()
}

/// El archivo de la caché: el mismo nombre que la de la letra pero `.trad.json`.
pub fn archivo(carpeta: &Path, titulo: &str, artista: &str, segundos: i64) -> PathBuf {
    let letra = crate::letras::archivo(carpeta, titulo, artista, segundos);
    let nombre = letra
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    letra.with_file_name(format!("{nombre}.trad.json"))
}

/// Lo que haya guardado de esa letra (solo si no cambió: misma huella). Sin internet es lo único que sale.
pub fn guardada(
    carpeta: &Path,
    titulo: &str,
    artista: &str,
    segundos: i64,
    lineas: &[String],
) -> Option<Traduccion> {
    let t: Traduccion =
        serde_json::from_str(&std::fs::read_to_string(archivo(carpeta, titulo, artista, segundos)).ok()?)
            .ok()?;
    (t.huella == huella(lineas) && t.traduccion.len() == lineas.len()).then_some(t)
}

/// La traducción guardada, o la pide (`pedir`) y la guarda. `Err` si no hay conexión y no estaba guardada.
pub fn de_con(
    pedir: Pedir<'_>,
    carpeta: &Path,
    titulo: &str,
    artista: &str,
    segundos: i64,
    lineas: &[String],
    destino: &str,
) -> Result<Traduccion, String> {
    if let Some(t) = guardada(carpeta, titulo, artista, segundos, lineas) {
        return Ok(t);
    }
    let t = traducir_lineas(pedir, lineas, destino)?;
    let f = archivo(carpeta, titulo, artista, segundos);
    let _ = std::fs::create_dir_all(carpeta);
    let _ = vortex_core::config::escribir_atomico(&f, &json!(t).to_string());
    Ok(t)
}

/// `de_con` con internet de verdad, al español.
pub fn de(
    carpeta: &Path,
    titulo: &str,
    artista: &str,
    segundos: i64,
    lineas: &[String],
) -> Result<Traduccion, String> {
    let gtx = pedir_gtx(DESTINO);
    de_con(&gtx, carpeta, titulo, artista, segundos, lineas, DESTINO)
}

//! El bloqueo de anuncios y rastreadores. Las listas (EasyList, EasyPrivacy y la de anuncios en español)
//! se bajan una vez por semana y `adblock-rust` (el motor de Brave) las convierte en reglas de bloqueo de
//! contenido de WebKit. WebKit las compila una vez a su propio formato y las comparte entre todas las
//! pestañas: bloquear no le cuesta memoria a cada página, al revés que una extensión.

use std::path::{Path, PathBuf};

/// (archivo, dirección) de cada lista.
pub const LISTAS: [(&str, &str); 3] = [
    ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
    ("easyprivacy.txt", "https://easylist.to/easylist/easyprivacy.txt"),
    (
        "easylistspanish.txt",
        "https://easylist-downloads.adblockplus.org/easylistspanish.txt",
    ),
];

/// Las del modo ligero (avisos de cookies, botones y cajas de redes, avisos de «activa las
/// notificaciones» y molestias): van en un filtro aparte que solo se pone con el modo ligero.
pub const LISTAS_LIGERO: [(&str, &str); 1] = [(
    "fanboy-annoyance.txt",
    "https://secure.fanboy.co.nz/fanboy-annoyance.txt",
)];

/// Reglas propias del modo ligero: burbujas de chat de soporte y reproductores de video que se pegan
/// en la esquina (traen su propio video y anuncios). Van siempre, aunque no se haya bajado nada.
pub const PROPIAS_LIGERO: &str = "[Adblock Plus 2.0]
! Burbujas de chat
||widget.intercom.io^$third-party
||js.intercomcdn.com^$third-party
||js.driftt.com^$third-party
||embed.tawk.to^$third-party
||client.crisp.chat^$third-party
||code.tidio.co^$third-party
||cdn.livechatinc.com^$third-party
||static.zdassets.com/ekr/snippet.js$third-party
||wchat.freshchat.com^$third-party
||js.usemessages.com^$third-party
! Videos que se pegan en la esquina
||connatix.com^$third-party
||primis.tech^$third-party
||ex.co^$third-party
||aniview.com^$third-party
||vidazoo.com^$third-party
||anyclip.com^$third-party
||springserve.com^$third-party
||vidverto.io^$third-party
";

/// Cada cuánto se vuelven a bajar las listas.
pub const VIGENCIA_SEG: u64 = 7 * 24 * 3600;

/// La carpeta donde viven las listas y las reglas convertidas.
pub fn carpeta() -> PathBuf {
    crate::carpeta_cache().join("bloqueo")
}

/// El archivo de reglas para WebKit.
pub fn reglas(carpeta: &Path) -> PathBuf {
    carpeta.join("reglas-webkit.json")
}

/// El archivo de reglas del modo ligero.
pub fn reglas_ligero(carpeta: &Path) -> PathBuf {
    carpeta.join("reglas-ligero.json")
}

/// ¿Hace falta bajar las listas otra vez? (no existen, falta la del modo ligero o tienen más de una
/// semana)
pub fn hay_que_actualizar(carpeta: &Path) -> bool {
    if LISTAS_LIGERO
        .iter()
        .any(|(nombre, _)| !carpeta.join(nombre).exists())
    {
        return true;
    }
    let r = reglas(carpeta);
    match std::fs::metadata(&r).and_then(|m| m.modified()) {
        Ok(t) => t.elapsed().map(|e| e.as_secs() > VIGENCIA_SEG).unwrap_or(true),
        Err(_) => true,
    }
}

/// Convierte el texto de las listas (formato Adblock Plus) en el JSON de reglas de WebKit.
/// Devuelve (json, cuántas reglas).
pub fn convertir(listas: &[String]) -> Result<(String, usize), String> {
    use adblock::lists::{FilterSet, ParseOptions, RuleTypes};
    let mut set = FilterSet::new(true);
    for texto in listas {
        set.add_filter_list(
            texto.clone(),
            ParseOptions {
                rule_types: RuleTypes::All,
                ..Default::default()
            },
        );
    }
    let (mut reglas, _sin_convertir) = set
        .into_content_blocking()
        .map_err(|_| "no se pudieron convertir las listas".to_string())?;
    // WebKit rechaza toda la lista si una regla trae una expresión que no entiende: se quitan las que
    // usan cosas que su motor de expresiones no tiene (llaves de repetición, alternativas, clases \d).
    reglas.retain(|r| aceptable_para_webkit(&r.trigger.url_filter));
    let n = reglas.len();
    serde_json::to_string(&reglas)
        .map(|j| (j, n))
        .map_err(|e| e.to_string())
}

/// El motor de WebKit para `url-filter` solo acepta un subconjunto de expresiones regulares.
pub fn aceptable_para_webkit(filtro: &str) -> bool {
    if !filtro.is_ascii() {
        return false;
    }
    let b = filtro.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => {
                // Solo escapes de caracteres literales.
                match b.get(i + 1) {
                    Some(c) if c.is_ascii_alphanumeric() => return false,
                    Some(_) => i += 2,
                    None => return false,
                }
                continue;
            }
            b'{' | b'}' | b'|' => return false,
            _ => {}
        }
        i += 1;
    }
    true
}

fn escribir(destino: &Path, json: &str) -> Result<(), String> {
    let tmp = destino.with_extension("tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, destino).map_err(|e| e.to_string())
}

fn leer_listas(carpeta: &Path, listas: &[(&str, &str)]) -> Vec<String> {
    listas
        .iter()
        .filter_map(|(archivo, _)| std::fs::read_to_string(carpeta.join(archivo)).ok())
        .filter(|t| t.len() > 1000)
        .collect()
}

/// Escribe las reglas del modo ligero (las propias y, si ya se bajó, la de Fanboy). Devuelve cuántas.
pub fn reconstruir_ligero(carpeta: &Path) -> Result<usize, String> {
    let mut textos = leer_listas(carpeta, &LISTAS_LIGERO);
    textos.push(PROPIAS_LIGERO.to_string());
    let (json, n) = convertir(&textos)?;
    std::fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    escribir(&reglas_ligero(carpeta), &json)?;
    Ok(n)
}

/// Lee las listas bajadas de `carpeta`, las convierte y escribe las reglas (las de siempre y las del
/// modo ligero). Devuelve cuántas reglas quedaron en las de siempre.
pub fn reconstruir(carpeta: &Path) -> Result<usize, String> {
    let _ = reconstruir_ligero(carpeta);
    let textos = leer_listas(carpeta, &LISTAS);
    if textos.is_empty() {
        return Err("no hay listas bajadas".into());
    }
    let (json, n) = convertir(&textos)?;
    escribir(&reglas(carpeta), &json)?;
    Ok(n)
}

/// Baja las listas con curl (si una falla se queda la de antes) y reconstruye las reglas.
pub fn actualizar(carpeta: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    for (archivo, url) in LISTAS.iter().chain(LISTAS_LIGERO.iter()) {
        let tmp = carpeta.join(format!("{archivo}.bajando"));
        let ok = std::process::Command::new("curl")
            .args(["-fsSL", "--max-time", "90", "--retry", "2", "-o"])
            .arg(&tmp)
            .arg(url)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok && std::fs::metadata(&tmp).map(|m| m.len() > 1000).unwrap_or(false) {
            let _ = std::fs::rename(&tmp, carpeta.join(archivo));
        } else {
            let _ = std::fs::remove_file(&tmp);
        }
    }
    reconstruir(carpeta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn convierte_reglas() {
        let lista = "[Adblock Plus 2.0]\n! Prueba\n||doubleclick.net^\n||ads.example.com^$third-party\n##.anuncio-grande\nejemplo.com##.banner\n@@||example.com/permitido^\n".to_string();
        let (json, n) = convertir(&[lista]).unwrap();
        assert!(n >= 4, "{json}");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let reglas = v.as_array().unwrap();
        assert!(reglas.iter().any(|r| {
            r["action"]["type"] == "block"
                && r["trigger"]["url-filter"]
                    .as_str()
                    .unwrap()
                    .contains("doubleclick")
        }));
        assert!(reglas.iter().any(|r| r["action"]["type"] == "css-display-none"));
        assert!(
            reglas
                .iter()
                .any(|r| r["action"]["type"] == "ignore-previous-rules")
        );
    }

    #[test]
    fn filtros_para_webkit() {
        assert!(aceptable_para_webkit(
            "^https?://([^/]+\\.)?doubleclick\\.net[/:]"
        ));
        assert!(!aceptable_para_webkit("a{2,3}"));
        assert!(!aceptable_para_webkit("(a|b)"));
        assert!(!aceptable_para_webkit("\\d+"));
        assert!(!aceptable_para_webkit("ñ"));
    }

    #[test]
    fn reconstruir_y_vigencia() {
        let d = tempfile::tempdir().unwrap();
        assert!(hay_que_actualizar(d.path()));
        assert!(reconstruir(d.path()).is_err());
        let mut texto = String::from("[Adblock Plus 2.0]\n");
        for i in 0..200 {
            texto.push_str(&format!("||anuncios{i}.example^\n"));
        }
        std::fs::write(d.path().join("easylist.txt"), texto).unwrap();
        // Las 200 de la lista (adblock-rust puede sumar alguna suya, p. ej. para excepciones).
        assert!(reconstruir(d.path()).unwrap() >= 200);
        // Sin la lista del modo ligero (una instalación de antes) también toca bajar.
        assert!(hay_que_actualizar(d.path()));
        std::fs::write(d.path().join(LISTAS_LIGERO[0].0), "[Adblock Plus 2.0]\n").unwrap();
        assert!(!hay_que_actualizar(d.path()));
    }

    #[test]
    fn reglas_del_modo_ligero() {
        let d = tempfile::tempdir().unwrap();
        // Sin nada bajado salen las propias.
        let n = reconstruir_ligero(d.path()).unwrap();
        assert!(n >= 18, "{n}");
        let json = std::fs::read_to_string(reglas_ligero(d.path())).unwrap();
        assert!(json.contains("intercom"));
        assert!(json.contains("connatix"));
    }
}

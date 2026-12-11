use std::io::{self, Write};
use std::path::Path;
use std::sync::LazyLock;
use std::{env, fs};

use regex::Regex;

const XML_VACIO: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<actions>\n</actions>\n";
const ACCION: &str = "<action>
\t<icon>application-pdf</icon>
\t<name>Hacer PDF</name>
\t<submenu></submenu>
\t<unique-id>vortex-pdf</unique-id>
\t<command>vortex-pdf %F</command>
\t<description>Junta las fotos en un PDF, enderezadas y con el fondo blanco (Vortexine's)</description>
\t<range></range>
\t<patterns>*.jpg;*.jpeg;*.png;*.webp;*.heic;*.JPG;*.JPEG;*.PNG;*.WEBP;*.HEIC</patterns>
\t<image-files/>
</action>
";

static DECLARACION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\A<\?xml[ \t\r\n]+version[ \t\r\n]*=[ \t\r\n]*(?:"1\.0"|'1\.0')(?:[ \t\r\n]+encoding[ \t\r\n]*=[ \t\r\n]*(?:"(?i:utf-8)"|'(?i:utf-8)'))?(?:[ \t\r\n]+standalone[ \t\r\n]*=[ \t\r\n]*(?:"(?:yes|no)"|'(?:yes|no)'))?[ \t\r\n]*\?>"#)
        .expect("declaración XML")
});
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)\A(?:<!--(?<comentario>.*?)-->|<!\[CDATA\[(?<cdata>.*?)\]\]>|</(?<cierre>[\w:.-]+)[ \t\r\n]*>|<(?<apertura>[A-Za-z_:][\w:.-]*)(?<atributos>(?:[ \t\r\n]+[A-Za-z_:][\w:.-]*[ \t\r\n]*=[ \t\r\n]*(?:"[^"<]*"|'[^'<]*'))*)[ \t\r\n]*(?<vacio>/)?>|(?<texto>[^<]+))"#)
        .expect("elementos XML de Thunar")
});
static ATRIBUTO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"([A-Za-z_:][\w:.-]*)[ \t\r\n]*=[ \t\r\n]*(?:"([^"]*)"|'([^']*)')"#).expect("atributo XML")
});

fn caracter_xml(c: char) -> bool {
    matches!(c, '\t' | '\r' | '\n' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}

fn entidades_validas(texto: &str) -> bool {
    texto.split('&').skip(1).all(|resto| {
        let Some((entidad, _)) = resto.split_once(';') else {
            return false;
        };
        match entidad {
            "amp" | "lt" | "gt" | "apos" | "quot" => true,
            _ => {
                let numero = if let Some(hex) = entidad.strip_prefix("#x") {
                    u32::from_str_radix(hex, 16)
                } else if let Some(decimal) = entidad.strip_prefix('#') {
                    decimal.parse()
                } else {
                    return false;
                };
                !entidad.contains('+') && numero.ok().and_then(char::from_u32).is_some_and(caracter_xml)
            }
        }
    })
}

/// Inserta solo en un documento reconocible de Thunar y conserva la escritura de las demás acciones.
fn con_accion(xml: &str) -> Option<String> {
    if !xml.chars().all(caracter_xml) {
        return None;
    }
    let tras_bom = usize::from(xml.starts_with('\u{feff}')) * '\u{feff}'.len_utf8();
    let mut i = DECLARACION
        .find(&xml[tras_bom..])
        .map_or(tras_bom, |m| tras_bom + m.end());
    let mut pila = Vec::new();
    let mut raiz = false;
    let mut edicion = None;
    let mut instalada = false;
    while i < xml.len() {
        let token = TOKEN.captures(&xml[i..])?;
        let largo = token.get(0)?.end();
        if let Some(cierre) = token.name("cierre") {
            if pila.pop()? != cierre.as_str() {
                return None;
            }
            if pila.is_empty() {
                edicion = Some((i, i, ""));
            }
        } else if let Some(apertura) = token.name("apertura") {
            let nombre = apertura.as_str();
            let atributos = token.name("atributos")?;
            let mut nombres = std::collections::HashSet::new();
            for atributo in ATRIBUTO.captures_iter(atributos.as_str()) {
                let valor = atributo.get(2).or_else(|| atributo.get(3))?;
                if !nombres.insert(atributo.get(1)?.as_str()) || !entidades_validas(valor.as_str()) {
                    return None;
                }
            }
            if pila.is_empty() {
                if raiz || nombre != "actions" {
                    return None;
                }
                raiz = true;
                if let Some(vacio) = token.name("vacio") {
                    // Cambia solo "/>" de una raíz vacía y agrega su cierre.
                    edicion = Some((i + vacio.start(), i + largo, "</actions>"));
                }
            }
            if token.name("vacio").is_none() {
                pila.push(nombre);
            }
        } else if let Some(texto) = token.name("texto") {
            let texto = texto.as_str();
            if !entidades_validas(texto)
                || texto.contains("]]>")
                || (pila.len() <= 1 && !texto.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n')))
            {
                return None;
            }
            instalada |=
                pila.as_slice() == ["actions", "action", "unique-id"] && texto.trim() == "vortex-pdf";
        } else if let Some(comentario) = token.name("comentario") {
            if comentario.as_str().contains("--") || comentario.as_str().ends_with('-') {
                return None;
            }
        } else if let Some(cdata) = token.name("cdata") {
            if pila.len() <= 1 {
                return None;
            }
            instalada |= pila.as_slice() == ["actions", "action", "unique-id"]
                && cdata.as_str().trim() == "vortex-pdf";
        }
        i += largo;
    }
    if !pila.is_empty() || instalada {
        return None;
    }
    let (inicio, fin, cierre) = edicion?;
    let apertura = if inicio == fin { "" } else { ">\n" };
    Some(format!(
        "{}{apertura}{ACCION}{cierre}{}",
        &xml[..inicio],
        &xml[fin..]
    ))
}

fn editar(ruta: &Path) -> io::Result<()> {
    let (ruta, original) = match fs::read_to_string(ruta) {
        Ok(xml) => (ruta.canonicalize()?, Some(xml)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => (ruta.to_path_buf(), None),
        Err(error) if error.kind() == io::ErrorKind::InvalidData => return Ok(()),
        Err(error) => return Err(error),
    };
    let Some(nuevo) = con_accion(original.as_deref().unwrap_or(XML_VACIO)) else {
        return Ok(());
    };
    let carpeta = ruta.parent().expect("uca.xml tiene carpeta");
    fs::create_dir_all(carpeta)?;
    let mut temporal = tempfile::NamedTempFile::new_in(carpeta)?;
    temporal.write_all(nuevo.as_bytes())?;
    if let Some(original) = original {
        temporal
            .as_file()
            .set_permissions(fs::metadata(&ruta)?.permissions())?;
        // Si Thunar u otro proceso guardó cambios desde la lectura, se respeta su versión.
        if fs::read_to_string(&ruta)? == original {
            temporal.persist(&ruta).map_err(|error| error.error)?;
        }
    } else {
        match temporal.persist_noclobber(&ruta) {
            Ok(_) => {}
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.error),
        }
    }
    Ok(())
}

pub fn instalar() -> io::Result<()> {
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|ruta| ruta.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(".config")))
        .ok_or_else(|| io::Error::other("no se pudo encontrar la carpeta de configuración de Thunar"))?;
    editar(&config.join("Thunar/uca.xml"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn insercion_sin_reescribir_las_acciones() {
        let xml = "<?xml version='1.0' encoding='utf-8'?>\r\n<actions>\r\n\
            <action><name>A &amp; B</name><command argumento='a>b'>ejemplo</command></action>\r\n\
            </actions>\r\n<!-- </actions> -->";
        let nuevo = con_accion(xml).unwrap();
        assert_eq!(nuevo.replacen(ACCION, "", 1), xml);
        assert!(nuevo.contains("<command>vortex-pdf %F</command>"));
        assert!(con_accion(&nuevo).is_none());
        assert!(con_accion("<actions />").unwrap().contains("</actions>"));
        assert!(
            con_accion("<actions><action><unique-id> vortex-pdf </unique-id></action></actions>").is_none()
        );
    }

    #[test]
    fn rechaza_xml_malformado_aunque_tenga_cierre() {
        for xml in [
            "algo raro",
            "<actions><action></actions>",
            "<otra-raiz></actions>",
            "<actions/><actions></actions>",
            "<actions></actions> basura",
            "<actions><action nombre='1' nombre='2'/></actions>",
            "<actions><action>&desconocida;</action></actions>",
            "<actions><action>&#x0;</action></actions>",
        ] {
            assert!(con_accion(xml).is_none(), "{xml}");
        }
    }

    #[test]
    fn archivo_nuevo_o_malformado() {
        let tmp = tempfile::tempdir().unwrap();
        let ruta = tmp.path().join("Thunar/uca.xml");
        editar(&ruta).unwrap();
        assert!(fs::read_to_string(&ruta).unwrap().contains(ACCION));
        for original in [b"<actions><action></actions>".as_slice(), b"\xFF\xFE"] {
            fs::write(&ruta, original).unwrap();
            editar(&ruta).unwrap();
            assert_eq!(fs::read(&ruta).unwrap(), original);
        }
    }
}

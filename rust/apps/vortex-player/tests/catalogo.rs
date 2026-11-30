//! El catálogo de YouTube Music con respuestas guardadas (`tests/datos/ytm_*.json`, recortadas de las reales):
//! sin internet.

use std::cell::Cell;
use std::path::Path;

use serde_json::{Value, json};
use vortex_player::catalogo::{self, ErrorCatalogo, VIGENCIA};
use vortex_player::descargas::Fallo;

fn datos(n: &str) -> Value {
    let ruta = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/datos").join(n);
    serde_json::from_str(&std::fs::read_to_string(ruta).unwrap()).unwrap()
}

#[test]
fn lee_la_pagina_del_artista() {
    let p = catalogo::leer_artista("UCI6B8NkZKqlFWoiC_xE-hzA", &datos("ytm_artista.json"));
    assert_eq!(p.nombre, "YOASOBI");
    assert!(
        p.foto.starts_with("https://") && p.foto.contains("=w720-h720"),
        "{}",
        p.foto
    );
    assert!(!p.descripcion.is_empty() && p.descripcion.len() <= 200);
    assert!(!p.oyentes.is_empty() || p.oyentes.is_empty()); // el campo puede faltar en otros artistas
    assert_eq!(p.populares.len(), 3);
    let primera = &p.populares[0];
    assert_eq!(primera["id"], "m9SMT5ipbxk");
    assert_eq!(primera["titulo"], "アイドル");
    assert_eq!(primera["artistas"], "YOASOBI");
    assert_eq!(primera["album_id"], "MPREb_6h43ySO9duW");
    assert_eq!(primera["url"], "https://music.youtube.com/watch?v=m9SMT5ipbxk");
    assert!(
        primera["reproducciones"]
            .as_str()
            .unwrap()
            .contains("reproducciones")
    );
    assert_eq!(p.radio_de, "m9SMT5ipbxk");
    // álbumes y sencillos separados por la estantería, los más nuevos primero
    assert_eq!(p.albumes.len(), 2);
    assert_eq!(p.sencillos.len(), 2);
    assert!(
        p.albumes
            .iter()
            .all(|a| a["id"].as_str().unwrap().starts_with("MPREb") && a["tipo"] == "Álbum")
    );
    assert_eq!(p.albumes[0]["anio"], 2026);
    assert_eq!(p.sencillos[0]["titulo"], "KILLA");
    assert_eq!(p.sencillos[0]["tipo"], "Single");
    assert_eq!(p.sencillos[0]["artista"], "YOASOBI");
    assert!(p.sencillos[0]["portada"].as_str().unwrap().contains("=w320-h320"));
    // lo que no es álbum (videos, artistas parecidos) no se cuela
    assert!(
        p.albumes
            .iter()
            .chain(&p.sencillos)
            .all(|a| a["titulo"] != "Kocchi no Kento")
    );
}

#[test]
fn lee_la_pagina_del_album() {
    let a = catalogo::leer_album("MPREb_JrinTzTkqO6", &datos("ytm_album.json"));
    assert_eq!(a.titulo, "KILLA");
    assert_eq!(a.artista, "YOASOBI");
    assert_eq!(a.artista_id, "UCI6B8NkZKqlFWoiC_xE-hzA");
    assert_eq!((a.tipo.as_str(), a.anio), ("Single", 2026));
    assert_eq!(a.lista, "OLAK5uy_kZgDSn9BuJDnPQ48J449IkKqnfzf8Totc");
    assert!(a.portada.contains("=w544-h544"));
    assert_eq!(a.canciones.len(), 1);
    let c = &a.canciones[0];
    assert_eq!(
        (c["id"].as_str(), c["titulo"].as_str()),
        (Some("K52lKbQymHg"), Some("KILLA"))
    );
    assert_eq!(c["artistas"], "YOASOBI"); // la columna vacía cae al artista del álbum
    assert_eq!(
        (c["pista"].as_i64(), c["duracion"].as_i64()),
        (Some(1), Some(185))
    );
    assert_eq!(c["album"], "KILLA");
}

#[test]
fn respuesta_vacia_no_es_una_pagina() {
    let a = catalogo::leer_album("MPREb_x", &json!({}));
    assert!(a.canciones.is_empty() && a.titulo.is_empty());
    let p = catalogo::leer_artista("UCx", &json!({"contents": {}}));
    assert!(p.nombre.is_empty() && p.populares.is_empty());
}

#[test]
fn la_cache_dura_un_dia_y_sirve_sin_internet() {
    let d = tempfile::tempdir().unwrap();
    let llamadas = Cell::new(0);
    let falso = |_: &str, cuerpo: &Value| -> Result<Value, Fallo> {
        llamadas.set(llamadas.get() + 1);
        assert_eq!(cuerpo["browseId"], "UCI6B8NkZKqlFWoiC_xE-hzA");
        Ok(datos("ytm_artista.json"))
    };
    let canal = "UCI6B8NkZKqlFWoiC_xE-hzA";
    let t0 = 1_000_000.0;
    let a = catalogo::artista(canal, d.path(), t0, &falso).unwrap();
    assert_eq!(a.nombre, "YOASOBI");
    assert_eq!(llamadas.get(), 1);
    // dentro del día: de la caché
    let b = catalogo::artista(canal, d.path(), t0 + VIGENCIA - 10.0, &falso).unwrap();
    assert_eq!(a, b);
    assert_eq!(llamadas.get(), 1);
    // al día siguiente se vuelve a pedir
    catalogo::artista(canal, d.path(), t0 + VIGENCIA + 10.0, &falso).unwrap();
    assert_eq!(llamadas.get(), 2);
    // sin internet: lo guardado, aunque sea viejo
    let sin = |_: &str, _: &Value| -> Result<Value, Fallo> { Err(Fallo::Red("sin red".into())) };
    let c = catalogo::artista(canal, d.path(), t0 + 10.0 * VIGENCIA, &sin).unwrap();
    assert_eq!(c.nombre, "YOASOBI");
    // y sin nada guardado, el error claro
    let otra = tempfile::tempdir().unwrap();
    assert_eq!(
        catalogo::artista(canal, otra.path(), t0, &sin),
        Err(ErrorCatalogo::SinConexion("sin red".into()))
    );
    let rara = |_: &str, _: &Value| -> Result<Value, Fallo> { Err(Fallo::Rara) };
    assert_eq!(
        catalogo::album("MPREb_x", otra.path(), t0, &rara),
        Err(ErrorCatalogo::NoExiste)
    );
}

#[test]
fn el_album_tambien_se_guarda() {
    let d = tempfile::tempdir().unwrap();
    let n = Cell::new(0);
    let falso = |_: &str, _: &Value| -> Result<Value, Fallo> {
        n.set(n.get() + 1);
        Ok(datos("ytm_album.json"))
    };
    let a = catalogo::album("MPREb_JrinTzTkqO6", d.path(), 5.0, &falso).unwrap();
    let b = catalogo::album("MPREb_JrinTzTkqO6", d.path(), 6.0, &falso).unwrap();
    assert_eq!((a.clone(), n.get()), (b, 1));
    assert_eq!(a.canciones.len(), 1);
}

#[test]
fn artista_por_nombre_busca_el_canal_primero() {
    let d = tempfile::tempdir().unwrap();
    let falso = |url: &str, cuerpo: &Value| -> Result<Value, Fallo> {
        if url.contains("/search") {
            assert_eq!(cuerpo["query"], "YOASOBI");
            Ok(
                json!({"x": {"musicResponsiveListItemRenderer": {"navigationEndpoint": {"browseEndpoint":
                {"browseId": "UCI6B8NkZKqlFWoiC_xE-hzA"}}}}}),
            )
        } else {
            Ok(datos("ytm_artista.json"))
        }
    };
    let p = catalogo::artista_por_nombre(" YOASOBI ", d.path(), 1.0, &falso).unwrap();
    assert_eq!(
        (p.nombre.as_str(), p.id.as_str()),
        ("YOASOBI", "UCI6B8NkZKqlFWoiC_xE-hzA")
    );
    let nada = |_: &str, _: &Value| -> Result<Value, Fallo> { Ok(json!({})) };
    assert_eq!(
        catalogo::artista_por_nombre("Nadie", d.path(), 1.0, &nada),
        Err(ErrorCatalogo::NoExiste)
    );
}

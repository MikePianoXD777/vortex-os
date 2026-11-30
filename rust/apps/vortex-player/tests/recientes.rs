//! «Recientes»: orden, sin repetidos, tope de 20 y que sobreviva a reabrir (ajustes.json).

use vortex_player::biblioteca::Biblioteca;
use vortex_player::recientes::{self, MAXIMO};

#[test]
fn el_mas_nuevo_va_primero_y_sin_repetidos() {
    let d = tempfile::tempdir().unwrap();
    recientes::anotar_en(d.path(), "playlist", "1", "Rock", "", 10.0).unwrap();
    recientes::anotar_en(d.path(), "artista", "UC1", "Ado", "http://f", 20.0).unwrap();
    recientes::anotar_en(d.path(), "playlist", "2", "Pop", "", 30.0).unwrap();
    let l = recientes::anotar_en(d.path(), "playlist", "1", "Rock (nuevo nombre)", "", 40.0).unwrap();
    let ids: Vec<_> = l.iter().map(|r| (r.tipo.as_str(), r.id.as_str())).collect();
    assert_eq!(ids, [("playlist", "1"), ("playlist", "2"), ("artista", "UC1")]);
    assert_eq!(l[0].nombre, "Rock (nuevo nombre)");
    // el mismo id con otro tipo no es repetido
    let l = recientes::anotar_en(d.path(), "album", "1", "Disco", "", 50.0).unwrap();
    assert_eq!(l.len(), 4);
}

#[test]
fn guarda_hasta_veinte_y_sobrevive_a_reabrir() {
    let d = tempfile::tempdir().unwrap();
    for n in 0..30 {
        recientes::anotar_en(d.path(), "cancion", &format!("c{n}"), "x", "", 1.0 + f64::from(n)).unwrap();
    }
    let l = recientes::leer_en(d.path());
    assert_eq!(l.len(), MAXIMO);
    assert_eq!(l[0].id, "c29");
    assert_eq!(l[MAXIMO - 1].id, "c10");
    assert_eq!(l[0].cuando, 30.0);
}

#[test]
fn convive_con_otros_ajustes_y_tolera_basura() {
    let d = tempfile::tempdir().unwrap();
    Biblioteca::guardar_ajuste_en(d.path(), "volumen", serde_json::json!(55)).unwrap();
    Biblioteca::guardar_ajuste_en(
        d.path(),
        "recientes",
        serde_json::json!([{"tipo": "mezcla", "id": "dia", "nombre": "Tu mezcla"}, 5, {"tipo": "", "id": "x", "nombre": "?"}]),
    )
    .unwrap();
    let l = recientes::leer_en(d.path());
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].portada, "");
    recientes::anotar_en(d.path(), "radio", "v1", "Radio", "", 0.0).unwrap();
    assert_eq!(Biblioteca::ajustes_en(d.path()).volumen(), 55);
    assert!(recientes::leer_en(d.path())[0].cuando > 1.0e9);
    recientes::quitar_en(d.path(), "mezcla", "dia").unwrap();
    assert_eq!(recientes::leer_en(d.path()).len(), 1);
}

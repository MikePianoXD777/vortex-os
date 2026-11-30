//! «Tu biblioteca» tipo Spotify (artistas, álbumes, órdenes, «Bajadas») y «Tu 2026» (Wrapped), con una base de
//! datos temporal y escuchas inventadas.

use rusqlite::{Connection, params};
use vortex_player::biblioteca::Biblioteca;
use vortex_player::fecha::marca_local;
use vortex_player::vista::{self, OrdenVista, artista_principal};
use vortex_player::wrapped;

/// (ruta, titulo, artista, album, pista, agregada)
type Fila = (&'static str, &'static str, &'static str, &'static str, i64, f64);

fn bib_con(canciones: &[Fila]) -> (tempfile::TempDir, Biblioteca) {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("b.db");
    drop(Biblioteca::abrir(Some(&db), "ffprobe").unwrap());
    let c = Connection::open(&db).unwrap();
    for (ruta, titulo, artista, album, pista, agregada) in canciones {
        c.execute(
            "INSERT INTO canciones (ruta, mtime, titulo, artista, album, pista, duracion, codec, bits, hz, kbps, \
             portada, origen, agregada) VALUES (?1, 0, ?2, ?3, ?4, ?5, 200, 'opus', 16, 48000, 128, 1, ?6, ?7)",
            params![
                ruta,
                titulo,
                artista,
                album,
                pista,
                if ruta.contains('[') { "youtube" } else { "local" },
                agregada
            ],
        )
        .unwrap();
    }
    drop(c);
    let b = Biblioteca::abrir(Some(&db), "ffprobe").unwrap();
    (d, b)
}

fn escucha(b: &Biblioteca, ruta: &str, titulo: &str, artista: &str, cuando: f64, seg: f64) {
    let c = b.cancion(ruta).unwrap();
    let mut c = c.unwrap_or_else(|| {
        let mut x = b.cancion("/m/a.mp3").unwrap().unwrap();
        x.ruta = ruta.into();
        x
    });
    c.titulo = titulo.into();
    c.artista = artista.into();
    b.anotar_escucha(&c, seg, Some(cuando)).unwrap();
}

const FILAS: &[Fila] = &[
    ("/m/a.mp3", "Idol", "YOASOBI", "The Book", 1, 100.0),
    ("/m/b.mp3", "Racing", "YOASOBI feat. Ado", "The Book", 2, 110.0),
    ("/m/c [abcdefghijk].opus", "Usseewa", "Ado", "Kyougen", 1, 300.0),
    ("/m/d.mp3", "Dueto", "Ado & YOASOBI", "", 0, 50.0),
    (
        "/m/e [bbbbbbbbbbb].opus",
        "Mil",
        "Kenshi Yonezu - Topic",
        "Bootleg",
        3,
        200.0,
    ),
    ("/m/f.mp3", "Otra", "Otro", "The Book", 1, 10.0),
];

#[test]
fn el_artista_principal_no_lleva_colaboradores() {
    for (de, a) in [
        ("YOASOBI feat. Ado", "YOASOBI"),
        ("YOASOBI ft. Ado", "YOASOBI"),
        ("Ado & YOASOBI", "Ado"),
        ("Ado, YOASOBI", "Ado"),
        ("Kenshi Yonezu - Topic", "Kenshi Yonezu"),
        ("AdoVEVO", "Ado"),
        ("Daft Punk", "Daft Punk"),
        ("  Eve  ", "Eve"),
        ("Tyler x Frank", "Tyler"),
        ("Alguien (feat. Otro)", "Alguien"),
        ("", ""),
    ] {
        assert_eq!(artista_principal(de), a, "{de}");
    }
}

#[test]
fn agrupa_por_artista_y_por_album() {
    let (_d, b) = bib_con(FILAS);
    let artistas = b.artistas(OrdenVista::AZ, false, "").unwrap();
    let nombres: Vec<_> = artistas.iter().map(|a| a.nombre.as_str()).collect();
    assert_eq!(nombres, ["Ado", "Kenshi Yonezu", "Otro", "YOASOBI"]);
    let yoasobi = artistas.iter().find(|a| a.nombre == "YOASOBI").unwrap();
    assert_eq!((yoasobi.canciones, yoasobi.albumes), (2, 1));
    assert!(yoasobi.portada_de == "/m/a.mp3" || yoasobi.portada_de == "/m/b.mp3");
    let ado = artistas.iter().find(|a| a.nombre == "Ado").unwrap();
    assert_eq!(ado.canciones, 2); // «Usseewa» y «Ado & YOASOBI»

    let albumes = b.albumes(OrdenVista::AZ, false, "").unwrap();
    let a: Vec<_> = albumes
        .iter()
        .map(|a| (a.album.as_str(), a.artista.as_str(), a.canciones))
        .collect();
    // «The Book» de dos artistas distintos son dos álbumes; sin álbum no entra
    assert_eq!(
        a,
        [
            ("Bootleg", "Kenshi Yonezu", 1),
            ("Kyougen", "Ado", 1),
            ("The Book", "Otro", 1),
            ("The Book", "YOASOBI", 2)
        ]
    );
    assert_eq!(albumes[3].duracion, 400.0);

    let del_artista = b.canciones_de_artista("yoasobi").unwrap();
    assert_eq!(del_artista.len(), 2);
    assert_eq!(del_artista[0].titulo, "Idol");
    let del_album = b.canciones_de_album("The Book", "YOASOBI").unwrap();
    assert_eq!(del_album.iter().map(|c| c.pista).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(b.canciones_de_album("The Book", "").unwrap().len(), 3);
}

#[test]
fn filtro_bajadas_y_busqueda() {
    let (_d, b) = bib_con(FILAS);
    let bajadas = b.canciones_vista(OrdenVista::AZ, true, "").unwrap();
    let t: Vec<_> = bajadas.iter().map(|c| c.titulo.as_str()).collect();
    assert_eq!(t, ["Mil", "Usseewa"]);
    let artistas = b.artistas(OrdenVista::AZ, true, "").unwrap();
    assert_eq!(
        artistas.iter().map(|a| a.nombre.as_str()).collect::<Vec<_>>(),
        ["Ado", "Kenshi Yonezu"]
    );
    assert_eq!(b.albumes(OrdenVista::AZ, true, "").unwrap().len(), 2);
    // buscar dentro de la biblioteca
    assert_eq!(b.artistas(OrdenVista::AZ, false, "  yoa").unwrap().len(), 1);
    assert_eq!(b.albumes(OrdenVista::AZ, false, "kyou").unwrap().len(), 1);
    assert_eq!(
        b.albumes(OrdenVista::AZ, false, "ado").unwrap().len(),
        1,
        "también por artista"
    );
    assert_eq!(b.canciones_vista(OrdenVista::AZ, false, "idol").unwrap().len(), 1);
}

#[test]
fn los_cuatro_ordenes() {
    let (_d, b) = bib_con(FILAS);
    escucha(&b, "/m/f.mp3", "Otra", "Otro", 1000.0, 120.0); // la última que sonó
    for _ in 0..3 {
        escucha(&b, "/m/c [abcdefghijk].opus", "Usseewa", "Ado", 500.0, 120.0);
    }
    escucha(&b, "/m/a.mp3", "Idol", "YOASOBI", 600.0, 120.0);

    let titulos = |o| -> Vec<String> {
        b.canciones_vista(o, false, "")
            .unwrap()
            .into_iter()
            .map(|c| c.titulo)
            .collect()
    };
    // A-Z
    assert_eq!(
        titulos(OrdenVista::AZ),
        ["Dueto", "Idol", "Mil", "Otra", "Racing", "Usseewa"]
    );
    // Agregadas recientemente: por `agregada`
    assert_eq!(
        titulos(OrdenVista::Agregadas),
        ["Usseewa", "Mil", "Racing", "Idol", "Dueto", "Otra"].map(String::from)
    );
    // Más escuchadas: Usseewa (3), luego las de 1 por título, luego sin escuchas
    assert_eq!(
        titulos(OrdenVista::MasEscuchadas),
        ["Usseewa", "Idol", "Otra", "Dueto", "Mil", "Racing"].map(String::from)
    );
    // Recientes: lo último que sonó o se agregó (lo que no sonó, por cuándo se agregó)
    assert_eq!(
        titulos(OrdenVista::Recientes),
        ["Otra", "Idol", "Usseewa", "Mil", "Racing", "Dueto"].map(String::from)
    );
    // y lo mismo en artistas
    let art = |o| -> Vec<String> {
        b.artistas(o, false, "")
            .unwrap()
            .into_iter()
            .map(|a| a.nombre)
            .collect()
    };
    assert_eq!(art(OrdenVista::MasEscuchadas)[0], "Ado");
    assert_eq!(art(OrdenVista::Recientes)[0], "Otro");
    assert_eq!(art(OrdenVista::Agregadas)[0], "Ado"); // «Usseewa» (300) y «Dueto»
    let alb = b.albumes(OrdenVista::MasEscuchadas, false, "").unwrap();
    assert_eq!(alb[0].album, "Kyougen");
    assert_eq!(OrdenVista::desde_str("az"), OrdenVista::AZ);
    assert_eq!(OrdenVista::desde_str("loquesea"), OrdenVista::Recientes);
    assert_eq!(OrdenVista::MasEscuchadas.como_str(), "escuchadas");
    let _ = vista::es_bajada;
}

// --- Tu 2026 ---------------------------------------------------------------------------------------------

fn t(mes: u32, dia: u32, hora: u32) -> f64 {
    marca_local(2026, mes, dia, hora, 30)
}

#[test]
fn wrapped_cuenta_el_anio() {
    let (_d, b) = bib_con(FILAS);
    // Idol: 4 veces (3 en marzo de noche, 1 en julio); Usseewa: 2; Mil: 1; y una de 2025 que no cuenta
    for d in 1..=3 {
        escucha(&b, "/m/a.mp3", "Idol", "YOASOBI feat. Ado", t(3, d, 23), 180.0);
    }
    escucha(&b, "/m/a.mp3", "Idol", "YOASOBI", t(7, 4, 21), 180.0);
    escucha(
        &b,
        "/m/c [abcdefghijk].opus",
        "Usseewa",
        "Ado",
        t(7, 4, 22),
        200.0,
    );
    escucha(
        &b,
        "/m/c [abcdefghijk].opus",
        "usseewa",
        "Ado ",
        t(7, 5, 2),
        200.0,
    );
    escucha(
        &b,
        "/m/e [bbbbbbbbbbb].opus",
        "Mil",
        "Kenshi Yonezu - Topic",
        t(12, 1, 9),
        600.0,
    );
    b.anotar_escucha(
        &b.cancion("/m/a.mp3").unwrap().unwrap(),
        3600.0,
        Some(marca_local(2025, 6, 1, 10, 0)),
    )
    .unwrap();

    let w = wrapped::wrapped(&b, 2026).unwrap();
    assert_eq!(w.anio, 2026);
    assert_eq!(w.escuchas, 7);
    assert_eq!(w.minutos, 29); // (540 + 180 + 400 + 600) / 60 = 28,67
    assert_eq!(w.dias, 6);
    assert_eq!(w.distintas, 3);
    let c = &w.top_canciones;
    assert_eq!(
        c.iter()
            .map(|x| (x.titulo.as_str(), x.artista.as_str(), x.veces))
            .collect::<Vec<_>>(),
        [
            ("Idol", "YOASOBI", 4),
            ("Usseewa", "Ado", 2),
            ("Mil", "Kenshi Yonezu", 1)
        ]
    );
    assert_eq!((c[0].ruta.as_str(), c[0].minutos), ("/m/a.mp3", 12));
    // artistas por minutos
    assert_eq!(
        w.top_artistas
            .iter()
            .map(|a| (a.artista.as_str(), a.minutos))
            .collect::<Vec<_>>(),
        [("YOASOBI", 12), ("Kenshi Yonezu", 10), ("Ado", 7)]
    );
    // el mes con más música: diciembre fue de 10 min; marzo 9; julio 10 (3 + 3,3 + 3,3 = 9,7): gana diciembre
    assert_eq!(w.minutos_por_mes[2], 9);
    assert_eq!(w.mes_top, 12);
    assert_eq!(w.mes_top_minutos, 10);
    // las escuchas fueron de noche (23, 21, 22, 2) salvo la de las 9
    assert!(w.nocturno);
    assert_eq!(w.hora_top, 9); // en esa hora estuvo la más larga (600 s)
    // otro año distinto: vacío
    let v = wrapped::wrapped(&b, 2024).unwrap();
    assert_eq!(
        (v.minutos, v.escuchas, v.mes_top, v.hora_top, v.nocturno),
        (0, 0, 0, -1, false)
    );
    assert!(v.top_canciones.is_empty());
}

#[test]
fn quien_escucha_de_dia_no_es_nocturno() {
    let (_d, b) = bib_con(FILAS);
    escucha(&b, "/m/a.mp3", "Idol", "YOASOBI", t(5, 5, 10), 600.0);
    escucha(&b, "/m/a.mp3", "Idol", "YOASOBI", t(5, 6, 22), 100.0);
    let w = wrapped::wrapped(&b, 2026).unwrap();
    assert!(!w.nocturno);
    assert_eq!(w.hora_top, 10);
    assert_eq!(w.mes_top, 5);
}

#[test]
fn cuando_sale_tu_anio() {
    // solo del 1 de diciembre al 31 de enero
    assert_eq!(wrapped::disponible(marca_local(2026, 11, 30, 23, 59)), None);
    assert_eq!(wrapped::disponible(marca_local(2026, 12, 1, 0, 0)), Some(2026));
    assert_eq!(wrapped::disponible(marca_local(2026, 12, 31, 23, 59)), Some(2026));
    assert_eq!(
        wrapped::disponible(marca_local(2027, 1, 1, 0, 0)),
        Some(2026),
        "en enero cuenta el año anterior"
    );
    assert_eq!(wrapped::disponible(marca_local(2027, 1, 31, 23, 59)), Some(2026));
    assert_eq!(wrapped::disponible(marca_local(2027, 2, 1, 0, 0)), None);
    assert_eq!(wrapped::disponible(marca_local(2026, 7, 15, 12, 0)), None);

    let (_d, b) = bib_con(FILAS);
    let dic = marca_local(2026, 12, 10, 12, 0);
    assert_eq!(
        wrapped::debe_salir(&b, dic).unwrap(),
        None,
        "sin escuchas no sale"
    );
    escucha(&b, "/m/a.mp3", "Idol", "YOASOBI", t(3, 1, 10), 59.0 * 60.0);
    assert_eq!(
        wrapped::debe_salir(&b, dic).unwrap(),
        None,
        "59 minutos no alcanzan"
    );
    escucha(&b, "/m/a.mp3", "Idol", "YOASOBI", t(3, 2, 10), 60.0);
    assert_eq!(wrapped::debe_salir(&b, dic).unwrap(), Some(2026), "60 minutos sí");
    assert_eq!(
        wrapped::debe_salir(&b, marca_local(2027, 1, 20, 12, 0)).unwrap(),
        Some(2026)
    );
    assert_eq!(
        wrapped::debe_salir(&b, marca_local(2026, 8, 20, 12, 0)).unwrap(),
        None
    );
}

#[test]
fn tocar_tu_top_crea_y_actualiza_la_playlist() {
    let (_d, b) = bib_con(FILAS);
    escucha(&b, "/m/a.mp3", "Idol", "YOASOBI", t(3, 1, 10), 3000.0);
    escucha(&b, "/m/a.mp3", "Idol", "YOASOBI", t(3, 2, 10), 3000.0);
    escucha(
        &b,
        "/m/c [abcdefghijk].opus",
        "Usseewa",
        "Ado",
        t(3, 2, 11),
        300.0,
    );
    escucha(&b, "/m/borrada.mp3", "Fantasma", "Nadie", t(3, 3, 11), 300.0);
    let w = wrapped::wrapped(&b, 2026).unwrap();
    let pid = wrapped::crear_top(&b, &w).unwrap().unwrap();
    let nombres: Vec<_> = b
        .canciones_de_playlist(pid)
        .unwrap()
        .into_iter()
        .map(|c| c.titulo)
        .collect();
    assert_eq!(
        nombres,
        ["Idol", "Usseewa"],
        "la que ya no está en tu biblioteca no entra"
    );
    // otra vez: la misma playlist, sin duplicados
    escucha(
        &b,
        "/m/e [bbbbbbbbbbb].opus",
        "Mil",
        "Kenshi Yonezu",
        t(4, 1, 10),
        5000.0,
    );
    let w = wrapped::wrapped(&b, 2026).unwrap();
    let pid2 = wrapped::crear_top(&b, &w).unwrap().unwrap();
    assert_eq!(pid, pid2);
    assert_eq!(b.canciones_de_playlist(pid).unwrap().len(), 3);
    assert_eq!(
        b.playlists()
            .unwrap()
            .iter()
            .filter(|p| p.nombre == "Tu top 2026")
            .count(),
        1
    );
    // sin nada que tocar
    let vacio = wrapped::wrapped(&b, 2020).unwrap();
    assert_eq!(wrapped::crear_top(&b, &vacio).unwrap(), None);
}

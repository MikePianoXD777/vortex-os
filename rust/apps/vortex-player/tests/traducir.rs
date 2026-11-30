//! Traducción y romaji de letras con respuestas de Google Translate guardadas (sin internet).

use std::cell::{Cell, RefCell};

use serde_json::{Value, json};
use vortex_player::traducir::{self, MAX_TANDA, Traduccion, tandas, tiene_romaji};

fn lineas(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// Una respuesta real (recortada) de `gtx` para una letra en japonés.
fn real_japones() -> Value {
    json!([
        [
            [
                "Haz realidad tus sueños\nhola\n\nhola",
                "夢をかなえて\nこんにちは\n\nhello",
                null,
                null,
                3
            ],
            [null, null, null, "Yume o kanaete kon'nichiwa hello"]
        ],
        null,
        "ja",
        null,
        null,
        null,
        1,
        [],
        [["ja"], null, [1], ["ja"]]
    ])
}

#[test]
fn lee_una_respuesta_real() {
    let r = traducir::leer_respuesta(&real_japones()).unwrap();
    assert_eq!(r.traduccion, "Haz realidad tus sueños\nhola\n\nhola");
    assert_eq!(r.romaji, "Yume o kanaete kon'nichiwa hello");
    assert_eq!(r.idioma, "ja");
    // varios segmentos de traducción se pegan tal cual
    let v = json!([
        [
            ["hola mi amigo\n", "Hello my friend\n", null, null],
            ["como estas", "How are you", null, null]
        ],
        null,
        "en"
    ]);
    let r = traducir::leer_respuesta(&v).unwrap();
    assert_eq!(r.traduccion, "hola mi amigo\ncomo estas");
    assert_eq!((r.romaji.as_str(), r.idioma.as_str()), ("", "en"));
    assert!(traducir::leer_respuesta(&json!({"x": 1})).is_none());
}

#[test]
fn reparte_en_tandas_de_a_lo_mas_4000() {
    let l: Vec<String> = (0..10).map(|i| format!("{i}{}", "a".repeat(998))).collect(); // 999 + salto
    let t = tandas(&l, MAX_TANDA);
    assert_eq!(t, vec![vec![0, 1, 2, 3], vec![4, 5, 6, 7], vec![8, 9]]);
    // las vacías no cuentan ni van
    let t = tandas(&lineas(&["a", "", "  ", "b"]), MAX_TANDA);
    assert_eq!(t, vec![vec![0, 3]]);
    assert!(tandas(&lineas(&["", ""]), 10).is_empty());
    // una línea larguísima va sola
    let t = tandas(&lineas(&["corta", &"x".repeat(5000), "otra"]), MAX_TANDA);
    assert_eq!(t, vec![vec![0], vec![1], vec![2]]);
}

#[test]
fn empareja_traduccion_y_romaji_por_linea() {
    let enviados = RefCell::new(Vec::new());
    let pedir = |q: &str| -> Result<Value, String> {
        enviados.borrow_mut().push(q.to_string());
        // las líneas con salto: traducción con saltos, romaji sin ellos (como Google)
        Ok(json!([
            [
                ["uno\ndos\ntres", "x", null, null],
                [null, null, null, "ichi ni san"]
            ],
            null,
            "ja"
        ]))
    };
    let letra = lineas(&["一", "", "二", "三"]);
    let t = traducir::traducir_lineas(&pedir, &letra, "es").unwrap();
    // romaji sin saltos: pide otra vez con la marca; el falso devuelve lo mismo y el romaji queda sin emparejar
    assert_eq!(t.traduccion, ["uno", "", "dos", "tres"]);
    assert_eq!(t.idioma, "ja");
    assert!(enviados.borrow()[0] == "一\n二\n三");
    assert!(t.hay_traduccion());
    assert_eq!(t.huella, traducir::huella(&letra));
}

#[test]
fn el_romaji_se_recupera_con_la_marca() {
    let pedir = |q: &str| -> Result<Value, String> {
        if q.contains('¶') {
            Ok(json!([
                [
                    ["uno ¶ dos ¶ tres", "x", null, null],
                    [null, null, null, "ichi¶ ni¶ san"]
                ],
                null,
                "ja"
            ]))
        } else {
            Ok(json!([
                [
                    ["uno\ndos\ntres", "x", null, null],
                    [null, null, null, "ichi ni san"]
                ],
                null,
                "ja"
            ]))
        }
    };
    let t = traducir::traducir_lineas(&pedir, &lineas(&["一", "二", "三"]), "es").unwrap();
    assert_eq!(t.traduccion, ["uno", "dos", "tres"]);
    assert_eq!(t.romaji, ["ichi", "ni", "san"]);
    assert!(t.hay_romaji() && t.hay_traduccion());
}

#[test]
fn si_google_junta_las_lineas_cae_a_la_marca_y_luego_a_una_por_una() {
    let llamadas = Cell::new(0);
    let pedir = |q: &str| -> Result<Value, String> {
        llamadas.set(llamadas.get() + 1);
        if q.contains('\n') || q.contains('¶') {
            // siempre devuelve una sola línea (mala respuesta)
            Ok(json!([[["todo junto", "x", null, null]], null, "en"]))
        } else {
            Ok(json!([[[format!("es:{q}"), q, null, null]], null, "en"]))
        }
    };
    let t = traducir::traducir_lineas(&pedir, &lineas(&["a", "b"]), "es").unwrap();
    assert_eq!(t.traduccion, ["es:a", "es:b"]);
    assert_eq!(llamadas.get(), 4); // \n, marca, y una por línea
}

#[test]
fn una_letra_en_espanol_no_tiene_traduccion() {
    let pedir = |_: &str| -> Result<Value, String> {
        Ok(json!([[["hola\nadiós", "hola\nadiós", null, null]], null, "es"]))
    };
    let t = traducir::traducir_lineas(&pedir, &lineas(&["hola", "adiós"]), "es").unwrap();
    assert_eq!(t.idioma, "es");
    assert!(!t.hay_traduccion() && !t.hay_romaji());
}

#[test]
fn letras_largas_van_en_varias_peticiones() {
    let n = Cell::new(0);
    let pedir = |q: &str| -> Result<Value, String> {
        n.set(n.get() + 1);
        assert!(q.chars().count() <= MAX_TANDA);
        let l: Vec<String> = q.split('\n').map(|x| format!("T{}", &x[..1])).collect();
        Ok(json!([[[l.join("\n"), q, null, null]], null, "en"]))
    };
    let letra: Vec<String> = (0..10).map(|i| format!("{i}{}", "a".repeat(998))).collect();
    let t = traducir::traducir_lineas(&pedir, &letra, "es").unwrap();
    assert_eq!(n.get(), 3);
    assert_eq!(t.traduccion[0], "T0");
    assert_eq!(t.traduccion[9], "T9");
}

#[test]
fn la_cache_se_guarda_junto_a_la_letra() {
    let d = tempfile::tempdir().unwrap();
    let letra = lineas(&["Hello", "World"]);
    let n = Cell::new(0);
    let pedir = |_: &str| -> Result<Value, String> {
        n.set(n.get() + 1);
        Ok(json!([[["Hola\nMundo", "x", null, null]], null, "en"]))
    };
    let f = traducir::archivo(d.path(), "Song", "Artist", 200);
    assert!(f.to_string_lossy().ends_with(".trad.json"));
    assert_eq!(
        f.parent(),
        vortex_player::letras::archivo(d.path(), "Song", "Artist", 200).parent()
    );
    let t = traducir::de_con(&pedir, d.path(), "Song", "Artist", 200, &letra, "es").unwrap();
    assert_eq!(t.traduccion, ["Hola", "Mundo"]);
    assert!(f.exists());
    let en_disco: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
    assert_eq!(en_disco["idioma"], "en");
    assert_eq!(en_disco["traduccion"], json!(["Hola", "Mundo"]));
    assert_eq!(en_disco["romaji"], json!(["", ""]));
    // de la caché, sin pedir
    let otra = traducir::de_con(&pedir, d.path(), "Song", "Artist", 200, &letra, "es").unwrap();
    assert_eq!((otra, n.get()), (t.clone(), 1));
    // sin internet y letra ya traducida: sale; si la letra cambió y no hay internet: error
    let sin = |_: &str| -> Result<Value, String> { Err("sin red".into()) };
    assert!(traducir::de_con(&sin, d.path(), "Song", "Artist", 200, &letra, "es").is_ok());
    assert_eq!(
        traducir::de_con(
            &sin,
            d.path(),
            "Song",
            "Artist",
            200,
            &lineas(&["Otra", "Letra"]),
            "es"
        ),
        Err("sin red".to_string())
    );
    assert!(traducir::guardada(d.path(), "Song", "Artist", 200, &lineas(&["Otra", "Letra"])).is_none());
    assert!(traducir::guardada(d.path(), "Otra", "Artist", 200, &letra).is_none());
}

#[test]
fn idiomas_con_romanizacion() {
    for i in ["ja", "ko", "zh-CN", "ru", "ar", "hi", "th", "el"] {
        assert!(tiene_romaji(i), "{i}");
    }
    for i in ["en", "es", "fr", "pt", "de", "it", ""] {
        assert!(!tiene_romaji(i), "{i}");
    }
    let t = Traduccion {
        idioma: "en".into(),
        traduccion: vec!["x".into()],
        romaji: vec!["y".into()],
        ..Traduccion::default()
    };
    assert!(
        t.hay_traduccion() && !t.hay_romaji(),
        "el inglés no tiene pronunciación"
    );
}

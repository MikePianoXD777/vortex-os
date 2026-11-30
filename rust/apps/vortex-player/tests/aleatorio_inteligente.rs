//! El aleatorio de 3 estados (no / sí / inteligente) y las recomendadas que se meten 1 por cada 3 tuyas.

use serde_json::{Value, json};
use vortex_player::reproductor::{ModoAleatorio, Reproductor, es_recomendada, recomendada_de};

fn cancion(n: usize) -> Value {
    json!({"ruta": format!("/musica/{n}.mp3"), "titulo": format!("t{n}"), "duracion": 200.0})
}

fn tuyas(n: usize) -> Vec<Value> {
    (0..n).map(cancion).collect()
}

fn rec(n: usize) -> Value {
    recomendada_de(
        &json!({"id": format!("vid{n:08}"), "url": format!("https://music.youtube.com/watch?v=vid{n:08}"),
        "titulo": format!("r{n}"), "artistas": "Alguien", "album": "", "duracion": 180, "portada": "http://p"}),
    )
}

fn nuevo() -> Reproductor {
    let mut r = Reproductor::new();
    r.reloj = || 1000.0;
    r
}

/// El tipo de lo que viene: `t` tuya, `r` recomendada.
fn patron(r: &Reproductor) -> String {
    r.cola_siguientes()
        .iter()
        .map(|c| if es_recomendada(c) { 'r' } else { 't' })
        .collect()
}

#[test]
fn el_boton_pasa_por_tres_estados() {
    let mut r = nuevo();
    assert_eq!(r.modo_aleatorio(), ModoAleatorio::No);
    assert!(!r.aleatorio());
    r.ciclar_aleatorio();
    assert_eq!(r.modo_aleatorio(), ModoAleatorio::Si);
    assert!(r.aleatorio());
    r.ciclar_aleatorio();
    assert_eq!(r.modo_aleatorio(), ModoAleatorio::Inteligente);
    assert!(r.aleatorio()); // para quien solo mira el booleano de antes
    r.ciclar_aleatorio();
    assert_eq!(r.modo_aleatorio(), ModoAleatorio::No);
    // el interruptor de siempre: desde inteligente, apaga
    r.poner_modo_aleatorio(ModoAleatorio::Inteligente);
    r.alternar_aleatorio();
    assert_eq!(r.modo_aleatorio(), ModoAleatorio::No);
    r.alternar_aleatorio();
    assert_eq!(r.modo_aleatorio(), ModoAleatorio::Si);
}

#[test]
fn el_estado_guardado_viejo_era_booleano() {
    assert_eq!(ModoAleatorio::desde_valor(&json!(true)), ModoAleatorio::Si);
    assert_eq!(ModoAleatorio::desde_valor(&json!(false)), ModoAleatorio::No);
    assert_eq!(
        ModoAleatorio::desde_valor(&json!("inteligente")),
        ModoAleatorio::Inteligente
    );
    assert_eq!(ModoAleatorio::desde_valor(&json!("sí")), ModoAleatorio::Si);
    assert_eq!(ModoAleatorio::desde_valor(&json!(null)), ModoAleatorio::No);

    // restaurar con el formato viejo (solo `aleatorio: true`)
    let mut r = nuevo();
    let cola = tuyas(4);
    let vieja = json!({"rutas": ["/musica/0.mp3","/musica/1.mp3","/musica/2.mp3","/musica/3.mp3"],
        "orden": [0,1,2,3], "i": 1, "posicion": 5.0, "aleatorio": true, "repetir": "no", "origen": "x"});
    assert!(r.restaurar(&cola, &vieja));
    assert_eq!(r.modo_aleatorio(), ModoAleatorio::Si);
    // y la sesión nueva guarda las dos cosas
    r.poner_modo_aleatorio(ModoAleatorio::Inteligente);
    let s = r.sesion();
    assert_eq!(s["aleatorio"], json!(true));
    assert_eq!(s["aleatorio_modo"], json!("inteligente"));
    let mut otro = nuevo();
    assert!(otro.restaurar(&cola, &s));
    assert_eq!(otro.modo_aleatorio(), ModoAleatorio::Inteligente);
}

#[test]
fn mete_una_recomendada_por_cada_tres_tuyas() {
    let mut r = nuevo();
    r.poner_modo_aleatorio(ModoAleatorio::Inteligente);
    r.tocar(&tuyas(11), 0); // la actual + 10 que vienen
    assert_eq!(patron(&r), "tttttttttt");
    assert!(r.pedir_recomendadas());
    assert!(
        !r.pedir_recomendadas(),
        "con una petición en vuelo no se pide otra"
    );
    r.poner_recomendadas(&[rec(1), rec(2), rec(3), rec(4), rec(5)]);
    // 10 tuyas → 3 recomendadas completas (después de cada 3) y las otras 2 siguen al final
    assert_eq!(patron(&r), "tttrtttrtttrtrr");
    assert_eq!(r.recomendadas_pendientes(), 5);
    assert!(
        r.cola_siguientes()
            .iter()
            .filter(|c| es_recomendada(c))
            .all(|c| c["ruta"].as_str().unwrap().starts_with("https://"))
    );
    // las recomendadas suenan por URL (como la radio) y no están en tu biblioteca
    assert!(
        r.cola_siguientes()
            .iter()
            .filter(|c| es_recomendada(c))
            .all(|c| c["radio"] == json!(true))
    );
}

#[test]
fn pide_mas_cuando_quedan_dos_por_sonar() {
    let mut r = nuevo();
    r.poner_modo_aleatorio(ModoAleatorio::Inteligente);
    r.tocar(&tuyas(30), 0);
    assert!(r.pedir_recomendadas());
    r.poner_recomendadas(&(1..=4).map(rec).collect::<Vec<_>>());
    assert_eq!(r.recomendadas_pendientes(), 4);
    assert!(!r.pedir_recomendadas(), "con 4 por sonar todavía no");
    // se van tocando hasta que quedan 2
    let mut n = 0;
    while r.recomendadas_pendientes() > 2 {
        r.siguiente();
        n += 1;
        assert!(n < 40);
    }
    assert_eq!(r.recomendadas_pendientes(), 2);
    assert!(r.pedir_recomendadas());
    // llegan más: se mezclan con lo que falta, sin repetir las que ya había
    r.poner_recomendadas(&[rec(3), rec(4), rec(5), rec(6)]);
    assert_eq!(r.recomendadas_pendientes(), 4, "rec(3) y rec(4) ya estaban");
    let rutas: Vec<String> = r
        .cola()
        .iter()
        .map(|c| c["ruta"].as_str().unwrap().to_string())
        .collect();
    let mut unicas = rutas.clone();
    unicas.sort();
    unicas.dedup();
    assert_eq!(unicas.len(), rutas.len());
}

#[test]
fn sin_internet_es_aleatorio_normal_y_no_insiste() {
    let mut r = nuevo();
    r.poner_modo_aleatorio(ModoAleatorio::Inteligente);
    r.tocar(&tuyas(6), 0);
    assert!(r.pedir_recomendadas());
    r.fallo_recomendadas();
    assert_eq!(patron(&r), "ttttt");
    assert!(!r.pedir_recomendadas(), "tras un fallo espera un rato");
    // el reloj de mentira no avanza: otro reloj, ya pasó el rato
    r.reloj = || 1000.0 + 61.0;
    assert!(r.pedir_recomendadas());
    // una respuesta vacía tampoco mete nada y espera
    r.poner_recomendadas(&[]);
    assert_eq!(patron(&r), "ttttt");
    assert!(!r.pedir_recomendadas() || r.recomendadas_pendientes() == 0);
}

#[test]
fn solo_en_inteligente_y_con_las_semillas_tuyas() {
    let mut r = nuevo();
    r.poner_modo_aleatorio(ModoAleatorio::Si);
    r.tocar(&tuyas(5), 0);
    assert!(!r.pedir_recomendadas(), "el aleatorio normal no pide nada");
    r.poner_recomendadas(&[rec(1)]);
    assert_eq!(patron(&r), "tttt", "fuera del modo inteligente no se meten");

    r.poner_modo_aleatorio(ModoAleatorio::Inteligente);
    assert!(r.pedir_recomendadas());
    let semillas = r.semillas_recomendadas(3);
    assert_eq!(semillas.len(), 3);
    assert!(semillas.iter().all(|c| !es_recomendada(c)));
    assert_eq!(semillas[0], r.cancion(), "la primera semilla es la que suena");
}

#[test]
fn al_apagar_el_inteligente_se_van_las_recomendadas_que_no_han_sonado() {
    let mut r = nuevo();
    r.poner_modo_aleatorio(ModoAleatorio::Inteligente);
    r.tocar(&tuyas(10), 0);
    assert!(r.pedir_recomendadas());
    r.poner_recomendadas(&[rec(1), rec(2), rec(3)]);
    assert_eq!(r.recomendadas_pendientes(), 3);
    let actual = r.cancion();
    r.poner_modo_aleatorio(ModoAleatorio::Si);
    assert_eq!(r.recomendadas_pendientes(), 0);
    assert_eq!(r.cola().len(), 10);
    assert_eq!(r.cancion(), actual, "la que suena sigue sonando");
    r.ciclar_aleatorio(); // sí → no
    assert_eq!(r.cola().len(), 10);
}

#[test]
fn tocar_una_recomendada_y_apagar_no_corta_la_que_suena() {
    let mut r = nuevo();
    r.poner_modo_aleatorio(ModoAleatorio::Inteligente);
    r.tocar(&tuyas(8), 0);
    assert!(r.pedir_recomendadas());
    r.poner_recomendadas(&[rec(1), rec(2)]);
    // avanza hasta que suene una recomendada
    let mut n = 0;
    while !es_recomendada(&r.cancion()) {
        r.siguiente();
        n += 1;
        assert!(n < 12);
    }
    let sonando = r.cancion();
    r.poner_modo_aleatorio(ModoAleatorio::No);
    assert_eq!(r.cancion(), sonando);
    assert_eq!(r.recomendadas_pendientes(), 0);
}

#[test]
fn las_recomendadas_salen_de_la_radio_sin_lo_que_ya_tienes() {
    use vortex_player::descargas::Fallo;
    use vortex_player::reproductor::recomendadas_de_youtube;
    let radio = |_: &str, cuerpo: &Value| -> Result<Value, Fallo> {
        assert_eq!(cuerpo["videoId"], "AAAAAAAAAAA");
        let item = |vid: &str, t: &str, a: &str| {
            json!({"playlistPanelVideoRenderer": {"videoId": vid, "title": {"runs": [{"text": t}]},
                "longBylineText": {"runs": [{"text": a}, {"text": " • "}, {"text": "Disco"}]},
                "lengthText": {"runs": [{"text": "3:00"}]}}})
        };
        Ok(json!({"x": [item("BBBBBBBBBBB", "Nueva", "Ella"), item("CCCCCCCCCCC", "Ya la tengo", "Ado")]}))
    };
    let semillas = [json!({"ruta": "/m/Algo [AAAAAAAAAAA].opus", "titulo": "Algo", "artista": "Ado"})];
    let tienes = [json!({"id": "", "titulo": "Ya la tengo", "artista": "Ado"})];
    let v = recomendadas_de_youtube(&semillas, &tienes, 5, &radio).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0]["ruta"], "https://music.youtube.com/watch?v=BBBBBBBBBBB");
    assert_eq!(v[0]["titulo"], "Nueva");
    assert!(es_recomendada(&v[0]));
    // sin internet: error (la interfaz llama a fallo_recomendadas)
    let sin = |_: &str, _: &Value| -> Result<Value, Fallo> { Err(Fallo::Red("sin red".into())) };
    assert!(recomendadas_de_youtube(&semillas, &tienes, 5, &sin).is_err());
}

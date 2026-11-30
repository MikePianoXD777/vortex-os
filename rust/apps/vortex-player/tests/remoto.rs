//! El control remoto con un cel falso en 127.0.0.1 (puertos 0 y tiempos cortos): enlazar, código malo, hola con
//! token, órdenes, pasar, traer, desconexión por silencio, límite de conexiones y descubrimiento UDP.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, TcpStream, UdpSocket};
use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use serde_json::{Value, json};
use vortex_player::remoto::{
    self, Comando, Config, EstadoRemoto, Orden, Remoto, aplicar_comando, mensaje_traido, preparar_pasar,
};
use vortex_player::reproductor::{ModoAleatorio, Reproductor};

const ESPERA: Duration = Duration::from_secs(3);

fn config(carpeta: &std::path::Path) -> Config {
    Config {
        direccion: IpAddr::V4(Ipv4Addr::LOCALHOST),
        puerto_tcp: 0,
        puerto_udp: 0,
        carpeta: carpeta.to_path_buf(),
        nombre: "PC de Mike".into(),
        vigencia_codigo: Duration::from_secs(120),
        intentos_codigo: 5,
        silencio: Duration::from_secs(40),
        max_conexiones: 4,
    }
}

fn servidor(c: Config) -> (Remoto, Receiver<Orden>) {
    let (r, rx) = Remoto::nuevo(c);
    r.prender().unwrap();
    (r, rx)
}

struct Cel {
    lector: BufReader<TcpStream>,
    escritor: TcpStream,
}

impl Cel {
    fn conectar(puerto: u16) -> Self {
        let s = TcpStream::connect(("127.0.0.1", puerto)).unwrap();
        s.set_read_timeout(Some(ESPERA)).unwrap();
        Self {
            lector: BufReader::new(s.try_clone().unwrap()),
            escritor: s,
        }
    }
    fn mandar(&mut self, v: Value) {
        let _ = writeln!(self.escritor, "{v}");
    }
    /// La siguiente línea; `None` si se cerró (o no llegó nada a tiempo).
    fn leer(&mut self) -> Option<Value> {
        let mut l = String::new();
        match self.lector.read_line(&mut l) {
            Ok(0) | Err(_) => None,
            Ok(_) => serde_json::from_str(l.trim()).ok(),
        }
    }
    fn esperar(&mut self, t: &str) -> Value {
        let v = self.leer().unwrap_or_else(|| panic!("esperaba «{t}» y no llegó"));
        assert_eq!(v["t"], t, "{v}");
        v
    }
    /// Enlazarse de cero: devuelve el token.
    fn enlazar(&mut self, rx: &Receiver<Orden>, id: &str, nombre: &str) -> String {
        self.mandar(json!({"t": "enlazar", "nombre": nombre, "id": id}));
        self.esperar("codigo");
        let Orden::PedirEnlazar { codigo, .. } = rx.recv_timeout(ESPERA).unwrap() else {
            panic!("esperaba PedirEnlazar")
        };
        self.mandar(json!({"t": "codigo", "codigo": codigo}));
        let ok = self.esperar("ok");
        assert!(matches!(siguiente(rx), Orden::Enlazado { .. }));
        assert!(matches!(siguiente(rx), Orden::Conectado { .. }));
        ok["token"].as_str().unwrap().to_string()
    }
}

fn siguiente(rx: &Receiver<Orden>) -> Orden {
    rx.recv_timeout(ESPERA).expect("esperaba una orden")
}

fn sin_orden(rx: &Receiver<Orden>) {
    assert!(
        rx.recv_timeout(Duration::from_millis(250)).is_err(),
        "no debía llegar nada"
    );
}

#[test]
fn enlazar_con_codigo_y_guardar_el_token() {
    let d = tempfile::tempdir().unwrap();
    let (r, rx) = servidor(config(d.path()));
    let mut cel = Cel::conectar(r.puerto_tcp());
    cel.mandar(json!({"t": "enlazar", "nombre": "POCO M5s", "id": "cel-1"}));
    cel.esperar("codigo");
    let Orden::PedirEnlazar {
        id,
        nombre,
        codigo,
        vence_en,
        ..
    } = siguiente(&rx)
    else {
        panic!("PedirEnlazar")
    };
    assert_eq!(
        (id.as_str(), nombre.as_str(), vence_en),
        ("cel-1", "POCO M5s", 120)
    );
    assert_eq!(codigo.len(), 4);
    assert!(codigo.bytes().all(|b| b.is_ascii_digit()));
    // código malo
    let malo = if codigo == "0000" { "1111" } else { "0000" };
    cel.mandar(json!({"t": "codigo", "codigo": malo}));
    let e = cel.esperar("error");
    assert_eq!(e["motivo"], "Código incorrecto");
    // código bueno
    cel.mandar(json!({"t": "codigo", "codigo": codigo}));
    let ok = cel.esperar("ok");
    assert_eq!(ok["nombre"], "PC de Mike");
    let token = ok["token"].as_str().unwrap();
    assert_eq!(token.len(), 32);
    assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(!ok["id"].as_str().unwrap().is_empty());
    assert!(matches!(siguiente(&rx), Orden::Enlazado { ref id, .. } if id == "cel-1"));
    assert!(matches!(siguiente(&rx), Orden::Conectado { ref nombre, .. } if nombre == "POCO M5s"));
    // guardado: el archivo es privado (0600) y está en la lista de aparatos
    let a = r.aparatos();
    assert_eq!(a.len(), 1);
    assert_eq!((a[0].id.as_str(), a[0].token.as_str()), ("cel-1", token));
    let modo = std::fs::metadata(d.path().join("remoto.json"))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(modo, 0o600);
    // y el id de la PC es el mismo en la respuesta y en el archivo
    assert_eq!(remoto::id_del_equipo(d.path()), ok["id"].as_str().unwrap());
    r.apagar();
}

#[test]
fn cinco_codigos_malos_cortan_la_conexion() {
    let d = tempfile::tempdir().unwrap();
    let (r, rx) = servidor(config(d.path()));
    let mut cel = Cel::conectar(r.puerto_tcp());
    cel.mandar(json!({"t": "enlazar", "nombre": "X", "id": "cel-x"}));
    cel.esperar("codigo");
    let Orden::PedirEnlazar { codigo, .. } = siguiente(&rx) else {
        panic!()
    };
    let malo = if codigo == "0000" { "1111" } else { "0000" };
    for n in 1..=5 {
        cel.mandar(json!({"t": "codigo", "codigo": malo}));
        let e = cel.esperar("error");
        if n < 5 {
            assert_eq!(e["motivo"], "Código incorrecto");
        } else {
            assert_eq!(e["motivo"], "Demasiados intentos");
        }
    }
    assert!(cel.leer().is_none(), "se corta tras el quinto intento");
    assert!(
        matches!(siguiente(&rx), Orden::EnlaceCancelado { ref motivo, .. } if motivo == "Demasiados intentos")
    );
    assert!(r.aparatos().is_empty());
    r.apagar();
}

#[test]
fn el_codigo_vence() {
    let d = tempfile::tempdir().unwrap();
    let mut c = config(d.path());
    c.vigencia_codigo = Duration::from_millis(200);
    let (r, rx) = servidor(c);
    let mut cel = Cel::conectar(r.puerto_tcp());
    cel.mandar(json!({"t": "enlazar", "nombre": "X", "id": "cel-x"}));
    cel.esperar("codigo");
    let Orden::PedirEnlazar { codigo, .. } = siguiente(&rx) else {
        panic!()
    };
    std::thread::sleep(Duration::from_millis(350));
    cel.mandar(json!({"t": "codigo", "codigo": codigo}));
    assert_eq!(cel.esperar("error")["motivo"], "El código venció");
    assert!(matches!(siguiente(&rx), Orden::EnlaceCancelado { .. }));
    assert!(r.aparatos().is_empty());
    r.apagar();
}

#[test]
fn hola_con_token_y_sin_token() {
    let d = tempfile::tempdir().unwrap();
    let (r, rx) = servidor(config(d.path()));
    let token = {
        let mut cel = Cel::conectar(r.puerto_tcp());
        let t = cel.enlazar(&rx, "cel-1", "POCO");
        drop(cel);
        assert!(matches!(siguiente(&rx), Orden::Desconectado { ref id, .. } if id == "cel-1"));
        t
    };
    // la próxima vez: hola con el token
    let mut cel = Cel::conectar(r.puerto_tcp());
    cel.mandar(json!({"t": "hola", "token": token, "id": "cel-1"}));
    let ok = cel.esperar("ok");
    assert!(ok.get("token").is_none(), "el token no se repite");
    assert!(matches!(siguiente(&rx), Orden::Conectado { ref nombre, .. } if nombre == "POCO"));
    assert_eq!(r.conectados().len(), 1);
    // token malo
    let mut otro = Cel::conectar(r.puerto_tcp());
    otro.mandar(json!({"t": "hola", "token": "00000000000000000000000000000000", "id": "cel-1"}));
    assert_eq!(otro.esperar("error")["motivo"], "Ya no estás enlazado");
    assert!(otro.leer().is_none());
    // token de otro aparato
    let mut otro = Cel::conectar(r.puerto_tcp());
    otro.mandar(json!({"t": "hola", "token": token, "id": "cel-2"}));
    assert_eq!(otro.esperar("error")["motivo"], "Ya no estás enlazado");
    // desenlazar: corta al conectado y ya no entra más
    assert!(r.quitar_aparato("cel-1").unwrap());
    assert!(cel.leer().is_none());
    let mut de_nuevo = Cel::conectar(r.puerto_tcp());
    de_nuevo.mandar(json!({"t": "hola", "token": token, "id": "cel-1"}));
    assert_eq!(de_nuevo.esperar("error")["motivo"], "Ya no estás enlazado");
    r.apagar();
}

#[test]
fn sin_ok_no_se_acepta_nada() {
    let d = tempfile::tempdir().unwrap();
    let (r, rx) = servidor(config(d.path()));
    let mut cel = Cel::conectar(r.puerto_tcp());
    cel.mandar(json!({"t": "cmd", "c": "siguiente"}));
    cel.esperar("error");
    cel.mandar(json!({"t": "ping"}));
    cel.esperar("error");
    cel.mandar(json!({"t": "traer"}));
    cel.esperar("error");
    cel.mandar(json!({"t": "codigo", "codigo": "1234"}));
    assert_eq!(cel.esperar("error")["motivo"], "Primero pide enlazarte");
    sin_orden(&rx);
    r.apagar();
}

#[test]
fn ping_ordenes_pasar_y_traer() {
    let d = tempfile::tempdir().unwrap();
    let (r, rx) = servidor(config(d.path()));
    let mut cel = Cel::conectar(r.puerto_tcp());
    cel.enlazar(&rx, "cel-1", "POCO");
    cel.mandar(json!({"t": "ping"}));
    cel.esperar("pong");

    for (c, esperado) in [
        (json!({"c": "alternar"}), Comando::Alternar),
        (json!({"c": "tocar"}), Comando::Tocar),
        (json!({"c": "pausa"}), Comando::Pausa),
        (json!({"c": "siguiente"}), Comando::Siguiente),
        (json!({"c": "anterior"}), Comando::Anterior),
        (json!({"c": "aleatorio"}), Comando::Aleatorio),
        (json!({"c": "repetir"}), Comando::Repetir),
        (json!({"c": "posicion", "v": 12.5}), Comando::Posicion(12.5)),
        (json!({"c": "volumen", "v": 140}), Comando::Volumen(100)),
        (json!({"c": "volumen", "v": 35}), Comando::Volumen(35)),
        (json!({"c": "saltar", "v": 3}), Comando::Saltar(3)),
    ] {
        let mut m = c.clone();
        m["t"] = json!("cmd");
        cel.mandar(m);
        let Orden::Cmd { comando, nombre, .. } = siguiente(&rx) else {
            panic!("Cmd {c}")
        };
        assert_eq!((comando, nombre.as_str()), (esperado, "POCO"));
    }
    // órdenes que no se entienden o a medias: se ignoran
    cel.mandar(json!({"t": "cmd", "c": "bailar"}));
    cel.mandar(json!({"t": "cmd", "c": "volumen"}));
    cel.mandar(json!({"t": "loquesea"}));
    cel.mandar(json!("no es un objeto"));
    sin_orden(&rx);

    // pasar la música del cel a la PC
    cel.mandar(json!({"t": "pasar", "cola": [{"titulo": "A", "artista": "X", "videoId": "aaaaaaaaaaa"},
        {"titulo": "B", "artista": "Y", "videoId": "bbbbbbbbbbb"}], "indice": 1, "posicion": 42.5, "de": "Tu playlist"}));
    let Orden::Pasar {
        cola,
        indice,
        posicion,
        de,
        ..
    } = siguiente(&rx)
    else {
        panic!("Pasar")
    };
    assert_eq!(
        (cola.len(), indice, posicion, de.as_str()),
        (2, 1, 42.5, "Tu playlist")
    );

    // traer la música de la PC al cel
    cel.mandar(json!({"t": "traer"}));
    let Orden::Traer { conexion, .. } = siguiente(&rx) else {
        panic!("Traer")
    };
    let mut rep = Reproductor::new();
    rep.tocar(
        &[
            json!({"ruta": "/m/uno [aaaaaaaaaaa].opus", "titulo": "Uno", "artista": "X"}),
            json!({"ruta": "/m/dos.mp3", "titulo": "Dos", "artista": "Y"}),
        ],
        1,
    );
    rep.poner_origen("Mi playlist");
    assert!(r.enviar_a(conexion, &mensaje_traido(&rep)));
    let t = cel.esperar("traido");
    assert_eq!(
        (t["indice"].as_i64(), t["de"].as_str()),
        (Some(1), Some("Mi playlist"))
    );
    assert_eq!(t["cola"][0]["videoId"], "aaaaaaaaaaa");
    assert_eq!(
        t["cola"][0]["portada"],
        "https://i.ytimg.com/vi/aaaaaaaaaaa/mqdefault.jpg"
    );
    assert_eq!(t["cola"][1]["videoId"], "");
    assert_eq!(t["cola"][1]["portada"], "");
    r.apagar();
}

#[test]
fn el_estado_llega_a_todos_y_al_que_entra_despues() {
    let d = tempfile::tempdir().unwrap();
    let (r, rx) = servidor(config(d.path()));
    let mut a = Cel::conectar(r.puerto_tcp());
    a.enlazar(&rx, "cel-a", "A");
    let mut b = Cel::conectar(r.puerto_tcp());
    b.enlazar(&rx, "cel-b", "B");
    let estado = EstadoRemoto {
        titulo: "Idol".into(),
        sonando: true,
        volumen: 70,
        aleatorio: "inteligente".into(),
        repetir: "todo".into(),
        ..EstadoRemoto::default()
    };
    r.enviar_estado(&estado.a_json());
    for cel in [&mut a, &mut b] {
        let e = cel.esperar("estado");
        assert_eq!(
            (e["titulo"].as_str(), e["volumen"].as_i64()),
            (Some("Idol"), Some(70))
        );
        assert_eq!(e["aleatorio"], "inteligente");
        assert_eq!(e["sonando"], true);
    }
    // uno que se conecta después recibe el último estado justo tras el ok
    let token = r.aparatos().into_iter().find(|x| x.id == "cel-a").unwrap().token;
    let mut c = Cel::conectar(r.puerto_tcp());
    c.mandar(json!({"t": "hola", "token": token, "id": "cel-a"}));
    c.esperar("ok");
    assert_eq!(c.esperar("estado")["titulo"], "Idol");
    assert_eq!(r.conectados().len(), 3);
    r.apagar();
}

#[test]
fn el_silencio_desconecta() {
    let d = tempfile::tempdir().unwrap();
    let mut c = config(d.path());
    c.silencio = Duration::from_millis(500);
    let (r, rx) = servidor(c);
    let mut cel = Cel::conectar(r.puerto_tcp());
    cel.enlazar(&rx, "cel-1", "POCO");
    // un ping a tiempo mantiene la conexión viva
    std::thread::sleep(Duration::from_millis(300));
    cel.mandar(json!({"t": "ping"}));
    cel.esperar("pong");
    std::thread::sleep(Duration::from_millis(300));
    cel.mandar(json!({"t": "ping"}));
    cel.esperar("pong");
    // y callado se corta
    assert!(cel.leer().is_none());
    assert!(matches!(siguiente(&rx), Orden::Desconectado { .. }));
    assert!(r.conectados().is_empty());
    r.apagar();
}

#[test]
fn hasta_cuatro_conexiones() {
    let d = tempfile::tempdir().unwrap();
    let (r, rx) = servidor(config(d.path()));
    let mut vivos: Vec<Cel> = (0..4).map(|_| Cel::conectar(r.puerto_tcp())).collect();
    for (n, c) in vivos.iter_mut().enumerate() {
        c.mandar(json!({"t": "enlazar", "nombre": "X", "id": format!("cel-{n}")}));
        c.esperar("codigo");
        let Orden::PedirEnlazar { codigo, .. } = siguiente(&rx) else {
            panic!()
        };
        c.mandar(json!({"t": "codigo", "codigo": codigo}));
        c.esperar("ok");
        assert!(matches!(siguiente(&rx), Orden::Enlazado { .. }));
        assert!(matches!(siguiente(&rx), Orden::Conectado { .. }));
    }
    let mut quinto = Cel::conectar(r.puerto_tcp());
    assert_eq!(
        quinto.esperar("error")["motivo"],
        "Hay demasiados aparatos conectados"
    );
    assert!(quinto.leer().is_none());
    // cuando uno se va, cabe otro
    vivos.pop();
    std::thread::sleep(Duration::from_millis(300));
    let mut otro = Cel::conectar(r.puerto_tcp());
    otro.mandar(json!({"t": "ping"}));
    assert_eq!(otro.esperar("error")["motivo"], "Primero hay que enlazarse");
    r.apagar();
}

#[test]
fn el_cel_encuentra_a_la_pc_por_udp() {
    let d = tempfile::tempdir().unwrap();
    let (r, _rx) = servidor(config(d.path()));
    let u = UdpSocket::bind("127.0.0.1:0").unwrap();
    u.set_read_timeout(Some(ESPERA)).unwrap();
    u.send_to(b"VORTEX-PLAYER?", ("127.0.0.1", r.puerto_udp()))
        .unwrap();
    let mut buf = [0u8; 1024];
    let (n, _) = u.recv_from(&mut buf).unwrap();
    let v: Value = serde_json::from_slice(&buf[..n]).unwrap();
    assert_eq!(v["t"], "aqui");
    assert_eq!(v["nombre"], "PC de Mike");
    assert_eq!(v["puerto"].as_u64(), Some(u64::from(r.puerto_tcp())));
    assert_eq!(v["v"], 1);
    assert_eq!(v["id"], remoto::id_del_equipo(d.path()));
    // otra pregunta no recibe respuesta
    u.send_to(b"hola?", ("127.0.0.1", r.puerto_udp())).unwrap();
    u.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
    assert!(u.recv_from(&mut buf).is_err());
    r.apagar();
}

#[test]
fn se_apaga_y_se_prende_en_vivo() {
    let d = tempfile::tempdir().unwrap();
    let (r, rx) = Remoto::nuevo(config(d.path()));
    assert!(!r.esta_prendido());
    assert_eq!(r.puerto_tcp(), 0);
    r.prender().unwrap();
    r.prender().unwrap(); // otra vez: nada
    let puerto = r.puerto_tcp();
    assert!(r.esta_prendido() && puerto != 0);
    let mut cel = Cel::conectar(puerto);
    let token = cel.enlazar(&rx, "cel-1", "POCO");
    // apagar: corta al conectado y deja de escuchar
    r.apagar();
    assert!(!r.esta_prendido());
    assert!(cel.leer().is_none());
    assert!(
        TcpStream::connect_timeout(
            &format!("127.0.0.1:{puerto}").parse().unwrap(),
            Duration::from_millis(500)
        )
        .is_err()
    );
    // sigue enlazado: prender de nuevo y entrar con el mismo token; el canal de órdenes es el mismo
    r.prender().unwrap();
    let mut cel = Cel::conectar(r.puerto_tcp());
    cel.mandar(json!({"t": "hola", "token": token, "id": "cel-1"}));
    cel.esperar("ok");
    assert!(
        matches!(siguiente(&rx), Orden::Desconectado { .. }),
        "el que se cortó al apagar"
    );
    assert!(matches!(siguiente(&rx), Orden::Conectado { .. }));
    r.apagar();
    // el interruptor guardado: prendido de fábrica
    assert!(remoto::interruptor_en(d.path()));
    remoto::guardar_interruptor_en(d.path(), false).unwrap();
    assert!(!remoto::interruptor_en(d.path()));
}

#[test]
fn puerto_ocupado_es_un_error_claro() {
    let d = tempfile::tempdir().unwrap();
    let (a, _rx) = servidor(config(d.path()));
    let mut c = config(d.path());
    c.puerto_tcp = a.puerto_tcp();
    let (b, _rx2) = Remoto::nuevo(c);
    assert!(b.prender().is_err());
    assert!(!b.esta_prendido());
    a.apagar();
}

// --- lo que no necesita red -------------------------------------------------------------------------------

#[test]
fn el_estado_sale_del_reproductor() {
    let mut rep = Reproductor::new();
    let canciones: Vec<Value> = (0..30)
        .map(|n| {
            json!({"ruta": format!("/m/c{n} [{n:011}].opus"), "titulo": format!("T{n}"), "artista": "Ado",
                   "album": "Disco", "duracion": 200.0})
        })
        .collect();
    rep.poner_modo_aleatorio(ModoAleatorio::No);
    rep.tocar(&canciones, 0);
    rep.poner_origen("Tu biblioteca");
    rep.poner_volumen(42);
    let e = EstadoRemoto::desde_reproductor(&rep);
    assert_eq!(
        (e.titulo.as_str(), e.artista.as_str(), e.album.as_str()),
        ("T0", "Ado", "Disco")
    );
    assert_eq!(e.video_id, "00000000000");
    assert_eq!(e.portada, "https://i.ytimg.com/vi/00000000000/mqdefault.jpg");
    assert_eq!((e.volumen, e.duracion), (42, 200.0));
    assert_eq!(
        (e.aleatorio.as_str(), e.repetir.as_str(), e.de.as_str()),
        ("no", "no", "Tu biblioteca")
    );
    assert_eq!(e.cola.len(), 20);
    assert_eq!(e.cola[0].titulo, "T1");
    let j = e.a_json();
    assert_eq!(j["t"], "estado");
    assert_eq!(j["videoId"], "00000000000");
    assert_eq!(j["cola"][0]["videoId"], "00000000001");
    assert!(j["sonando"].is_boolean());
    for k in [
        "titulo",
        "artista",
        "album",
        "portada",
        "duracion",
        "posicion",
        "volumen",
        "aleatorio",
        "repetir",
        "cola",
        "de",
    ] {
        assert!(j.get(k).is_some(), "falta {k}");
    }
    // una canción propia (sin videoId): sin portada
    rep.tocar(&[json!({"ruta": "/m/mio.mp3", "titulo": "Mío"})], 0);
    let e = EstadoRemoto::desde_reproductor(&rep);
    assert_eq!((e.video_id.as_str(), e.portada.as_str()), ("", ""));
}

#[test]
fn las_ordenes_mueven_el_reproductor() {
    let mut rep = Reproductor::new();
    let canciones: Vec<Value> = (0..6)
        .map(|n| json!({"ruta": format!("/m/{n}.mp3"), "titulo": format!("T{n}")}))
        .collect();
    rep.tocar(&canciones, 0);
    aplicar_comando(&mut rep, &Comando::Siguiente);
    assert_eq!(rep.cancion()["titulo"], "T1");
    aplicar_comando(&mut rep, &Comando::Saltar(2)); // la tercera de «cola» (T2, T3, T4…) = T4
    assert_eq!(rep.cancion()["titulo"], "T4");
    aplicar_comando(&mut rep, &Comando::Anterior);
    aplicar_comando(&mut rep, &Comando::Volumen(33));
    assert_eq!(rep.volumen(), 33);
    aplicar_comando(&mut rep, &Comando::Repetir);
    assert_eq!(rep.repetir(), "todo");
    aplicar_comando(&mut rep, &Comando::Aleatorio);
    assert_eq!(rep.modo_aleatorio(), ModoAleatorio::Si);
    aplicar_comando(&mut rep, &Comando::Aleatorio);
    assert_eq!(rep.modo_aleatorio(), ModoAleatorio::Inteligente);
    aplicar_comando(&mut rep, &Comando::Posicion(12.0));
    assert_eq!(rep.posicion(), 12.0);
    aplicar_comando(&mut rep, &Comando::Saltar(-1)); // fuera de la cola: nada
    aplicar_comando(&mut rep, &Comando::Saltar(99));
}

#[test]
fn pasar_usa_el_archivo_local_o_el_streaming() {
    let mut locales = HashMap::new();
    locales.insert("aaaaaaaaaaa".to_string(), "/m/A [aaaaaaaaaaa].opus".to_string());
    let cola = [
        json!({"titulo": "A", "artista": "X", "videoId": "aaaaaaaaaaa"}),
        json!({"titulo": "propia", "artista": "Y", "videoId": ""}), // sin videoId: se salta
        json!({"titulo": "B", "artista": "Y", "videoId": "bbbbbbbbbbb"}),
        json!({"titulo": "C", "artista": "Z", "videoId": "ccccccccccc"}),
    ];
    let (lista, i) = preparar_pasar(&cola, 2, &locales);
    assert_eq!(lista.len(), 3);
    assert_eq!(lista[0]["ruta"], "/m/A [aaaaaaaaaaa].opus");
    assert_eq!(lista[0]["radio"], false);
    assert_eq!(lista[1]["ruta"], "https://music.youtube.com/watch?v=bbbbbbbbbbb");
    assert_eq!(lista[1]["radio"], true);
    assert_eq!(i, 1, "B sigue siendo la que sonaba aunque se saltó una");
    // si la que sonaba se salta, sigue la siguiente que sí se puede
    let (_, i) = preparar_pasar(&cola, 1, &locales);
    assert_eq!(i, 1);
    // nada que tocar
    let (lista, i) = preparar_pasar(&[json!({"titulo": "x"})], 0, &locales);
    assert!(lista.is_empty() && i == -1);
    // y el reproductor la toca
    let mut rep = Reproductor::new();
    let (lista, i) = preparar_pasar(&cola, 2, &locales);
    rep.tocar_desde(&lista, i, 30.0);
    assert_eq!(rep.cancion()["titulo"], "B");
}

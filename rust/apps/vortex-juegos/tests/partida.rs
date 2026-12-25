//! vortex-partida-rs por fuera (la prueba larga es pruebas/partida.sh, que pasó igual con el de bash).

mod comun;
use comun::{Pc, ahora, hasta};
use std::io::{Read, Write};
use std::process::Command;

const E: &str = "home/.local/state/vortex";

fn partida(p: &Pc, args: &[&str]) -> Command {
    let mut c = p.orden(env!("CARGO_BIN_EXE_vortex-partida-rs"), args);
    c.env("VORTEX_HWMON", p.ruta("hwmon"))
        .env("VORTEX_PARTIDA_CLIPS", p.ruta("clips"))
        .env("VORTEX_PARTIDA_PASO", "0.05");
    c
}

#[test]
fn mide_por_el_socket_de_hyprland_y_termina_con_el_resumen() {
    let p = Pc::nueva();
    p.programa("hyprctl", "exit 1");
    p.programa("notify-send", "");
    p.poner("hwmon/hwmon0/name", "acpitz\n");
    p.poner("hwmon/hwmon0/temp1_input", "99000\n");
    p.poner("hwmon/hwmon1/name", "k10temp\n");
    p.poner("hwmon/hwmon1/temp1_input", "61500\n");
    std::fs::create_dir_all(p.ruta("run/hypr/firma")).unwrap();
    let s = std::os::unix::net::UnixListener::bind(p.ruta("run/hypr/firma/.socket.sock")).unwrap();
    std::thread::spawn(move || {
        for mut c in s.incoming().flatten() {
            let mut b = [0; 64];
            let n = c.read(&mut b).unwrap_or(0);
            if &b[..n] == b"j/activewindow" {
                let _ = c.write_all(r#"{"initialTitle": "Uno, dos", "fullscreen": 2}"#.as_bytes());
            }
        }
    });
    let con = |args: &[&str]| {
        let mut c = partida(&p, args);
        c.env("HYPRLAND_INSTANCE_SIGNATURE", "firma")
            .env("VORTEX_PARTIDA_MINIMO", "0");
        p.correr(&mut c)
    };
    assert_eq!(con(&["empezar"]), (0, String::new(), String::new()));
    assert_eq!(con(&["empezar"]).0, 0);
    let estado = || std::fs::read_to_string(p.ruta(E).join("partida")).unwrap_or_default();
    assert!(
        hasta(|| estado().contains("cpu=61\njuego=Uno  dos\n")),
        "{}",
        estado()
    );
    // Hay un solo medidor y tiene el candado hasta que la partida termina.
    let candado = std::fs::File::open(p.ruta(E).join("partida.lock")).unwrap();
    assert!(candado.try_lock().is_err());
    let (codigo, salida, _) = con(&["terminar"]);
    assert_eq!(
        (codigo, salida.as_str()),
        (0, "Uno  dos\nJugaste 0 min\nMáximo: CPU 61 °C\n")
    );
    assert!(hasta(|| candado.try_lock().is_ok()));
    assert_eq!(con(&["terminar"]).1, "");
    let csv = std::fs::read_to_string(p.ruta(E).join("partidas.csv")).unwrap();
    assert!(csv.starts_with("fecha,juego,minutos,fps,fps_1_bajo,cpu_max,gpu_max\n"));
    assert!(csv.ends_with(",Uno  dos,0,,,61,\n"), "{csv}");
    assert!(!p.log().contains("hyprctl"), "{}", p.log());
}

#[test]
fn cuenta_clips_tirones_y_fps() {
    let p = Pc::nueva();
    p.programa("hyprctl", "echo '{}'");
    p.programa("notify-send", "echo clips");
    p.programa("xdg-open", "");
    p.programa(
        "vortex-tirones",
        "echo '2 tirones por la memoria'; echo 'Cierra algo'",
    );
    let inicio = ahora() - 7500;
    p.poner(
        format!("{E}/partida"),
        &format!("inicio={inicio}\ngpu=70\njuego=Año\n"),
    );
    p.poner(
        format!("{E}/mangohud/a.csv"),
        &format!("os\nArch\nfps,x\n{}", "60,1\n".repeat(200)),
    );
    p.poner(format!("{E}/mangohud/b.csv"), "fps,x\n1\n1\n1\n1\n1\n");
    p.poner(format!("{E}/mangohud/a_summary.csv"), &"fps,x\n9,9\n".repeat(500));
    p.poner("clips/uno.mp4", "x");
    p.poner("clips/dentro/dos.mkv", "x");
    p.poner("clips/nota.txt", "x");
    let (_, salida, _) = p.correr(&mut partida(&p, &["terminar"]));
    assert_eq!(
        salida,
        "Año\nJugaste 2 h 5 min\nFPS promedio 60 · 1 % bajo 60\nMáximo: GPU 70 °C\nGuardaste 2 clips\n\
         2 tirones por la memoria\nCierra algo\n"
    );
    assert!(hasta(|| p.log().contains("xdg-open ")), "{}", p.log());
    assert!(
        p.log()
            .contains(&format!("vortex-tirones terminar --desde {inicio}\n"))
    );
}

#[test]
fn ayuda_y_partidas_cortas() {
    let p = Pc::nueva();
    let (codigo, salida, _) = p.correr(&mut partida(&p, &[]));
    assert!(codigo == 0 && salida.starts_with("vortex-partida (1.10): el resumen de la partida."));
    assert_eq!(p.correr(&mut partida(&p, &["otra"])).0, 1);
    assert_eq!(
        p.correr(&mut partida(&p, &["historial"])).1,
        "Todavía no hay partidas\n"
    );
    p.poner(format!("{E}/partida"), &format!("inicio={}\n", ahora() - 100));
    assert_eq!(
        p.correr(&mut partida(&p, &["terminar"])),
        (0, String::new(), String::new())
    );
    assert!(!p.ruta(E).join("partidas.csv").exists() && !p.ruta(E).join("partida").exists());
}

#[test]
fn una_partida_cortada_por_un_apagon_no_cuenta_el_rato_apagada() {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let p = Pc::nueva();
    p.programa("hyprctl", "echo '{}'");
    let estado = p.ruta(E).join("partida");
    let csv = p.ruta(E).join("partidas.csv");
    // Se apagó ayer a los 50 minutos de jugar; el archivo quedó abierto.
    let visto = ahora() - 86_400;
    let cortada = |juego: &str| {
        p.poner(
            format!("{E}/partida"),
            &format!("inicio={}\njuego={juego}\n", visto - 3000),
        );
        let f = std::fs::File::options().write(true).open(&estado).unwrap();
        f.set_modified(UNIX_EPOCH + Duration::from_secs(visto)).unwrap();
    };
    cortada("Celeste");
    p.poner(
        format!("{E}/partidas.csv"),
        "fecha,juego,minutos\n2026-01-01 10:00,Ce",
    );
    assert_eq!(
        p.correr(&mut partida(&p, &["terminar"])),
        (0, String::new(), String::new())
    );
    assert!(!estado.exists());
    let texto = std::fs::read_to_string(&csv).unwrap();
    assert!(
        texto.contains(",Ce\n") && texto.ends_with(",Celeste,50,,,,\n"),
        "{texto}"
    );

    // Al empezar otra: la vieja se anota aparte y la nueva arranca de cero.
    cortada("Hades");
    assert_eq!(p.correr(&mut partida(&p, &["empezar"])).0, 0);
    assert!(
        std::fs::read_to_string(&csv)
            .unwrap()
            .ends_with(",Hades,50,,,,\n")
    );
    let nuevo = std::fs::read_to_string(&estado).unwrap();
    let inicio: u64 = nuevo
        .lines()
        .next()
        .unwrap()
        .strip_prefix("inicio=")
        .unwrap()
        .parse()
        .unwrap();
    assert!(ahora() - inicio < 30, "{nuevo}");
    // El medidor renueva la señal de vida aunque no haya nada nuevo que anotar.
    let f = std::fs::File::options().write(true).open(&estado).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(3600))
        .unwrap();
    assert!(hasta(|| {
        std::fs::metadata(&estado).unwrap().modified().unwrap() > SystemTime::now() - Duration::from_secs(60)
    }));
    p.correr(&mut partida(&p, &["terminar"]));

    let (codigo, salida, _) = p.correr(&mut partida(&p, &["horas"]));
    assert_eq!(codigo, 0);
    let v: serde_json::Value = serde_json::from_str(&salida).unwrap();
    let nombres: Vec<&str> = v["juegos"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|j| j["juego"].as_str())
        .collect();
    assert_eq!(nombres.len(), 2, "{salida}");
    assert!(
        nombres.contains(&"Celeste") && nombres.contains(&"Hades"),
        "{salida}"
    );
}

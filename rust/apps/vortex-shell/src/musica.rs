//! `musica.py`: el metrónomo y el afinador del panel «Metrónomo y afinador» (musica/MusicaPopup.qml).
//!
//! El metrónomo es su propio proceso, para que siga sonando con el panel cerrado: uno solo (candado en
//! DIR/metronomo.lock) que lee DIR/metronomo-control.json y escribe DIR/metronomo.json en cada pulso. Hace el sonido él
//! mismo y se lo pasa a pw-cat: los pulsos se cuentan en muestras, no con temporizadores, así caen exactos aunque la
//! computadora esté ocupada.
//!
//! El afinador lee el micrófono con pw-record y busca la nota con YIN (de Cheveigné y Kawahara, 2002).

use crate::{decir, sistema};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use vortex_core::json::{J, cargar, dumps, obj, v};

const USO: &str = "  musica DIR metronomo BPM COMPAS [FIGURA]
                                       empieza a sonar (o, si ya suena, cambia el tempo, el compás y la
                                       figura: negras, octavos, tresillos, dieciseisavos o sincopa)
  musica DIR parar                     lo detiene
  musica afinador                      escucha el micrófono: una línea JSON por lectura, 10 por segundo";

const PROPIEDADES: &str = r#"{"application.name":"Vortexine's OS","media.role":"Music"}"#;

fn escribir_json(ruta: &Path, datos: &J) -> std::io::Result<()> {
    let mut tmp = ruta.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, dumps(datos, None))?;
    std::fs::rename(&tmp, ruta)
}

fn leer_json(ruta: &Path) -> J {
    std::fs::read_to_string(ruta)
        .ok()
        .and_then(|t| cargar(&t))
        .filter(|j| j.objeto().is_some())
        .unwrap_or(J::Obj(Vec::new()))
}

// ---------------------------------------------------------------- metrónomo

const TASA: usize = 48000;
/// 10 ms: cada cuánto revisa si cambió el tempo.
const BLOQUE: usize = 480;
/// Lo que tarda en oírse lo que se escribe: el pulso se marca en el panel cuando suena.
const ADELANTO: f64 = 0.06;

fn golpe(frecuencia: f64, volumen: f64) -> Vec<i16> {
    let tasa = TASA as f64;
    (0..(tasa * 0.035) as usize)
        .map(|i| {
            let i = i as f64;
            let onda = (2.0 * std::f64::consts::PI * frecuencia * i / tasa).sin();
            (32767.0 * volumen * onda * (-i / (tasa * 0.008)).exp()) as i16
        })
        .collect()
}

/// Cuántos golpes caben en cada pulso. La síncopa son octavos con el fuerte a contratiempo (en el «y»).
const FIGURAS: [(&str, usize); 5] = [
    ("negras", 1),
    ("octavos", 2),
    ("tresillos", 3),
    ("dieciseisavos", 4),
    ("sincopa", 2),
];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Ajustes {
    bpm: i64,
    compas: i64,
    figura: &'static str,
}

impl Ajustes {
    fn nuevos(bpm: i64, compas: i64, figura: &str) -> Self {
        Self {
            bpm: bpm.clamp(20, 300),
            compas: compas.clamp(1, 12),
            figura: FIGURAS
                .iter()
                .find(|(n, _)| *n == figura)
                .map_or("negras", |(n, _)| n),
        }
    }

    fn del_control(j: &J) -> Self {
        let n = |clave: &str, defecto: i64| {
            match j.get(clave) {
                Some(J::V(x)) => x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)),
                _ => None,
            }
            .unwrap_or(defecto)
        };
        let figura = j.get("figura").and_then(J::texto).unwrap_or("negras");
        Self::nuevos(n("bpm", 100), n("compas", 4), figura)
    }

    fn golpes(&self) -> usize {
        FIGURAS
            .iter()
            .find(|(n, _)| *n == self.figura)
            .map_or(1, |(_, g)| *g)
    }

    /// Muestras de un pulso.
    fn pulso(&self) -> f64 {
        (TASA * 60) as f64 / self.bpm as f64
    }
}

fn ahora() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn metronomo(carpeta: &Path, mut a: Ajustes) -> std::io::Result<i32> {
    std::fs::create_dir_all(carpeta)?;
    let ruta_control = carpeta.join("metronomo-control.json");
    let ruta_estado = carpeta.join("metronomo.json");
    escribir_json(
        &ruta_control,
        &obj([
            ("bpm", v(a.bpm)),
            ("compas", v(a.compas)),
            ("figura", v(a.figura)),
            ("sonando", v(true)),
        ]),
    )?;
    let candado = File::create(carpeta.join("metronomo.lock"))?;
    if candado.try_lock().is_err() {
        return Ok(0); // ya está sonando: lee el control nuevo solo
    }
    sistema::salir_con_calma();
    let cat = Command::new("pw-cat")
        .args(["--playback", "--raw", "--format", "s16", "--rate", "48000"])
        .args(["--channels", "1", "--latency", "20ms", "-P", PROPIEDADES, "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut cat) = cat else {
        escribir_json(
            &ruta_estado,
            &obj([("sonando", v(false)), ("error", v("pw-cat"))]),
        )?;
        return Ok(1);
    };
    let Some(mut tubo) = cat.stdin.take() else {
        return Ok(1);
    };
    sistema::tubo_de(&tubo, 4096); // que un cambio de tempo se oiga ya

    let (acento, normal) = (golpe(1760.0, 0.9), golpe(1175.0, 0.6));
    let division = golpe(880.0, 0.3); // los golpes de en medio, más bajitos
    let (suave_acento, suave) = (golpe(1760.0, 0.3), golpe(1175.0, 0.3)); // el pulso en la síncopa
    let mut muestra = 0usize; // muestras escritas
    let mut siguiente = 0.0f64; // muestra del próximo golpe
    let mut ultimo = 0.0; // del último golpe
    let mut ultimo_pulso = 0.0; // del último pulso (el golpe con que empieza cada tiempo)
    let mut pulso = 0i64;
    let mut paso = 0usize; // qué golpe del tiempo toca: 0 es el pulso
    let mut cuenta = 0i64;
    let mut resto: &[i16] = &[];
    let mut pendientes: VecDeque<(Instant, i64, i64)> = VecDeque::new(); // (cuándo se oye, número, pulso en el compás)
    let mut marca: Option<SystemTime> = None;
    let mut estado = obj([
        ("sonando", v(true)),
        ("bpm", v(a.bpm)),
        ("compas", v(a.compas)),
        ("figura", v(a.figura)),
        ("pulso", v(-1)),
        ("n", v(0)),
        ("t", v(ahora())),
    ]);
    escribir_json(&ruta_estado, &estado)?;

    while !sistema::hay_que_salir() {
        let m = std::fs::metadata(&ruta_control).and_then(|m| m.modified()).ok();
        if m != marca {
            marca = m;
            let control = leer_json(&ruta_control);
            if !control.get("sonando").is_none_or(J::verdad) {
                break;
            }
            let nuevo = Ajustes::del_control(&control);
            if nuevo.bpm != a.bpm && cuenta > 0 {
                siguiente = (muestra as f64).max(ultimo + nuevo.pulso() / a.golpes() as f64);
            }
            if nuevo.figura != a.figura && cuenta > 0 && paso > 0 {
                // La figura nueva empieza en el siguiente pulso, no a media división.
                siguiente = (muestra as f64).max(ultimo_pulso + nuevo.pulso());
                paso = 0;
                pulso = (pulso + 1) % a.compas;
            }
            if nuevo.compas != a.compas {
                pulso = 0;
            }
            a = nuevo;
            estado.poner("bpm", v(a.bpm));
            estado.poner("compas", v(a.compas));
            estado.poner("figura", v(a.figura));
            escribir_json(&ruta_estado, &estado)?;
        }
        let golpes = a.golpes();
        let sincopa = a.figura == "sincopa";
        let periodo = a.pulso() / golpes as f64;

        let mut buf = [0i16; BLOQUE];
        let k = resto.len().min(BLOQUE);
        buf[..k].copy_from_slice(&resto[..k]);
        resto = &resto[k..];
        while siguiente < (muestra + BLOQUE) as f64 {
            let desde = (siguiente.round_ties_even() as usize)
                .saturating_sub(muestra)
                .min(BLOQUE);
            let primero = a.compas > 1 && pulso == 0;
            let g: &[i16] = if paso == 0 {
                let cuando = Duration::from_secs_f64(ADELANTO + desde as f64 / TASA as f64);
                pendientes.push_back((Instant::now() + cuando, cuenta, pulso));
                cuenta += 1;
                ultimo_pulso = siguiente;
                match (sincopa, primero) {
                    (true, true) => &suave_acento,
                    (true, false) => &suave,
                    (false, true) => &acento,
                    (false, false) => &normal,
                }
            } else if sincopa {
                &normal
            } else {
                &division
            };
            let k = g.len().min(BLOQUE - desde);
            buf[desde..desde + k].copy_from_slice(&g[..k]);
            resto = &g[k..];
            ultimo = siguiente;
            siguiente += periodo;
            paso += 1;
            if paso >= golpes {
                paso = 0;
                pulso = (pulso + 1) % a.compas;
            }
        }
        let bytes: Vec<u8> = buf.iter().flat_map(|x| x.to_le_bytes()).collect();
        if tubo.write_all(&bytes).is_err() {
            break;
        }
        muestra += BLOQUE;

        while let Some((_, n, p)) = pendientes.pop_front_if(|x| x.0 <= Instant::now()) {
            estado.poner("pulso", v(p));
            estado.poner("n", v(n + 1));
            estado.poner("t", v(ahora()));
            escribir_json(&ruta_estado, &estado)?;
        }
    }

    drop(tubo);
    sistema::terminar(cat.id());
    estado.poner("sonando", v(false));
    estado.poner("pulso", v(-1));
    escribir_json(&ruta_estado, &estado)?;
    Ok(0)
}

fn parar(carpeta: &Path) -> std::io::Result<i32> {
    let ruta = carpeta.join("metronomo-control.json");
    let mut control = leer_json(&ruta);
    control.poner("sonando", v(false));
    if carpeta.is_dir() {
        escribir_json(&ruta, &control)?;
    }
    Ok(0)
}

// ---------------------------------------------------------------- afinador

const TASA_MIC: usize = 16000;
/// 100 ms entre lecturas.
const LECTURA: usize = 1600;
const VENTANA: usize = 2048;
/// La1, lo más grave que busca.
const RETRASO_MAX: usize = TASA_MIC / 55;
/// Lo más agudo: un poco arriba del Sol5.
const RETRASO_MIN: usize = TASA_MIC / 1600;
const UMBRAL: f64 = 0.15;
/// RMS (de 32768) por debajo del que no hay nota.
const SILENCIO: f64 = 400.0;

/// Frecuencia de la nota en x (YIN), o 0 si no hay una clara.
fn tono(x: &[f64]) -> f64 {
    let w = x.len() - RETRASO_MAX - 1;
    let mut acumulado = vec![0.0];
    for (i, y) in x.iter().enumerate() {
        acumulado.push(acumulado[i] + y * y);
    }
    let mut d = vec![0.0; RETRASO_MAX + 2];
    for tau in 1..RETRASO_MAX + 2 {
        let cruce: f64 = x[..w].iter().zip(&x[tau..tau + w]).map(|(a, b)| a * b).sum();
        d[tau] = acumulado[w] + acumulado[tau + w] - acumulado[tau] - 2.0 * cruce;
    }
    let mut dn = vec![1.0; RETRASO_MAX + 2];
    let mut suma = 0.0;
    for tau in 1..RETRASO_MAX + 2 {
        suma += d[tau];
        dn[tau] = if suma > 0.0 {
            d[tau] * tau as f64 / suma
        } else {
            1.0
        };
    }
    let mut tau = RETRASO_MIN;
    while tau <= RETRASO_MAX && dn[tau] >= UMBRAL {
        tau += 1;
    }
    if tau > RETRASO_MAX {
        tau = (RETRASO_MIN..=RETRASO_MAX).fold(RETRASO_MIN, |m, t| if dn[t] < dn[m] { t } else { m });
        if dn[tau] > 0.35 {
            return 0.0;
        }
    }
    while tau < RETRASO_MAX && dn[tau + 1] < dn[tau] {
        tau += 1;
    }
    // La diferencia sin normalizar: la parábola queda más fina.
    let (a, b, c) = (d[tau - 1], d[tau], d[tau + 1]);
    let curva = a - 2.0 * b + c;
    let fino = tau as f64 + if curva > 0.0 { 0.5 * (a - c) / curva } else { 0.0 };
    TASA_MIC as f64 / fino
}

/// La nota (número MIDI) y a cuántos cents está.
fn nota(hz: f64) -> (i64, i64) {
    let midi = 69.0 + 12.0 * (hz / 440.0).log2();
    let n = midi.round_ties_even();
    (n as i64, (100.0 * (midi - n)).round_ties_even() as i64)
}

/// `round(x, n)` de Python.
fn redondo(x: f64, n: usize) -> f64 {
    format!("{x:.n$}").parse().unwrap_or(x)
}

fn afinador() -> i32 {
    sistema::morir_con_el_padre();
    let mut c = Command::new("pw-record");
    c.args(["--raw", "--format", "s16", "--rate", "16000", "--channels", "1"])
        .args(["-P", PROPIEDADES, "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut rec) = sistema::hijo_muere_conmigo(&mut c).spawn() else {
        decir("{\"error\": \"pw-record\"}\n");
        return 1;
    };
    sistema::al_terminar_matar(rec.id());
    let Some(mut entrada) = rec.stdout.take() else {
        return 1;
    };
    let mut x = vec![0.0; VENTANA];
    let mut ultimos: Vec<f64> = Vec::new();
    loop {
        let mut datos = Vec::with_capacity(LECTURA * 2);
        let leido = entrada.by_ref().take(LECTURA as u64 * 2).read_to_end(&mut datos);
        if leido.is_err() || datos.len() < 2 {
            break;
        }
        x.extend(
            datos
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| f64::from(i16::from_le_bytes(*b))),
        );
        x.drain(..x.len() - VENTANA);
        let rms = (x[VENTANA - LECTURA..].iter().map(|y| y * y).sum::<f64>() / LECTURA as f64).sqrt();
        let mut salida = obj([("hz", v(0)), ("nivel", v(redondo((rms / 8000.0).min(1.0), 2)))]);
        let hz = if rms >= SILENCIO { tono(&x) } else { 0.0 };
        if hz == 0.0 {
            ultimos.clear();
        } else {
            ultimos.push(hz);
            if ultimos.len() > 3 {
                ultimos.remove(0);
            }
            // La mediana de las últimas 3: la aguja no brinca.
            let mut orden = ultimos.clone();
            orden.sort_by(f64::total_cmp);
            let hz = orden[orden.len() / 2];
            let (n, cents) = nota(hz);
            salida.poner("hz", v(redondo(hz, 1)));
            salida.poner("midi", v(n));
            salida.poner("cents", v(cents));
        }
        if !decir(&(dumps(&salida, None) + "\n")) {
            break;
        }
    }
    sistema::terminar(rec.id());
    0
}

pub fn orden(args: &[String]) -> i32 {
    if args.first().is_some_and(|a| a == "afinador") {
        return afinador();
    }
    let resultado = match args {
        [dir, que, ..] if que == "parar" => parar(Path::new(dir)),
        [dir, que, resto @ ..] if que == "metronomo" => {
            let numero = |i: usize, defecto: i64| match resto.get(i) {
                Some(t) => t.trim().parse::<i64>().map_err(|_| t.clone()),
                None => Ok(defecto),
            };
            let figura = resto.get(2).map_or("negras", String::as_str);
            match (numero(0, 100), numero(1, 4)) {
                (Ok(bpm), Ok(compas)) => metronomo(Path::new(dir), Ajustes::nuevos(bpm, compas, figura)),
                (Err(t), _) | (_, Err(t)) => {
                    eprintln!("musica: «{t}» no es un número");
                    return 1;
                }
            }
        }
        _ => {
            eprintln!("{USO}");
            return 2;
        }
    };
    resultado.unwrap_or_else(|e| {
        eprintln!("musica: {e}");
        1
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn afina() {
        let onda = |f: f64| -> Vec<f64> {
            (0..VENTANA)
                .map(|i| (6000.0 * (2.0 * std::f64::consts::PI * f * i as f64 / 16000.0).sin()).trunc())
                .collect()
        };
        for (f, n) in [(440.0, 69), (261.63, 60), (98.0, 43), (784.0, 79)] {
            assert_eq!(nota(tono(&onda(f))), (n, 0), "{f}");
        }
        assert_eq!(nota(440.0 * 2f64.powf(20.0 / 1200.0)), (69, 20));
    }

    #[test]
    fn ajustes_dentro_de_lo_posible() {
        let a = Ajustes::nuevos(999, 99, "polka");
        assert_eq!((a.bpm, a.compas, a.figura), (300, 12, "negras"));
        let a = Ajustes::del_control(&cargar(r#"{"bpm": 70.9, "figura": "sincopa"}"#).unwrap());
        assert_eq!((a.bpm, a.compas, a.figura, a.golpes()), (70, 4, "sincopa", 2));
    }
}

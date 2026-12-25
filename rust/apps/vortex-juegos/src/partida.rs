//! vortex-partida (1.10): el resumen de la partida. Mientras dura el modo juego anota cada 5 s la temperatura de la
//! CPU y de la GPU y qué juego está en pantalla completa; al salir avisa con cuánto jugaste, las temperaturas
//! máximas, los FPS (del registro de MangoHud), los clips y los tirones. Cada partida queda en partidas.csv.
//!
//! El estado de la partida abierta es `~/.local/state/vortex/partida`, con una línea `clave=valor` por dato. El
//! medidor es un proceso aparte (`_medir`) que recibe el candado `partida.lock` por su entrada: así lo tiene desde
//! antes de arrancar y lo suelta al terminar. Con `partida.datos` se turnan él y «terminar» para tocar el estado.

use crate::comun::{self, avisar, decir, existe, leer, var};
use crate::{horas, hypr, sis};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const AYUDA: &str = include_str!("ayuda-partida.txt");

/// Sin medidor y sin señales de vida durante este rato, la partida abierta se cortó.
const ABANDONADA: i64 = 10 * 60;

struct Partida {
    estado: PathBuf,
    archivo: PathBuf,
    historial: PathBuf,
    hwmon: PathBuf,
}

pub fn principal(args: &[String]) -> i32 {
    let estado = comun::estado();
    let p = Partida {
        archivo: estado.join("partida"),
        historial: estado.join("partidas.csv"),
        hwmon: PathBuf::from(var("VORTEX_HWMON", "/sys/class/hwmon")),
        estado,
    };
    let orden = args.first().map_or("", String::as_str);
    match orden {
        "empezar" => p.empezar(),
        "terminar" => p.terminar(),
        "historial" => return p.historial(),
        "horas" => p.horas(),
        "_medir" => p.medir(),
        "_no-abrio" => juego_que_no_abrio(),
        "_clips" if args.len() == 4 => aviso_con_clips(&args[1], &args[2], &args[3]),
        _ => {
            decir(AYUDA);
            return i32::from(!orden.is_empty());
        }
    }
    0
}

impl Partida {
    fn abierta(&self) -> bool {
        comun::con_algo(&self.archivo)
    }

    fn dato(&self, clave: &str) -> String {
        dato_en(&leer(&self.archivo), clave)
    }

    /// Solo cambia una partida que sigue abierta (si «terminar» ya la cerró, no la revive).
    fn poner(&self, clave: &str, valor: &str) {
        if !self.abierta() {
            return;
        }
        let antes = leer(&self.archivo);
        let nuevo = con_dato(&antes, clave, valor);
        if nuevo.trim_end_matches('\n') == antes {
            return;
        }
        let tmp = self.estado.join(format!("partida.{}", std::process::id()));
        if fs::write(&tmp, nuevo).is_ok() {
            let _ = fs::rename(&tmp, &self.archivo);
        }
    }

    /// El turno para tocar el estado: se suelta al cerrar el archivo.
    fn turno(&self) -> Option<File> {
        let f = File::create(self.estado.join("partida.datos")).ok()?;
        f.lock().ok()?;
        Some(f)
    }

    fn muestra(&self) {
        for (clave, t) in [("cpu", temp_cpu(&self.hwmon)), ("gpu", temp_gpu(&self.hwmon))] {
            if let Some(t) = t
                && t > self.dato(clave).parse().unwrap_or(0)
            {
                self.poner(clave, &t.to_string());
            }
        }
        // El juego: la ventana en pantalla completa
        let v = hypr::ventana();
        if v.completa() {
            let juego = nombre_de_juego(v.texto(&["initialTitle", "title", "class"]));
            if !juego.is_empty() {
                self.poner("juego", &juego);
            }
        }
    }

    fn empezar(&self) {
        let _ = fs::create_dir_all(&self.estado);
        let Ok(candado) = File::create(self.estado.join("partida.lock")) else {
            return;
        };
        // Con el candado libre no hay medidor: lo que quedara abierto puede ser de antes de un apagón.
        let libre = candado.try_lock().is_ok();
        if libre {
            self.cerrar_cortada();
        }
        // Dos «on» seguidos (gamemode y el gestor) son la misma partida
        if !self.abierta() {
            let _ = fs::write(&self.archivo, format!("inicio={}\n", comun::ahora()));
        }
        if libre {
            comun::seguir_aparte(&["_medir"], Stdio::from(candado));
        }
    }

    /// La última señal de vida de la partida abierta: la fecha de su archivo (el medidor la renueva cada vuelta).
    fn latido(&self) {
        let _ = File::options()
            .write(true)
            .open(&self.archivo)
            .and_then(|f| f.set_modified(SystemTime::now()));
    }

    fn sin_medidor(&self) -> bool {
        File::create(self.estado.join("partida.lock")).is_ok_and(|c| c.try_lock().is_ok())
    }

    /// Una partida que se quedó abierta (apagón, cuelgue, cerrar la sesión) se anota hasta su última señal de vida,
    /// sin aviso: si no, la siguiente contaría también todo el rato con la PC apagada. Solo sin medidor.
    fn cerrar_cortada(&self) {
        if !self.abierta() {
            return;
        }
        let Some(visto) = segundo_de_cambio(&self.archivo) else {
            return;
        };
        let arranque = comun::numero_var("VORTEX_PARTIDA_ARRANQUE", arranque());
        if visto >= arranque && comun::ahora() - visto <= ABANDONADA {
            return;
        }
        let (inicio, juego) = (self.dato("inicio"), self.dato("juego"));
        let (cpu, gpu) = (self.dato("cpu"), self.dato("gpu"));
        let _ = fs::remove_file(&self.archivo);
        let Ok(inicio) = inicio.parse::<i64>() else { return };
        let seg = visto - inicio;
        if seg >= comun::numero_var("VORTEX_PARTIDA_MINIMO", 120) {
            self.anotar(inicio, &juego, seg / 60, None, &cpu, &gpu);
        }
    }

    fn horas(&self) {
        let csv = fs::read(&self.historial).unwrap_or_default();
        let [a, me, d, ..] = sis::hora_local(comun::ahora());
        decir(&format!("{}\n", horas::sumar(&csv, [a, me, d])));
    }

    fn medir(&self) {
        let paso = var("VORTEX_PARTIDA_PASO", "5");
        let pausa =
            Duration::try_from_secs_f64(paso.parse().unwrap_or(5.0)).unwrap_or(Duration::from_secs(5));
        // Con un paso con decimales (las pruebas) no hay cuenta de minutos.
        let paso: Option<u64> = paso.parse().ok();
        let mut vuelta = 0;
        let mut miku: Vec<Child> = Vec::new();
        while self.abierta() {
            if let Some(_turno) = self.turno() {
                self.muestra();
                self.latido();
            }
            vuelta += 1;
            miku.retain_mut(|h| matches!(h.try_wait(), Ok(None)));
            // Cada minuto: Miku decide si se asoma a hablarte (vortex-miku platicadora; ella lleva la cuenta)
            if paso.is_some_and(|p| vuelta * p % 60 < p) {
                miku.extend(self.miku_jugando());
            }
            std::thread::sleep(pausa);
        }
    }

    fn miku_jugando(&self) -> Option<Child> {
        let inicio: i64 = self.dato("inicio").parse().ok()?;
        if !existe("vortex-miku") {
            return None;
        }
        comun::orden("vortex-miku")
            .args(["sentir", "jugando", &self.dato("juego")])
            .arg(((comun::ahora() - inicio) / 60).to_string())
            .args([self.dato("cpu"), self.dato("gpu")])
            .spawn()
            .ok()
    }

    fn terminar(&self) {
        if self.sin_medidor() {
            self.cerrar_cortada();
        }
        if !self.abierta() {
            return;
        }
        let turno = self.turno();
        self.muestra();
        let fin = comun::ahora();
        let (inicio, juego) = (self.dato("inicio"), self.dato("juego"));
        let (cpu, gpu) = (self.dato("cpu"), self.dato("gpu"));
        let _ = fs::remove_file(&self.archivo);
        drop(turno);
        let Ok(inicio) = inicio.parse::<i64>() else { return };
        let seg = fin - inicio;
        // Para al detector (también en las partidas cortas, que no avisan) y trae su resumen de esta partida.
        let detector = var("VORTEX_PARTIDA_TIRONES", "vortex-tirones");
        let tirones = if existe(&detector) {
            let args = ["terminar", "--desde", &inicio.to_string()];
            comun::salida_con(&detector, &args, Duration::from_secs(6))
                .map(|s| s.1)
                .unwrap_or_default()
        } else {
            String::new()
        };
        if seg < 60 && existe("vortex-arreglar") && existe("notify-send") {
            comun::seguir_aparte(&["_no-abrio"], Stdio::null());
        }
        if seg < comun::numero_var("VORTEX_PARTIDA_MINIMO", 120) {
            return;
        }
        let fps = fps_de_partida(&self.estado.join("mangohud"), inicio);
        self.anotar(inicio, &juego, seg / 60, fps, &cpu, &gpu);

        let mut lineas = vec![format!("Jugaste {}", duracion(seg))];
        if let Some((fps, bajo)) = fps {
            lineas.push(format!("FPS promedio {fps} · 1 % bajo {bajo}"));
        }
        let maximas: Vec<String> = [("CPU", &cpu), ("GPU", &gpu)]
            .iter()
            .filter(|(_, t)| !t.is_empty())
            .map(|(n, t)| format!("{n} {t} °C"))
            .collect();
        if !maximas.is_empty() {
            lineas.push(format!("Máximo: {}", maximas.join(" · ")));
        }
        let carpeta = comun::ruta_var("VORTEX_PARTIDA_CLIPS").unwrap_or_else(comun::carpeta_clips);
        let clips = clips_desde(&carpeta, inicio);
        match clips {
            0 => {}
            1 => lineas.push("Guardaste 1 clip".into()),
            n => lineas.push(format!("Guardaste {n} clips")),
        }
        if !tirones.is_empty() {
            lineas.push(tirones);
        }
        let cuerpo = lineas.join("\n");
        if existe("notify-send") {
            let titulo = if juego.is_empty() {
                "Resumen de la partida"
            } else {
                &juego
            };
            if clips > 0 {
                // Con botón el aviso espera tu clic: va aparte para no frenar el fin del modo juego.
                let args = ["_clips", titulo, &cuerpo, &carpeta.to_string_lossy()];
                comun::seguir_aparte(&args, Stdio::null());
            } else {
                avisar(&["-i", "applications-games", titulo, &cuerpo]);
            }
        }
        // Miku se entera (sus sentimientos) y, si toca, al rato te dice algo; si están apagados, nada.
        if existe("vortex-miku") {
            let o_cero = |t: &str| {
                if t.is_empty() {
                    "0".to_string()
                } else {
                    t.to_string()
                }
            };
            let args = [&juego, &(seg / 60).to_string(), &o_cero(&cpu), &o_cero(&gpu)];
            comun::aparte(
                "vortex-miku",
                &["sentir", "partida", args[0], args[1], args[2], args[3]],
            );
        }
        let juego = if juego.is_empty() { "Partida" } else { &juego };
        decir(&format!("{juego}\n{cuerpo}\n"));
    }

    fn anotar(&self, inicio: i64, juego: &str, minutos: i64, fps: Option<(i64, i64)>, cpu: &str, gpu: &str) {
        let mut linea = String::new();
        if !comun::con_algo(&self.historial) {
            linea.push_str("fecha,juego,minutos,fps,fps_1_bajo,cpu_max,gpu_max\n");
        } else if fs::read(&self.historial).is_ok_and(|t| !t.ends_with(b"\n")) {
            // Un renglón a medias (apagón) no se pega con el siguiente.
            linea.push('\n');
        }
        let [a, me, d, h, mi, _] = sis::hora_local(inicio);
        let (fps, bajo) = fps.map_or_else(Default::default, |(f, b)| (f.to_string(), b.to_string()));
        linea.push_str(&format!(
            "{a:04}-{me:02}-{d:02} {h:02}:{mi:02},{juego},{minutos},{fps},{bajo},{cpu},{gpu}\n"
        ));
        let _ = File::options()
            .create(true)
            .append(true)
            .open(&self.historial)
            .and_then(|mut f| f.write_all(linea.as_bytes()));
    }

    /// Las últimas 20, en columnas (con `column`, de util-linux).
    fn historial(&self) -> i32 {
        if !comun::con_algo(&self.historial) {
            decir("Todavía no hay partidas\n");
            return 0;
        }
        let texto = leer(&self.historial);
        let lineas: Vec<&str> = texto.lines().collect();
        let mut tabla = vec![lineas[0]];
        tabla.extend(&lineas[1.max(lineas.len().saturating_sub(20))..]);
        let hijo = comun::orden("column")
            .args(["-s,", "-t"])
            .stdin(Stdio::piped())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn();
        let Ok(mut hijo) = hijo else {
            comun::quejarse("vortex-partida: falta column (util-linux)");
            return 127;
        };
        if let Some(mut e) = hijo.stdin.take() {
            let _ = e.write_all((tabla.join("\n") + "\n").as_bytes());
        }
        hijo.wait().ok().and_then(|s| s.code()).unwrap_or(1)
    }
}

fn segundo_de_cambio(ruta: &Path) -> Option<i64> {
    let t = fs::metadata(ruta).and_then(|m| m.modified()).ok()?;
    i64::try_from(t.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()
}

/// Cuándo se prendió la PC (segundos desde 1970); 0 si no se sabe.
fn arranque() -> i64 {
    leer(Path::new("/proc/stat"))
        .lines()
        .find_map(|l| l.strip_prefix("btime ")?.trim().parse().ok())
        .unwrap_or(0)
}

/// El último `clave=valor` del estado (vacío si no está).
fn dato_en(texto: &str, clave: &str) -> String {
    texto
        .split('\n')
        .rev()
        .find_map(|l| l.strip_prefix(clave)?.strip_prefix('='))
        .unwrap_or("")
        .to_string()
}

fn con_dato(texto: &str, clave: &str, valor: &str) -> String {
    let igual = format!("{clave}=");
    let mut r: String = texto
        .split('\n')
        .filter(|l| !l.is_empty() && !l.starts_with(&igual))
        .map(|l| format!("{l}\n"))
        .collect();
    r.push_str(&format!("{igual}{valor}\n"));
    r
}

/// El título, sin comas ni saltos de línea (va a un CSV) y de 40 letras como mucho.
fn nombre_de_juego(titulo: &str) -> String {
    let t: String = titulo
        .chars()
        .map(|c| if matches!(c, ',' | '\n') { ' ' } else { c })
        .filter(|c| *c != '\0')
        .take(40)
        .collect();
    t
}

/// La temperatura en °C del primer sensor que se llame así y se pueda leer.
fn sensor(hwmon: &Path, nombres: &[&str]) -> Option<i64> {
    comun::nombres(hwmon)
        .iter()
        .filter(|n| n.as_encoded_bytes().starts_with(b"hwmon"))
        .map(|n| hwmon.join(n))
        .filter(|h| nombres.contains(&leer(&h.join("name")).as_str()))
        .find_map(|h| leer(&h.join("temp1_input")).trim().parse::<i64>().ok())
        .map(|m| m / 1000)
}

/// Intel: coretemp; AMD: k10temp o zenpower.
fn temp_cpu(hwmon: &Path) -> Option<i64> {
    sensor(hwmon, &["coretemp", "k10temp", "zenpower"])
}

/// NVIDIA con nvidia-smi; AMD con su sensor (amdgpu).
fn temp_gpu(hwmon: &Path) -> Option<i64> {
    let pregunta = ["--query-gpu=temperature.gpu", "--format=csv,noheader,nounits"];
    existe("nvidia-smi")
        .then(|| comun::salida("nvidia-smi", &pregunta))
        .flatten()
        .and_then(|(_, t)| grados(&t))
        .or_else(|| sensor(hwmon, &["amdgpu"]))
}

/// La primera línea de nvidia-smi. Los drivers nuevos (620) dan decimales («84.06»): se corta en el punto.
fn grados(salida: &str) -> Option<i64> {
    let entero = salida.lines().next()?.split('.').next()?;
    let digitos: String = entero.chars().filter(char::is_ascii_digit).collect();
    digitos.parse().ok()
}

fn duracion(seg: i64) -> String {
    let m = seg / 60;
    if m < 60 {
        format!("{m} min")
    } else {
        format!("{} h {} min", m / 60, m % 60)
    }
}

/// `find -newermt @SEGUNDO`
fn cambio_despues(m: &fs::Metadata, segundo: i64) -> bool {
    let desde = UNIX_EPOCH + Duration::from_secs(u64::try_from(segundo).unwrap_or(0));
    m.modified().is_ok_and(|t| t > desde)
}

/// Cuántos clips se guardaron desde ese segundo (los de vortex-clips, en Vídeos/Clips y sus carpetas).
fn clips_desde(carpeta: &Path, inicio: i64) -> usize {
    fn contar(carpeta: &Path, inicio: i64, fondo: u8) -> usize {
        let Ok(d) = fs::read_dir(carpeta) else { return 0 };
        d.flatten()
            .map(|e| {
                let Ok(m) = e.metadata() else { return 0 };
                if m.is_dir() {
                    return if fondo > 1 {
                        contar(&e.path(), inicio, fondo - 1)
                    } else {
                        0
                    };
                }
                let nombre = e.file_name();
                let nombre = nombre.as_encoded_bytes();
                let video = [&b".mp4"[..], b".mkv", b".webm"]
                    .iter()
                    .any(|x| nombre.ends_with(x));
                usize::from(video && m.is_file() && cambio_despues(&m, inicio))
            })
            .sum()
    }
    contar(carpeta, inicio, 2)
}

/// FPS promedio y 1 % bajo del registro de MangoHud de esta partida (columna «fps»). Si hay varios, el más grande:
/// el del rato más largo.
fn fps_de_partida(registros: &Path, inicio: i64) -> Option<(i64, i64)> {
    let (_, ruta) = fs::read_dir(registros)
        .ok()?
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.ends_with(".csv") && !n.contains("summary")
        })
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            cambio_despues(&m, inicio).then(|| (m.len(), e.path()))
        })
        .max()?;
    fps_de(BufReader::new(File::open(ruta).ok()?))
}

fn fps_de(registro: impl BufRead) -> Option<(i64, i64)> {
    let mut v: Vec<f64> = Vec::new();
    let mut datos = false;
    for linea in registro.split(b'\n').map_while(Result::ok) {
        let campo = linea.split(|b| *b == b',').next().unwrap_or_default();
        if datos {
            let n = numero(&String::from_utf8_lossy(campo));
            if n > 0.0 {
                v.push(n);
            }
        } else {
            datos = campo == b"fps";
        }
    }
    if v.len() < 5 {
        return None;
    }
    let promedio = v.iter().sum::<f64>() / v.len() as f64;
    // 1 % bajo: el promedio del 1 % de los peores momentos
    v.sort_by(f64::total_cmp);
    let k = (v.len() / 100).max(1);
    let bajo = v[..k].iter().sum::<f64>() / k as f64;
    Some((promedio as i64, bajo as i64))
}

/// El número con el que empieza un texto, como lo lee awk («120.5 fps» → 120.5; nada → 0).
fn numero(t: &str) -> f64 {
    let t = t.trim_start();
    let fin = t
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_digit() || matches!(c, '.' | '+' | '-' | 'e' | 'E')))
        .map_or(t.len(), |(i, _)| i);
    (1..=fin)
        .rev()
        .find_map(|i| t[..i].parse::<f64>().ok())
        .unwrap_or(0.0)
}

/// 2.7: un juego que se cerró casi al abrir avisa, con un botón que lleva a la explicación. Steam anota el cierre
/// un momento después, así que espera; corre en su propio proceso.
fn juego_que_no_abrio() {
    let espera = var("VORTEX_PARTIDA_ESPERA_STEAM", "5").parse().unwrap_or(5.0);
    std::thread::sleep(Duration::try_from_secs_f64(espera).unwrap_or_default());
    let r = comun::salida_con("vortex-arreglar", &["juego"], Duration::from_secs(120))
        .map(|s| s.1)
        .unwrap_or_default();
    let r: serde_json::Value = serde_json::from_str(&r).unwrap_or_default();
    if r.is_null() || r["estado"] == "bien" {
        return;
    }
    let detalle = r["detalle"].as_str().unwrap_or("");
    let boton = ["-i", "applications-games", "-A", "ver=Ver qué pasó"];
    if avisar(&[&boton[..], &["¿No abrió?", detalle]].concat()) == "ver" {
        let evento = "hl.dsp.event(\"serpantinum:toggle arreglar\")";
        comun::salida("hyprctl", &["dispatch", evento]);
    }
}

/// El resumen con «Ver clips», en su propio proceso.
fn aviso_con_clips(titulo: &str, cuerpo: &str, carpeta: &str) {
    let boton = ["-i", "applications-games", "-A", "clips=Ver clips"];
    if avisar(&[&boton[..], &[titulo, cuerpo]].concat()) == "clips" {
        comun::aparte("xdg-open", &[carpeta]);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_estado() {
        let t = con_dato("inicio=5\ncpu=60\n\njuego=A\n", "cpu", "61");
        assert_eq!(t, "inicio=5\njuego=A\ncpu=61\n");
        assert_eq!(dato_en(&t, "cpu"), "61");
        assert_eq!(dato_en(&t, "gpu"), "");
        assert_eq!(dato_en("juego=a=b", "juego"), "a=b");
    }

    #[test]
    fn grados_de_nvidia() {
        assert_eq!(grados("84.06\n70"), Some(84));
        assert_eq!(grados("55"), Some(55));
        assert_eq!(grados("[N/A]"), None);
        assert_eq!(grados(""), None);
    }

    #[test]
    fn nombres_para_el_csv() {
        assert_eq!(nombre_de_juego("Uno, dos\ntres"), "Uno  dos tres");
        assert_eq!(nombre_de_juego(&"ñ".repeat(50)).chars().count(), 40);
    }

    #[test]
    fn fps_del_registro() {
        let mut t = String::from("os,cpu\nArch,i7\nfps,frametime\n");
        t.push_str(&"120,8.3\n".repeat(99));
        t.push_str("30,33\n0,0\nmal,1\n");
        assert_eq!(fps_de(t.as_bytes()), Some((119, 30)));
        assert_eq!(fps_de("fps\n1\n2\n3\n4\n".as_bytes()), None);
        assert_eq!(fps_de("1\n2\n3\n4\n5\n6\n".as_bytes()), None);
    }

    #[test]
    fn numeros_como_awk() {
        for (t, n) in [
            ("120.5 fps", 120.5),
            (" 7", 7.0),
            ("1e2x", 100.0),
            ("e", 0.0),
            ("", 0.0),
            ("ñ", 0.0),
        ] {
            assert_eq!(numero(t), n, "{t}");
        }
    }

    #[test]
    fn cuanto_jugaste() {
        assert_eq!(duracion(59), "0 min");
        assert_eq!(duracion(3599), "59 min");
        assert_eq!(duracion(3660), "1 h 1 min");
    }
}

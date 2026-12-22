//! vortex-disco (3.0): el aviso de disco casi lleno, con un botón que libera espacio sin tocar tus archivos (lo
//! mismo que «Algo no funciona»), y (4.0) la salud de los discos (SMART).
//!
//! ```text
//! vortex-disco revisar       avisa si hace falta (lo llama vortex-gestor cada 10 min; nunca con un juego)
//! vortex-disco --ver         solo dice qué avisaría
//! vortex-disco salud [--ver] la salud de cada disco (la llama un temporizador de systemd una vez al día)
//! ```
//!
//! Dos niveles, para no molestar con discos grandes medio llenos: casi lleno (menos de 5 GB: aviso que se queda
//! hasta que lo cierres, una vez al día) y se llena (menos de 15 GB y al 85 % o más: aviso normal, una vez a la
//! semana). Nunca borra nada por su cuenta: liberar es de vortex-arreglar.

use crate::comun::{self, avisar, cambio_hace_menos, decir, existe, leer, quejarse, var};
use serde_json::Value;
use std::fs;
use std::time::Duration;

const LLENO_MB: i64 = 5 * 1024;
const LLENANDO_MB: i64 = 15 * 1024;
const LLENANDO_USO: i64 = 85;
const DIA: i64 = 1440;

const ICONO: [&str; 2] = ["-i", "drive-harddisk"];

pub fn principal(args: &[String]) -> i32 {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["revisar", ..] => revisar(),
        ["--ver", ..] => ver(),
        ["salud", resto @ ..] => salud(resto.first() == Some(&"--ver")),
        _ => {
            quejarse("uso: vortex-disco revisar | --ver | salud [--ver]");
            return 2;
        }
    }
    0
}

// ------------------------------------------------------------------------------------- disco casi lleno

/// Lo ocupado (%) y lo libre (MB) del disco donde está tu carpeta.
fn medir() -> Option<(i64, i64)> {
    let ruta = var("VORTEX_DISCO_RUTA", &comun::home().to_string_lossy());
    medida_de(&comun::salida("df", &["-P", "-m", &ruta])?.1)
}

fn medida_de(df: &str) -> Option<(i64, i64)> {
    let c: Vec<&str> = df.lines().nth(1)?.split_whitespace().collect();
    let numero = |t: &str| comun::solo_digitos(t).then(|| t.parse().ok()).flatten();
    Some((numero(&c.get(4)?.replace('%', ""))?, numero(c.get(3)?)?))
}

fn gb(mb: i64) -> String {
    let g = mb as f64 / 1024.0;
    if mb >= 10240 {
        format!("{g:.0} GB")
    } else {
        format!("{g:.1} GB")
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Nivel {
    Lleno,
    Llenando,
}

fn nivel(uso: i64, libre: i64) -> Option<Nivel> {
    if libre < LLENO_MB {
        Some(Nivel::Lleno)
    } else if libre < LLENANDO_MB && uso >= LLENANDO_USO {
        Some(Nivel::Llenando)
    } else {
        None
    }
}

fn texto(n: Nivel, libre: i64) -> String {
    let q = gb(libre);
    match n {
        Nivel::Lleno => format!(
            "Quedan {q}. Con el disco lleno fallan las actualizaciones, los juegos no arrancan y las apps pueden \
             perder lo que guardan."
        ),
        Nivel::Llenando => format!("Quedan {q}. Libera espacio antes de que se llene."),
    }
}

fn ver() {
    let Some((uso, libre)) = medir() else { return };
    decir(&match nivel(uso, libre) {
        Some(n) => format!("{}\n", texto(n, libre)),
        None => format!("Bien: quedan {} ({uso} % usado).\n", gb(libre)),
    });
}

fn revisar() {
    let Some((uso, libre)) = medir() else { return };
    let Some(n) = nivel(uso, libre) else { return };
    // Ya avisó de este nivel hace poco: lleno, en el último día; llenando, en la última semana.
    let (nombre, minutos, titulo, urgencia) = match n {
        Nivel::Lleno => ("lleno", DIA, "El disco está casi lleno", "critical"),
        Nivel::Llenando => ("llenando", 7 * DIA, "El disco se está llenando", "normal"),
    };
    let estado = comun::estado();
    let marca = estado.join(format!("aviso-disco-{nombre}"));
    if cambio_hace_menos(&marca, minutos) || !existe("notify-send") {
        return;
    }
    let _ = fs::create_dir_all(&estado).and_then(|()| fs::write(&marca, ""));
    let mut args = vec!["-a", comun::APP];
    args.extend(ICONO);
    args.extend(["-u", urgencia, "-t", "30000"]);
    args.extend(["-A", "liberar=Liberar espacio", "-A", "no=Ahora no", titulo]);
    let cuerpo = texto(n, libre);
    args.push(&cuerpo);
    let accion = comun::salida_con("notify-send", &args, Duration::from_secs(1800));
    if accion.is_some_and(|(bien, a)| bien && a == "liberar") {
        liberar();
    }
}

fn liberar() {
    let arreglar = var("VORTEX_DISCO_ARREGLAR", "vortex-arreglar");
    // Sin prisa: limpiar un disco lento puede tardar.
    let resultado = comun::salida_con(&arreglar, &["arreglar", "disco"], Duration::from_secs(6 * 3600))
        .filter(|(bien, t)| *bien && !t.is_empty())
        .map(|(_, t)| t + " ")
        .unwrap_or_default();
    let Some((uso, libre)) = medir() else { return };
    let mut cuerpo = format!("{resultado}Ahora quedan {}.", gb(libre));
    // Lo que queda ya es tuyo: Vortex no lo borra por ti.
    if nivel(uso, libre).is_some() {
        cuerpo.push_str(" Lo que ocupa el resto es tuyo (juegos, videos, Descargas): revisa qué ya no usas.");
    }
    avisar(&[&ICONO[..], &["Espacio liberado", &cuerpo]].concat());
}

// ------------------------------------------------------------------------------------- salud (4.0)
// Los discos avisan antes de morirse (SMART): sectores dañados, el desgaste de un SSD, errores de memoria. Se lee
// con smartctl (si el sistema lo deja sin root) y, si no, con udisks, que sí lo deja a tu usuario. Los discos USB
// se saltan (los pendrives fallan seguido y no son «tu disco»).

/// Las parejas `CLAVE="valor"` de una línea de `lsblk -P`.
fn parejas(linea: &str) -> Vec<(String, String)> {
    let mut r = Vec::new();
    let mut resto = linea;
    while let Some((clave, r2)) = resto.split_once("=\"") {
        let mut valor = String::new();
        let mut letras = r2.char_indices().peekable();
        let mut fin = r2.len();
        while let Some((i, c)) = letras.next() {
            match c {
                '"' => {
                    fin = i + 1;
                    break;
                }
                // Lo que bash quitaba dentro de comillas dobles; un «\x20» se queda como está.
                '\\' if letras
                    .peek()
                    .is_some_and(|(_, s)| matches!(s, '"' | '\\' | '$' | '`')) =>
                {
                    valor.extend(letras.next().map(|(_, s)| s));
                }
                _ => valor.push(c),
            }
        }
        r.push((clave.trim().to_lowercase(), valor));
        resto = &r2[fin..];
    }
    r
}

/// Dispositivo y nombre de cada disco interno de verdad.
fn discos_internos(lsblk: &str) -> Vec<(String, String)> {
    let mut r = Vec::new();
    for l in lsblk.lines() {
        let p = parejas(l);
        let de = |c: &str| {
            p.iter()
                .rev()
                .find(|(k, _)| k == c)
                .map_or("", |(_, v)| v.as_str())
        };
        let nombre = de("name");
        if de("type") != "disk"
            || de("tran") == "usb"
            || nombre.starts_with("zram")
            || nombre.starts_with("loop")
        {
            continue;
        }
        let modelo = if de("model").is_empty() {
            nombre
        } else {
            de("model")
        };
        r.push((format!("/dev/{nombre}"), modelo.replace('\t', " ")));
    }
    r
}

#[derive(Debug, PartialEq)]
struct Smart {
    bien: bool,
    malos: i64,
    critico: i64,
    usado: i64,
    reserva: i64,
    reserva_min: i64,
    errores: i64,
}

impl Smart {
    fn simple(bien: bool, malos: i64, critico: i64) -> Self {
        Self {
            bien,
            malos,
            critico,
            usado: 0,
            reserva: 100,
            reserva_min: 0,
            errores: 0,
        }
    }
}

fn entero(v: &Value, fabrica: i64) -> i64 {
    v.as_i64()
        .or_else(|| v.as_u64().map(|_| i64::MAX))
        .or_else(|| v.as_f64().map(|f| f as i64))
        .unwrap_or(fabrica)
}

fn leer_smartctl(dev: &str) -> Option<Smart> {
    let programa = var("VORTEX_DISCO_SMARTCTL", "smartctl");
    let args = ["-j", "-H", "-A", "-n", "standby", dev];
    let (_, t) = comun::salida_con(&programa, &args, Duration::from_secs(60))?;
    smart_de(&serde_json::from_str(&t).ok()?)
}

fn smart_de(j: &Value) -> Option<Smart> {
    let estado = j["smart_status"].as_object()?;
    let malos = j["ata_smart_attributes"]["table"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| matches!(a["id"].as_i64(), Some(5 | 197 | 198)))
        .fold(0_i64, |s, a| s.saturating_add(entero(&a["raw"]["value"], 0)));
    let n = &j["nvme_smart_health_information_log"];
    Some(Smart {
        bien: estado.get("passed") != Some(&Value::Bool(false)),
        malos,
        critico: entero(&n["critical_warning"], 0),
        usado: entero(&n["percentage_used"], 0),
        reserva: entero(&n["available_spare"], 100),
        reserva_min: entero(&n["available_spare_threshold"], 0),
        errores: entero(&n["media_errors"], 0),
    })
}

/// Lo mismo con lo que udisks ya sabe del disco (sin root).
fn leer_udisks(dev: &str) -> Option<Smart> {
    let (_, info) = comun::salida(&var("VORTEX_DISCO_UDISKSCTL", "udisksctl"), &["info", "-b", dev])?;
    let objeto = info.lines().find_map(|l| {
        l.trim_start_matches(' ')
            .strip_prefix("Drive:")?
            .trim_start_matches(' ')
            .strip_prefix('\'')?
            .strip_suffix('\'')
    })?;
    if objeto.is_empty() {
        return None;
    }
    let busctl = var("VORTEX_DISCO_BUSCTL", "busctl");
    let propiedad = |interfaz: &str, nombre: &str| {
        let interfaz = format!("org.freedesktop.UDisks2.{interfaz}");
        let args = [
            "--system",
            "get-property",
            "org.freedesktop.UDisks2",
            objeto,
            &interfaz,
            nombre,
        ];
        comun::salida(&busctl, &args)
            .filter(|(bien, _)| *bien)
            .map(|(_, t)| t)
    };
    if let Some(falla) = propiedad("Drive.Ata", "SmartFailing") {
        let malos = propiedad("Drive.Ata", "SmartNumBadSectors")
            .and_then(|t| t.split_whitespace().nth(1).map(String::from))
            .filter(|t| comun::solo_digitos(t))
            .and_then(|t| t.parse().ok())
            .unwrap_or(0);
        return Some(Smart::simple(falla != "b true", malos, 0));
    }
    // «as 0» = sin avisos; «as 1 "spare"» = hay alguno
    let critico = propiedad("NVMe.Controller", "SmartCriticalWarning")?;
    Some(if critico == "as 0" {
        Smart::simple(true, 0, 0)
    } else {
        Smart::simple(false, 0, 1)
    })
}

/// De los números al veredicto: nada si está bien; si no, si es grave y el motivo en palabras normales.
fn evaluar(s: &Smart) -> Option<(bool, String)> {
    let mut m: Vec<(bool, String)> = Vec::new();
    if !s.bien {
        m.push((true, "el propio disco dice que está fallando".into()));
    }
    if s.critico != 0 {
        m.push((true, "el disco reporta una falla crítica".into()));
    }
    if s.reserva_min > 0 && s.reserva <= s.reserva_min {
        m.push((true, "se le acabó el espacio de repuesto".into()));
    }
    if s.malos > 0 {
        m.push((s.malos >= 100, format!("tiene {} sectores dañados", s.malos)));
    }
    if s.usado >= 100 {
        m.push((true, "ya gastó toda su vida útil".into()));
    } else if s.usado >= 90 {
        m.push((false, format!("ya gastó el {} % de su vida útil", s.usado)));
    }
    if s.errores > 0 {
        m.push((false, format!("registró {} errores de memoria", s.errores)));
    }
    let grave = m.iter().any(|(g, _)| *g);
    let textos: Vec<String> = m.into_iter().map(|(_, t)| t).collect();
    let (ultimo, antes) = textos.split_last()?;
    Some((
        grave,
        if antes.is_empty() {
            ultimo.clone()
        } else {
            format!("{} y {ultimo}", antes.join(", "))
        },
    ))
}

fn avisar_salud(grave: bool, nombre: &str, motivo: &str) {
    let mut letras = motivo.chars();
    let motivo: String = letras
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(letras)
        .collect();
    let (urgencia, titulo, cuerpo) = if grave {
        (
            "critical",
            format!("Tu disco «{nombre}» está fallando"),
            format!(
                "{motivo}. Copia ya tus archivos importantes a otro lado (otro disco, un pendrive o la nube) y \
                 cambia el disco pronto: puede dejar de funcionar de un momento a otro."
            ),
        )
    } else {
        (
            "normal",
            format!("Tu disco «{nombre}» empieza a desgastarse"),
            format!(
                "{motivo}. No es urgente, pero haz una copia de tus archivos importantes y ve pensando en cambiarlo."
            ),
        )
    };
    avisar(&[&ICONO[..], &["-u", urgencia, "-t", "0", &titulo, &cuerpo]].concat());
}

fn salud(ver: bool) {
    // 4.0: con una partida en curso no se lee el disco ni se avisa; el temporizador lo vuelve a intentar mañana.
    if !ver && comun::salida("vortex", &["jugando"]).is_some_and(|s| s.0) {
        return;
    }
    let args = ["-dnPo", "NAME,TYPE,TRAN,MODEL"];
    let lsblk = comun::salida(&var("VORTEX_DISCO_LSBLK", "lsblk"), &args)
        .map(|s| s.1)
        .unwrap_or_default();
    let estado = comun::estado();
    for (dev, nombre) in discos_internos(&lsblk) {
        let Some(datos) = leer_smartctl(&dev).or_else(|| leer_udisks(&dev)) else {
            if ver {
                decir(&format!("{nombre}: este disco no dice su salud.\n"));
            }
            continue;
        };
        let seguro: String = nombre
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '_' | '-') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let marca = estado.join(format!("salud-disco-{seguro}"));
        let Some((grave, motivo)) = evaluar(&datos) else {
            if ver {
                decir(&format!("{nombre}: bien.\n"));
            } else {
                let _ = fs::remove_file(&marca);
            }
            continue;
        };
        let nivel = if grave { "grave" } else { "atencion" };
        if ver {
            decir(&format!("{nombre}: {motivo} ({nivel}).\n"));
            continue;
        }
        // Ya avisó de este disco igual que ahora hace poco: si falla, cada semana; si se desgasta, cada mes.
        let firma = format!("{nivel}|{motivo}");
        let minutos = if grave { 7 * DIA } else { 30 * DIA };
        if (leer(&marca) == firma && cambio_hace_menos(&marca, minutos)) || !existe("notify-send") {
            continue;
        }
        let _ = fs::create_dir_all(&estado).and_then(|()| fs::write(&marca, &firma));
        avisar_salud(grave, &nombre, &motivo);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn niveles_y_tamanos() {
        assert_eq!(nivel(10, 5119), Some(Nivel::Lleno));
        assert_eq!(nivel(85, 15359), Some(Nivel::Llenando));
        assert_eq!((nivel(84, 15359), nivel(99, 15360)), (None, None));
        assert_eq!(
            (gb(3000), gb(10239), gb(10240)),
            ("2.9 GB".into(), "10.0 GB".into(), "10 GB".into())
        );
        assert_eq!(gb(10752), "10 GB"); // 10.5: al par, como printf
    }

    #[test]
    fn lo_que_dice_df() {
        assert_eq!(
            medida_de("S B U D U M\n/dev/x 100 1 3000 97% /\n"),
            Some((97, 3000))
        );
        assert_eq!(medida_de("basura"), None);
        assert_eq!(medida_de("a\n/dev/x 100 1 - 97% /"), None);
    }

    #[test]
    fn discos_de_lsblk() {
        let l = "NAME=\"sda\" TYPE=\"disk\" TRAN=\"sata\" MODEL=\"A \\x22B\\x22 C\"\n\
                 NAME=\"sdb\" TYPE=\"disk\" TRAN=\"usb\" MODEL=\"P\"\n\
                 NAME=\"zram0\" TYPE=\"disk\" TRAN=\"\" MODEL=\"\"\n\
                 NAME=\"sr0\" TYPE=\"rom\" TRAN=\"sata\" MODEL=\"D\"\n\
                 NAME=\"vda\" TYPE=\"disk\" TRAN=\"\" MODEL=\"\"";
        assert_eq!(
            discos_internos(l),
            [
                ("/dev/sda".into(), "A \\x22B\\x22 C".into()),
                ("/dev/vda".into(), "vda".into())
            ]
        );
    }

    #[test]
    fn veredictos() {
        let s = |x: Value| evaluar(&smart_de(&x).unwrap());
        assert_eq!(s(json!({"smart_status": {"passed": true}})), None);
        let t = json!({"smart_status": {"passed": false}, "ata_smart_attributes": {"table": [
            {"id": 5, "raw": {"value": 60}}, {"id": 197, "raw": {"value": 40}}, {"id": 9, "raw": {"value": 9}}]},
            "nvme_smart_health_information_log": {"media_errors": 2}});
        assert_eq!(
            s(t),
            Some((
                true,
                "el propio disco dice que está fallando, tiene 100 sectores dañados y registró 2 errores de memoria"
                    .into()
            ))
        );
        assert_eq!(smart_de(&json!({"smart_status": null})), None);
    }
}

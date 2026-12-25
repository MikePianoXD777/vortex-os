//! «vortex-partida horas»: cuánto se ha jugado cada juego, sumando partidas.csv, en JSON para «Tus juegos».
//!
//! El CSV se lee a prueba de golpes: de cada renglón solo hacen falta la fecha, el juego y los minutos, y el que no
//! los tenga bien (encabezado, renglón a medias por un apagón, basura) se salta sin tirar los demás.

use serde_json::{Value, json};
use std::collections::HashMap;

/// Más que esto en una sola partida no es una partida: es un renglón roto.
const MINUTOS_MAXIMOS: i64 = 30 * 24 * 60;

#[derive(Default)]
struct Juego {
    minutos: i64,
    semana: i64,
    veces: i64,
    ultima: String,
}

/// Días desde 1970-01-01 de una fecha del calendario (algoritmo de Howard Hinnant).
fn dias(a: i64, m: i64, d: i64) -> i64 {
    let a = if m <= 2 { a - 1 } else { a };
    let era = a.div_euclid(400);
    let ya = a - era * 400;
    let dy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + ya * 365 + ya / 4 - ya / 100 + dy - 719_468
}

/// «2026-12-20 18:30» → el número de su día. `None` si no es una fecha así.
fn dia_de(fecha: &str) -> Option<i64> {
    let b = fecha.as_bytes();
    let forma = b.len() == 16
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b' ',
            13 => *c == b':',
            _ => c.is_ascii_digit(),
        });
    if !forma {
        return None;
    }
    let n = |r: std::ops::Range<usize>| fecha[r].parse::<i64>().unwrap_or(-1);
    let (a, m, d) = (n(0..4), n(5..7), n(8..10));
    ((1..=12).contains(&m) && (1..=31).contains(&d) && n(11..13) < 24 && n(14..16) < 60)
        .then(|| dias(a, m, d))
}

/// El total por juego, el más reciente primero. `hoy` es [año, mes, día] en hora local; la semana empieza el lunes.
pub fn sumar(csv: &[u8], hoy: [i32; 3]) -> Value {
    let hoy = dias(hoy[0].into(), hoy[1].into(), hoy[2].into());
    // El 1970-01-01 fue jueves: (día + 3) mod 7 = cuántos días van desde el lunes.
    let lunes = hoy - (hoy + 3).rem_euclid(7);
    let mut juegos: HashMap<String, Juego> = HashMap::new();
    let mut semana = 0;
    for renglon in csv.split(|c| *c == b'\n') {
        // Un apagón puede dejar ceros en medio del archivo.
        let limpio: Vec<u8> = renglon
            .iter()
            .copied()
            .filter(|c| !matches!(c, 0 | b'\r'))
            .collect();
        let texto = String::from_utf8_lossy(&limpio);
        let mut campos = texto.split(',');
        let (Some(fecha), Some(nombre), Some(minutos)) = (campos.next(), campos.next(), campos.next()) else {
            continue;
        };
        let (Some(dia), Ok(minutos)) = (dia_de(fecha), minutos.parse::<i64>()) else {
            continue;
        };
        if !(1..=MINUTOS_MAXIMOS).contains(&minutos) {
            continue;
        }
        let j = juegos.entry(nombre.trim().to_string()).or_default();
        j.minutos += minutos;
        j.veces += 1;
        if fecha > j.ultima.as_str() {
            j.ultima = fecha.to_string();
        }
        if dia >= lunes {
            j.semana += minutos;
            semana += minutos;
        }
    }
    let mut lista: Vec<(String, Juego)> = juegos.into_iter().collect();
    lista.sort_by(|a, b| b.1.ultima.cmp(&a.1.ultima).then_with(|| a.0.cmp(&b.0)));
    let lista: Vec<Value> = lista
        .into_iter()
        .map(|(juego, j)| {
            json!({ "juego": juego, "minutos": j.minutos, "semana": j.semana, "veces": j.veces, "ultima": j.ultima })
        })
        .collect();
    json!({ "juegos": lista, "semana": semana })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_dias() {
        assert_eq!(dias(1970, 1, 1), 0);
        assert_eq!(dias(2000, 3, 1), 11017);
        assert_eq!(dia_de("2026-12-23 10:00"), Some(dias(2026, 12, 23)));
        for mala in [
            "",
            "fecha",
            "2026-13-01 10:00",
            "2026-12-23 24:00",
            "2026-12-23",
            "2026-12-23 10:0ñ",
        ] {
            assert_eq!(dia_de(mala), None, "{mala}");
        }
    }

    #[test]
    fn suma_por_juego_aunque_el_csv_venga_roto() {
        let csv = b"fecha,juego,minutos,fps,fps_1_bajo,cpu_max,gpu_max\n\
            2026-12-13 20:00,Celeste,60,,,,\n\
            2026-12-21 09:00,Celeste,30\r\n\
            \0\0\0\x002026-12-22 18:30,Minecraft 1.21,120,90,60,70,65\n\
            2026-12-22 19:00,Cele\n\
            2026-12-22 19:30,Celeste,abc\n\
            2026-12-22 19:30,Celeste,0\n\
            2026-12-22 19:30,Celeste,-5\n\
            2026-12-22 19:30,Celeste,99999999999\n\
            basura\xff\xfe,,,\n\
            2026-12-20 23:00,,15,,,,\n\
            2026-12-23 08:00,Celeste,1";
        let r = sumar(csv, [2026, 12, 23]);
        let j = r["juegos"].as_array().unwrap();
        assert_eq!(j.len(), 3, "{r}");
        assert_eq!(
            j[0],
            json!({"juego": "Celeste", "minutos": 91, "semana": 31, "veces": 3, "ultima": "2026-12-23 08:00"})
        );
        assert_eq!(j[1]["juego"], "Minecraft 1.21");
        assert_eq!(j[1]["semana"], 120);
        assert_eq!(
            j[2],
            json!({"juego": "", "minutos": 15, "semana": 0, "veces": 1, "ultima": "2026-12-20 23:00"})
        );
        assert_eq!(r["semana"], 151);
        assert_eq!(sumar(b"", [2026, 12, 23]), json!({"juegos": [], "semana": 0}));
    }
}

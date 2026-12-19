//! La semana ISO de un día (año-Wsemana), sin dependencias. La comparten el conteo anónimo de la PC
//! (`conteo.rs`) y su servidor (`servidor/conteo`), para que los dos opinen igual sobre qué semana es.

/// La semana ISO (año-Wsemana) de un día dado en días desde 1970-01-01 (UTC).
pub fn semana_iso(dias: i64) -> String {
    // 1970-01-01 fue jueves. Día de la semana ISO: lunes = 1 … domingo = 7.
    let dia_semana = (dias + 3).rem_euclid(7) + 1;
    // El jueves de esta semana decide el año ISO.
    let jueves = dias - dia_semana + 4;
    let (anio, _, _) = fecha(jueves);
    let primero = dias_desde_epoca(anio, 1, 1);
    let semana = (jueves - primero) / 7 + 1;
    format!("{anio}-W{semana:02}")
}

/// Días desde 1970-01-01 → (año, mes, día). Algoritmo de Howard Hinnant.
pub fn fecha(dias: i64) -> (i64, i64, i64) {
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

pub fn dias_desde_epoca(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

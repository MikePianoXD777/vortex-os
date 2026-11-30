//! «Tu 2026» (Wrapped): lo que escuchaste en el año, de la tabla `escuchas` (las mismas de «Tu resumen»; solo
//! cuentan escuchas de verdad). Por aparato: no se suma la PC con el cel.
//!
//! [`calcular`] es una función pura sobre las escuchas; [`wrapped`] la une con la biblioteca.
//! [`disponible`] y [`debe_salir`] dicen cuándo sale (del 1 de diciembre al 31 de enero, con 60 min o más).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::biblioteca::{Biblioteca, ErrorBiblioteca, Escucha, redondear};
use crate::fecha;
use crate::vista::artista_principal;

/// Minutos mínimos escuchados en el año para que salga «Tu año».
pub const MINUTOS_MINIMOS: i64 = 60;
/// Cuántas canciones trae el top (alcanza para «Tocar tu top»: 50).
pub const TOP_CANCIONES: usize = 50;
/// Cuántos artistas trae el top.
pub const TOP_ARTISTAS: usize = 10;

/// Una canción del top.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopCancion {
    pub titulo: String,
    pub artista: String,
    /// La ruta de una de sus escuchas (para la portada y para tocarla).
    pub ruta: String,
    pub veces: i64,
    pub minutos: i64,
}

/// Un artista del top (por su artista principal).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopArtista {
    pub artista: String,
    pub minutos: i64,
    pub veces: i64,
}

/// Todo «Tu año».
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Wrapped {
    pub anio: i32,
    /// Minutos escuchados en el año.
    pub minutos: i64,
    /// Días distintos con música.
    pub dias: i64,
    /// Cuántas escuchas (veces que sonó algo).
    pub escuchas: i64,
    /// Cuántas canciones distintas.
    pub distintas: i64,
    pub top_canciones: Vec<TopCancion>,
    pub top_artistas: Vec<TopArtista>,
    /// El mes (1–12) con más música; 0 si no hubo.
    pub mes_top: i64,
    /// Minutos de ese mes.
    pub mes_top_minutos: i64,
    /// Minutos por mes (enero = índice 0).
    pub minutos_por_mes: [i64; 12],
    /// La hora del día (0–23) en que más escuchas; -1 si no hubo.
    pub hora_top: i64,
    /// Más de la mitad de tu música fue de 20 a 5 h.
    pub nocturno: bool,
}

/// Desde el 1 de enero del año hasta el 1 de enero del siguiente (a la medianoche de aquí).
pub fn limites(anio: i32) -> (f64, f64) {
    (
        fecha::marca_local(anio, 1, 1, 0, 0),
        fecha::marca_local(anio + 1, 1, 1, 0, 0),
    )
}

fn clave(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Las cuentas de un año sobre estas escuchas (las de otros años se ignoran).
pub fn calcular(escuchas: &[Escucha], anio: i32) -> Wrapped {
    #[derive(Default)]
    struct Cuenta {
        titulo: String,
        artista: String,
        ruta: String,
        veces: i64,
        segundos: f64,
    }
    let (desde, hasta) = limites(anio);
    let mut canciones: HashMap<String, Cuenta> = HashMap::new();
    let mut orden_c: Vec<String> = Vec::new();
    let mut artistas: HashMap<String, Cuenta> = HashMap::new();
    let mut orden_a: Vec<String> = Vec::new();
    let mut dias = HashSet::new();
    let mut por_mes = [0.0f64; 12];
    let mut por_hora = [0.0f64; 24];
    let mut total = 0.0;
    let mut n = 0i64;
    for e in escuchas.iter().filter(|e| e.cuando >= desde && e.cuando < hasta) {
        let seg = e.segundos.max(0.0);
        let l = fecha::local(e.cuando);
        n += 1;
        total += seg;
        dias.insert((l.mes, l.dia));
        por_mes[(l.mes as usize).clamp(1, 12) - 1] += seg;
        por_hora[(l.hora as usize).min(23)] += seg;
        let principal = artista_principal(&e.artista);
        let k = format!("{}\u{0}{}", clave(&e.titulo), clave(&principal));
        let c = canciones.entry(k.clone()).or_insert_with(|| {
            orden_c.push(k);
            Cuenta {
                titulo: e.titulo.clone(),
                artista: if principal.is_empty() {
                    e.artista.clone()
                } else {
                    principal.clone()
                },
                ruta: e.ruta.clone(),
                ..Cuenta::default()
            }
        });
        c.veces += 1;
        c.segundos += seg;
        if !principal.is_empty() {
            let ka = clave(&principal);
            let a = artistas.entry(ka.clone()).or_insert_with(|| {
                orden_a.push(ka);
                Cuenta {
                    artista: principal.clone(),
                    ..Cuenta::default()
                }
            });
            a.veces += 1;
            a.segundos += seg;
        }
    }
    // (veces, segundos) de más a menos; estable en orden de aparición
    let mut top_c: Vec<Cuenta> = orden_c.iter().filter_map(|k| canciones.remove(k)).collect();
    top_c.sort_by(|a, b| b.veces.cmp(&a.veces).then(b.segundos.total_cmp(&a.segundos)));
    let distintas = top_c.len() as i64;
    let mut top_a: Vec<Cuenta> = orden_a.iter().filter_map(|k| artistas.remove(k)).collect();
    top_a.sort_by(|a, b| b.segundos.total_cmp(&a.segundos).then(b.veces.cmp(&a.veces)));

    let mut mes_top = 0usize;
    let mut hora_top = -1i64;
    let mut mejor_mes = 0.0;
    for (m, s) in por_mes.iter().enumerate() {
        if *s > mejor_mes {
            mejor_mes = *s;
            mes_top = m + 1;
        }
    }
    let mut mejor_hora = 0.0;
    for (h, s) in por_hora.iter().enumerate() {
        if *s > mejor_hora {
            mejor_hora = *s;
            hora_top = h as i64;
        }
    }
    let de_noche: f64 = (0..24).filter(|h| *h >= 20 || *h < 5).map(|h| por_hora[h]).sum();
    let mut minutos_por_mes = [0i64; 12];
    for (m, s) in por_mes.iter().enumerate() {
        minutos_por_mes[m] = redondear(*s / 60.0);
    }
    Wrapped {
        anio,
        minutos: redondear(total / 60.0),
        dias: dias.len() as i64,
        escuchas: n,
        distintas,
        top_canciones: top_c
            .into_iter()
            .take(TOP_CANCIONES)
            .map(|c| TopCancion {
                titulo: c.titulo,
                artista: c.artista,
                ruta: c.ruta,
                veces: c.veces,
                minutos: redondear(c.segundos / 60.0),
            })
            .collect(),
        top_artistas: top_a
            .into_iter()
            .take(TOP_ARTISTAS)
            .map(|a| TopArtista {
                artista: a.artista,
                minutos: redondear(a.segundos / 60.0),
                veces: a.veces,
            })
            .collect(),
        mes_top: mes_top as i64,
        mes_top_minutos: if mes_top > 0 {
            minutos_por_mes[mes_top - 1]
        } else {
            0
        },
        minutos_por_mes,
        hora_top,
        nocturno: total > 0.0 && de_noche * 2.0 > total,
    }
}

/// «Tu año» de la biblioteca (la tabla `escuchas`).
pub fn wrapped(bib: &Biblioteca, anio: i32) -> Result<Wrapped, ErrorBiblioteca> {
    let (desde, hasta) = limites(anio);
    Ok(calcular(&bib.escuchas_entre(desde, hasta)?, anio))
}

/// El año del que toca mostrar «Tu año» en ese momento: en diciembre, el actual; en enero, el anterior;
/// el resto del año, ninguno.
pub fn disponible(ahora: f64) -> Option<i32> {
    let l = fecha::local(ahora);
    match l.mes {
        12 => Some(l.anio),
        1 => Some(l.anio - 1),
        _ => None,
    }
}

/// Si hay que mostrarlo ahora: es temporada y escuchaste 60 minutos o más ese año. Da el año.
pub fn debe_salir(bib: &Biblioteca, ahora: f64) -> Result<Option<i32>, ErrorBiblioteca> {
    let Some(anio) = disponible(ahora) else {
        return Ok(None);
    };
    let (desde, hasta) = limites(anio);
    let segundos: f64 = bib
        .escuchas_entre(desde, hasta)?
        .iter()
        .map(|e| e.segundos.max(0.0))
        .sum();
    Ok((segundos / 60.0 >= MINUTOS_MINIMOS as f64).then_some(anio))
}

/// «Tu top 2026»: crea (o vacía y vuelve a llenar) la playlist con tus canciones más escuchadas del año que
/// siguen en tu biblioteca (hasta 50). Devuelve su id. `Ok(None)` si ninguna sigue en tu biblioteca.
pub fn crear_top(bib: &Biblioteca, w: &Wrapped) -> Result<Option<i64>, ErrorBiblioteca> {
    let nombre = format!("Tu top {}", w.anio);
    let rutas: Vec<String> = w
        .top_canciones
        .iter()
        .filter(|c| bib.cancion(&c.ruta).ok().flatten().is_some())
        .map(|c| c.ruta.clone())
        .take(50)
        .collect();
    if rutas.is_empty() {
        return Ok(None);
    }
    let pid = match bib
        .playlists()?
        .into_iter()
        .find(|p| p.nombre == nombre && p.nube.is_empty() && p.url.is_empty())
    {
        Some(p) => {
            for c in bib.canciones_de_playlist(p.id)? {
                bib.quitar_de_playlist(p.id, &c.ruta)?;
            }
            p.id
        }
        None => bib.crear_playlist(&nombre, "")?,
    };
    for r in &rutas {
        bib.agregar_a_playlist(pid, r)?;
    }
    Ok(Some(pid))
}

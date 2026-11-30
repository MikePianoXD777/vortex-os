//! «Recientes» de Inicio: los últimos contextos que tocaste (una playlist, un artista, un álbum, tu mezcla…).
//!
//! Hasta 20, el más nuevo primero y sin repetidos (la misma `tipo` + `id` sube arriba). Se guardan en
//! `ajustes.json` (clave `recientes`), el mismo almacén de ajustes de la app.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::biblioteca::{Biblioteca, ErrorBiblioteca};

/// La clave de `ajustes.json`.
pub const CLAVE: &str = "recientes";
/// Cuántos se guardan.
pub const MAXIMO: usize = 20;
/// Los tipos que existen.
pub const TIPOS: [&str; 7] = [
    "playlist", "artista", "album", "mezcla", "radio", "cancion", "megusta",
];

/// Un contexto tocado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reciente {
    pub tipo: String,
    pub id: String,
    pub nombre: String,
    #[serde(default)]
    pub portada: String,
    /// Segundos desde 1970.
    #[serde(default)]
    pub cuando: f64,
}

/// Pone `nuevo` arriba de la lista: quita el que tenga el mismo `tipo` + `id`, y recorta a `MAXIMO`.
pub fn anotar_en_lista(lista: &mut Vec<Reciente>, nuevo: Reciente) {
    lista.retain(|r| !(r.tipo == nuevo.tipo && r.id == nuevo.id));
    lista.insert(0, nuevo);
    lista.truncate(MAXIMO);
}

/// Lee la lista de un `ajustes.json` (lo que no se entienda se salta).
pub fn de_ajustes(valor: Option<&Value>) -> Vec<Reciente> {
    let mut v: Vec<Reciente> = valor
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| serde_json::from_value::<Reciente>(x.clone()).ok())
        .filter(|r| !r.tipo.is_empty() && !r.id.is_empty())
        .collect();
    v.truncate(MAXIMO);
    v
}

/// Los recientes guardados en esa carpeta de configuración, el más nuevo primero.
pub fn leer_en(dir: &Path) -> Vec<Reciente> {
    de_ajustes(Biblioteca::ajustes_en(dir).valor(CLAVE))
}

/// Los recientes de la carpeta de configuración de siempre.
pub fn leer() -> Vec<Reciente> {
    leer_en(&crate::rutas::config())
}

/// Anota que tocaste este contexto (al empezar a tocar desde él) en la carpeta dada. `cuando` = ahora si es 0.
pub fn anotar_en(
    dir: &Path,
    tipo: &str,
    id: &str,
    nombre: &str,
    portada: &str,
    cuando: f64,
) -> Result<Vec<Reciente>, ErrorBiblioteca> {
    let mut lista = leer_en(dir);
    anotar_en_lista(
        &mut lista,
        Reciente {
            tipo: tipo.to_string(),
            id: id.to_string(),
            nombre: nombre.to_string(),
            portada: portada.to_string(),
            cuando: if cuando > 0.0 {
                cuando
            } else {
                crate::fecha::ahora()
            },
        },
    );
    Biblioteca::guardar_ajuste_en(dir, CLAVE, serde_json::to_value(&lista)?)?;
    Ok(lista)
}

/// `anotar_en` en la carpeta de siempre.
pub fn anotar(tipo: &str, id: &str, nombre: &str, portada: &str) -> Result<Vec<Reciente>, ErrorBiblioteca> {
    anotar_en(&crate::rutas::config(), tipo, id, nombre, portada, 0.0)
}

/// Quita uno (por ejemplo, la playlist ya no existe).
pub fn quitar_en(dir: &Path, tipo: &str, id: &str) -> Result<(), ErrorBiblioteca> {
    let mut lista = leer_en(dir);
    let antes = lista.len();
    lista.retain(|r| !(r.tipo == tipo && r.id == id));
    if lista.len() != antes {
        Biblioteca::guardar_ajuste_en(dir, CLAVE, serde_json::to_value(&lista)?)?;
    }
    Ok(())
}

/// Los primeros `n` como JSON para QML (`{tipo, id, nombre, portada, cuando}`).
pub fn como_json(lista: &[Reciente], n: usize) -> Value {
    serde_json::to_value(&lista[..n.min(lista.len())]).unwrap_or_default()
}

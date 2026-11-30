//! «Tu biblioteca» tipo Spotify: tu música agrupada por artista y por álbum, con los 4 órdenes (Recientes ·
//! Agregadas recientemente · A-Z · Más escuchadas), el filtro «Bajadas» (las de YouTube) y la búsqueda.
//!
//! La lógica es pura (recibe las canciones y las escuchas); [`Biblioteca::artistas`], [`Biblioteca::albumes`] y
//! [`Biblioteca::canciones_vista`] la juntan con la base de datos.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::biblioteca::{Biblioteca, Cancion, ErrorBiblioteca, VecesEscuchada, id_de};
use crate::letras;

/// Cómo se ordena la biblioteca.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OrdenVista {
    /// Lo último que tocaste o agregaste.
    #[default]
    Recientes,
    /// Lo último que agregaste (el archivo entró a la biblioteca).
    Agregadas,
    /// De la A a la Z.
    AZ,
    /// Lo que más has escuchado.
    MasEscuchadas,
}

impl OrdenVista {
    /// «recientes», «agregadas», «az» o «escuchadas» (cualquier otra cosa: recientes).
    pub fn desde_str(t: &str) -> Self {
        match t {
            "agregadas" => Self::Agregadas,
            "az" | "a-z" => Self::AZ,
            "escuchadas" | "mas_escuchadas" => Self::MasEscuchadas,
            _ => Self::Recientes,
        }
    }
    pub fn como_str(self) -> &'static str {
        match self {
            Self::Recientes => "recientes",
            Self::Agregadas => "agregadas",
            Self::AZ => "az",
            Self::MasEscuchadas => "escuchadas",
        }
    }
}

/// Un artista de tu biblioteca (por su artista principal).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrupoArtista {
    pub nombre: String,
    pub canciones: usize,
    pub albumes: usize,
    pub escuchas: i64,
    /// La última vez que tocaste algo suyo (0 = nunca).
    pub ultima: f64,
    /// Cuándo agregaste lo más nuevo suyo.
    pub agregada: f64,
    /// La ruta de una canción con portada (para dibujarla); vacía si ninguna tiene.
    pub portada_de: String,
}

/// Un álbum de tu biblioteca.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrupoAlbum {
    pub album: String,
    /// El artista principal del álbum (el más común entre sus canciones).
    pub artista: String,
    pub canciones: usize,
    pub duracion: f64,
    pub escuchas: i64,
    pub ultima: f64,
    pub agregada: f64,
    pub portada_de: String,
}

/// El artista principal: sin «feat.», «ft.», «featuring», «&», «x», «;» ni «, » (y sin «- Topic» ni «VEVO»).
pub fn artista_principal(artista: &str) -> String {
    let mut fin = artista.len();
    let bajo = artista.to_lowercase();
    // los separadores se buscan en minúsculas; to_lowercase puede cambiar el largo en casos raros: se descarta
    if bajo.len() == artista.len() {
        for sep in [
            ",",
            ";",
            " & ",
            " y ",
            " and ",
            " x ",
            " feat.",
            " feat ",
            " ft.",
            " ft ",
            " featuring ",
            " con ",
            " with ",
            " (feat",
            " [feat",
            " (ft",
            " [ft",
        ] {
            if let Some(p) = bajo.find(sep) {
                fin = fin.min(p);
            }
        }
    }
    let primero = artista[..fin].trim();
    let limpio = letras::limpiar_artista(primero);
    if limpio.is_empty() {
        primero.to_string()
    } else {
        limpio
    }
}

/// La clave para agrupar: sin mayúsculas ni espacios de más.
fn clave(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Si la canción es de YouTube Music: la bajaste tú (tiene su id de 11 caracteres en el nombre).
pub fn es_bajada(c: &Cancion) -> bool {
    c.origen == "youtube" || !id_de(&c.ruta).is_empty()
}

/// Cuándo fue lo último que hiciste con ella (escucharla o agregarla), para «Recientes».
fn actividad(c: &Cancion, esc: &HashMap<String, VecesEscuchada>) -> f64 {
    esc.get(&c.ruta).map_or(0.0, |e| e.ultima).max(c.agregada)
}

/// Filtra y ordena las canciones (para la lista plana de «Tu biblioteca»).
pub fn ordenar_canciones(
    canciones: Vec<Cancion>,
    orden: OrdenVista,
    solo_bajadas: bool,
    esc: &HashMap<String, VecesEscuchada>,
) -> Vec<Cancion> {
    let mut v: Vec<Cancion> = canciones
        .into_iter()
        .filter(|c| !solo_bajadas || es_bajada(c))
        .collect();
    match orden {
        OrdenVista::Recientes => v.sort_by(|a, b| actividad(b, esc).total_cmp(&actividad(a, esc))),
        OrdenVista::Agregadas => v.sort_by(|a, b| b.agregada.total_cmp(&a.agregada)),
        OrdenVista::AZ => v.sort_by_key(|c| (clave(&c.titulo), clave(&c.artista))),
        OrdenVista::MasEscuchadas => v.sort_by(|a, b| {
            let (x, y) = (
                esc.get(&a.ruta).map_or(0, |e| e.veces),
                esc.get(&b.ruta).map_or(0, |e| e.veces),
            );
            y.cmp(&x).then_with(|| clave(&a.titulo).cmp(&clave(&b.titulo)))
        }),
    }
    v
}

/// Agrupa por artista principal.
pub fn agrupar_artistas(
    canciones: &[Cancion],
    orden: OrdenVista,
    solo_bajadas: bool,
    esc: &HashMap<String, VecesEscuchada>,
) -> Vec<GrupoArtista> {
    struct Acum {
        nombres: HashMap<String, usize>,
        g: GrupoArtista,
        albumes: std::collections::HashSet<String>,
    }
    let mut mapa: HashMap<String, Acum> = HashMap::new();
    let mut orden_de_aparicion = Vec::new();
    for c in canciones.iter().filter(|c| !solo_bajadas || es_bajada(c)) {
        let nombre = artista_principal(&c.artista);
        let k = clave(&nombre);
        let e = mapa.entry(k.clone()).or_insert_with(|| {
            orden_de_aparicion.push(k.clone());
            Acum {
                nombres: HashMap::new(),
                g: GrupoArtista {
                    nombre: String::new(),
                    canciones: 0,
                    albumes: 0,
                    escuchas: 0,
                    ultima: 0.0,
                    agregada: 0.0,
                    portada_de: String::new(),
                },
                albumes: Default::default(),
            }
        });
        *e.nombres.entry(nombre).or_default() += 1;
        e.g.canciones += 1;
        if !c.album.trim().is_empty() {
            e.albumes.insert(clave(&c.album));
        }
        if let Some(x) = esc.get(&c.ruta) {
            e.g.escuchas += x.veces;
            e.g.ultima = e.g.ultima.max(x.ultima);
        }
        e.g.agregada = e.g.agregada.max(c.agregada);
        if e.g.portada_de.is_empty() && c.portada {
            e.g.portada_de = c.ruta.clone();
        }
    }
    let mut v: Vec<GrupoArtista> = orden_de_aparicion
        .into_iter()
        .filter_map(|k| mapa.remove(&k))
        .map(|mut a| {
            // el nombre que más se repite (y, si empatan, el que tenga más mayúsculas bien puestas: el primero)
            let mut nombres: Vec<_> = a.nombres.into_iter().collect();
            nombres.sort_by(|x, y| y.1.cmp(&x.1).then_with(|| x.0.cmp(&y.0)));
            a.g.nombre = nombres.into_iter().next().map(|n| n.0).unwrap_or_default();
            if a.g.nombre.is_empty() {
                a.g.nombre = "Artista desconocido".into();
            }
            a.g.albumes = a.albumes.len();
            a.g
        })
        .collect();
    match orden {
        OrdenVista::Recientes => {
            v.sort_by(|a, b| b.ultima.max(b.agregada).total_cmp(&a.ultima.max(a.agregada)))
        }
        OrdenVista::Agregadas => v.sort_by(|a, b| b.agregada.total_cmp(&a.agregada)),
        OrdenVista::AZ => v.sort_by_key(|a| clave(&a.nombre)),
        OrdenVista::MasEscuchadas => v.sort_by(|a, b| {
            b.escuchas
                .cmp(&a.escuchas)
                .then_with(|| clave(&a.nombre).cmp(&clave(&b.nombre)))
        }),
    }
    v
}

/// Agrupa por álbum (las canciones sin álbum no entran).
pub fn agrupar_albumes(
    canciones: &[Cancion],
    orden: OrdenVista,
    solo_bajadas: bool,
    esc: &HashMap<String, VecesEscuchada>,
) -> Vec<GrupoAlbum> {
    struct Acum {
        nombre: String,
        artistas: HashMap<String, usize>,
        g: GrupoAlbum,
    }
    let mut mapa: HashMap<String, Acum> = HashMap::new();
    let mut orden_de_aparicion = Vec::new();
    for c in canciones.iter().filter(|c| !solo_bajadas || es_bajada(c)) {
        let album = c.album.split_whitespace().collect::<Vec<_>>().join(" ");
        if album.is_empty() {
            continue;
        }
        let principal = artista_principal(&c.artista);
        // el mismo nombre de álbum de dos artistas distintos son álbumes distintos
        let k = format!("{}\u{0}{}", clave(&album), clave(&principal));
        let e = mapa.entry(k.clone()).or_insert_with(|| {
            orden_de_aparicion.push(k.clone());
            Acum {
                nombre: album.clone(),
                artistas: HashMap::new(),
                g: GrupoAlbum {
                    album: album.clone(),
                    artista: String::new(),
                    canciones: 0,
                    duracion: 0.0,
                    escuchas: 0,
                    ultima: 0.0,
                    agregada: 0.0,
                    portada_de: String::new(),
                },
            }
        });
        let _ = &e.nombre;
        *e.artistas.entry(principal).or_default() += 1;
        e.g.canciones += 1;
        e.g.duracion += c.duracion;
        if let Some(x) = esc.get(&c.ruta) {
            e.g.escuchas += x.veces;
            e.g.ultima = e.g.ultima.max(x.ultima);
        }
        e.g.agregada = e.g.agregada.max(c.agregada);
        if e.g.portada_de.is_empty() && c.portada {
            e.g.portada_de = c.ruta.clone();
        }
    }
    let mut v: Vec<GrupoAlbum> = orden_de_aparicion
        .into_iter()
        .filter_map(|k| mapa.remove(&k))
        .map(|mut a| {
            let mut artistas: Vec<_> = a.artistas.into_iter().collect();
            artistas.sort_by(|x, y| y.1.cmp(&x.1).then_with(|| x.0.cmp(&y.0)));
            a.g.artista = artistas.into_iter().next().map(|n| n.0).unwrap_or_default();
            a.g
        })
        .collect();
    match orden {
        OrdenVista::Recientes => {
            v.sort_by(|a, b| b.ultima.max(b.agregada).total_cmp(&a.ultima.max(a.agregada)))
        }
        OrdenVista::Agregadas => v.sort_by(|a, b| b.agregada.total_cmp(&a.agregada)),
        OrdenVista::AZ => v.sort_by_key(|a| (clave(&a.album), clave(&a.artista))),
        OrdenVista::MasEscuchadas => v.sort_by(|a, b| {
            b.escuchas
                .cmp(&a.escuchas)
                .then_with(|| clave(&a.album).cmp(&clave(&b.album)))
        }),
    }
    v
}

/// Las canciones de un artista principal (en el orden de álbum y pista), para su página.
pub fn canciones_del_artista(canciones: &[Cancion], artista: &str) -> Vec<Cancion> {
    let k = clave(&artista_principal(artista));
    let mut v: Vec<Cancion> = canciones
        .iter()
        .filter(|c| clave(&artista_principal(&c.artista)) == k)
        .cloned()
        .collect();
    v.sort_by_key(|c| (clave(&c.album), c.pista, clave(&c.titulo)));
    v
}

/// Las canciones de un álbum (de ese artista principal; `artista` vacío = de cualquiera), por número de pista.
pub fn canciones_del_album(canciones: &[Cancion], album: &str, artista: &str) -> Vec<Cancion> {
    let ka = clave(album);
    let kr = clave(&artista_principal(artista));
    let mut v: Vec<Cancion> = canciones
        .iter()
        .filter(|c| {
            clave(&c.album) == ka && (artista.is_empty() || clave(&artista_principal(&c.artista)) == kr)
        })
        .cloned()
        .collect();
    v.sort_by_key(|c| (c.pista, clave(&c.titulo)));
    v
}

fn coincide(texto: &str, q: &str) -> bool {
    q.is_empty() || clave(texto).contains(q)
}

impl Biblioteca {
    /// Tus artistas, ordenados; `buscar` filtra por nombre.
    pub fn artistas(
        &self,
        orden: OrdenVista,
        solo_bajadas: bool,
        buscar: &str,
    ) -> Result<Vec<GrupoArtista>, ErrorBiblioteca> {
        let canciones = self.canciones("", crate::biblioteca::Orden::Agregada)?;
        let esc = self.escuchas_por_ruta()?;
        let q = clave(buscar);
        Ok(agrupar_artistas(&canciones, orden, solo_bajadas, &esc)
            .into_iter()
            .filter(|a| coincide(&a.nombre, &q))
            .collect())
    }

    /// Tus álbumes, ordenados; `buscar` filtra por álbum o artista.
    pub fn albumes(
        &self,
        orden: OrdenVista,
        solo_bajadas: bool,
        buscar: &str,
    ) -> Result<Vec<GrupoAlbum>, ErrorBiblioteca> {
        let canciones = self.canciones("", crate::biblioteca::Orden::Agregada)?;
        let esc = self.escuchas_por_ruta()?;
        let q = clave(buscar);
        Ok(agrupar_albumes(&canciones, orden, solo_bajadas, &esc)
            .into_iter()
            .filter(|a| coincide(&a.album, &q) || coincide(&a.artista, &q))
            .collect())
    }

    /// Tus canciones con el orden y el filtro de «Tu biblioteca».
    pub fn canciones_vista(
        &self,
        orden: OrdenVista,
        solo_bajadas: bool,
        buscar: &str,
    ) -> Result<Vec<Cancion>, ErrorBiblioteca> {
        let canciones = self.canciones(buscar, crate::biblioteca::Orden::Agregada)?;
        let esc = self.escuchas_por_ruta()?;
        Ok(ordenar_canciones(canciones, orden, solo_bajadas, &esc))
    }

    /// Lo tuyo de un artista (su página).
    pub fn canciones_de_artista(&self, artista: &str) -> Result<Vec<Cancion>, ErrorBiblioteca> {
        Ok(canciones_del_artista(
            &self.canciones("", crate::biblioteca::Orden::Agregada)?,
            artista,
        ))
    }

    /// Lo tuyo de un álbum (su página).
    pub fn canciones_de_album(&self, album: &str, artista: &str) -> Result<Vec<Cancion>, ErrorBiblioteca> {
        Ok(canciones_del_album(
            &self.canciones("", crate::biblioteca::Orden::Agregada)?,
            album,
            artista,
        ))
    }
}

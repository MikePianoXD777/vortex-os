//! Las páginas de artista y de álbum (YouTube Music `browse`, más lo tuyo de ese artista o álbum), el aleatorio
//! inteligente (pedir las recomendadas y bajar la que suena) y el `pedir` de YouTube Music que las pruebas
//! cambian por uno de mentira (`VORTEX_PLAYER_CATALOGO_FALSO=<carpeta con ytm_artista.json y ytm_album.json>`).
//!
//! Las llamadas de red van en hilos (`lanzar`) y vuelven al hilo de la interfaz con una «vuelta»: si abres otra
//! página mientras carga, la respuesta vieja se descarta.

use crate::motor::{con_rep, leer};
use crate::puente::qobject::Puente;
use crate::puente::{cancion_valor, lanzar, numero, semilla, texto, titulo_y, variante};
use core::pin::Pin;
use cxx_qt::Threading;
use cxx_qt_lib::QString;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use vortex_player::biblioteca::{Cancion, Orden};
use vortex_player::catalogo::{self, ErrorCatalogo, PaginaAlbum, PaginaArtista};
use vortex_player::descargas::{self, Fallo};
use vortex_player::reproductor::{ModoAleatorio, es_recomendada, recomendada_de, recomendadas_de_youtube};
use vortex_player::{fecha, rutas};

const SIN_CONEXION: &str = "Sin conexión: solo se ve lo que tienes en tu biblioteca";

fn env_activa(nombre: &str) -> bool {
    std::env::var_os(nombre).is_some_and(|v| !v.is_empty())
}

/// La carpeta con las respuestas guardadas de YouTube Music (solo para las pruebas).
fn catalogo_falso() -> Option<PathBuf> {
    std::env::var_os("VORTEX_PLAYER_CATALOGO_FALSO")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Seis canciones «recomendadas» de mentira (las pruebas del aleatorio inteligente).
fn radio_falsa() -> Value {
    let items: Vec<Value> = (1..=6)
        .map(|n| {
            json!({"playlistPanelVideoRenderer": {
                "videoId": format!("rec{n:08}"),
                "title": {"runs": [{"text": format!("Recomendada {n}")}]},
                "longBylineText": {"runs": [{"text": "Artista Nuevo • Disco Nuevo • 2024"}]},
                "lengthText": {"runs": [{"text": "3:10"}]},
                "thumbnail": {"thumbnails": [{"url": format!("https://i.ytimg.com/vi/rec{n:08}/mqdefault.jpg")}]},
            }})
        })
        .collect();
    json!({"contents": items})
}

/// El `pedir` de YouTube Music: el de verdad, o (en pruebas) las respuestas guardadas.
pub fn pedir_ytm(url: &str, cuerpo: &Value) -> Result<Value, Fallo> {
    let Some(dir) = catalogo_falso() else {
        return descargas::pedir_json(url, cuerpo);
    };
    if url.contains("/next") {
        return Ok(radio_falsa());
    }
    let id = cuerpo["browseId"].as_str().unwrap_or("");
    let archivo = if id.starts_with("UC") {
        "ytm_artista.json"
    } else if id.starts_with("MPREb") {
        "ytm_album.json"
    } else {
        return Err(Fallo::Rara);
    };
    std::fs::read_to_string(dir.join(archivo))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or(Fallo::Rara)
}

/// Las recomendadas de mentira de las pruebas (en vez de ir a YouTube Music).
fn recomendadas_falsas() -> Vec<Value> {
    descargas::leer_radio(&radio_falsa())
        .iter()
        .map(recomendada_de)
        .collect()
}

fn texto_a_sin_red(e: &ErrorCatalogo) -> &'static str {
    match e {
        ErrorCatalogo::SinConexion(_) => SIN_CONEXION,
        ErrorCatalogo::NoExiste => "No lo encontré en YouTube Music",
    }
}

fn vacio(v: &Value) -> bool {
    v.as_object().is_none_or(serde_json::Map::is_empty)
}

impl Puente {
    // --- lo tuyo ---------------------------------------------------------------------------------------------

    /// Si hay internet para pedir cosas (en pruebas, solo con el catálogo de mentira).
    fn hay_red_catalogo(&self) -> bool {
        catalogo_falso().is_some() || !self.es().sin_red
    }

    fn claves_biblioteca(&self) -> HashSet<String> {
        self.bib()
            .canciones("", Orden::Agregada)
            .unwrap_or_default()
            .iter()
            .map(|c| descargas::clave(&c.titulo, &c.artista))
            .collect()
    }

    /// De YouTube Music, con su estado: «biblioteca» si ya la tienes (por id o por título limpio), «bajando».
    fn estado_catalogo(&self, lista: &[Value], artista: &str) -> Vec<Value> {
        let claves = self.claves_biblioteca();
        self.con_estado(lista)
            .into_iter()
            .map(|mut c| {
                if c["estado"] != "biblioteca" {
                    let a = texto(&c, "artistas");
                    let a = if a.is_empty() { artista.to_string() } else { a };
                    if claves.contains(&descargas::clave(&texto(&c, "titulo"), &a)) {
                        c["estado"] = json!("biblioteca");
                    }
                }
                c
            })
            .collect()
    }

    fn valores(&self, lista: &[Cancion]) -> Vec<Value> {
        lista
            .iter()
            .map(|c| cancion_valor(c, self.es().portadas.get(&c.ruta).map_or("", String::as_str)))
            .collect()
    }

    /// Una cola con lo de YouTube Music: la copia que ya tienes si la hay (suena tu archivo) y, si no, por
    /// streaming (como la radio).
    fn cola_catalogo(mut self: Pin<&mut Self>, lista: &[Value], artista_def: &str) -> Vec<Value> {
        let todas = self.bib().canciones("", Orden::Agregada).unwrap_or_default();
        let por_clave: HashMap<String, &Cancion> = todas
            .iter()
            .map(|c| (descargas::clave(&c.titulo, &c.artista), c))
            .collect();
        let por_id: HashMap<String, &Cancion> = todas
            .iter()
            .filter_map(|c| {
                let id = vortex_player::biblioteca::id_de(&c.ruta);
                (!id.is_empty()).then_some((id, c))
            })
            .collect();
        let mut salida = Vec::new();
        for it in lista {
            let a = texto(it, "artistas");
            let a = if a.is_empty() { artista_def.to_string() } else { a };
            let tuya = por_id
                .get(&texto(it, "id"))
                .or_else(|| por_clave.get(&descargas::clave(&texto(it, "titulo"), &a)));
            if let Some(c) = tuya {
                let portada = self
                    .es()
                    .portadas
                    .get(&c.ruta)
                    .map_or("", String::as_str)
                    .to_string();
                salida.push(cancion_valor(c, &portada));
            } else {
                let mut x = it.clone();
                x["artistas"] = json!(a);
                salida.push(self.as_mut().de_la_radio(&x));
            }
        }
        salida
    }

    // --- la página del artista -------------------------------------------------------------------------------

    pub fn poner_artista(mut self: Pin<&mut Self>) {
        let base = self.es().art_base.clone();
        if vacio(&base) {
            self.as_mut().set_artista(variante(&json!({})));
            return;
        }
        let nombre = texto(&base, "nombre");
        let pop = self.estado_catalogo(&self.es().art_populares.clone(), &nombre);
        let mut v = base.as_object().cloned().unwrap_or_default();
        v.insert("tuyas".into(), Value::Array(self.es().art_tuyas.clone()));
        v.insert("populares".into(), Value::Array(pop));
        self.set_artista(variante(&Value::Object(v)));
    }

    pub fn abrir_artista(mut self: Pin<&mut Self>, nombre_: &QString, canal_: &QString) {
        let (nombre, canal) = (nombre_.to_string(), canal_.to_string());
        // «A feat. B» abre la página de A
        let nombre = vortex_player::vista::artista_principal(&nombre);
        let lista = if nombre.is_empty() {
            Vec::new()
        } else {
            self.bib().canciones_de_artista(&nombre).unwrap_or_default()
        };
        let foto_ruta = lista
            .iter()
            .find(|c| c.portada)
            .or_else(|| lista.first())
            .map(|c| c.ruta.clone())
            .unwrap_or_default();
        let tuyas = self.valores(&lista);
        let red = self.hay_red_catalogo();
        let vuelta = {
            let e = self.as_mut().em();
            e.art_vuelta += 1;
            e.art_tuyas = tuyas;
            e.art_populares = Vec::new();
            e.art_base = json!({
                "cargando": red, "error": if red { "" } else { SIN_CONEXION }, "sinConexion": !red,
                "id": canal, "nombre": nombre, "foto": "", "fotoRuta": foto_ruta, "descripcion": "",
                "oyentes": "", "albumes": [], "sencillos": [], "radioDe": "",
            });
            e.art_vuelta
        };
        self.as_mut().poner_artista();
        if !red {
            return;
        }
        lanzar(
            self.qt_thread(),
            move || {
                let (carpeta, ahora) = (rutas::cache(), fecha::ahora());
                let id = if canal.is_empty() {
                    catalogo::id_de_artista(&nombre, &carpeta, ahora, &pedir_ytm)?
                } else {
                    canal
                };
                if id.is_empty() {
                    return Err(ErrorCatalogo::NoExiste);
                }
                catalogo::artista(&id, &carpeta, ahora, &pedir_ytm)
            },
            move |obj, r| obj.fin_artista(vuelta, r),
        );
    }

    fn fin_artista(mut self: Pin<&mut Self>, vuelta: u64, r: Result<PaginaArtista, ErrorCatalogo>) {
        if vuelta != self.es().art_vuelta {
            return;
        }
        match r {
            Ok(p) => {
                let e = self.as_mut().em();
                let nombre = if p.nombre.is_empty() {
                    texto(&e.art_base, "nombre")
                } else {
                    p.nombre.clone()
                };
                e.art_populares = p.populares;
                e.art_base["cargando"] = json!(false);
                e.art_base["error"] = json!("");
                e.art_base["sinConexion"] = json!(false);
                e.art_base["id"] = json!(p.id);
                e.art_base["nombre"] = json!(nombre);
                e.art_base["foto"] = json!(p.foto);
                e.art_base["descripcion"] = json!(p.descripcion);
                e.art_base["oyentes"] = json!(p.oyentes);
                e.art_base["albumes"] = json!(p.albumes);
                e.art_base["sencillos"] = json!(p.sencillos);
                e.art_base["radioDe"] = json!(p.radio_de);
            }
            Err(e) => {
                let hay_tuyas = !self.es().art_tuyas.is_empty();
                let b = &mut self.as_mut().em().art_base;
                b["cargando"] = json!(false);
                b["sinConexion"] = json!(matches!(e, ErrorCatalogo::SinConexion(_)));
                // sin ser de YouTube Music pero con canciones tuyas, la página sirve igual: sin mensaje de error
                b["error"] = json!(if hay_tuyas && matches!(e, ErrorCatalogo::NoExiste) {
                    ""
                } else {
                    texto_a_sin_red(&e)
                });
            }
        }
        self.poner_artista();
    }

    /// Anota el artista en «Recientes» y lo toca: lo tuyo y, si no hay nada tuyo, sus populares.
    pub fn tocar_artista(mut self: Pin<&mut Self>, aleatorio: bool) {
        let (base, tuyas, pop) = {
            let e = self.es();
            (e.art_base.clone(), e.art_tuyas.clone(), e.art_populares.clone())
        };
        let nombre = texto(&base, "nombre");
        let lista = if tuyas.is_empty() {
            self.as_mut().cola_catalogo(&pop, &nombre)
        } else {
            tuyas
        };
        if lista.is_empty() {
            self.avisar("Todavía no hay nada para tocar de este artista");
            return;
        }
        let portada = {
            let r = texto(&base, "fotoRuta");
            if r.is_empty() { texto(&base, "foto") } else { r }
        };
        self.as_mut().anotar_ctx("artista", &nombre, &nombre, &portada);
        con_rep(|r| {
            r.poner_origen(&nombre);
            if aleatorio && r.modo_aleatorio() == ModoAleatorio::No {
                r.poner_modo_aleatorio(ModoAleatorio::Si);
            }
            r.tocar(&lista, 0);
        });
    }

    /// Toca una de la página: de «tuyas» o de «populares» (suena tu copia si la tienes).
    pub fn tocar_de_artista(mut self: Pin<&mut Self>, de: &QString, i: i32) {
        let (base, tuyas, pop) = {
            let e = self.es();
            (e.art_base.clone(), e.art_tuyas.clone(), e.art_populares.clone())
        };
        let nombre = texto(&base, "nombre");
        let lista = if de.to_string() == "tuyas" {
            tuyas
        } else {
            self.as_mut().cola_catalogo(&pop, &nombre)
        };
        if lista.is_empty() {
            return;
        }
        let portada = texto(&base, "fotoRuta");
        self.as_mut().anotar_ctx("artista", &nombre, &nombre, &portada);
        con_rep(|r| {
            r.poner_origen(&nombre);
            r.tocar(&lista, i64::from(i));
        });
    }

    /// «Iniciar radio»: toca uno de sus populares y detrás, sin fin, parecidas.
    pub fn radio_artista(mut self: Pin<&mut Self>) {
        let (base, pop, tuyas) = {
            let e = self.es();
            (e.art_base.clone(), e.art_populares.clone(), e.art_tuyas.clone())
        };
        let nombre = texto(&base, "nombre");
        let radio_de = texto(&base, "radioDe");
        let semilla_ = pop
            .iter()
            .find(|c| texto(c, "id") == radio_de)
            .or_else(|| pop.first())
            .cloned();
        let c = if let Some(s) = semilla_ {
            self.as_mut().de_la_radio(&s)
        } else if let Some(t) = tuyas.first() {
            t.clone()
        } else {
            self.avisar("Sin conexión: la radio necesita internet");
            return;
        };
        self.as_mut().iniciar_radio(&variante(&c));
        con_rep(|r| r.poner_origen(&format!("Radio de {nombre}")));
        self.anotar_ctx(
            "radio",
            &nombre,
            &format!("Radio de {nombre}"),
            &texto(&base, "fotoRuta"),
        );
    }

    pub fn escuchar_popular(self: Pin<&mut Self>, i: i32) {
        if let Some(c) = usize::try_from(i)
            .ok()
            .and_then(|i| self.es().art_populares.get(i))
            .cloned()
        {
            self.escuchar(&c);
        }
    }

    pub fn bajar_popular(self: Pin<&mut Self>, i: i32, playlist: i32) {
        if let Some(c) = usize::try_from(i)
            .ok()
            .and_then(|i| self.es().art_populares.get(i))
            .cloned()
        {
            let nombre = titulo_y(&texto(&c, "titulo"), &texto(&c, "artistas"));
            self.bajar_con(&texto(&c, "url"), i64::from(playlist), &texto(&c, "id"), &nombre);
        }
    }

    // --- la página del álbum ---------------------------------------------------------------------------------

    pub fn poner_album(mut self: Pin<&mut Self>) {
        let base = self.es().alb_base.clone();
        if vacio(&base) {
            self.as_mut().set_album(variante(&json!({})));
            return;
        }
        let artista = texto(&base, "artista");
        let tuyas = self.es().alb_tuyas.clone();
        let online = self.es().alb_canciones.clone();
        let canciones: Vec<Value> = if online.is_empty() {
            tuyas
                .iter()
                .map(|c| {
                    json!({"id": "", "titulo": texto(c, "titulo"), "artistas": texto(c, "artista"),
                           "duracion": numero(c, "duracion"), "pista": numero(c, "pista"), "ruta": texto(c, "ruta"),
                           "estado": "biblioteca", "tuya": true})
                })
                .collect()
        } else {
            self.estado_catalogo(&online, &artista)
        };
        let mut v = base.as_object().cloned().unwrap_or_default();
        v.insert("canciones".into(), Value::Array(canciones));
        v.insert("tuyas".into(), Value::Array(tuyas));
        self.set_album(variante(&Value::Object(v)));
    }

    /// Abre un álbum: con `id` («MPREb…») de YouTube Music; sin él, el de tu biblioteca (por título y artista).
    pub fn abrir_album(mut self: Pin<&mut Self>, id_: &QString, titulo_: &QString, artista_: &QString) {
        let (id, titulo, artista) = (id_.to_string(), titulo_.to_string(), artista_.to_string());
        let lista = if titulo.is_empty() {
            Vec::new()
        } else {
            self.bib()
                .canciones_de_album(&titulo, &artista)
                .unwrap_or_default()
        };
        let portada_ruta = lista
            .iter()
            .find(|c| c.portada)
            .or_else(|| lista.first())
            .map(|c| c.ruta.clone())
            .unwrap_or_default();
        let tuyas = self.valores(&lista);
        let en_linea = id.starts_with("MPREb") && self.hay_red_catalogo();
        let local = !id.starts_with("MPREb");
        let vuelta = {
            let e = self.as_mut().em();
            e.alb_vuelta += 1;
            e.alb_tuyas = tuyas;
            e.alb_canciones = Vec::new();
            e.alb_base = json!({
                "cargando": en_linea, "error": if id.starts_with("MPREb") && !en_linea { SIN_CONEXION } else { "" },
                "local": local, "id": id, "titulo": titulo, "artista": artista, "artistaId": "", "tipo": "Álbum",
                "anio": 0, "portada": "", "portadaRuta": portada_ruta, "lista": "",
            });
            e.alb_vuelta
        };
        self.as_mut().poner_album();
        if !en_linea {
            return;
        }
        lanzar(
            self.qt_thread(),
            move || catalogo::album(&id, &rutas::cache(), fecha::ahora(), &pedir_ytm),
            move |obj, r| obj.fin_album(vuelta, r),
        );
    }

    fn fin_album(mut self: Pin<&mut Self>, vuelta: u64, r: Result<PaginaAlbum, ErrorCatalogo>) {
        if vuelta != self.es().alb_vuelta {
            return;
        }
        match r {
            Ok(p) => {
                let e = self.as_mut().em();
                e.alb_canciones = p.canciones;
                e.alb_base["cargando"] = json!(false);
                e.alb_base["error"] = json!("");
                if !p.titulo.is_empty() {
                    e.alb_base["titulo"] = json!(p.titulo);
                }
                if !p.artista.is_empty() {
                    e.alb_base["artista"] = json!(p.artista);
                }
                e.alb_base["artistaId"] = json!(p.artista_id);
                e.alb_base["tipo"] = json!(p.tipo);
                e.alb_base["anio"] = json!(p.anio);
                e.alb_base["portada"] = json!(p.portada);
                e.alb_base["lista"] = json!(p.lista);
            }
            Err(e) => {
                let b = &mut self.as_mut().em().alb_base;
                b["cargando"] = json!(false);
                b["error"] = json!(texto_a_sin_red(&e));
            }
        }
        self.poner_album();
    }

    /// Toca el álbum (desde la canción `desde`); en aleatorio, revuelto.
    pub fn tocar_album(mut self: Pin<&mut Self>, aleatorio: bool, desde: i32) {
        let (base, online, tuyas) = {
            let e = self.es();
            (e.alb_base.clone(), e.alb_canciones.clone(), e.alb_tuyas.clone())
        };
        let (titulo, artista) = (texto(&base, "titulo"), texto(&base, "artista"));
        let lista = if online.is_empty() {
            tuyas
        } else {
            self.as_mut().cola_catalogo(&online, &artista)
        };
        if lista.is_empty() {
            self.avisar("Todavía no hay nada para tocar de este álbum");
            return;
        }
        let id = if texto(&base, "id").is_empty() {
            format!("{titulo}|{artista}")
        } else {
            texto(&base, "id")
        };
        let portada = {
            let r = texto(&base, "portadaRuta");
            if r.is_empty() { texto(&base, "portada") } else { r }
        };
        self.as_mut().anotar_ctx("album", &id, &titulo, &portada);
        con_rep(|r| {
            r.poner_origen(&titulo);
            if aleatorio && r.modo_aleatorio() == ModoAleatorio::No {
                r.poner_modo_aleatorio(ModoAleatorio::Si);
            }
            r.tocar(&lista, i64::from(desde));
        });
    }

    pub fn escuchar_de_album(self: Pin<&mut Self>, i: i32) {
        let artista = texto(&self.es().alb_base, "artista");
        if let Some(mut c) = usize::try_from(i)
            .ok()
            .and_then(|i| self.es().alb_canciones.get(i))
            .cloned()
        {
            if texto(&c, "artistas").is_empty() {
                c["artistas"] = json!(artista);
            }
            self.escuchar(&c);
        }
    }

    pub fn bajar_de_album(self: Pin<&mut Self>, i: i32, playlist: i32) {
        let artista = texto(&self.es().alb_base, "artista");
        if let Some(c) = usize::try_from(i)
            .ok()
            .and_then(|i| self.es().alb_canciones.get(i))
            .cloned()
        {
            let a = if texto(&c, "artistas").is_empty() {
                artista
            } else {
                texto(&c, "artistas")
            };
            self.bajar_con(
                &texto(&c, "url"),
                i64::from(playlist),
                &texto(&c, "id"),
                &titulo_y(&texto(&c, "titulo"), &a),
            );
        }
    }

    /// «Bajar todo» (cada canción suelta, las que falten) o «Bajar como playlist» (queda una playlist con el
    /// nombre del álbum).
    pub fn bajar_album(mut self: Pin<&mut Self>, como: &QString) {
        let (base, online) = {
            let e = self.es();
            (e.alb_base.clone(), e.alb_canciones.clone())
        };
        let (titulo, artista, lista) = (
            texto(&base, "titulo"),
            texto(&base, "artista"),
            texto(&base, "lista"),
        );
        if online.is_empty() {
            self.avisar("Este álbum es solo de tu biblioteca");
            return;
        }
        if como.to_string() == "playlist" && !lista.is_empty() {
            let url = format!("https://music.youtube.com/playlist?list={lista}");
            self.bajar_con(&url, -1, "", &titu_y_artista(&titulo, &artista));
            return;
        }
        let faltan: Vec<Value> = self
            .estado_catalogo(&online, &artista)
            .into_iter()
            .filter(|c| c["estado"] == "")
            .collect();
        if faltan.is_empty() {
            self.avisar("Ya tienes todo el álbum");
            return;
        }
        for c in faltan {
            let a = if texto(&c, "artistas").is_empty() {
                artista.clone()
            } else {
                texto(&c, "artistas")
            };
            self.as_mut().bajar_con(
                &texto(&c, "url"),
                -1,
                &texto(&c, "id"),
                &titulo_y(&texto(&c, "titulo"), &a),
            );
        }
    }

    /// Cada cambio de las descargas (o de tu biblioteca): las páginas abiertas ponen al día «En tu biblioteca».
    pub fn poner_catalogo(mut self: Pin<&mut Self>) {
        if !vacio(&self.es().art_base) {
            self.as_mut().poner_artista();
        }
        if !vacio(&self.es().alb_base) {
            self.as_mut().poner_album();
        }
    }

    /// Cuando cambia tu biblioteca (se bajó algo, se quitó algo) lo «tuyo» de las páginas se vuelve a leer.
    pub fn releer_tuyas(mut self: Pin<&mut Self>) {
        let nombre = texto(&self.es().art_base, "nombre");
        if !nombre.is_empty() {
            let lista = self.bib().canciones_de_artista(&nombre).unwrap_or_default();
            let v = self.valores(&lista);
            self.as_mut().em().art_tuyas = v;
        }
        let (t, a) = (
            texto(&self.es().alb_base, "titulo"),
            texto(&self.es().alb_base, "artista"),
        );
        if !t.is_empty() {
            let lista = self.bib().canciones_de_album(&t, &a).unwrap_or_default();
            let v = self.valores(&lista);
            self.as_mut().em().alb_tuyas = v;
        }
        self.poner_catalogo();
    }

    // --- aleatorio inteligente -------------------------------------------------------------------------------

    /// Si toca pedir recomendadas (modo inteligente, quedan 2 o menos), las pide en un hilo y las mete en la cola.
    /// Sin internet sigue como aleatorio normal.
    pub fn revisar_recomendadas(self: Pin<&mut Self>) {
        if leer(|r| r.modo_aleatorio()) != ModoAleatorio::Inteligente {
            return;
        }
        if !con_rep(|r| r.pedir_recomendadas()) {
            return;
        }
        let falsas = env_activa("VORTEX_PLAYER_RECOMENDADAS_FALSAS");
        if self.es().sin_red && !falsas {
            con_rep(|r| r.fallo_recomendadas());
            return;
        }
        let semillas = leer(|r| r.semillas_recomendadas(3));
        let tienes: Vec<Value> = self
            .bib()
            .canciones("", Orden::Agregada)
            .unwrap_or_default()
            .iter()
            .map(semilla)
            .collect();
        lanzar(
            self.qt_thread(),
            move || {
                if falsas {
                    Ok(recomendadas_falsas())
                } else {
                    recomendadas_de_youtube(&semillas, &tienes, 10, &descargas::pedir_json)
                }
            },
            |_obj, r: Result<Vec<Value>, String>| match r {
                Ok(l) => con_rep(|r| r.poner_recomendadas(&l)),
                Err(_) => con_rep(|r| r.fallo_recomendadas()),
            },
        );
    }

    /// El «+» de una recomendada: la baja y la agrega a la playlist de donde viene (o a la biblioteca).
    pub fn bajar_recomendada(mut self: Pin<&mut Self>, ruta: &QString) {
        let ruta = ruta.to_string();
        let (cola, origen) = leer(|r| (r.cola(), r.origen().to_string()));
        let Some(c) = cola
            .into_iter()
            .find(|x| texto(x, "ruta") == ruta && (es_recomendada(x) || x["radio"] == true))
        else {
            return;
        };
        if self.es().bajando_radio.contains(&ruta) {
            return;
        }
        let playlist = self
            .es()
            .playlists
            .iter()
            .find(|p| texto(p, "nombre") == origen && texto(p, "url").is_empty())
            .and_then(|p| p["id"].as_i64())
            .unwrap_or(-1);
        self.as_mut().em().bajando_radio.push(ruta.clone());
        let nombre = titulo_y(&texto(&c, "titulo"), &texto(&c, "artista"));
        self.as_mut()
            .bajar_con(&ruta, playlist, &texto(&c, "id"), &nombre);
        self.avisar(if playlist >= 0 {
            "Bajando y agregando a la playlist"
        } else {
            "Bajando a tu biblioteca"
        });
    }
}

fn titu_y_artista(titulo: &str, artista: &str) -> String {
    if artista.is_empty() {
        titulo.to_string()
    } else {
        format!("{titulo} · {artista}")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_radio_falsa_se_lee_como_la_de_verdad() {
        let l = recomendadas_falsas();
        assert_eq!(l.len(), 6);
        assert!(es_recomendada(&l[0]));
        assert_eq!(l[0]["ruta"], "https://music.youtube.com/watch?v=rec00000001");
        assert_eq!(l[0]["artista"], "Artista Nuevo");
    }
}

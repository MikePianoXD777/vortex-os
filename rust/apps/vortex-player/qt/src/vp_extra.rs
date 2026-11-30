//! Lo nuevo de `vp` en Inicio y alrededor: los «recientes», tus artistas y tus más escuchadas, «Tu biblioteca»
//! tipo Spotify (filtros, orden, lista o cuadrícula), las letras traducidas y Tu 2026 (Wrapped).

use crate::motor::con_rep;
use crate::puente::qobject::Puente;
use crate::puente::{cancion_valor, guardar_ajuste, lanzar, numero, texto, variante};
use core::pin::Pin;
use cxx_qt::Threading;
use cxx_qt_lib::QString;
use serde_json::{Value, json};
use std::collections::HashMap;
use vortex_player::biblioteca::{Biblioteca, Cancion};
use vortex_player::reproductor::ModoAleatorio;
use vortex_player::traducir::{self, Traduccion};
use vortex_player::vista::{OrdenVista, artista_principal};
use vortex_player::wrapped::{self, Wrapped};
use vortex_player::{fecha, recientes, rutas};

const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

/// `VORTEX_PLAYER_WRAPPED`: fuerza que «Tu 2026» salga aunque no sea diciembre (las pruebas y las capturas).
/// Un año («2026») o cualquier otra cosa (el año de hoy).
pub fn wrapped_forzado() -> Option<i32> {
    let v = std::env::var("VORTEX_PLAYER_WRAPPED").ok()?;
    let v = v.trim();
    if v.is_empty() {
        return None;
    }
    Some(v.parse().unwrap_or_else(|_| fecha::local(fecha::ahora()).anio))
}

/// Solo en las pruebas (`VORTEX_PLAYER_LETRA_FALSA=1`): una letra en japonés con su traducción y su romaji, sin
/// internet, para ver el selector «Original · Traducción · Pronunciación».
pub fn letra_falsa() -> Option<(Vec<vortex_player::letras::LineaLrc>, Traduccion)> {
    if !(std::env::var_os("VORTEX_PLAYER_PRUEBA").is_some_and(|v| !v.is_empty())
        && std::env::var_os("VORTEX_PLAYER_LETRA_FALSA").is_some_and(|v| !v.is_empty()))
    {
        return None;
    }
    let original = [
        "夜に駆ける",
        "沈むように溶けてゆくように",
        "二人だけの空が広がる夜に",
        "さよならだけだった",
    ];
    let traduccion = [
        "Corriendo hacia la noche",
        "Como hundiéndome, como disolviéndome",
        "En la noche donde se abre un cielo solo para los dos",
        "Todo era solo un adiós",
    ];
    let romaji = [
        "Yoru ni kakeru",
        "Shizumu you ni tokete yuku you ni",
        "Futari dake no sora ga hirogaru yoru ni",
        "Sayonara dake datta",
    ];
    let lineas = original
        .iter()
        .enumerate()
        .map(|(i, t)| vortex_player::letras::LineaLrc {
            ms: i as i64 * 6000,
            texto: (*t).to_string(),
        })
        .collect();
    let t = Traduccion {
        idioma: "ja".into(),
        destino: "es".into(),
        traduccion: traduccion.iter().map(|x| (*x).to_string()).collect(),
        romaji: romaji.iter().map(|x| (*x).to_string()).collect(),
        huella: String::new(),
    };
    Some((lineas, t))
}

/// «11 p. m.» de una hora de 0 a 23.
pub fn hora_texto(h: i64) -> String {
    if h < 0 {
        return String::new();
    }
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    format!("{h12} {}", if h < 12 { "a. m." } else { "p. m." })
}

fn es_http(t: &str) -> bool {
    t.starts_with("http://") || t.starts_with("https://")
}

fn canciones_plural(n: i64) -> String {
    format!("{n} {}", if n == 1 { "canción" } else { "canciones" })
}

impl Puente {
    // --- Recientes -------------------------------------------------------------------------------------------

    /// Anota lo que empezaste a tocar (una playlist, un artista, un álbum, la mezcla, una radio, una canción).
    pub fn anotar_ctx(mut self: Pin<&mut Self>, tipo: &str, id: &str, nombre: &str, portada: &str) {
        let _ = recientes::anotar(tipo, id, nombre, portada);
        self.as_mut().esperar("inicio", 400, |o| o.refrescar_inicio());
    }

    pub fn anotar_reciente(
        self: Pin<&mut Self>,
        tipo: &QString,
        id: &QString,
        nombre: &QString,
        portada: &QString,
    ) {
        self.anotar_ctx(
            &tipo.to_string(),
            &id.to_string(),
            &nombre.to_string(),
            &portada.to_string(),
        );
    }

    /// Lo que se está viendo en la lista de canciones, como «reciente» (playlist, Tus me gusta o nada).
    pub fn contexto_de_vista(&self) -> Option<(String, String, String, String)> {
        let e = self.es();
        let p = e.playlists.iter().find(|p| p["id"].as_i64() == Some(e.vista))?;
        let portada = p["portadas"][0].as_str().unwrap_or("").to_string();
        let tipo = if p["meGusta"] == true {
            "megusta"
        } else {
            "playlist"
        };
        Some((tipo.into(), e.vista.to_string(), texto(p, "nombre"), portada))
    }

    /// Toca uno de los «recientes» (el botón de tocar de la tarjeta).
    pub fn tocar_reciente(mut self: Pin<&mut Self>, tipo: &QString, id: &QString) {
        let (tipo, id) = (tipo.to_string(), id.to_string());
        let playlists = self.es().playlists.clone();
        match tipo.as_str() {
            "playlist" | "megusta" => {
                let p = playlists.iter().find(|p| {
                    if tipo == "megusta" {
                        p["meGusta"] == true
                    } else {
                        p["id"].as_i64().map(|i| i.to_string()) == Some(id.clone())
                    }
                });
                let Some(p) = p.cloned() else { return };
                let pid = p["id"].as_i64().unwrap_or(-1);
                let lista = self.bib().canciones_de_playlist(pid).unwrap_or_default();
                let valores: Vec<Value> = lista
                    .iter()
                    .map(|c| cancion_valor(c, self.es().portadas.get(&c.ruta).map_or("", String::as_str)))
                    .collect();
                if valores.is_empty() {
                    self.avisar("Esta playlist está vacía");
                    return;
                }
                let nombre = texto(&p, "nombre");
                self.as_mut().anotar_ctx(
                    &tipo,
                    &pid.to_string(),
                    &nombre,
                    p["portadas"][0].as_str().unwrap_or(""),
                );
                con_rep(|r| {
                    r.poner_origen(&nombre);
                    r.tocar(&valores, 0);
                });
            }
            "mezcla" => {
                self.as_mut().anotar_ctx("mezcla", "", "Tu mezcla del día", "");
                self.tocar_mezcla();
            }
            "artista" | "radio" => {
                let lista = self.bib().canciones_de_artista(&id).unwrap_or_default();
                let valores: Vec<Value> = lista
                    .iter()
                    .map(|c| cancion_valor(c, self.es().portadas.get(&c.ruta).map_or("", String::as_str)))
                    .collect();
                if valores.is_empty() {
                    self.avisar("Sin canciones tuyas de este artista todavía");
                    return;
                }
                let portada = lista[0].ruta.clone();
                self.as_mut().anotar_ctx("artista", &id, &id, &portada);
                con_rep(|r| {
                    r.poner_origen(&id);
                    r.tocar(&valores, 0);
                });
            }
            "album" => {
                if id.starts_with("MPREb") {
                    self.lanzamiento(&QString::from(id.as_str()), &QString::from("tocar"));
                    return;
                }
                let (album, artista) = id.split_once('|').unwrap_or((&id, ""));
                let lista = self.bib().canciones_de_album(album, artista).unwrap_or_default();
                let valores: Vec<Value> = lista
                    .iter()
                    .map(|c| cancion_valor(c, self.es().portadas.get(&c.ruta).map_or("", String::as_str)))
                    .collect();
                if valores.is_empty() {
                    return;
                }
                let album = album.to_string();
                let portada = lista[0].ruta.clone();
                self.as_mut().anotar_ctx("album", &id, &album, &portada);
                con_rep(|r| {
                    r.poner_origen(&album);
                    r.tocar(&valores, 0);
                });
            }
            "cancion" => {
                let Some(c) = self.bib().cancion(&id).ok().flatten() else {
                    return;
                };
                let v = cancion_valor(&c, self.es().portadas.get(&c.ruta).map_or("", String::as_str));
                self.as_mut().anotar_ctx("cancion", &id, &c.titulo, &c.ruta);
                con_rep(|r| {
                    r.poner_origen("Tu biblioteca");
                    r.tocar(std::slice::from_ref(&v), 0);
                });
            }
            _ => {}
        }
    }

    // --- Inicio ----------------------------------------------------------------------------------------------

    /// Una tarjeta de la cuadrícula de recientes (con las portadas que dibuja `Mosaico`).
    fn reciente_a_json(&self, r: &recientes::Reciente) -> Option<Value> {
        let e = self.es();
        match r.tipo.as_str() {
            "playlist" | "megusta" => {
                let p = e.playlists.iter().find(|p| {
                    if r.tipo == "megusta" {
                        p["meGusta"] == true
                    } else {
                        p["id"].as_i64().map(|i| i.to_string()) == Some(r.id.clone())
                    }
                })?;
                Some(
                    json!({"tipo": r.tipo, "id": p["id"].as_i64().unwrap_or(-1).to_string(),
                    "nombre": texto(p, "nombre"), "rutas": p["portadas"], "url": "", "meGusta": p["meGusta"] == true}),
                )
            }
            "mezcla" => {
                let m = Value::Object(e.mezcla.clone());
                (numero(&m, "cuantas") > 0.0).then(|| {
                    json!({"tipo": "mezcla", "id": "", "nombre": "Tu mezcla del día", "rutas": m["portadas"],
                    "url": "", "meGusta": false})
                })
            }
            tipo => Some(json!({
                "tipo": tipo, "id": r.id, "nombre": r.nombre,
                "rutas": if r.portada.is_empty() || es_http(&r.portada) { json!([]) } else { json!([r.portada]) },
                "url": if es_http(&r.portada) { r.portada.clone() } else { String::new() }, "meGusta": false,
            })),
        }
    }

    /// Los 8 de la cuadrícula: primero lo último que tocaste; si faltan, tus playlists (como antes).
    fn recientes_de_inicio(&self) -> Vec<Value> {
        let mut salida: Vec<Value> = Vec::new();
        let visto = |v: &Value, salida: &Vec<Value>| {
            salida
                .iter()
                .any(|x| x["tipo"] == v["tipo"] && x["id"] == v["id"])
        };
        for r in recientes::leer() {
            if let Some(v) = self.reciente_a_json(&r)
                && !visto(&v, &salida)
            {
                salida.push(v);
            }
            if salida.len() >= 8 {
                return salida;
            }
        }
        let e = self.es();
        let mut ordenadas: Vec<&Value> = e.playlists.iter().filter(|p| p["meGusta"] == true).collect();
        ordenadas.extend(e.playlists.iter().filter(|p| p["meGusta"] != true));
        for p in ordenadas {
            let v = json!({"tipo": if p["meGusta"] == true { "megusta" } else { "playlist" },
                "id": p["id"].as_i64().unwrap_or(-1).to_string(), "nombre": texto(p, "nombre"),
                "rutas": p["portadas"], "url": "", "meGusta": p["meGusta"] == true});
            if !visto(&v, &salida) {
                salida.push(v);
            }
            if salida.len() >= 8 {
                return salida;
            }
        }
        if numero(&Value::Object(e.mezcla.clone()), "cuantas") > 0.0 {
            let m = Value::Object(e.mezcla.clone());
            let v = json!({"tipo": "mezcla", "id": "", "nombre": "Tu mezcla del día", "rutas": m["portadas"],
                "url": "", "meGusta": false});
            if !visto(&v, &salida) && salida.len() < 8 {
                salida.push(v);
            }
        }
        salida
    }

    /// ¿Sale «Tu 2026»? Da el año.
    fn wrapped_del_ano(&self) -> Option<i32> {
        if let Some(a) = wrapped_forzado() {
            return Some(a);
        }
        wrapped::debe_salir(&self.bib(), fecha::ahora()).ok().flatten()
    }

    pub fn refrescar_inicio(self: Pin<&mut Self>) {
        let recientes_ = self.recientes_de_inicio();
        let (artistas, mas) = {
            let b = self.bib();
            let artistas: Vec<Value> = b
                .artistas(OrdenVista::MasEscuchadas, false, "")
                .unwrap_or_default()
                .into_iter()
                .filter(|a| !a.nombre.is_empty())
                .take(12)
                .map(|a| {
                    json!({"nombre": a.nombre, "canciones": a.canciones, "escuchas": a.escuchas,
                           "portada": a.portada_de, "detalle": "Artista"})
                })
                .collect();
            let esc = b.escuchas_por_ruta().unwrap_or_default();
            let mut v: Vec<(&String, i64)> = esc.iter().map(|(r, x)| (r, x.veces)).collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
            let mas: Vec<Cancion> = v
                .into_iter()
                .filter_map(|(r, _)| b.cancion(r).ok().flatten())
                .take(12)
                .collect();
            (artistas, mas)
        };
        let mas: Vec<Value> = mas
            .iter()
            .map(|c| cancion_valor(c, self.es().portadas.get(&c.ruta).map_or("", String::as_str)))
            .collect();
        let anio = self.wrapped_del_ano();
        let nombre = self.es().nombre_usuario.clone();
        let v = json!({
            "nombre": nombre,
            "recientes": recientes_,
            "artistas": artistas,
            "masEscuchadas": mas,
            "wrapped": {"disponible": anio.is_some(), "anio": anio.unwrap_or(0), "forzado": wrapped_forzado().is_some()},
        });
        self.set_inicio(variante(&v));
    }

    // --- Tu biblioteca tipo Spotify --------------------------------------------------------------------------

    /// Las playlists en el orden pedido (las no tocadas, por lo último que agregaste).
    fn ordenar_playlists(&self, lista: &mut [Value], orden: OrdenVista) {
        match orden {
            OrdenVista::AZ => lista.sort_by_key(|p| texto(p, "nombre").to_lowercase()),
            OrdenVista::Agregadas => lista.sort_by_key(|p| std::cmp::Reverse(p["id"].as_i64().unwrap_or(0))),
            OrdenVista::MasEscuchadas => {
                let b = self.bib();
                let esc = b.escuchas_por_ruta().unwrap_or_default();
                let mut con_veces: Vec<(i64, Value)> = lista
                    .iter()
                    .map(|p| {
                        let veces: i64 = b
                            .canciones_de_playlist(p["id"].as_i64().unwrap_or(-1))
                            .unwrap_or_default()
                            .iter()
                            .map(|c| esc.get(&c.ruta).map_or(0, |x| x.veces))
                            .sum();
                        (veces, p.clone())
                    })
                    .collect();
                con_veces.sort_by_key(|(v, p)| {
                    (
                        std::cmp::Reverse(*v),
                        std::cmp::Reverse(p["id"].as_i64().unwrap_or(0)),
                    )
                });
                for (dst, (_, p)) in lista.iter_mut().zip(con_veces) {
                    *dst = p;
                }
            }
            OrdenVista::Recientes => {
                let pos: HashMap<String, usize> = recientes::leer()
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.tipo == "playlist" || r.tipo == "megusta")
                    .map(|(i, r)| (format!("{}:{}", r.tipo, r.id), i))
                    .collect();
                let clave = |p: &Value| {
                    let t = if p["meGusta"] == true {
                        "megusta"
                    } else {
                        "playlist"
                    };
                    let id = p["id"].as_i64().unwrap_or(0);
                    pos.get(&format!("{t}:{id}"))
                        .or_else(|| pos.get(&format!("{t}:")))
                        .copied()
                        .unwrap_or(usize::MAX)
                };
                lista.sort_by_key(|p| (clave(p), std::cmp::Reverse(p["id"].as_i64().unwrap_or(0))));
            }
        }
    }

    /// Arma lo que muestra «Tu biblioteca» del lateral: el filtro, el orden, la búsqueda y la vista.
    pub fn poner_biblioteca(self: Pin<&mut Self>) {
        let (chip, orden, buscar) = {
            let e = self.es();
            (e.bib_chip.clone(), e.bib_orden.clone(), e.bib_buscar.clone())
        };
        let ord = OrdenVista::desde_str(&orden);
        let q = buscar.trim().to_lowercase();
        let mut items: Vec<Value> = Vec::new();
        if matches!(chip.as_str(), "playlists" | "bajadas" | "") {
            let mut pl: Vec<Value> = self
                .es()
                .playlists
                .iter()
                .filter(|p| {
                    (chip != "bajadas" || !texto(p, "url").is_empty())
                        && (q.is_empty() || texto(p, "nombre").to_lowercase().contains(&q))
                })
                .cloned()
                .collect();
            self.ordenar_playlists(&mut pl, ord);
            for p in pl {
                let n = p["canciones"].as_i64().unwrap_or(0);
                let importada = !texto(&p, "url").is_empty();
                items.push(json!({
                    "tipo": "playlist", "id": p["id"], "nombre": texto(&p, "nombre"),
                    "detalle": format!("{} · {}", if importada { "Importada" } else { "Playlist" }, canciones_plural(n)),
                    "portadas": p["portadas"], "portada": "", "meGusta": p["meGusta"] == true, "url": texto(&p, "url"),
                }));
            }
        }
        if matches!(chip.as_str(), "artistas" | "") {
            for a in self.bib().artistas(ord, false, &buscar).unwrap_or_default() {
                items.push(json!({"tipo": "artista", "id": a.nombre, "nombre": a.nombre,
                    "detalle": format!("Artista · {}", canciones_plural(a.canciones as i64)),
                    "portada": a.portada_de, "portadas": [], "meGusta": false, "url": ""}));
            }
        }
        if matches!(chip.as_str(), "albumes" | "bajadas" | "") {
            for a in self
                .bib()
                .albumes(ord, chip == "bajadas", &buscar)
                .unwrap_or_default()
            {
                items.push(
                    json!({"tipo": "album", "id": format!("{}|{}", a.album, a.artista), "nombre": a.album,
                    "artista": a.artista, "detalle": format!("Álbum · {}", a.artista),
                    "portada": a.portada_de, "portadas": [], "meGusta": false, "url": ""}),
                );
            }
        }
        let vista = {
            let v = Biblioteca::ajustes().texto("biblioteca_vista");
            if v == "cuadricula" { v } else { "lista".into() }
        };
        let v = json!({"chip": chip, "orden": orden, "buscar": buscar, "vista": vista, "items": items});
        self.set_biblioteca_vista(variante(&v));
    }

    pub fn ver_biblioteca(mut self: Pin<&mut Self>, chip: &QString, orden: &QString, buscar: &QString) {
        let orden = OrdenVista::desde_str(&orden.to_string()).como_str().to_string();
        if orden != self.es().bib_orden {
            guardar_ajuste("biblioteca_orden", json!(orden));
        }
        {
            let e = self.as_mut().em();
            e.bib_chip = chip.to_string();
            e.bib_orden = orden;
            e.bib_buscar = buscar.to_string();
        }
        self.poner_biblioteca();
    }

    pub fn poner_vista_biblioteca(mut self: Pin<&mut Self>, vista: &QString) {
        let v = if vista.to_string() == "cuadricula" {
            "cuadricula"
        } else {
            "lista"
        };
        guardar_ajuste("biblioteca_vista", json!(v));
        self.as_mut().poner_ajustes();
        self.poner_biblioteca();
    }

    // --- letras traducidas y romaji --------------------------------------------------------------------------

    pub fn poner_letra_trad(mut self: Pin<&mut Self>) {
        let (estado, ruta, trad) = {
            let e = self.es();
            (e.trad_estado.clone(), e.letra_ruta.clone(), e.trad.clone())
        };
        let t = trad.unwrap_or_default();
        let v = json!({
            "estado": estado, "ruta": ruta, "idioma": t.idioma,
            "hayTraduccion": t.hay_traduccion(), "hayRomaji": t.hay_romaji(),
            "traduccion": t.traduccion, "romaji": t.romaji,
        });
        self.as_mut().set_letra_trad(variante(&v));
    }

    /// Reinicia lo traducido (cambió la canción o su letra).
    pub fn olvidar_traduccion(mut self: Pin<&mut Self>) {
        let e = self.as_mut().em();
        e.trad_vuelta += 1;
        e.trad = None;
        e.trad_estado = "nada".into();
        self.poner_letra_trad();
    }

    /// Pide la traducción y la pronunciación de la letra que se ve (de la caché si ya está; si no, en un hilo).
    pub fn traducir_letra(mut self: Pin<&mut Self>) {
        let (lineas, (titulo, artista, dur), ya) = {
            let e = self.es();
            (
                e.letra_lineas
                    .iter()
                    .map(|l| l.texto.clone())
                    .collect::<Vec<String>>(),
                e.letra_meta.clone(),
                e.trad.is_some() && e.trad_estado == "lista",
            )
        };
        if lineas.iter().all(|l| l.trim().is_empty()) {
            self.as_mut().em().trad_estado = "nada".into();
            self.poner_letra_trad();
            return;
        }
        if ya || self.es().trad_estado == "cargando" {
            return;
        }
        if let Some((_, t)) = letra_falsa() {
            let e = self.as_mut().em();
            e.trad = Some(t);
            e.trad_estado = "lista".into();
            self.poner_letra_trad();
            return;
        }
        let carpeta = rutas::cache().join("letras");
        if let Some(t) = traducir::guardada(&carpeta, &titulo, &artista, dur, &lineas) {
            let e = self.as_mut().em();
            e.trad = Some(t);
            e.trad_estado = "lista".into();
            self.poner_letra_trad();
            return;
        }
        if self.es().sin_red {
            self.as_mut().em().trad_estado = "sin_conexion".into();
            self.poner_letra_trad();
            return;
        }
        let vuelta = {
            let e = self.as_mut().em();
            e.trad_vuelta += 1;
            e.trad_estado = "cargando".into();
            e.trad_vuelta
        };
        self.as_mut().poner_letra_trad();
        lanzar(
            self.qt_thread(),
            move || traducir::de(&carpeta, &titulo, &artista, dur, &lineas),
            move |mut obj, r: Result<Traduccion, String>| {
                if vuelta != obj.es().trad_vuelta {
                    return;
                }
                let e = obj.as_mut().em();
                match r {
                    Ok(t) => {
                        e.trad = Some(t);
                        e.trad_estado = "lista".into();
                    }
                    Err(_) => e.trad_estado = "sin_conexion".into(),
                }
                obj.poner_letra_trad();
            },
        );
    }

    pub fn poner_modo_letra(mut self: Pin<&mut Self>, modo: &QString) {
        let m = match modo.to_string().as_str() {
            "traduccion" => "traduccion",
            "pronunciacion" => "pronunciacion",
            _ => "original",
        };
        guardar_ajuste("letra_modo", json!(m));
        self.as_mut().poner_ajustes();
        if m != "original" {
            self.traducir_letra();
        }
    }

    // --- Tu 2026 ---------------------------------------------------------------------------------------------

    fn wrapped_a_json(&self, w: &Wrapped) -> Value {
        let b = self.bib();
        let artistas: Vec<Value> = w
            .top_artistas
            .iter()
            .map(|a| {
                let ruta = w
                    .top_canciones
                    .iter()
                    .find(|c| artista_principal(&c.artista) == a.artista || c.artista == a.artista)
                    .map(|c| c.ruta.clone())
                    .or_else(|| {
                        b.canciones_de_artista(&a.artista)
                            .ok()
                            .and_then(|l| l.first().map(|c| c.ruta.clone()))
                    })
                    .unwrap_or_default();
                json!({"artista": a.artista, "minutos": a.minutos, "veces": a.veces, "ruta": ruta})
            })
            .collect();
        let canciones: Vec<Value> = w
            .top_canciones
            .iter()
            .take(10)
            .map(|c| json!({"titulo": c.titulo, "artista": c.artista, "ruta": c.ruta, "veces": c.veces, "minutos": c.minutos}))
            .collect();
        let mes = usize::try_from(w.mes_top).ok().filter(|m| (1..=12).contains(m));
        json!({
            "anio": w.anio, "minutos": w.minutos, "dias": w.dias, "escuchas": w.escuchas, "distintas": w.distintas,
            "topCanciones": canciones, "topArtistas": artistas,
            "mesTop": w.mes_top, "mesNombre": mes.map_or("", |m| MESES[m - 1]), "mesTopMinutos": w.mes_top_minutos,
            "minutosPorMes": w.minutos_por_mes, "horaTop": w.hora_top, "horaTexto": hora_texto(w.hora_top),
            "nocturno": w.nocturno,
        })
    }

    pub fn cargar_wrapped(mut self: Pin<&mut Self>) {
        let anio = wrapped_forzado().or_else(|| wrapped::disponible(fecha::ahora()));
        let Some(anio) = anio else {
            self.as_mut().em().wrapped = None;
            self.set_wrapped_datos(variante(&json!({})));
            return;
        };
        let w = wrapped::wrapped(&self.bib(), anio).unwrap_or_default();
        let v = self.wrapped_a_json(&w);
        self.as_mut().em().wrapped = Some(w);
        self.set_wrapped_datos(variante(&v));
    }

    /// «Tocar tu top 2026»: crea (o actualiza) la playlist y la toca.
    pub fn tocar_top(mut self: Pin<&mut Self>) {
        if self.es().wrapped.is_none() {
            self.as_mut().cargar_wrapped();
        }
        let Some(w) = self.es().wrapped.clone() else {
            return;
        };
        let hecho = wrapped::crear_top(&self.bib(), &w);
        let pid = match hecho {
            Ok(Some(p)) => p,
            _ => {
                self.avisar("Ninguna de tus más escuchadas sigue en tu biblioteca");
                return;
            }
        };
        self.as_mut().recargar();
        self.as_mut().cambio_local();
        let lista = self.bib().canciones_de_playlist(pid).unwrap_or_default();
        let valores: Vec<Value> = lista
            .iter()
            .map(|c| cancion_valor(c, self.es().portadas.get(&c.ruta).map_or("", String::as_str)))
            .collect();
        let nombre = format!("Tu top {}", w.anio);
        let portada = lista.first().map(|c| c.ruta.clone()).unwrap_or_default();
        self.as_mut()
            .anotar_ctx("playlist", &pid.to_string(), &nombre, &portada);
        con_rep(|r| {
            r.poner_origen(&nombre);
            if r.modo_aleatorio() != ModoAleatorio::No {
                r.poner_modo_aleatorio(ModoAleatorio::No);
            }
            r.tocar(&valores, 0);
        });
        self.avisar(&format!("Suena tu top {}", w.anio));
    }

    /// Solo en las pruebas: llena la tabla de escuchas del año con las canciones que haya (más a la primera).
    pub fn probar_sembrar(self: Pin<&mut Self>) {
        if !self.es().prueba {
            return;
        }
        let anio = wrapped_forzado().unwrap_or_else(|| fecha::local(fecha::ahora()).anio);
        let canciones = self
            .bib()
            .canciones("", vortex_player::biblioteca::Orden::Agregada)
            .unwrap_or_default();
        let b = self.bib();
        for (i, c) in canciones.iter().enumerate() {
            let veces = 24usize.saturating_sub(i * 9).max(3);
            for k in 0..veces {
                let mes = if i == 0 { 11 } else { 1 + ((k + i * 4) % 12) as u32 };
                let cuando = fecha::marca_local(anio, mes, 1 + (k % 27) as u32, 22 + (k % 2) as u32, 5);
                let v = cancion_valor(c, "");
                let _ = b.anotar_escucha_json(&v, 200.0, Some(cuando));
            }
        }
    }
}

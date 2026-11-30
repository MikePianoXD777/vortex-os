//! Historial y marcadores de una cuenta, en un SQLite (`almacen.db` en la carpeta de la cuenta).
//! También da las sugerencias de la barra y los «más visitados» de la pestaña nueva.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::path::Path;

/// Una visita (del historial propio o importada).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Visita {
    pub url: String,
    pub titulo: String,
    pub visitas: i64,
    /// Segundos desde 1970.
    pub ultima: i64,
}

/// Un marcador. `carpeta` vacía = la barra de marcadores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Marcador {
    pub url: String,
    pub titulo: String,
    pub carpeta: String,
}

/// Una sugerencia de la barra de direcciones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sugerencia {
    pub url: String,
    pub titulo: String,
    pub marcador: bool,
}

pub struct Almacen {
    db: Connection,
}

const ESQUEMA: &str = "
CREATE TABLE IF NOT EXISTS historial (
    url TEXT PRIMARY KEY,
    titulo TEXT NOT NULL DEFAULT '',
    visitas INTEGER NOT NULL DEFAULT 0,
    ultima INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS historial_ultima ON historial(ultima);
CREATE TABLE IF NOT EXISTS marcadores (
    url TEXT PRIMARY KEY,
    titulo TEXT NOT NULL DEFAULT '',
    carpeta TEXT NOT NULL DEFAULT '',
    creado INTEGER NOT NULL DEFAULT 0
);
";

/// Las direcciones que no se guardan en el historial.
fn se_guarda(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://")) && url.len() <= 4096
}

/// Escapa `%`, `_` y `\` para usar el texto dentro de un LIKE … ESCAPE '\'.
fn escapar_like(t: &str) -> String {
    let mut s = String::with_capacity(t.len() + 2);
    for c in t.chars() {
        if matches!(c, '%' | '_' | '\\') {
            s.push('\\');
        }
        s.push(c);
    }
    s
}

impl Almacen {
    /// Abre (o crea) el almacén en `ruta`.
    pub fn abrir(ruta: &Path) -> rusqlite::Result<Self> {
        if let Some(p) = ruta.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        Self::con(Connection::open(ruta)?)
    }

    /// Un almacén en memoria (pruebas).
    pub fn en_memoria() -> rusqlite::Result<Self> {
        Self::con(Connection::open_in_memory()?)
    }

    fn con(db: Connection) -> rusqlite::Result<Self> {
        // WAL: escribir una visita no traba la lectura de las sugerencias. Caché chica: es un navegador ligero.
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.pragma_update(None, "cache_size", -512)?;
        db.execute_batch(ESQUEMA)?;
        Ok(Self { db })
    }

    /// Anota una visita a `url` en el momento `ahora`.
    pub fn visitar(&self, url: &str, titulo: &str, ahora: i64) -> rusqlite::Result<()> {
        if !se_guarda(url) {
            return Ok(());
        }
        self.db.execute(
            "INSERT INTO historial(url, titulo, visitas, ultima) VALUES (?1, ?2, 1, ?3)
             ON CONFLICT(url) DO UPDATE SET visitas = visitas + 1, ultima = ?3,
               titulo = CASE WHEN ?2 <> '' THEN ?2 ELSE titulo END",
            params![url, titulo, ahora],
        )?;
        Ok(())
    }

    /// Pone el título de una página ya visitada (llega después de la visita).
    pub fn poner_titulo(&self, url: &str, titulo: &str) -> rusqlite::Result<()> {
        if titulo.is_empty() {
            return Ok(());
        }
        self.db.execute(
            "UPDATE historial SET titulo = ?2 WHERE url = ?1",
            params![url, titulo],
        )?;
        Ok(())
    }

    /// Suma visitas importadas sin perder las propias (se queda con la fecha más nueva).
    pub fn importar_visitas(&mut self, visitas: &[Visita]) -> rusqlite::Result<usize> {
        let tx = self.db.transaction()?;
        let mut n = 0;
        {
            let mut st = tx.prepare(
                "INSERT INTO historial(url, titulo, visitas, ultima) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(url) DO UPDATE SET visitas = visitas + ?3, ultima = MAX(ultima, ?4),
                   titulo = CASE WHEN titulo = '' THEN ?2 ELSE titulo END",
            )?;
            for v in visitas.iter().filter(|v| se_guarda(&v.url)) {
                st.execute(params![v.url, v.titulo, v.visitas.max(1), v.ultima])?;
                n += 1;
            }
        }
        tx.commit()?;
        Ok(n)
    }

    /// Agrega marcadores importados (los que ya estaban no se tocan).
    pub fn importar_marcadores(&mut self, marcadores: &[Marcador], ahora: i64) -> rusqlite::Result<usize> {
        let tx = self.db.transaction()?;
        let mut n = 0;
        {
            let mut st = tx.prepare(
                "INSERT OR IGNORE INTO marcadores(url, titulo, carpeta, creado) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for m in marcadores {
                n += st.execute(params![m.url, m.titulo, m.carpeta, ahora])?;
            }
        }
        tx.commit()?;
        Ok(n)
    }

    /// Las últimas `n` páginas visitadas, de la más nueva a la más vieja.
    pub fn historial(&self, n: usize) -> rusqlite::Result<Vec<Visita>> {
        let mut st = self
            .db
            .prepare("SELECT url, titulo, visitas, ultima FROM historial ORDER BY ultima DESC LIMIT ?1")?;
        let filas = st.query_map(params![n as i64], |f| {
            Ok(Visita {
                url: f.get(0)?,
                titulo: f.get(1)?,
                visitas: f.get(2)?,
                ultima: f.get(3)?,
            })
        })?;
        filas.collect()
    }

    /// Busca en el historial por dirección o título.
    pub fn buscar_historial(&self, texto: &str, n: usize) -> rusqlite::Result<Vec<Visita>> {
        let patron = format!("%{}%", escapar_like(texto.trim()));
        let mut st = self.db.prepare(
            "SELECT url, titulo, visitas, ultima FROM historial
             WHERE url LIKE ?1 ESCAPE '\\' OR titulo LIKE ?1 ESCAPE '\\'
             ORDER BY ultima DESC LIMIT ?2",
        )?;
        let filas = st.query_map(params![patron, n as i64], |f| {
            Ok(Visita {
                url: f.get(0)?,
                titulo: f.get(1)?,
                visitas: f.get(2)?,
                ultima: f.get(3)?,
            })
        })?;
        filas.collect()
    }

    /// Borra todo el historial (o solo lo de después de `desde`, en segundos).
    pub fn borrar_historial(&self, desde: Option<i64>) -> rusqlite::Result<usize> {
        match desde {
            Some(t) => self
                .db
                .execute("DELETE FROM historial WHERE ultima >= ?1", params![t]),
            None => self.db.execute("DELETE FROM historial", []),
        }
    }

    /// Borra una página del historial.
    pub fn borrar_visita(&self, url: &str) -> rusqlite::Result<()> {
        self.db
            .execute("DELETE FROM historial WHERE url = ?1", params![url])?;
        Ok(())
    }

    /// Los sitios que más visitas (uno por dominio), para los accesos de la pestaña nueva.
    pub fn mas_visitados(&self, n: usize) -> rusqlite::Result<Vec<Visita>> {
        let mut st = self.db.prepare(
            "SELECT url, titulo, visitas, ultima FROM historial ORDER BY visitas DESC, ultima DESC LIMIT 400",
        )?;
        let filas = st.query_map([], |f| {
            Ok(Visita {
                url: f.get(0)?,
                titulo: f.get(1)?,
                visitas: f.get(2)?,
                ultima: f.get(3)?,
            })
        })?;
        let mut vistos = std::collections::HashSet::new();
        let mut out = Vec::new();
        for v in filas {
            let v = v?;
            let d = crate::omnibox::dominio(&v.url);
            if d.is_empty() || !vistos.insert(d.clone()) {
                continue;
            }
            // El acceso va a la portada del sitio, no a la página exacta.
            let esquema = v.url.split("://").next().unwrap_or("https");
            out.push(Visita {
                url: format!(
                    "{esquema}://{}/",
                    v.url
                        .split("://")
                        .nth(1)
                        .and_then(|r| r.split('/').next())
                        .unwrap_or(&d)
                ),
                titulo: d,
                ..v
            });
            if out.len() == n {
                break;
            }
        }
        Ok(out)
    }

    /// Guarda un marcador (si ya estaba, le cambia el título y la carpeta).
    pub fn marcar(&self, url: &str, titulo: &str, carpeta: &str, ahora: i64) -> rusqlite::Result<()> {
        self.db.execute(
            "INSERT INTO marcadores(url, titulo, carpeta, creado) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(url) DO UPDATE SET titulo = ?2, carpeta = ?3",
            params![url, titulo, carpeta, ahora],
        )?;
        Ok(())
    }

    pub fn desmarcar(&self, url: &str) -> rusqlite::Result<()> {
        self.db
            .execute("DELETE FROM marcadores WHERE url = ?1", params![url])?;
        Ok(())
    }

    pub fn es_marcador(&self, url: &str) -> rusqlite::Result<bool> {
        Ok(self
            .db
            .query_row(
                "SELECT 1 FROM marcadores WHERE url = ?1",
                params![url],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// Todos los marcadores, por carpeta y en el orden en que se guardaron.
    pub fn marcadores(&self) -> rusqlite::Result<Vec<Marcador>> {
        let mut st = self
            .db
            .prepare("SELECT url, titulo, carpeta FROM marcadores ORDER BY carpeta, creado, rowid")?;
        let filas = st.query_map([], |f| {
            Ok(Marcador {
                url: f.get(0)?,
                titulo: f.get(1)?,
                carpeta: f.get(2)?,
            })
        })?;
        filas.collect()
    }

    /// Sugerencias para lo escrito: primero marcadores, luego el historial (por visitas y por qué tan
    /// nuevo es); lo que empieza igual que el dominio va arriba.
    pub fn sugerencias(&self, texto: &str, n: usize) -> rusqlite::Result<Vec<Sugerencia>> {
        let t = texto.trim().to_lowercase();
        if t.is_empty() {
            return Ok(Vec::new());
        }
        let patron = format!("%{}%", escapar_like(&t));
        let mut out: Vec<(i64, Sugerencia)> = Vec::new();
        let puntaje = |url: &str, base: i64| -> i64 {
            let d = crate::omnibox::dominio(url);
            if d.starts_with(&t) { base + 1_000_000 } else { base }
        };
        {
            let mut st = self.db.prepare(
                "SELECT url, titulo FROM marcadores
                 WHERE lower(url) LIKE ?1 ESCAPE '\\' OR lower(titulo) LIKE ?1 ESCAPE '\\' LIMIT 50",
            )?;
            for f in st.query_map(params![patron], |f| {
                Ok((f.get::<_, String>(0)?, f.get::<_, String>(1)?))
            })? {
                let (url, titulo) = f?;
                out.push((
                    puntaje(&url, 500_000),
                    Sugerencia {
                        url,
                        titulo,
                        marcador: true,
                    },
                ));
            }
        }
        {
            let mut st = self.db.prepare(
                "SELECT url, titulo, visitas, ultima FROM historial
                 WHERE lower(url) LIKE ?1 ESCAPE '\\' OR lower(titulo) LIKE ?1 ESCAPE '\\'
                 ORDER BY visitas DESC, ultima DESC LIMIT 200",
            )?;
            let ahora = crate::ahora();
            for f in st.query_map(params![patron], |f| {
                Ok((
                    f.get::<_, String>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, i64>(2)?,
                    f.get::<_, i64>(3)?,
                ))
            })? {
                let (url, titulo, visitas, ultima) = f?;
                if out.iter().any(|(_, s)| s.url == url) {
                    continue;
                }
                // Cada visita vale 100; lo de la última semana suma hasta 700 más.
                let dias = ((ahora - ultima).max(0) / 86_400).min(7);
                let base = visitas.min(1000) * 100 + (7 - dias) * 100;
                out.push((
                    puntaje(&url, base),
                    Sugerencia {
                        url,
                        titulo,
                        marcador: false,
                    },
                ));
            }
        }
        out.sort_by_key(|x| std::cmp::Reverse(x.0));
        Ok(out.into_iter().take(n).map(|(_, s)| s).collect())
    }

    /// La dirección que completa lo escrito dentro de la barra (lo más visitado cuyo dominio empieza igual).
    pub fn completar(&self, texto: &str) -> rusqlite::Result<Option<String>> {
        let t = texto.trim().to_lowercase();
        if t.len() < 2 || t.contains(char::is_whitespace) || t.contains('/') {
            return Ok(None);
        }
        Ok(self
            .sugerencias(&t, 8)?
            .into_iter()
            .map(|s| crate::omnibox::dominio(&s.url))
            .find(|d| d.starts_with(&t)))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn historial_y_sugerencias() {
        let a = Almacen::en_memoria().unwrap();
        let ahora = crate::ahora();
        a.visitar("https://www.youtube.com/watch?v=1", "Video", ahora)
            .unwrap();
        a.visitar("https://www.youtube.com/watch?v=1", "", ahora).unwrap();
        a.visitar("https://yahoo.com/", "Yahoo", ahora - 30 * 86_400)
            .unwrap();
        a.visitar("about:blank", "", ahora).unwrap();
        let h = a.historial(10).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].visitas, 2);
        assert_eq!(h[0].titulo, "Video");
        let s = a.sugerencias("y", 5).unwrap();
        assert_eq!(s[0].url, "https://www.youtube.com/watch?v=1");
        assert_eq!(a.completar("you").unwrap().as_deref(), Some("youtube.com"));
        assert_eq!(a.completar("you tu").unwrap(), None);
        // Un 50 % y un guion bajo no son comodines.
        assert!(a.sugerencias("%_", 5).unwrap().is_empty());
        let m = a.mas_visitados(8).unwrap();
        assert_eq!(m[0].url, "https://www.youtube.com/");
        assert_eq!(m[0].titulo, "youtube.com");
    }

    #[test]
    fn marcadores_primero() {
        let mut a = Almacen::en_memoria().unwrap();
        a.visitar("https://github.com/x", "x", 1).unwrap();
        a.marcar("https://github.com/MikePianoXD777", "Mike", "", 1)
            .unwrap();
        assert!(a.es_marcador("https://github.com/MikePianoXD777").unwrap());
        let s = a.sugerencias("git", 5).unwrap();
        assert!(s[0].marcador);
        let n = a
            .importar_marcadores(
                &[
                    Marcador {
                        url: "https://github.com/MikePianoXD777".into(),
                        titulo: "otro".into(),
                        carpeta: "".into(),
                    },
                    Marcador {
                        url: "https://neusco.mx/".into(),
                        titulo: "Neusco".into(),
                        carpeta: "Trabajo".into(),
                    },
                ],
                2,
            )
            .unwrap();
        assert_eq!(n, 1);
        assert_eq!(a.marcadores().unwrap().len(), 2);
        a.desmarcar("https://neusco.mx/").unwrap();
        assert_eq!(a.marcadores().unwrap().len(), 1);
        a.importar_visitas(&[Visita {
            url: "https://github.com/x".into(),
            titulo: "".into(),
            visitas: 4,
            ultima: 9,
        }])
        .unwrap();
        let h = a.historial(5).unwrap();
        assert_eq!((h[0].visitas, h[0].ultima, h[0].titulo.as_str()), (5, 9, "x"));
        assert_eq!(a.borrar_historial(None).unwrap(), 1);
    }
}

//! Importar marcadores e historial de otros navegadores: Firefox (`places.sqlite`) y los de la familia
//! Chromium: Brave, Chrome, Chromium, Vivaldi y Edge (`Bookmarks` en JSON e `History` en SQLite), también
//! los de Flatpak. Las bases se copian antes de abrirlas: el navegador puede estar abierto y tenerlas trabadas.
//! También las sesiones abiertas (cookies, ver [`crate::galletas`]) y, en los Chromium, el nombre de cada
//! perfil (de su `Local State`), para traer cada perfil de Brave como una cuenta.

use crate::almacen::{Marcador, Visita};
use crate::galletas::{self, Galleta};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Firefox,
    Chromium,
}

/// Un navegador (y perfil suyo) del que se puede importar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fuente {
    /// Lo que se lee en el botón: «Brave», «Brave (Trabajo)», «Firefox»…
    pub nombre: String,
    /// «Brave», «Firefox»…
    pub navegador: String,
    /// El nombre del perfil en ese navegador («Persona 1», «Trabajo», «default-release»).
    pub perfil: String,
    /// Para los Chromium: con qué nombre guarda su contraseña en el llavero («brave», «chrome»…).
    pub llavero: Option<String>,
    pub tipo: Tipo,
    /// La carpeta del perfil de ese navegador.
    pub carpeta: PathBuf,
}

#[derive(Debug, Default)]
pub struct Importado {
    pub marcadores: Vec<Marcador>,
    pub visitas: Vec<Visita>,
    pub galletas: Vec<Galleta>,
    /// Las contraseñas guardadas.
    pub claves: Vec<crate::contrasenas::Clave>,
    /// Si las contraseñas no se pudieron traer, por qué (p. ej. Firefox con contraseña principal).
    pub aviso_claves: Option<String>,
}

/// Máximo de páginas del historial que se traen (las más nuevas).
const MAX_VISITAS: i64 = 20_000;

/// Los navegadores de la familia Chromium: (nombre, carpeta relativa a HOME, nombre en el llavero).
const CHROMIUM: [(&str, &str, &str); 10] = [
    ("Brave", ".config/BraveSoftware/Brave-Browser", "brave"),
    (
        "Brave (Flatpak)",
        ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser",
        "brave",
    ),
    ("Chrome", ".config/google-chrome", "chrome"),
    (
        "Chrome (Flatpak)",
        ".var/app/com.google.Chrome/config/google-chrome",
        "chrome",
    ),
    ("Chromium", ".config/chromium", "chromium"),
    (
        "Chromium (Flatpak)",
        ".var/app/org.chromium.Chromium/config/chromium",
        "chromium",
    ),
    ("Vivaldi", ".config/vivaldi", "vivaldi"),
    ("Edge", ".config/microsoft-edge", "microsoft-edge"),
    (
        "Edge (Flatpak)",
        ".var/app/com.microsoft.Edge/config/microsoft-edge",
        "microsoft-edge",
    ),
    ("Opera", ".config/opera", "opera"),
];

const FIREFOX: [(&str, &str); 4] = [
    ("Firefox", ".mozilla/firefox"),
    ("Firefox", ".config/mozilla/firefox"),
    (
        "Firefox (Flatpak)",
        ".var/app/org.mozilla.firefox/.mozilla/firefox",
    ),
    ("LibreWolf", ".librewolf"),
];

fn tamano(p: &Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

/// Los nombres que le pusiste a cada perfil de un Chromium («Profile 1» → «Trabajo»), de su `Local State`.
fn nombres_de_perfiles(raiz: &Path) -> std::collections::HashMap<String, String> {
    std::fs::read_to_string(raiz.join("Local State"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| {
            v.pointer("/profile/info_cache")
                .and_then(Value::as_object)
                .cloned()
        })
        .map(|m| {
            m.into_iter()
                .filter_map(|(dir, info)| {
                    let n = info.get("name").and_then(Value::as_str)?.trim().to_string();
                    (!n.is_empty()).then_some((dir, n))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn hay_perfil_firefox(raiz: &Path) -> bool {
    std::fs::read_dir(raiz).is_ok_and(|d| d.flatten().any(|e| e.path().join("places.sqlite").is_file()))
}

/// Los navegadores instalados en `home` de los que hay algo que importar.
pub fn detectar(home: &Path) -> Vec<Fuente> {
    let mut out = Vec::new();
    for (nombre, rel) in FIREFOX {
        let raiz = home.join(rel);
        let Ok(dir) = std::fs::read_dir(&raiz) else {
            continue;
        };
        let mut perfiles: Vec<PathBuf> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("places.sqlite").is_file())
            .collect();
        // El perfil que más usas primero (el de historial más grande).
        perfiles.sort_by_key(|p| std::cmp::Reverse(tamano(&p.join("places.sqlite"))));
        let varios = perfiles.len() > 1;
        // El Firefox de ahora guarda sus perfiles en ~/.config/mozilla y a veces deja los de antes en ~/.mozilla.
        let etiqueta =
            if rel == ".mozilla/firefox" && hay_perfil_firefox(&home.join(".config/mozilla/firefox")) {
                "Firefox (carpeta vieja)"
            } else {
                nombre
            };
        for p in perfiles {
            let perfil = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            // «abcd1234.default-release» → «default-release».
            let corto = perfil.split_once('.').map(|(_, r)| r).unwrap_or(perfil);
            out.push(Fuente {
                nombre: if varios {
                    format!("{etiqueta} ({corto})")
                } else {
                    etiqueta.to_string()
                },
                navegador: nombre.to_string(),
                perfil: corto.to_string(),
                llavero: None,
                tipo: Tipo::Firefox,
                carpeta: p,
            });
        }
    }
    for (nombre, rel, llavero) in CHROMIUM {
        let raiz = home.join(rel);
        let nombres = nombres_de_perfiles(&raiz);
        let Ok(dir) = std::fs::read_dir(&raiz) else {
            continue;
        };
        let mut perfiles: Vec<PathBuf> = dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                (n == "Default" || n.starts_with("Profile "))
                    && (p.join("Bookmarks").is_file() || p.join("History").is_file())
            })
            .collect();
        perfiles.sort();
        let varios = perfiles.len() > 1;
        for p in perfiles {
            let carpeta = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            let perfil = nombres.get(&carpeta).cloned().unwrap_or(carpeta);
            out.push(Fuente {
                nombre: if varios {
                    format!("{nombre} ({perfil})")
                } else {
                    nombre.to_string()
                },
                navegador: nombre.to_string(),
                perfil,
                llavero: Some(llavero.to_string()),
                tipo: Tipo::Chromium,
                carpeta: p,
            });
        }
    }
    out
}

/// El navegador que usas de verdad: el de historial más reciente.
pub fn mas_usado(fuentes: &[Fuente]) -> Option<&Fuente> {
    fuentes.iter().max_by_key(|f| {
        let base = match f.tipo {
            Tipo::Firefox => f.carpeta.join("places.sqlite"),
            Tipo::Chromium => f.carpeta.join("History"),
        };
        std::fs::metadata(base).and_then(|m| m.modified()).ok()
    })
}

/// Copia una base SQLite (y su WAL) a una carpeta temporal y la abre solo para leer.
fn abrir_copia(original: &Path, tmp: &Path) -> rusqlite::Result<Connection> {
    let _ = std::fs::create_dir_all(tmp);
    let destino = tmp.join("copia.sqlite");
    let _ = std::fs::remove_file(tmp.join("copia.sqlite-wal"));
    std::fs::copy(original, &destino).map_err(|e| {
        rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
            Some(e.to_string()),
        )
    })?;
    let wal = PathBuf::from(format!("{}-wal", original.display()));
    if wal.is_file() {
        let _ = std::fs::copy(&wal, tmp.join("copia.sqlite-wal"));
    }
    // Lectura y escritura sobre la copia: SQLite necesita escribir para aplicar el WAL.
    Connection::open_with_flags(&destino, OpenFlags::SQLITE_OPEN_READ_WRITE)
}

/// Lee los marcadores, el historial y las sesiones de una fuente. `tmp` es una carpeta de trabajo (se
/// borra al final). Para descifrar las sesiones de un Chromium le pide su contraseña al llavero.
pub fn leer(fuente: &Fuente, tmp: &Path) -> Importado {
    let mut claves = Vec::new();
    if let Some(c) = fuente
        .llavero
        .as_deref()
        .and_then(galletas::contrasena_del_llavero)
    {
        claves.push(galletas::clave(&c));
    }
    claves.push(galletas::clave_sin_llavero());
    leer_con(fuente, tmp, &claves)
}

/// Como [`leer`], con las claves de las cookies ya dadas (las pruebas no tocan el llavero).
pub fn leer_con(fuente: &Fuente, tmp: &Path, claves: &[[u8; 16]]) -> Importado {
    let mut r = match fuente.tipo {
        Tipo::Firefox => leer_firefox(&fuente.carpeta, tmp),
        Tipo::Chromium => leer_chromium(&fuente.carpeta, tmp),
    };
    let ahora = crate::ahora();
    let tmp_g = tmp.join("galletas");
    r.galletas = match fuente.tipo {
        Tipo::Firefox => abrir_copia(&fuente.carpeta.join("cookies.sqlite"), &tmp_g)
            .map(|db| galletas::leer_firefox(&db, ahora))
            .unwrap_or_default(),
        Tipo::Chromium => {
            let nueva = fuente.carpeta.join("Network/Cookies");
            let base = if nueva.is_file() {
                nueva
            } else {
                fuente.carpeta.join("Cookies")
            };
            abrir_copia(&base, &tmp_g)
                .map(|db| galletas::leer_chromium(&db, claves, ahora))
                .unwrap_or_default()
        }
    };
    let tmp_c = tmp.join("claves");
    match fuente.tipo {
        Tipo::Firefox => {
            let json = std::fs::read_to_string(fuente.carpeta.join("logins.json")).ok();
            let key4 = abrir_copia(&fuente.carpeta.join("key4.db"), &tmp_c).ok();
            if let (Some(json), Some(key4)) = (json, key4) {
                match crate::claves_firefox::leer(&key4, &json, b"") {
                    Ok(c) => r.claves = c,
                    Err(crate::claves_firefox::ErrorFirefox::ContrasenaPrincipal) => {
                        r.aviso_claves = Some(format!(
                            "{} tiene contraseña principal: quítala en sus ajustes (Contraseñas) para traer tus contraseñas.",
                            fuente.navegador
                        ))
                    }
                    Err(_) => {
                        r.aviso_claves = Some(format!(
                            "No se pudieron leer las contraseñas de {}.",
                            fuente.navegador
                        ))
                    }
                }
            }
        }
        Tipo::Chromium => {
            if let Ok(db) = abrir_copia(&fuente.carpeta.join("Login Data"), &tmp_c) {
                r.claves = crate::contrasenas::leer_chromium(&db, claves);
            }
        }
    }
    let _ = std::fs::remove_dir_all(tmp);
    r
}

fn leer_firefox(perfil: &Path, tmp: &Path) -> Importado {
    let mut out = Importado::default();
    let Ok(db) = abrir_copia(&perfil.join("places.sqlite"), tmp) else {
        return out;
    };
    // Las carpetas de fábrica de Firefox (menú, barra, otros, móvil) se cuentan como «sin carpeta».
    if let Ok(mut st) = db.prepare(
        "SELECT p.url, COALESCE(b.title, p.title, ''),
                CASE WHEN padre.guid IN ('menu________', 'toolbar_____', 'unfiled_____', 'mobile______', 'root________')
                     THEN '' ELSE COALESCE(padre.title, '') END
         FROM moz_bookmarks b
         JOIN moz_places p ON p.id = b.fk
         LEFT JOIN moz_bookmarks padre ON padre.id = b.parent
         WHERE b.type = 1 AND p.url NOT LIKE 'place:%'
         ORDER BY b.parent, b.position",
    ) && let Ok(filas) = st.query_map([], |f| {
        Ok(Marcador {
            url: f.get(0)?,
            titulo: f.get(1)?,
            carpeta: f.get(2)?,
        })
    }) {
        out.marcadores = filas.flatten().collect();
    }
    if let Ok(mut st) = db.prepare(
        "SELECT url, COALESCE(title, ''), visit_count, last_visit_date FROM moz_places
         WHERE visit_count > 0 AND last_visit_date IS NOT NULL AND hidden = 0
         ORDER BY last_visit_date DESC LIMIT ?1",
    ) && let Ok(filas) = st.query_map([MAX_VISITAS], |f| {
        Ok(Visita {
            url: f.get(0)?,
            titulo: f.get(1)?,
            visitas: f.get(2)?,
            // Microsegundos desde 1970.
            ultima: f.get::<_, i64>(3)? / 1_000_000,
        })
    }) {
        out.visitas = filas.flatten().collect();
    }
    out
}

/// Segundos entre 1601-01-01 (el origen del reloj de Chromium) y 1970-01-01.
pub(crate) const DE_1601_A_1970: i64 = 11_644_473_600;

fn leer_chromium(perfil: &Path, tmp: &Path) -> Importado {
    let mut out = Importado::default();
    if let Ok(texto) = std::fs::read_to_string(perfil.join("Bookmarks"))
        && let Ok(v) = serde_json::from_str::<Value>(&texto)
        && let Some(raices) = v.get("roots").and_then(Value::as_object)
    {
        for clave in ["bookmark_bar", "other", "synced"] {
            if let Some(nodo) = raices.get(clave) {
                recorrer_chromium(nodo, "", true, &mut out.marcadores);
            }
        }
    }
    if let Ok(db) = abrir_copia(&perfil.join("History"), tmp)
        && let Ok(mut st) = db.prepare(
            "SELECT url, COALESCE(title, ''), visit_count, last_visit_time FROM urls
             WHERE hidden = 0 AND visit_count > 0 ORDER BY last_visit_time DESC LIMIT ?1",
        )
        && let Ok(filas) = st.query_map([MAX_VISITAS], |f| {
            Ok(Visita {
                url: f.get(0)?,
                titulo: f.get(1)?,
                visitas: f.get(2)?,
                ultima: (f.get::<_, i64>(3)? / 1_000_000 - DE_1601_A_1970).max(0),
            })
        })
    {
        out.visitas = filas.flatten().collect();
    }
    out
}

fn recorrer_chromium(nodo: &Value, carpeta: &str, raiz: bool, out: &mut Vec<Marcador>) {
    let nombre = nodo.get("name").and_then(Value::as_str).unwrap_or("");
    match nodo.get("type").and_then(Value::as_str) {
        Some("url") => {
            if let Some(url) = nodo.get("url").and_then(Value::as_str) {
                out.push(Marcador {
                    url: url.to_string(),
                    titulo: nombre.to_string(),
                    carpeta: carpeta.to_string(),
                });
            }
        }
        Some("folder") => {
            // La raíz («Barra de favoritos», «Otros favoritos») no cuenta como carpeta.
            let sub = if raiz {
                carpeta.to_string()
            } else if carpeta.is_empty() {
                nombre.to_string()
            } else {
                format!("{carpeta}/{nombre}")
            };
            if let Some(hijos) = nodo.get("children").and_then(Value::as_array) {
                for h in hijos {
                    recorrer_chromium(h, &sub, false, out);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn chromium_y_firefox() {
        let home = tempfile::tempdir().unwrap();
        // Brave con un perfil.
        let brave = home.path().join(".config/BraveSoftware/Brave-Browser/Default");
        std::fs::create_dir_all(&brave).unwrap();
        std::fs::write(
            brave.join("Bookmarks"),
            r#"{"roots":{"bookmark_bar":{"type":"folder","name":"Barra","children":[
                {"type":"url","name":"YouTube","url":"https://youtube.com/"},
                {"type":"folder","name":"Escuela","children":[{"type":"url","name":"Classroom","url":"https://classroom.google.com/"}]}
            ]},"other":{"type":"folder","name":"Otros","children":[]}}}"#,
        )
        .unwrap();
        let db = Connection::open(brave.join("History")).unwrap();
        db.execute_batch(
            "CREATE TABLE urls(id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER, last_visit_time INTEGER, hidden INTEGER);
             INSERT INTO urls VALUES (1, 'https://web.whatsapp.com/', 'WhatsApp', 40, 13400000000000000, 0);
             INSERT INTO urls VALUES (2, 'https://oculta/', '', 1, 13400000000000000, 1);",
        )
        .unwrap();
        drop(db);
        let db = Connection::open(brave.join("Login Data")).unwrap();
        db.execute_batch(
            "CREATE TABLE logins(origin_url TEXT, username_value TEXT, password_value BLOB,
               date_last_used INTEGER, blacklisted_by_user INTEGER);",
        )
        .unwrap();
        db.execute(
            "INSERT INTO logins VALUES ('https://discord.com/login', 'mike', ?1, 0, 0)",
            [crate::galletas::cifrar(
                "de-brave",
                &crate::galletas::clave_sin_llavero(),
                false,
            )],
        )
        .unwrap();
        drop(db);
        // Firefox con un perfil.
        let ff = home.path().join(".mozilla/firefox/abcd.default-release");
        std::fs::create_dir_all(&ff).unwrap();
        let db = Connection::open(ff.join("places.sqlite")).unwrap();
        db.execute_batch(
            "CREATE TABLE moz_places(id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER, last_visit_date INTEGER, hidden INTEGER);
             CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER, parent INTEGER, position INTEGER, title TEXT, guid TEXT);
             INSERT INTO moz_places VALUES (1, 'https://es.wikipedia.org/', 'Wikipedia', 3, 1700000000000000, 0);
             INSERT INTO moz_places VALUES (2, 'place:sort=8', NULL, 0, NULL, 0);
             INSERT INTO moz_bookmarks VALUES (1, 2, NULL, 0, 0, '', 'root________');
             INSERT INTO moz_bookmarks VALUES (2, 2, NULL, 1, 0, 'toolbar', 'toolbar_____');
             INSERT INTO moz_bookmarks VALUES (3, 1, 1, 2, 0, 'Wiki', 'a');
             INSERT INTO moz_bookmarks VALUES (4, 1, 2, 2, 1, 'Recientes', 'b');",
        )
        .unwrap();
        drop(db);

        let fuentes = detectar(home.path());
        assert_eq!(fuentes.len(), 2);
        assert_eq!(fuentes[0].nombre, "Firefox");
        assert_eq!(fuentes[1].nombre, "Brave");

        let tmp = home.path().join("tmp");
        // Sin llavero: las pruebas nunca le preguntan al de verdad.
        let claves = [crate::galletas::clave_sin_llavero()];
        let ff = leer_con(&fuentes[0], &tmp, &claves);
        assert_eq!(ff.marcadores.len(), 1);
        assert_eq!(ff.marcadores[0].titulo, "Wiki");
        assert_eq!(ff.marcadores[0].carpeta, "");
        assert_eq!(ff.visitas[0].ultima, 1_700_000_000);

        let br = leer_con(&fuentes[1], &tmp, &claves);
        assert_eq!(br.marcadores.len(), 2);
        assert_eq!(br.marcadores[1].carpeta, "Escuela");
        assert_eq!(br.visitas.len(), 1);
        assert_eq!(br.visitas[0].ultima, 13_400_000_000 - DE_1601_A_1970);
        assert_eq!(br.claves.len(), 1);
        assert_eq!(br.claves[0].origen, "https://discord.com");
        assert_eq!(br.claves[0].contrasena, "de-brave");
        assert!(!tmp.exists());
    }

    #[test]
    fn perfiles_de_brave_con_nombre_y_sesiones() {
        let home = tempfile::tempdir().unwrap();
        let raiz = home.path().join(".config/BraveSoftware/Brave-Browser");
        for dir in ["Default", "Profile 1"] {
            std::fs::create_dir_all(raiz.join(dir)).unwrap();
            std::fs::write(raiz.join(dir).join("Bookmarks"), r#"{"roots":{}}"#).unwrap();
        }
        std::fs::write(
            raiz.join("Local State"),
            r#"{"profile":{"info_cache":{"Default":{"name":"Personal"},"Profile 1":{"name":"Escuela"}}}}"#,
        )
        .unwrap();
        std::fs::create_dir_all(raiz.join("Profile 1/Network")).unwrap();
        let db = Connection::open(raiz.join("Profile 1/Network/Cookies")).unwrap();
        db.execute_batch(
            "CREATE TABLE meta(key TEXT, value TEXT); INSERT INTO meta VALUES ('version', '24');
             CREATE TABLE cookies(host_key TEXT, name TEXT, value TEXT, encrypted_value BLOB, path TEXT,
               expires_utc INTEGER, is_secure INTEGER, is_httponly INTEGER, samesite INTEGER);",
        )
        .unwrap();
        let k = crate::galletas::clave_sin_llavero();
        db.execute(
            "INSERT INTO cookies VALUES ('.google.com', 'SID', '', ?1, '/', 0, 1, 1, 1)",
            [crate::galletas::cifrar("sesion-de-la-escuela", &k, true)],
        )
        .unwrap();
        drop(db);

        let fuentes = detectar(home.path());
        let nombres: Vec<_> = fuentes
            .iter()
            .map(|f| (f.nombre.as_str(), f.perfil.as_str()))
            .collect();
        assert_eq!(
            nombres,
            [("Brave (Personal)", "Personal"), ("Brave (Escuela)", "Escuela")]
        );
        assert_eq!(fuentes[1].llavero.as_deref(), Some("brave"));
        let leido = leer_con(&fuentes[1], &home.path().join("tmp"), &[k]);
        assert_eq!(leido.galletas.len(), 1);
        assert_eq!(leido.galletas[0].valor, "sesion-de-la-escuela");
    }

    #[test]
    fn firefox_en_la_carpeta_vieja_y_la_nueva() {
        let home = tempfile::tempdir().unwrap();
        for rel in [
            ".mozilla/firefox/a.default-release",
            ".config/mozilla/firefox/b.default-release",
        ] {
            let d = home.path().join(rel);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("places.sqlite"), b"").unwrap();
        }
        let nombres: Vec<_> = detectar(home.path())
            .into_iter()
            .map(|f| (f.nombre, f.navegador))
            .collect();
        assert_eq!(
            nombres,
            [
                ("Firefox (carpeta vieja)".to_string(), "Firefox".to_string()),
                ("Firefox".to_string(), "Firefox".to_string()),
            ]
        );
    }
}

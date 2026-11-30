//! Las contraseñas guardadas: un cofre por cuenta (`contrasenas.db`), cada una cifrada.
//!
//! - Cifrado: AES-256-CBC y HMAC-SHA256 (cifrar y luego firmar), con dos claves que salen de una clave
//!   maestra de 32 bytes al azar. La maestra vive en el llavero del sistema («Vortex Web Safe Storage»,
//!   como «Brave Safe Storage»); si no hay llavero, en un archivo que solo lee tu usuario.
//! - Se guardan por origen (`https://accounts.google.com`): solo se llenan en ese mismo origen.
//! - Se pueden traer de Firefox (`claves_firefox`) y de Brave, Chrome y demás ([`leer_chromium`]).

use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7};
use hmac::{Hmac, Mac};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

type HmacSha256 = Hmac<sha2::Sha256>;

/// Una contraseña guardada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clave {
    /// `https://sitio.com` (con el puerto si no es el de siempre).
    pub origen: String,
    pub usuario: String,
    pub contrasena: String,
    /// Segundos desde 1970 (0 = nunca).
    pub usada: i64,
}

/// Lo que pasó al guardar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guardado {
    Nueva,
    Actualizada,
    /// Ya estaba igual.
    Igual,
}

#[derive(Debug)]
pub enum ErrorCofre {
    Sqlite(rusqlite::Error),
    /// El cofre se cifró con otra clave maestra (el llavero cambió o se borró).
    ClaveEquivocada,
}

impl From<rusqlite::Error> for ErrorCofre {
    fn from(e: rusqlite::Error) -> Self {
        ErrorCofre::Sqlite(e)
    }
}

impl std::fmt::Display for ErrorCofre {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorCofre::Sqlite(e) => write!(f, "{e}"),
            ErrorCofre::ClaveEquivocada => write!(f, "las contraseñas se guardaron con otra clave"),
        }
    }
}

const VERSION: &[u8] = b"vw1";
const PRUEBA: &str = "vortex-web";

pub struct Cofre {
    db: Connection,
    cifrar: [u8; 32],
    firmar: [u8; 32],
}

fn derivar(maestra: &[u8; 32], para: &[u8]) -> [u8; 32] {
    let mut m = <HmacSha256 as Mac>::new_from_slice(maestra).expect("HMAC acepta cualquier clave");
    m.update(para);
    m.finalize().into_bytes().into()
}

/// Bytes al azar del sistema.
pub fn al_azar<const N: usize>() -> [u8; N] {
    use std::io::Read;
    let mut b = [0u8; N];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .expect("/dev/urandom");
    b
}

impl Cofre {
    pub fn abrir(ruta: &Path, maestra: &[u8; 32]) -> Result<Self, ErrorCofre> {
        Self::con(Connection::open(ruta)?, maestra)
    }

    pub fn en_memoria(maestra: &[u8; 32]) -> Result<Self, ErrorCofre> {
        Self::con(Connection::open_in_memory()?, maestra)
    }

    fn con(db: Connection, maestra: &[u8; 32]) -> Result<Self, ErrorCofre> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS claves(
               origen TEXT NOT NULL, usuario TEXT NOT NULL, cifrada BLOB NOT NULL,
               creada INTEGER NOT NULL, usada INTEGER NOT NULL, PRIMARY KEY(origen, usuario));
             CREATE TABLE IF NOT EXISTS nunca(origen TEXT PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v BLOB);",
        )?;
        let c = Cofre {
            db,
            cifrar: derivar(maestra, b"vortex-web cifrar"),
            firmar: derivar(maestra, b"vortex-web firmar"),
        };
        // Una muestra cifrada: si no se descifra, la clave maestra no es la de este cofre.
        let muestra: Option<Vec<u8>> =
            c.db.query_row("SELECT v FROM meta WHERE k = 'prueba'", [], |f| f.get(0))
                .optional()?;
        match muestra {
            Some(m) if c.descifrar(&m).as_deref() == Some(PRUEBA) => {}
            Some(_) => return Err(ErrorCofre::ClaveEquivocada),
            None => {
                c.db.execute(
                    "INSERT INTO meta(k, v) VALUES ('prueba', ?1)",
                    [c.cifrar_texto(PRUEBA)],
                )?;
            }
        }
        Ok(c)
    }

    fn cifrar_texto(&self, texto: &str) -> Vec<u8> {
        cifrar_con(&self.cifrar, &self.firmar, &al_azar(), texto)
    }

    fn descifrar(&self, datos: &[u8]) -> Option<String> {
        if datos.len() < VERSION.len() + 16 + 16 + 32 || !datos.starts_with(VERSION) {
            return None;
        }
        let (cuerpo, firma) = datos.split_at(datos.len() - 32);
        let mut m = <HmacSha256 as Mac>::new_from_slice(&self.firmar).unwrap();
        m.update(cuerpo);
        m.verify_slice(firma).ok()?;
        let iv: [u8; 16] = cuerpo[3..19].try_into().ok()?;
        let mut buf = cuerpo[19..].to_vec();
        let claro = cbc::Decryptor::<aes::Aes256>::new(&self.cifrar.into(), &iv.into())
            .decrypt_padded_mut::<Pkcs7>(&mut buf)
            .ok()?;
        String::from_utf8(claro.to_vec()).ok()
    }

    /// La contraseña que hay para ese usuario en ese origen.
    pub fn que_hay(&self, origen: &str, usuario: &str) -> Option<String> {
        let c: Vec<u8> = self
            .db
            .query_row(
                "SELECT cifrada FROM claves WHERE origen = ?1 AND usuario = ?2",
                params![origen, usuario],
                |f| f.get(0),
            )
            .ok()?;
        self.descifrar(&c)
    }

    pub fn guardar(
        &self,
        origen: &str,
        usuario: &str,
        contrasena: &str,
        ahora: i64,
    ) -> rusqlite::Result<Guardado> {
        let antes = self.que_hay(origen, usuario);
        if antes.as_deref() == Some(contrasena) {
            self.usar(origen, usuario, ahora)?;
            return Ok(Guardado::Igual);
        }
        self.db.execute(
            "INSERT INTO claves(origen, usuario, cifrada, creada, usada) VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT(origen, usuario) DO UPDATE SET cifrada = excluded.cifrada, usada = excluded.usada",
            params![origen, usuario, self.cifrar_texto(contrasena), ahora],
        )?;
        Ok(if antes.is_some() {
            Guardado::Actualizada
        } else {
            Guardado::Nueva
        })
    }

    pub fn usar(&self, origen: &str, usuario: &str, ahora: i64) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE claves SET usada = ?3 WHERE origen = ?1 AND usuario = ?2",
            params![origen, usuario, ahora],
        )?;
        Ok(())
    }

    pub fn borrar(&self, origen: &str, usuario: &str) -> rusqlite::Result<()> {
        self.db.execute(
            "DELETE FROM claves WHERE origen = ?1 AND usuario = ?2",
            params![origen, usuario],
        )?;
        Ok(())
    }

    fn leer(&self, sql: &str, p: &[&dyn rusqlite::ToSql]) -> Vec<Clave> {
        let Ok(mut st) = self.db.prepare(sql) else {
            return Vec::new();
        };
        let Ok(filas) = st.query_map(p, |f| {
            Ok((
                f.get::<_, String>(0)?,
                f.get::<_, String>(1)?,
                f.get::<_, Vec<u8>>(2)?,
                f.get::<_, i64>(3)?,
            ))
        }) else {
            return Vec::new();
        };
        filas
            .flatten()
            .filter_map(|(origen, usuario, c, usada)| {
                Some(Clave {
                    contrasena: self.descifrar(&c)?,
                    origen,
                    usuario,
                    usada,
                })
            })
            .collect()
    }

    /// Las de un origen, la más usada primero.
    pub fn de(&self, origen: &str) -> Vec<Clave> {
        self.leer(
            "SELECT origen, usuario, cifrada, usada FROM claves WHERE origen = ?1
             ORDER BY usada DESC, usuario",
            &[&origen],
        )
    }

    /// Todas, por sitio.
    pub fn todas(&self) -> Vec<Clave> {
        self.leer(
            "SELECT origen, usuario, cifrada, usada FROM claves ORDER BY origen, usuario",
            &[],
        )
    }

    pub fn cuantas(&self) -> usize {
        self.db
            .query_row("SELECT COUNT(*) FROM claves", [], |f| f.get::<_, i64>(0))
            .unwrap_or(0) as usize
    }

    /// Trae contraseñas de otro navegador. Las que ya tienes no se tocan. Devuelve cuántas entraron.
    pub fn importar(&mut self, claves: &[Clave], ahora: i64) -> rusqlite::Result<usize> {
        let mut n = 0;
        let tx = self.db.transaction()?;
        for c in claves {
            if c.contrasena.is_empty() {
                continue;
            }
            let ya: bool = tx
                .query_row(
                    "SELECT 1 FROM claves WHERE origen = ?1 AND usuario = ?2",
                    params![c.origen, c.usuario],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();
            if ya {
                continue;
            }
            // `self.cifrar_texto` no se puede: la transacción tiene prestado `self.db`.
            let cifrada = cifrar_con(&self.cifrar, &self.firmar, &al_azar(), &c.contrasena);
            let usada = if c.usada > 0 { c.usada } else { ahora };
            tx.execute(
                "INSERT INTO claves(origen, usuario, cifrada, creada, usada) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![c.origen, c.usuario, cifrada, ahora, usada],
            )?;
            n += 1;
        }
        tx.commit()?;
        Ok(n)
    }

    pub fn nunca(&self, origen: &str) -> rusqlite::Result<()> {
        self.db
            .execute("INSERT OR IGNORE INTO nunca(origen) VALUES (?1)", [origen])?;
        Ok(())
    }

    pub fn es_nunca(&self, origen: &str) -> bool {
        self.db
            .query_row("SELECT 1 FROM nunca WHERE origen = ?1", [origen], |_| Ok(()))
            .is_ok()
    }
}

fn cifrar_con(cifrar: &[u8; 32], firmar: &[u8; 32], iv: &[u8; 16], texto: &str) -> Vec<u8> {
    let n = texto.len();
    let mut buf = texto.as_bytes().to_vec();
    buf.resize(n + 16, 0);
    let cifrado = cbc::Encryptor::<aes::Aes256>::new(cifrar.into(), iv.into())
        .encrypt_padded_mut::<Pkcs7>(&mut buf, n)
        .expect("cabe con un bloque de más")
        .to_vec();
    let mut out = VERSION.to_vec();
    out.extend_from_slice(iv);
    out.extend(cifrado);
    let mut m = <HmacSha256 as Mac>::new_from_slice(firmar).unwrap();
    m.update(&out);
    out.extend_from_slice(&m.finalize().into_bytes());
    out
}

/// `https://Sitio.com:443/entrar?x` → `https://sitio.com`. Solo http y https.
pub fn origen(url: &str) -> Option<String> {
    let (esquema, resto) = url.split_once("://")?;
    let esquema = esquema.to_ascii_lowercase();
    if esquema != "http" && esquema != "https" {
        return None;
    }
    let anfitrion = resto.split(['/', '?', '#']).next()?;
    // Sin «usuario:contraseña@».
    let anfitrion = anfitrion.rsplit('@').next()?.to_ascii_lowercase();
    if anfitrion.is_empty() {
        return None;
    }
    let (h, puerto) = match anfitrion.strip_prefix('[') {
        // IPv6: «[::1]:8080».
        Some(r) => {
            let (dentro, resto) = r.split_once(']')?;
            (format!("[{dentro}]"), resto.strip_prefix(':').unwrap_or(""))
        }
        None => match anfitrion.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), p),
            None => (anfitrion.clone(), ""),
        },
    };
    let de_siempre =
        puerto.is_empty() || (esquema == "https" && puerto == "443") || (esquema == "http" && puerto == "80");
    Some(if de_siempre {
        format!("{esquema}://{h}")
    } else {
        format!("{esquema}://{h}:{puerto}")
    })
}

// ---- La clave maestra --------------------------------------------------------------------------------

const ETIQUETA: &str = "Vortex Web Safe Storage";

fn a_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn de_hex(t: &str) -> Option<[u8; 32]> {
    let t = t.trim();
    if t.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&t[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// La clave maestra: del llavero, del archivo de respaldo o una nueva. `None` si las contraseñas se
/// guardaron en el llavero y ahora no responde (para no hacer otra clave y perderlas).
/// Las pruebas no la usan: nunca tocan el llavero.
pub fn clave_maestra(carpeta: &Path) -> Option<[u8; 32]> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    if let Some(c) = crate::galletas::contrasena_del_llavero("vortex-web")
        && let Some(k) = std::str::from_utf8(&c).ok().and_then(de_hex)
    {
        return Some(k);
    }
    let archivo = carpeta.join("clave-contrasenas");
    if let Some(k) = std::fs::read_to_string(&archivo).ok().and_then(|t| de_hex(&t)) {
        return Some(k);
    }
    let marca = carpeta.join("contrasenas-en-llavero");
    if marca.exists() {
        return None;
    }
    let k: [u8; 32] = al_azar();
    let _ = std::fs::create_dir_all(carpeta);
    let guardada = Command::new("secret-tool")
        .args([
            "store",
            &format!("--label={ETIQUETA}"),
            "application",
            "vortex-web",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
        .and_then(|mut h| {
            h.stdin.take()?.write_all(a_hex(&k).as_bytes()).ok()?;
            h.wait().ok()
        })
        .is_some_and(|s| s.success());
    // Que de verdad se pueda leer de vuelta (hay llaveros que aceptan y no guardan).
    let confirmada = guardada
        && crate::galletas::contrasena_del_llavero("vortex-web")
            .and_then(|c| std::str::from_utf8(&c).ok().and_then(de_hex))
            == Some(k);
    if confirmada {
        let _ = std::fs::write(&marca, b"");
        return Some(k);
    }
    // Sin llavero: un archivo que solo tu usuario puede leer.
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&archivo)
        .ok()?;
    f.write_all(a_hex(&k).as_bytes()).ok()?;
    Some(k)
}

// ---- Brave, Chrome y demás ---------------------------------------------------------------------------

/// Las contraseñas de un `Login Data` de Chromium (ya copiado). Van cifradas como las cookies (`v10`,
/// `v11`), pero sin los 32 bytes del principio.
pub fn leer_chromium(db: &Connection, claves: &[[u8; 16]]) -> Vec<Clave> {
    let Ok(mut st) = db.prepare(
        "SELECT origin_url, username_value, password_value, COALESCE(date_last_used, 0),
                COALESCE(blacklisted_by_user, 0)
         FROM logins",
    ) else {
        return Vec::new();
    };
    let Ok(filas) = st.query_map([], |f| {
        Ok((
            f.get::<_, String>(0)?,
            f.get::<_, String>(1)?,
            f.get::<_, Vec<u8>>(2)?,
            f.get::<_, i64>(3)?,
            f.get::<_, i64>(4)?,
        ))
    }) else {
        return Vec::new();
    };
    filas
        .flatten()
        .filter_map(|(url, usuario, cifrada, usada, nunca)| {
            if nunca != 0 || cifrada.is_empty() {
                return None;
            }
            let contrasena = if cifrada.starts_with(b"v10") || cifrada.starts_with(b"v11") {
                crate::galletas::descifrar(&cifrada, claves, false)?
            } else {
                String::from_utf8(cifrada).ok()?
            };
            Some(Clave {
                origen: origen(&url)?,
                usuario,
                contrasena,
                usada: if usada > 0 {
                    (usada / 1_000_000 - crate::importar::DE_1601_A_1970).max(0)
                } else {
                    0
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn maestra() -> [u8; 32] {
        std::array::from_fn(|i| i as u8)
    }

    #[test]
    fn origenes() {
        assert_eq!(
            origen("https://Accounts.Google.com/v3/signin?x=1").as_deref(),
            Some("https://accounts.google.com")
        );
        assert_eq!(origen("https://a.com:443/").as_deref(), Some("https://a.com"));
        assert_eq!(
            origen("http://localhost:8080/x").as_deref(),
            Some("http://localhost:8080")
        );
        assert_eq!(
            origen("https://yo:secreto@a.com/").as_deref(),
            Some("https://a.com")
        );
        assert_eq!(origen("about:blank"), None);
        assert_eq!(origen("file:///home/x"), None);
    }

    #[test]
    fn cofre_guarda_cifrado() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("contrasenas.db");
        let c = Cofre::abrir(&ruta, &maestra()).unwrap();
        let o = "https://a.com";
        assert_eq!(c.guardar(o, "mike", "uno", 10).unwrap(), Guardado::Nueva);
        assert_eq!(c.guardar(o, "mike", "uno", 11).unwrap(), Guardado::Igual);
        assert_eq!(c.guardar(o, "mike", "dos", 12).unwrap(), Guardado::Actualizada);
        assert_eq!(c.guardar(o, "otro", "tres", 5).unwrap(), Guardado::Nueva);
        let de = c.de(o);
        assert_eq!(de.len(), 2);
        assert_eq!(
            (de[0].usuario.as_str(), de[0].contrasena.as_str()),
            ("mike", "dos")
        );
        assert!(c.de("https://b.com").is_empty());
        drop(c);
        // En el archivo no está la contraseña en claro.
        let crudo = std::fs::read(&ruta).unwrap();
        assert!(!crudo.windows(4).any(|w| w == b"tres"));
        // Con otra clave maestra no abre.
        assert!(matches!(
            Cofre::abrir(&ruta, &[7u8; 32]),
            Err(ErrorCofre::ClaveEquivocada)
        ));
        let c = Cofre::abrir(&ruta, &maestra()).unwrap();
        assert_eq!(c.que_hay(o, "otro").as_deref(), Some("tres"));
        c.borrar(o, "otro").unwrap();
        assert_eq!(c.cuantas(), 1);
        assert!(!c.es_nunca("https://banco.com"));
        c.nunca("https://banco.com").unwrap();
        assert!(c.es_nunca("https://banco.com"));
    }

    #[test]
    fn firma_protege() {
        let c = Cofre::en_memoria(&maestra()).unwrap();
        let mut d = c.cifrar_texto("hola");
        assert_eq!(c.descifrar(&d).as_deref(), Some("hola"));
        let n = d.len();
        d[n - 40] ^= 1;
        assert_eq!(c.descifrar(&d), None);
    }

    #[test]
    fn importar_no_pisa() {
        let mut c = Cofre::en_memoria(&maestra()).unwrap();
        c.guardar("https://a.com", "mike", "mia", 1).unwrap();
        let traidas = vec![
            Clave {
                origen: "https://a.com".into(),
                usuario: "mike".into(),
                contrasena: "vieja".into(),
                usada: 0,
            },
            Clave {
                origen: "https://b.com".into(),
                usuario: "mike".into(),
                contrasena: "nueva".into(),
                usada: 50,
            },
        ];
        assert_eq!(c.importar(&traidas, 100).unwrap(), 1);
        assert_eq!(c.que_hay("https://a.com", "mike").as_deref(), Some("mia"));
        assert_eq!(c.de("https://b.com")[0].usada, 50);
    }

    #[test]
    fn login_data_de_chromium() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE logins(origin_url TEXT, username_value TEXT, password_value BLOB,
               date_last_used INTEGER, blacklisted_by_user INTEGER);",
        )
        .unwrap();
        let k = crate::galletas::clave_sin_llavero();
        db.execute(
            "INSERT INTO logins VALUES ('https://www.facebook.com/login/', 'mike@x.com', ?1, 13400000000000000, 0)",
            [crate::galletas::cifrar("clave-fb", &k, false)],
        )
        .unwrap();
        db.execute(
            "INSERT INTO logins VALUES ('https://banco.com/', '', x'', 0, 1)",
            [],
        )
        .unwrap();
        let v = leer_chromium(&db, &[k]);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].origen, "https://www.facebook.com");
        assert_eq!(v[0].usuario, "mike@x.com");
        assert_eq!(v[0].contrasena, "clave-fb");
        assert!(v[0].usada > 1_700_000_000);
    }
}

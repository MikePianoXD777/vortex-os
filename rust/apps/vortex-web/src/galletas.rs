//! Las sesiones abiertas (cookies) de otros navegadores, para que al traer tu perfil de Brave o Firefox
//! sigas con la sesión iniciada en Google, YouTube, WhatsApp, Discord…
//!
//! Firefox las guarda tal cual (`cookies.sqlite`). Los de la familia Chromium (Brave, Chrome…) las
//! cifran con AES-128-CBC: la clave sale con PBKDF2-SHA1 de una contraseña que vive en el llavero del
//! sistema («Brave Safe Storage», prefijo `v11`) o, si no hay llavero, de la contraseña fija «peanuts»
//! (prefijo `v10`). Desde la versión 24 de su base, el texto descifrado empieza con 32 bytes (el SHA-256
//! del dominio) que no son parte del valor.

use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use rusqlite::Connection;

/// Una cookie lista para meterla en el navegador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Galleta {
    /// «.google.com» (vale para los subdominios) o «www.google.com».
    pub dominio: String,
    pub nombre: String,
    pub valor: String,
    pub ruta: String,
    /// Segundos desde 1970; 0 = de sesión (se borra al cerrar).
    pub expira: i64,
    pub segura: bool,
    pub solo_http: bool,
    pub mismo_sitio: MismoSitio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MismoSitio {
    Ninguno,
    Laxo,
    Estricto,
}

/// La clave de AES de una contraseña de Chromium.
pub fn clave(contrasena: &[u8]) -> [u8; 16] {
    let mut k = [0u8; 16];
    pbkdf2::pbkdf2_hmac::<sha1::Sha1>(contrasena, b"saltysalt", 1, &mut k);
    k
}

/// La clave de cuando no hay llavero (`v10`).
pub fn clave_sin_llavero() -> [u8; 16] {
    clave(b"peanuts")
}

/// La contraseña de «<Navegador> Safe Storage» del llavero (`application` = «brave», «chrome»…).
/// Usa `secret-tool`; si no está o el llavero no responde, no hay.
pub fn contrasena_del_llavero(aplicacion: &str) -> Option<Vec<u8>> {
    let salida = std::process::Command::new("secret-tool")
        .args(["lookup", "application", aplicacion])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let mut c = salida.stdout;
    while c.last().is_some_and(|b| *b == b'\n') {
        c.pop();
    }
    (salida.status.success() && !c.is_empty()).then_some(c)
}

const IV: [u8; 16] = [b' '; 16];

/// Descifra un `encrypted_value` de Chromium con la primera clave que funcione.
pub fn descifrar(cifrado: &[u8], claves: &[[u8; 16]], con_hash: bool) -> Option<String> {
    let resto = cifrado
        .strip_prefix(b"v10")
        .or_else(|| cifrado.strip_prefix(b"v11"))?;
    for k in claves {
        let mut buf = resto.to_vec();
        let Ok(claro) =
            cbc::Decryptor::<aes::Aes128>::new(k.into(), &IV.into()).decrypt_padded_mut::<Pkcs7>(&mut buf)
        else {
            continue;
        };
        let claro = if con_hash && claro.len() >= 32 {
            &claro[32..]
        } else {
            claro
        };
        if let Ok(s) = std::str::from_utf8(claro) {
            return Some(s.to_string());
        }
    }
    None
}

/// Cifra como Chromium (solo para las pruebas).
#[cfg(test)]
pub fn cifrar(valor: &str, clave: &[u8; 16], con_hash: bool) -> Vec<u8> {
    use aes::cipher::BlockEncryptMut;
    let mut claro = if con_hash { vec![7u8; 32] } else { Vec::new() };
    claro.extend_from_slice(valor.as_bytes());
    let n = claro.len();
    claro.resize(n + 16, 0);
    let cifrado = cbc::Encryptor::<aes::Aes128>::new(clave.into(), &IV.into())
        .encrypt_padded_mut::<Pkcs7>(&mut claro, n)
        .unwrap()
        .to_vec();
    let mut out = b"v10".to_vec();
    out.extend(cifrado);
    out
}

/// Microsegundos desde 1601 (Chromium) → segundos desde 1970.
fn de_chromium(t: i64) -> i64 {
    if t <= 0 {
        0
    } else {
        (t / 1_000_000 - crate::importar::DE_1601_A_1970).max(0)
    }
}

/// Las cookies de una base `Cookies` de Chromium (ya copiada). Las vencidas no se traen.
pub fn leer_chromium(db: &Connection, claves: &[[u8; 16]], ahora: i64) -> Vec<Galleta> {
    let version: i64 = db
        .query_row("SELECT value FROM meta WHERE key = 'version'", [], |f| {
            f.get::<_, String>(0)
        })
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let con_hash = version >= 24;
    let Ok(mut st) = db.prepare(
        "SELECT host_key, name, value, encrypted_value, path, expires_utc, is_secure, is_httponly, samesite
         FROM cookies",
    ) else {
        return Vec::new();
    };
    let Ok(filas) = st.query_map([], |f| {
        Ok((
            f.get::<_, String>(0)?,
            f.get::<_, String>(1)?,
            f.get::<_, String>(2)?,
            f.get::<_, Vec<u8>>(3)?,
            f.get::<_, String>(4)?,
            f.get::<_, i64>(5)?,
            f.get::<_, i64>(6)?,
            f.get::<_, i64>(7)?,
            f.get::<_, i64>(8)?,
        ))
    }) else {
        return Vec::new();
    };
    filas
        .flatten()
        .filter_map(
            |(dominio, nombre, valor, cifrado, ruta, expira, segura, solo_http, ms)| {
                let valor = if valor.is_empty() && !cifrado.is_empty() {
                    descifrar(&cifrado, claves, con_hash)?
                } else {
                    valor
                };
                let expira = de_chromium(expira);
                if expira != 0 && expira < ahora {
                    return None;
                }
                Some(Galleta {
                    dominio,
                    nombre,
                    valor,
                    ruta: if ruta.is_empty() { "/".into() } else { ruta },
                    expira,
                    segura: segura != 0,
                    solo_http: solo_http != 0,
                    mismo_sitio: match ms {
                        2 => MismoSitio::Estricto,
                        1 => MismoSitio::Laxo,
                        _ => MismoSitio::Ninguno,
                    },
                })
            },
        )
        .collect()
}

/// Las cookies de un `cookies.sqlite` de Firefox (ya copiado), sin las de contenedores.
pub fn leer_firefox(db: &Connection, ahora: i64) -> Vec<Galleta> {
    let Ok(mut st) = db.prepare(
        "SELECT host, name, value, path, expiry, isSecure, isHttpOnly, sameSite FROM moz_cookies
         WHERE originAttributes = ''",
    ) else {
        return Vec::new();
    };
    let Ok(filas) = st.query_map([], |f| {
        Ok((
            f.get::<_, String>(0)?,
            f.get::<_, String>(1)?,
            f.get::<_, String>(2)?,
            f.get::<_, String>(3)?,
            f.get::<_, i64>(4)?,
            f.get::<_, i64>(5)?,
            f.get::<_, i64>(6)?,
            f.get::<_, i64>(7)?,
        ))
    }) else {
        return Vec::new();
    };
    filas
        .flatten()
        .filter_map(|(dominio, nombre, valor, ruta, expira, segura, solo_http, ms)| {
            // Las versiones nuevas guardan milisegundos.
            let expira = if expira > 100_000_000_000 {
                expira / 1000
            } else {
                expira
            };
            if expira != 0 && expira < ahora {
                return None;
            }
            Some(Galleta {
                dominio,
                nombre,
                valor,
                ruta: if ruta.is_empty() { "/".into() } else { ruta },
                expira,
                segura: segura != 0,
                solo_http: solo_http != 0,
                mismo_sitio: match ms {
                    2 => MismoSitio::Estricto,
                    1 => MismoSitio::Laxo,
                    _ => MismoSitio::Ninguno,
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cifrado_de_chromium() {
        let k = clave_sin_llavero();
        let otra = clave(b"otra-contrasena");
        for con_hash in [false, true] {
            let c = cifrar("SID=abc123", &k, con_hash);
            assert_eq!(descifrar(&c, &[otra, k], con_hash).as_deref(), Some("SID=abc123"));
            assert_eq!(descifrar(&c, &[otra], con_hash), None);
        }
        assert_eq!(descifrar(b"xx", &[k], false), None);
    }

    #[test]
    fn base_de_chromium() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE meta(key TEXT, value TEXT); INSERT INTO meta VALUES ('version', '24');
             CREATE TABLE cookies(host_key TEXT, name TEXT, value TEXT, encrypted_value BLOB, path TEXT,
               expires_utc INTEGER, is_secure INTEGER, is_httponly INTEGER, samesite INTEGER);",
        )
        .unwrap();
        let k = clave_sin_llavero();
        // 13_500_000_000_000_000 µs desde 1601 ≈ 2028; 13_000_000_000_000_000 ≈ 2012 (vencida).
        db.execute(
            "INSERT INTO cookies VALUES ('.google.com', 'SID', '', ?1, '/', 13500000000000000, 1, 1, 1)",
            [cifrar("secreto", &k, true)],
        )
        .unwrap();
        db.execute(
            "INSERT INTO cookies VALUES ('vieja.com', 'x', 'y', x'', '', 13000000000000000, 0, 0, -1)",
            [],
        )
        .unwrap();
        let g = leer_chromium(&db, &[k], 1_800_000_000);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].valor, "secreto");
        assert_eq!(g[0].dominio, ".google.com");
        assert!(g[0].segura && g[0].solo_http);
        assert_eq!(g[0].mismo_sitio, MismoSitio::Laxo);
        assert!(g[0].expira > 1_800_000_000);
    }

    #[test]
    fn base_de_firefox() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE moz_cookies(host TEXT, name TEXT, value TEXT, path TEXT, expiry INTEGER,
               isSecure INTEGER, isHttpOnly INTEGER, sameSite INTEGER, originAttributes TEXT);
             INSERT INTO moz_cookies VALUES ('.youtube.com', 'LOGIN', 'si', '/', 2000000000000, 1, 0, 0, '');
             INSERT INTO moz_cookies VALUES ('.youtube.com', 'C', 'contenedor', '/', 2000000000, 1, 0, 0, '^userContextId=1');",
        )
        .unwrap();
        let g = leer_firefox(&db, 1_900_000_000);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].expira, 2_000_000_000);
    }
}

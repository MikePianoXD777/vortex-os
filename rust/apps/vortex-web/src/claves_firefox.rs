//! Las contraseñas de Firefox: `logins.json` (usuario y contraseña cifrados) y `key4.db` (la llave).
//!
//! Así las guarda NSS, la biblioteca de Firefox:
//! - En `key4.db`, `metaData` (id «password») trae una sal global y la frase «password-check» cifrada; si
//!   no se descifra con la contraseña principal vacía, la persona puso una contraseña principal.
//! - En `nssPrivate`, `a11` es la llave cifrada y `a102` su identificador (el mismo que trae cada login).
//! - Ambas van en DER: PBES2 (PBKDF2-SHA256 + AES-256-CBC, cuyo IV de 14 bytes lleva delante `04 0e`) o,
//!   en perfiles muy viejos, pbeWithSha1AndTripleDES-CBC.
//! - Cada usuario y contraseña de `logins.json` es base64 de un DER con el identificador de la llave, el
//!   algoritmo (3DES-CBC o AES-256-CBC), el IV y el texto cifrado.

use crate::contrasenas::{Clave, origen};
use crate::des::TripleDes;
use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use hmac::{Hmac, Mac};
use rusqlite::Connection;
use sha1::{Digest, Sha1};

const OID_PBES2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0d];
const OID_PBKDF2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0c];
const OID_HMAC_SHA1: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x07];
const OID_AES256_CBC: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x2a];
const OID_3DES_CBC: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x03, 0x07];
const OID_PBE_SHA1_3DES: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x05, 0x01, 0x03];

#[derive(Debug, PartialEq, Eq)]
pub enum ErrorFirefox {
    /// Tiene contraseña principal: sin ella no se puede.
    ContrasenaPrincipal,
    /// Algo que no se entiende (perfil dañado o de otro formato).
    Formato,
}

// ---- DER, lo mínimo -----------------------------------------------------------------------------------

/// (etiqueta, contenido, lo que sigue).
fn tlv(d: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&etiqueta, d) = d.split_first()?;
    let (&l, d) = d.split_first()?;
    let (largo, d) = if l < 0x80 {
        (l as usize, d)
    } else {
        let n = (l & 0x7f) as usize;
        if n == 0 || n > 4 || d.len() < n {
            return None;
        }
        let largo = d[..n].iter().fold(0usize, |s, &b| (s << 8) | b as usize);
        (largo, &d[n..])
    };
    if d.len() < largo {
        return None;
    }
    Some((etiqueta, &d[..largo], &d[largo..]))
}

/// Los hijos de una secuencia.
fn hijos(d: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let mut out = Vec::new();
    let mut resto = d;
    while !resto.is_empty() {
        let (t, c, r) = tlv(resto)?;
        out.push((t, c));
        resto = r;
    }
    Some(out)
}

fn secuencia(d: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let (t, c, _) = tlv(d)?;
    if t != 0x30 {
        return None;
    }
    hijos(c)
}

fn entero(c: &[u8]) -> Option<u32> {
    if c.is_empty() || c.len() > 5 {
        return None;
    }
    c.iter()
        .try_fold(0u32, |s, &b| s.checked_mul(256).map(|s| s + b as u32))
}

// ---- Base64 -------------------------------------------------------------------------------------------

pub fn base64(texto: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(texto.len() * 3 / 4);
    let mut acum = 0u32;
    let mut bits = 0;
    for c in texto.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        };
        acum = (acum << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acum >> bits) as u8);
        }
    }
    Some(out)
}

// ---- Descifrar ----------------------------------------------------------------------------------------

fn sha1_de(partes: &[&[u8]]) -> [u8; 20] {
    let mut h = Sha1::new();
    for p in partes {
        h.update(p);
    }
    h.finalize().into()
}

/// La contraseña principal hecha llave: SHA-1 de la sal global y la contraseña; las bases nuevas de la
/// NSS (sal de 48 bytes) usan SHA-384.
fn llave_de_principal(sal_global: &[u8], principal: &[u8]) -> Vec<u8> {
    if sal_global.len() == 48 {
        let mut h = sha2::Sha384::new();
        h.update(sal_global);
        h.update(principal);
        h.finalize().to_vec()
    } else {
        sha1_de(&[sal_global, principal]).to_vec()
    }
}

fn hmac_sha1(clave: &[u8], datos: &[&[u8]]) -> [u8; 20] {
    let mut m = <Hmac<Sha1> as Mac>::new_from_slice(clave).unwrap();
    for d in datos {
        m.update(d);
    }
    m.finalize().into_bytes().into()
}

fn aes256_cbc(clave: &[u8], iv: &[u8], datos: &[u8]) -> Option<Vec<u8>> {
    let mut buf = datos.to_vec();
    let claro = cbc::Decryptor::<aes::Aes256>::new_from_slices(clave, iv)
        .ok()?
        .decrypt_padded_mut::<Pkcs7>(&mut buf)
        .ok()?;
    Some(claro.to_vec())
}

fn tres_des_cbc(clave: &[u8], iv: &[u8], datos: &[u8]) -> Option<Vec<u8>> {
    let k: [u8; 24] = clave.get(..24)?.try_into().ok()?;
    let iv: [u8; 8] = iv.try_into().ok()?;
    TripleDes::new(&k).descifrar_cbc(&iv, datos)
}

/// Descifra un valor de `key4.db` (PBES2 o el 3DES viejo) con la sal global y la contraseña principal.
fn descifrar_pbe(der: &[u8], sal_global: &[u8], principal: &[u8]) -> Option<Vec<u8>> {
    let afuera = secuencia(der)?;
    let [(0x30, algoritmo), (0x04, cifrado)] = afuera.as_slice() else {
        return None;
    };
    let algoritmo = hijos(algoritmo)?;
    let [(0x06, oid), (0x30, parametros)] = algoritmo.as_slice() else {
        return None;
    };
    if *oid == OID_PBES2 {
        let p = hijos(parametros)?;
        let [(0x30, kdf), (0x30, esquema)] = p.as_slice() else {
            return None;
        };
        let kdf = hijos(kdf)?;
        let [(0x06, oid_kdf), (0x30, kdf_p)] = kdf.as_slice() else {
            return None;
        };
        if *oid_kdf != OID_PBKDF2 {
            return None;
        }
        let kdf_p = hijos(kdf_p)?;
        let (&(0x04, sal), resto) = kdf_p.split_first()? else {
            return None;
        };
        let iteraciones = match resto.first() {
            Some((0x02, i)) => entero(i)?,
            _ => return None,
        };
        // El pseudoaleatorio: SHA-256 de fábrica; SHA-1 si lo dice.
        let con_sha1 = resto.iter().any(|(t, c)| {
            *t == 0x30 && hijos(c).is_some_and(|h| h.first().is_some_and(|(_, o)| *o == OID_HMAC_SHA1))
        });
        let esquema = hijos(esquema)?;
        let [(0x06, oid_cifrado), (0x04, iv)] = esquema.as_slice() else {
            return None;
        };
        if *oid_cifrado != OID_AES256_CBC {
            return None;
        }
        let k = llave_de_principal(sal_global, principal);
        let mut clave = [0u8; 32];
        if con_sha1 {
            pbkdf2::pbkdf2_hmac::<Sha1>(&k, sal, iteraciones, &mut clave);
        } else {
            pbkdf2::pbkdf2_hmac::<sha2::Sha256>(&k, sal, iteraciones, &mut clave);
        }
        let iv: Vec<u8> = if iv.len() == 14 {
            [&[0x04, 0x0e][..], iv].concat()
        } else {
            iv.to_vec()
        };
        aes256_cbc(&clave, &iv, cifrado)
    } else if *oid == OID_PBE_SHA1_3DES {
        let p = hijos(parametros)?;
        let [(0x04, sal), ..] = p.as_slice() else {
            return None;
        };
        let hp = sha1_de(&[sal_global, principal]);
        let mut pes = sal.to_vec();
        pes.resize(20.max(sal.len()), 0);
        let chp = sha1_de(&[&hp, sal]);
        let k1 = hmac_sha1(&chp, &[&pes, sal]);
        let tk = hmac_sha1(&chp, &[&pes]);
        let k2 = hmac_sha1(&chp, &[&tk, sal]);
        let k = [k1, k2].concat();
        tres_des_cbc(&k[..24], &k[32..40], cifrado)
    } else {
        None
    }
}

/// Las llaves de `key4.db`: (identificador, llave).
pub type Llaves = Vec<(Vec<u8>, Vec<u8>)>;

pub fn llaves(key4: &Connection, principal: &[u8]) -> Result<Llaves, ErrorFirefox> {
    let (sal, prueba): (Vec<u8>, Vec<u8>) = key4
        .query_row(
            "SELECT item1, item2 FROM metaData WHERE id = 'password'",
            [],
            |f| Ok((f.get(0)?, f.get(1)?)),
        )
        .map_err(|_| ErrorFirefox::Formato)?;
    match descifrar_pbe(&prueba, &sal, principal) {
        Some(c) if c.starts_with(b"password-check") => {}
        _ if principal.is_empty() => return Err(ErrorFirefox::ContrasenaPrincipal),
        _ => return Err(ErrorFirefox::Formato),
    }
    let mut st = key4
        .prepare("SELECT a11, a102 FROM nssPrivate")
        .map_err(|_| ErrorFirefox::Formato)?;
    let filas = st
        .query_map([], |f| Ok((f.get::<_, Vec<u8>>(0)?, f.get::<_, Vec<u8>>(1)?)))
        .map_err(|_| ErrorFirefox::Formato)?;
    let out: Vec<_> = filas
        .flatten()
        .filter_map(|(a11, id)| Some((id, descifrar_pbe(&a11, &sal, principal)?)))
        .collect();
    if out.is_empty() {
        return Err(ErrorFirefox::Formato);
    }
    Ok(out)
}

/// Un usuario o contraseña de `logins.json`.
fn descifrar_login(b64: &str, llaves: &[(Vec<u8>, Vec<u8>)]) -> Option<String> {
    let der = base64(b64)?;
    let s = secuencia(&der)?;
    let [(0x04, id), (0x30, algoritmo), (0x04, cifrado)] = s.as_slice() else {
        return None;
    };
    let algoritmo = hijos(algoritmo)?;
    let [(0x06, oid), (0x04, iv)] = algoritmo.as_slice() else {
        return None;
    };
    // La llave con ese identificador o, si no cuadra ninguno, cualquiera que descifre.
    let mut candidatas: Vec<&Vec<u8>> = llaves.iter().filter(|(i, _)| i == id).map(|(_, k)| k).collect();
    candidatas.extend(llaves.iter().filter(|(i, _)| i != id).map(|(_, k)| k));
    for llave in candidatas {
        let claro = if *oid == OID_3DES_CBC {
            tres_des_cbc(llave, iv, cifrado)
        } else if *oid == OID_AES256_CBC {
            aes256_cbc(llave.get(..32)?, iv, cifrado)
        } else {
            return None;
        };
        if let Some(t) = claro.and_then(|c| String::from_utf8(c).ok()) {
            return Some(t);
        }
    }
    None
}

/// Las contraseñas de un perfil de Firefox (con los archivos ya leídos).
pub fn leer(key4: &Connection, logins_json: &str, principal: &[u8]) -> Result<Vec<Clave>, ErrorFirefox> {
    let llaves = llaves(key4, principal)?;
    let v: serde_json::Value = serde_json::from_str(logins_json).map_err(|_| ErrorFirefox::Formato)?;
    let Some(lista) = v.get("logins").and_then(|l| l.as_array()) else {
        return Ok(Vec::new());
    };
    Ok(lista
        .iter()
        .filter_map(|l| {
            let sitio = l.get("hostname")?.as_str()?;
            let usuario = descifrar_login(l.get("encryptedUsername")?.as_str()?, &llaves)?;
            let contrasena = descifrar_login(l.get("encryptedPassword")?.as_str()?, &llaves)?;
            if contrasena.is_empty() {
                return None;
            }
            let usada = l
                .get("timeLastUsed")
                .and_then(|t| t.as_i64())
                .map(|ms| ms / 1000)
                .unwrap_or(0);
            Some(Clave {
                origen: origen(sitio)?,
                usuario,
                contrasena,
                usada,
            })
        })
        .collect())
}

/// Para armar en las pruebas un `key4.db` y un `logins.json` de mentiras, como los hace Firefox.
#[cfg(test)]
pub(crate) mod armar {
    use super::*;
    use aes::cipher::BlockEncryptMut;

    pub fn der(etiqueta: u8, contenido: &[u8]) -> Vec<u8> {
        let mut out = vec![etiqueta];
        let n = contenido.len();
        if n < 0x80 {
            out.push(n as u8);
        } else if n < 0x100 {
            out.extend([0x81, n as u8]);
        } else {
            out.extend([0x82, (n >> 8) as u8, n as u8]);
        }
        out.extend_from_slice(contenido);
        out
    }

    pub fn seq(partes: &[Vec<u8>]) -> Vec<u8> {
        der(0x30, &partes.concat())
    }

    pub fn aes256_cifrar(clave: &[u8], iv: &[u8], datos: &[u8]) -> Vec<u8> {
        let n = datos.len();
        let mut buf = datos.to_vec();
        buf.resize(n + 16, 0);
        cbc::Encryptor::<aes::Aes256>::new_from_slices(clave, iv)
            .unwrap()
            .encrypt_padded_mut::<Pkcs7>(&mut buf, n)
            .unwrap()
            .to_vec()
    }

    /// PBES2 como lo arma NSS (IV de 14 bytes).
    pub fn pbes2(datos: &[u8], sal_global: &[u8], principal: &[u8]) -> Vec<u8> {
        let sal = [5u8; 32];
        let iv14 = [6u8; 14];
        let k = llave_de_principal(sal_global, principal);
        let mut clave = [0u8; 32];
        pbkdf2::pbkdf2_hmac::<sha2::Sha256>(&k, &sal, 1000, &mut clave);
        let iv = [&[0x04, 0x0e][..], &iv14].concat();
        let cifrado = aes256_cifrar(&clave, &iv, datos);
        seq(&[
            seq(&[
                der(0x06, OID_PBES2),
                seq(&[
                    seq(&[
                        der(0x06, OID_PBKDF2),
                        seq(&[
                            der(0x04, &sal),
                            der(0x02, &[0x03, 0xe8]),
                            der(0x02, &[0x20]),
                            seq(&[
                                der(0x06, &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x02, 0x09]),
                                der(0x05, &[]),
                            ]),
                        ]),
                    ]),
                    seq(&[der(0x06, OID_AES256_CBC), der(0x04, &iv14)]),
                ]),
            ]),
            der(0x04, &cifrado),
        ])
    }

    pub fn a_base64(d: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for t in d.chunks(3) {
            let b = [t[0], *t.get(1).unwrap_or(&0), *t.get(2).unwrap_or(&0)];
            let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
            for i in 0..4 {
                if i <= t.len() {
                    out.push(A[(n >> (18 - 6 * i)) as usize & 63] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    /// Un usuario o contraseña de `logins.json`, con 3DES (como las viejas) o AES (como las nuevas).
    pub fn login(id: &[u8], llave: &[u8], texto: &str, con_aes: bool) -> String {
        let der_ = if con_aes {
            let iv = [3u8; 16];
            seq(&[
                der(0x04, id),
                seq(&[der(0x06, OID_AES256_CBC), der(0x04, &iv)]),
                der(0x04, &aes256_cifrar(&llave[..32], &iv, texto.as_bytes())),
            ])
        } else {
            let iv = [4u8; 8];
            let k: [u8; 24] = llave[..24].try_into().unwrap();
            seq(&[
                der(0x04, id),
                seq(&[der(0x06, OID_3DES_CBC), der(0x04, &iv)]),
                der(0x04, &TripleDes::new(&k).cifrar_cbc(&iv, texto.as_bytes())),
            ])
        };
        a_base64(&der_)
    }
}

#[cfg(test)]
mod pruebas {
    use super::armar::*;
    use super::*;

    const ID: [u8; 16] = [0xf8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];

    fn key4(principal: &[u8], llave: &[u8]) -> Connection {
        key4_con(&[9u8; 20], principal, llave)
    }

    fn key4_con(sal: &[u8], principal: &[u8], llave: &[u8]) -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE metaData(id TEXT PRIMARY KEY, item1, item2);
             CREATE TABLE nssPrivate(a11 BLOB, a102 BLOB);",
        )
        .unwrap();
        db.execute(
            "INSERT INTO metaData VALUES ('password', ?1, ?2)",
            rusqlite::params![sal.to_vec(), pbes2(b"password-check\x02\x02", sal, principal)],
        )
        .unwrap();
        db.execute(
            "INSERT INTO nssPrivate VALUES (?1, ?2)",
            rusqlite::params![pbes2(llave, sal, principal), ID.to_vec()],
        )
        .unwrap();
        db
    }

    #[test]
    fn base64_ida_y_vuelta() {
        for t in [&b""[..], b"a", b"ab", b"abc", b"hola mundo!"] {
            assert_eq!(base64(&a_base64(t)).unwrap(), t);
        }
    }

    #[test]
    fn perfil_con_3des_y_aes() {
        // Una llave de 32: las viejas usan sus primeros 24 bytes con 3DES y las nuevas los 32 con AES.
        let llave: Vec<u8> = (0..32).map(|i| i * 3 + 1).collect();
        let db = key4(b"", &llave);
        let json = serde_json::json!({ "logins": [
            {
                "hostname": "https://accounts.google.com",
                "encryptedUsername": login(&ID, &llave, "mike@gmail.com", false),
                "encryptedPassword": login(&ID, &llave, "contraseña-vieja", false),
                "timeLastUsed": 1_750_000_000_000i64
            },
            {
                "hostname": "https://discord.com",
                "encryptedUsername": login(&ID, &llave, "mike", true),
                "encryptedPassword": login(&ID, &llave, "nueva-AES", true)
            }
        ]})
        .to_string();
        let v = leer(&db, &json, b"").unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].origen, "https://accounts.google.com");
        assert_eq!(v[0].usuario, "mike@gmail.com");
        assert_eq!(v[0].contrasena, "contraseña-vieja");
        assert_eq!(v[0].usada, 1_750_000_000);
        assert_eq!(
            (v[1].usuario.as_str(), v[1].contrasena.as_str()),
            ("mike", "nueva-AES")
        );
    }

    #[test]
    fn con_contrasena_principal() {
        let llave = vec![7u8; 24];
        let db = key4(b"secreta", &llave);
        assert_eq!(
            leer(&db, "{}", b"").unwrap_err(),
            ErrorFirefox::ContrasenaPrincipal
        );
        assert!(leer(&db, r#"{"logins":[]}"#, b"secreta").unwrap().is_empty());
        assert_eq!(leer(&db, "{}", b"otra").unwrap_err(), ErrorFirefox::Formato);
    }

    /// Las bases nuevas de la NSS con contraseña principal: sal de 48 bytes y SHA-384.
    #[test]
    fn con_contrasena_principal_nueva() {
        let db = key4_con(&[3u8; 48], b"maestra", &[7u8; 24]);
        assert_eq!(
            leer(&db, "{}", b"").unwrap_err(),
            ErrorFirefox::ContrasenaPrincipal
        );
        assert!(leer(&db, r#"{"logins":[]}"#, b"maestra").unwrap().is_empty());
    }
}

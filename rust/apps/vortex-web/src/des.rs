//! DES y Triple DES (EDE, CBC), solo para leer las contraseñas que Firefox guardó con 3DES (todas las
//! anteriores a que pasara a AES). Es el algoritmo de FIPS 46-3 tal cual, con sus tablas; se comprueba con
//! el vector de prueba clásico. No se usa para cifrar nada nuevo.

const IP: [u8; 64] = [
    58, 50, 42, 34, 26, 18, 10, 2, 60, 52, 44, 36, 28, 20, 12, 4, 62, 54, 46, 38, 30, 22, 14, 6, 64, 56, 48,
    40, 32, 24, 16, 8, 57, 49, 41, 33, 25, 17, 9, 1, 59, 51, 43, 35, 27, 19, 11, 3, 61, 53, 45, 37, 29, 21,
    13, 5, 63, 55, 47, 39, 31, 23, 15, 7,
];
const FP: [u8; 64] = [
    40, 8, 48, 16, 56, 24, 64, 32, 39, 7, 47, 15, 55, 23, 63, 31, 38, 6, 46, 14, 54, 22, 62, 30, 37, 5, 45,
    13, 53, 21, 61, 29, 36, 4, 44, 12, 52, 20, 60, 28, 35, 3, 43, 11, 51, 19, 59, 27, 34, 2, 42, 10, 50, 18,
    58, 26, 33, 1, 41, 9, 49, 17, 57, 25,
];
const E: [u8; 48] = [
    32, 1, 2, 3, 4, 5, 4, 5, 6, 7, 8, 9, 8, 9, 10, 11, 12, 13, 12, 13, 14, 15, 16, 17, 16, 17, 18, 19, 20,
    21, 20, 21, 22, 23, 24, 25, 24, 25, 26, 27, 28, 29, 28, 29, 30, 31, 32, 1,
];
const P: [u8; 32] = [
    16, 7, 20, 21, 29, 12, 28, 17, 1, 15, 23, 26, 5, 18, 31, 10, 2, 8, 24, 14, 32, 27, 3, 9, 19, 13, 30, 6,
    22, 11, 4, 25,
];
const PC1: [u8; 56] = [
    57, 49, 41, 33, 25, 17, 9, 1, 58, 50, 42, 34, 26, 18, 10, 2, 59, 51, 43, 35, 27, 19, 11, 3, 60, 52, 44,
    36, 63, 55, 47, 39, 31, 23, 15, 7, 62, 54, 46, 38, 30, 22, 14, 6, 61, 53, 45, 37, 29, 21, 13, 5, 28, 20,
    12, 4,
];
const PC2: [u8; 48] = [
    14, 17, 11, 24, 1, 5, 3, 28, 15, 6, 21, 10, 23, 19, 12, 4, 26, 8, 16, 7, 27, 20, 13, 2, 41, 52, 31, 37,
    47, 55, 30, 40, 51, 45, 33, 48, 44, 49, 39, 56, 34, 53, 46, 42, 50, 36, 29, 32,
];
const GIROS: [u32; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];
const S: [[u8; 64]; 8] = [
    [
        14, 4, 13, 1, 2, 15, 11, 8, 3, 10, 6, 12, 5, 9, 0, 7, 0, 15, 7, 4, 14, 2, 13, 1, 10, 6, 12, 11, 9, 5,
        3, 8, 4, 1, 14, 8, 13, 6, 2, 11, 15, 12, 9, 7, 3, 10, 5, 0, 15, 12, 8, 2, 4, 9, 1, 7, 5, 11, 3, 14,
        10, 0, 6, 13,
    ],
    [
        15, 1, 8, 14, 6, 11, 3, 4, 9, 7, 2, 13, 12, 0, 5, 10, 3, 13, 4, 7, 15, 2, 8, 14, 12, 0, 1, 10, 6, 9,
        11, 5, 0, 14, 7, 11, 10, 4, 13, 1, 5, 8, 12, 6, 9, 3, 2, 15, 13, 8, 10, 1, 3, 15, 4, 2, 11, 6, 7, 12,
        0, 5, 14, 9,
    ],
    [
        10, 0, 9, 14, 6, 3, 15, 5, 1, 13, 12, 7, 11, 4, 2, 8, 13, 7, 0, 9, 3, 4, 6, 10, 2, 8, 5, 14, 12, 11,
        15, 1, 13, 6, 4, 9, 8, 15, 3, 0, 11, 1, 2, 12, 5, 10, 14, 7, 1, 10, 13, 0, 6, 9, 8, 7, 4, 15, 14, 3,
        11, 5, 2, 12,
    ],
    [
        7, 13, 14, 3, 0, 6, 9, 10, 1, 2, 8, 5, 11, 12, 4, 15, 13, 8, 11, 5, 6, 15, 0, 3, 4, 7, 2, 12, 1, 10,
        14, 9, 10, 6, 9, 0, 12, 11, 7, 13, 15, 1, 3, 14, 5, 2, 8, 4, 3, 15, 0, 6, 10, 1, 13, 8, 9, 4, 5, 11,
        12, 7, 2, 14,
    ],
    [
        2, 12, 4, 1, 7, 10, 11, 6, 8, 5, 3, 15, 13, 0, 14, 9, 14, 11, 2, 12, 4, 7, 13, 1, 5, 0, 15, 10, 3, 9,
        8, 6, 4, 2, 1, 11, 10, 13, 7, 8, 15, 9, 12, 5, 6, 3, 0, 14, 11, 8, 12, 7, 1, 14, 2, 13, 6, 15, 0, 9,
        10, 4, 5, 3,
    ],
    [
        12, 1, 10, 15, 9, 2, 6, 8, 0, 13, 3, 4, 14, 7, 5, 11, 10, 15, 4, 2, 7, 12, 9, 5, 6, 1, 13, 14, 0, 11,
        3, 8, 9, 14, 15, 5, 2, 8, 12, 3, 7, 0, 4, 10, 1, 13, 11, 6, 4, 3, 2, 12, 9, 5, 15, 10, 11, 14, 1, 7,
        6, 0, 8, 13,
    ],
    [
        4, 11, 2, 14, 15, 0, 8, 13, 3, 12, 9, 7, 5, 10, 6, 1, 13, 0, 11, 7, 4, 9, 1, 10, 14, 3, 5, 12, 2, 15,
        8, 6, 1, 4, 11, 13, 12, 3, 7, 14, 10, 15, 6, 8, 0, 5, 9, 2, 6, 11, 13, 8, 1, 4, 10, 7, 9, 5, 0, 15,
        14, 2, 3, 12,
    ],
    [
        13, 2, 8, 4, 6, 15, 11, 1, 10, 9, 3, 14, 5, 0, 12, 7, 1, 15, 13, 8, 10, 3, 7, 4, 12, 5, 6, 11, 0, 14,
        9, 2, 7, 11, 4, 1, 9, 12, 14, 2, 0, 6, 10, 13, 15, 3, 5, 8, 2, 1, 14, 7, 4, 10, 8, 13, 15, 12, 9, 0,
        3, 5, 6, 11,
    ],
];

/// Reordena los bits según una tabla de FIPS (posición 1 = el bit más alto de una entrada de `ancho`).
fn permutar(entrada: u64, ancho: u32, tabla: &[u8]) -> u64 {
    tabla
        .iter()
        .fold(0, |s, &t| (s << 1) | ((entrada >> (ancho - t as u32)) & 1))
}

/// Las 16 subclaves de 48 bits.
fn subclaves(clave: u64) -> [u64; 16] {
    let k = permutar(clave, 64, &PC1);
    let mut c = (k >> 28) & 0x0fff_ffff;
    let mut d = k & 0x0fff_ffff;
    let mut out = [0u64; 16];
    for (i, &g) in GIROS.iter().enumerate() {
        c = ((c << g) | (c >> (28 - g))) & 0x0fff_ffff;
        d = ((d << g) | (d >> (28 - g))) & 0x0fff_ffff;
        out[i] = permutar((c << 28) | d, 56, &PC2);
    }
    out
}

fn f(r: u64, k: u64) -> u64 {
    let e = permutar(r, 32, &E) ^ k;
    let mut s = 0u64;
    for (i, caja) in S.iter().enumerate() {
        let seis = (e >> (42 - 6 * i)) & 0x3f;
        let fila = ((seis & 0x20) >> 4) | (seis & 1);
        let col = (seis >> 1) & 0xf;
        s = (s << 4) | caja[(fila * 16 + col) as usize] as u64;
    }
    permutar(s, 32, &P)
}

fn bloque(b: u64, ks: &[u64; 16], descifrar: bool) -> u64 {
    let ip = permutar(b, 64, &IP);
    let (mut l, mut r) = (ip >> 32, ip & 0xffff_ffff);
    for i in 0..16 {
        let k = if descifrar { ks[15 - i] } else { ks[i] };
        let nueva = l ^ f(r, k);
        l = r;
        r = nueva;
    }
    permutar((r << 32) | l, 64, &FP)
}

/// Triple DES (EDE) con una clave de 24 bytes.
pub struct TripleDes {
    k1: [u64; 16],
    k2: [u64; 16],
    k3: [u64; 16],
}

impl TripleDes {
    pub fn new(clave: &[u8; 24]) -> Self {
        let parte = |i: usize| u64::from_be_bytes(clave[i * 8..i * 8 + 8].try_into().unwrap());
        TripleDes {
            k1: subclaves(parte(0)),
            k2: subclaves(parte(1)),
            k3: subclaves(parte(2)),
        }
    }

    #[cfg(test)]
    fn cifrar_bloque(&self, b: u64) -> u64 {
        bloque(
            bloque(bloque(b, &self.k1, false), &self.k2, true),
            &self.k3,
            false,
        )
    }

    fn descifrar_bloque(&self, b: u64) -> u64 {
        bloque(bloque(bloque(b, &self.k3, true), &self.k2, false), &self.k1, true)
    }

    /// Descifra en CBC y quita el relleno PKCS#7. `None` si el relleno no cuadra (clave equivocada).
    pub fn descifrar_cbc(&self, iv: &[u8; 8], datos: &[u8]) -> Option<Vec<u8>> {
        if datos.is_empty() || !datos.len().is_multiple_of(8) {
            return None;
        }
        let mut anterior = u64::from_be_bytes(*iv);
        let mut out = Vec::with_capacity(datos.len());
        for trozo in datos.as_chunks::<8>().0 {
            let c = u64::from_be_bytes(*trozo);
            out.extend_from_slice(&(self.descifrar_bloque(c) ^ anterior).to_be_bytes());
            anterior = c;
        }
        quitar_relleno(out, 8)
    }

    /// Cifra en CBC con relleno PKCS#7 (para las pruebas).
    #[cfg(test)]
    pub fn cifrar_cbc(&self, iv: &[u8; 8], datos: &[u8]) -> Vec<u8> {
        let n = 8 - datos.len() % 8;
        let mut claro = datos.to_vec();
        claro.extend(std::iter::repeat_n(n as u8, n));
        let mut anterior = u64::from_be_bytes(*iv);
        let mut out = Vec::with_capacity(claro.len());
        for trozo in claro.as_chunks::<8>().0 {
            let p = u64::from_be_bytes(*trozo);
            anterior = self.cifrar_bloque(p ^ anterior);
            out.extend_from_slice(&anterior.to_be_bytes());
        }
        out
    }
}

/// Quita el relleno PKCS#7 de un bloque de `tam` bytes.
fn quitar_relleno(mut v: Vec<u8>, tam: usize) -> Option<Vec<u8>> {
    let n = *v.last()? as usize;
    if n == 0 || n > tam || n > v.len() || !v[v.len() - n..].iter().all(|&b| b as usize == n) {
        return None;
    }
    v.truncate(v.len() - n);
    Some(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn vector_clasico_de_des() {
        // El ejemplo de siempre (clave 133457799BBCDFF1).
        let ks = subclaves(0x1334_5779_9BBC_DFF1);
        assert_eq!(bloque(0x0123_4567_89AB_CDEF, &ks, false), 0x85E8_1354_0F0A_B405);
        assert_eq!(bloque(0x85E8_1354_0F0A_B405, &ks, true), 0x0123_4567_89AB_CDEF);
    }

    #[test]
    fn triple_des_cbc() {
        // Con las tres claves iguales, 3DES es DES.
        let mut k = [0u8; 24];
        for i in 0..3 {
            k[i * 8..i * 8 + 8].copy_from_slice(&0x1334_5779_9BBC_DFF1u64.to_be_bytes());
        }
        let t = TripleDes::new(&k);
        assert_eq!(t.cifrar_bloque(0x0123_4567_89AB_CDEF), 0x85E8_1354_0F0A_B405);
        let k: [u8; 24] = std::array::from_fn(|i| (i * 7 + 3) as u8);
        let t = TripleDes::new(&k);
        let iv = [9u8; 8];
        let c = t.cifrar_cbc(&iv, b"mi-contrasena-123");
        assert_eq!(c.len(), 24);
        assert_eq!(
            t.descifrar_cbc(&iv, &c).as_deref(),
            Some(&b"mi-contrasena-123"[..])
        );
        let otra = TripleDes::new(&[1u8; 24]);
        assert_ne!(
            otra.descifrar_cbc(&iv, &c).as_deref(),
            Some(&b"mi-contrasena-123"[..])
        );
    }
}

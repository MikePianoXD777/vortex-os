//! Base64 estándar (con `=`), lo único que hace falta: las imágenes van así en MCP y el WebSocket lo usa en su saludo.

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn codificar(datos: &[u8]) -> String {
    let mut s = String::with_capacity(datos.len().div_ceil(3) * 4);
    for t in datos.chunks(3) {
        let n = (u32::from(t[0]) << 16)
            | (u32::from(*t.get(1).unwrap_or(&0)) << 8)
            | u32::from(*t.get(2).unwrap_or(&0));
        s.push(ABC[(n >> 18) as usize & 63] as char);
        s.push(ABC[(n >> 12) as usize & 63] as char);
        s.push(if t.len() > 1 {
            ABC[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        s.push(if t.len() > 2 {
            ABC[n as usize & 63] as char
        } else {
            '='
        });
    }
    s
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn vectores() {
        assert_eq!(super::codificar(b""), "");
        assert_eq!(super::codificar(b"f"), "Zg==");
        assert_eq!(super::codificar(b"fo"), "Zm8=");
        assert_eq!(super::codificar(b"foobar"), "Zm9vYmFy");
    }
}

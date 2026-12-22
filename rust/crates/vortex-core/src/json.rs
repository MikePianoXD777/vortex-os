//! El `json` de Python (`dumps` y `loads`) para los archivos y salidas cuyo orden de claves importa: serde_json (sin
//! `preserve_order`) los ordenaría por nombre. Lo usan los programas que reemplazaron a uno de Python y tienen que
//! escribir lo mismo.

use serde_json::Value;

/// Un valor de JSON con las claves de los objetos en el orden en que se escriben.
#[derive(Debug, Clone)]
pub enum J {
    Obj(Vec<(String, J)>),
    Lista(Vec<J>),
    V(Value),
    /// Un número que serde_json no guarda igual (enteros enormes, NaN, Infinity): se escribe tal cual.
    Num(String),
}

impl From<Value> for J {
    fn from(v: Value) -> Self {
        J::V(v)
    }
}

/// Un objeto con este orden.
pub fn obj<const N: usize>(pares: [(&str, J); N]) -> J {
    J::Obj(pares.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub fn v(x: impl Into<Value>) -> J {
    J::V(x.into())
}

/// `json.dumps(x, ensure_ascii=False)` (separadores «, » y «: ») o, con `indent`, el formato con sangría.
pub fn dumps(j: &J, indent: Option<usize>) -> String {
    match indent {
        Some(n) => dumps_con(j, &" ".repeat(n)),
        None => {
            let mut s = String::new();
            escribir(j, None, 0, &mut s);
            s
        }
    }
}

/// Lo mismo, con la sangría que se diga (por ejemplo un tabulador, `indent="\t"`).
pub fn dumps_con(j: &J, sangria: &str) -> String {
    let mut s = String::new();
    escribir(j, Some(sangria), 0, &mut s);
    s
}

/// Un JSON ya escrito, con lo que no es ASCII como `\uXXXX` (el `ensure_ascii=True` de fábrica de Python).
pub fn solo_ascii(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        if c == '\u{7f}' || c.is_ascii() {
            s.push(c);
        } else {
            let mut b = [0u16; 2];
            for u in c.encode_utf16(&mut b) {
                s.push_str(&format!("\\u{u:04x}"));
            }
        }
    }
    s
}

/// Las claves de todos los objetos en orden alfabético (`sort_keys=True`).
pub fn ordenado(j: &J) -> J {
    match j {
        J::Obj(o) => {
            let mut l: Vec<(String, J)> = o.iter().map(|(k, x)| (k.clone(), ordenado(x))).collect();
            l.sort_by(|a, b| a.0.cmp(&b.0));
            J::Obj(l)
        }
        J::Lista(l) => J::Lista(l.iter().map(ordenado).collect()),
        otro => otro.clone(),
    }
}

/// Un float como lo escribe `repr()` de Python (`1.0`, `0.5`, `1e+16`, `1e-05`).
pub fn flotante(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    // Las cifras más cortas que dan este número. Con dos igual de cerca, Python toma la par y Rust la de arriba: se
    // redondea otra vez con esas mismas cifras (que sí va al par).
    let t = format!("{x:e}");
    let cifras = t
        .bytes()
        .take_while(|b| *b != b'e')
        .filter(u8::is_ascii_digit)
        .count();
    let par = format!("{x:.*e}", cifras - 1);
    let t = if par.parse() == Ok(x) { par } else { t };
    let (m, e) = t.split_once('e').unwrap_or((&t, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    if x != 0.0 && !(-4..16).contains(&e) {
        return format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs());
    }
    // Las mismas cifras sin exponente.
    let decimales = (cifras as i32 - 1 - e).max(1) as usize;
    format!("{x:.decimales$}")
}

impl J {
    /// El valor de una clave (`d.get(clave)`); nada si no es un objeto.
    pub fn get(&self, clave: &str) -> Option<&J> {
        match self {
            J::Obj(o) => o.iter().find(|(k, _)| k == clave).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Pone una clave: en su lugar si ya estaba, al final si es nueva (como un dict).
    pub fn poner(&mut self, clave: &str, valor: J) {
        if let J::Obj(o) = self {
            match o.iter_mut().find(|(k, _)| k == clave) {
                Some(p) => p.1 = valor,
                None => o.push((clave.to_string(), valor)),
            }
        }
    }

    /// Quita una clave y la devuelve (`d.pop(clave, None)`).
    pub fn quitar(&mut self, clave: &str) -> Option<J> {
        match self {
            J::Obj(o) => {
                let i = o.iter().position(|(k, _)| k == clave)?;
                Some(o.remove(i).1)
            }
            _ => None,
        }
    }

    pub fn objeto(&self) -> Option<&[(String, J)]> {
        match self {
            J::Obj(o) => Some(o),
            _ => None,
        }
    }

    pub fn lista(&self) -> Option<&[J]> {
        match self {
            J::Lista(l) => Some(l),
            _ => None,
        }
    }

    pub fn texto(&self) -> Option<&str> {
        match self {
            J::V(Value::String(s)) => Some(s),
            _ => None,
        }
    }

    pub fn nulo(&self) -> bool {
        matches!(self, J::V(Value::Null))
    }

    /// Lo que Python toma por verdadero: no vacío, no cero, no nulo.
    pub fn verdad(&self) -> bool {
        match self {
            J::Obj(o) => !o.is_empty(),
            J::Lista(l) => !l.is_empty(),
            J::Num(_) => true,
            J::V(Value::Null) => false,
            J::V(Value::Bool(b)) => *b,
            J::V(Value::Number(n)) => n.as_f64() != Some(0.0),
            J::V(Value::String(s)) => !s.is_empty(),
            J::V(Value::Array(a)) => !a.is_empty(),
            J::V(Value::Object(o)) => !o.is_empty(),
        }
    }
}

fn numero(j: &J) -> Option<f64> {
    match j {
        J::V(Value::Number(n)) => n.as_f64(),
        J::V(Value::Bool(b)) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

/// `a == b` de Python: los objetos sin importar el orden, y 1 == 1.0 == True.
impl PartialEq for J {
    fn eq(&self, otro: &J) -> bool {
        match (self, otro) {
            (J::Obj(a), J::Obj(b)) => a.len() == b.len() && a.iter().all(|(k, x)| otro.get(k) == Some(x)),
            (J::Lista(a), J::Lista(b)) => a == b,
            (J::Num(a), J::Num(b)) => a == b && a != "NaN",
            (J::V(Value::Number(a)), J::V(Value::Number(b))) if !a.is_f64() && !b.is_f64() => a == b,
            (J::V(a), J::V(b)) => match (numero(self), numero(otro)) {
                (Some(x), Some(y)) => x == y,
                _ => a == b,
            },
            _ => false,
        }
    }
}

fn escalar(v: &Value) -> String {
    match v {
        Value::Number(n) if n.is_f64() => flotante(n.as_f64().unwrap_or(0.0)),
        otro => serde_json::to_string(otro).unwrap_or_default(),
    }
}

fn escribir(j: &J, indent: Option<&str>, nivel: usize, s: &mut String) {
    match j {
        J::V(Value::Array(a)) => {
            let l: Vec<J> = a.iter().cloned().map(J::V).collect();
            escribir(&J::Lista(l), indent, nivel, s)
        }
        J::V(Value::Object(o)) => {
            let l: Vec<(String, J)> = o.iter().map(|(k, v)| (k.clone(), J::V(v.clone()))).collect();
            escribir(&J::Obj(l), indent, nivel, s)
        }
        J::V(x) => s.push_str(&escalar(x)),
        J::Num(t) => s.push_str(t),
        J::Lista(l) => {
            if l.is_empty() {
                s.push_str("[]");
                return;
            }
            s.push('[');
            for (i, x) in l.iter().enumerate() {
                separar(i, indent, nivel + 1, s);
                escribir(x, indent, nivel + 1, s);
            }
            cerrar(indent, nivel, s);
            s.push(']');
        }
        J::Obj(o) => {
            if o.is_empty() {
                s.push_str("{}");
                return;
            }
            s.push('{');
            for (i, (k, x)) in o.iter().enumerate() {
                separar(i, indent, nivel + 1, s);
                s.push_str(&serde_json::to_string(k).unwrap_or_default());
                s.push_str(": ");
                escribir(x, indent, nivel + 1, s);
            }
            cerrar(indent, nivel, s);
            s.push('}');
        }
    }
}

fn separar(i: usize, indent: Option<&str>, nivel: usize, s: &mut String) {
    match indent {
        Some(n) => {
            if i > 0 {
                s.push(',');
            }
            s.push('\n');
            s.push_str(&n.repeat(nivel));
        }
        None => {
            if i > 0 {
                s.push_str(", ");
            }
        }
    }
}

fn cerrar(indent: Option<&str>, nivel: usize, s: &mut String) {
    if let Some(n) = indent {
        s.push('\n');
        s.push_str(&n.repeat(nivel));
    }
}

/// `json.loads` que guarda el orden de las claves (para volver a escribir un archivo como estaba).
pub fn cargar(t: &str) -> Option<J> {
    let b = t.as_bytes();
    let mut i = 0;
    let v = valor(b, &mut i)?;
    espacios(b, &mut i);
    (i == b.len()).then_some(v)
}

fn espacios(b: &[u8], i: &mut usize) {
    while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\n' | b'\r') {
        *i += 1;
    }
}

fn cadena(b: &[u8], i: &mut usize) -> Option<String> {
    let inicio = *i;
    *i += 1;
    while *i < b.len() {
        match b[*i] {
            b'\\' => *i += 2,
            b'"' => {
                *i += 1;
                return serde_json::from_slice(&b[inicio..*i]).ok();
            }
            _ => *i += 1,
        }
    }
    None
}

fn fuera_de_rango(e: &serde_json::Error) -> bool {
    e.to_string().starts_with("number out of range")
}

fn valor(b: &[u8], i: &mut usize) -> Option<J> {
    espacios(b, i);
    match *b.get(*i)? {
        b'{' => {
            *i += 1;
            let mut pares: Vec<(String, J)> = Vec::new();
            espacios(b, i);
            if b.get(*i) == Some(&b'}') {
                *i += 1;
                return Some(J::Obj(pares));
            }
            loop {
                espacios(b, i);
                if b.get(*i) != Some(&b'"') {
                    return None;
                }
                let k = cadena(b, i)?;
                espacios(b, i);
                if b.get(*i) != Some(&b':') {
                    return None;
                }
                *i += 1;
                let v = valor(b, i)?;
                match pares.iter_mut().find(|(x, _)| *x == k) {
                    Some(p) => p.1 = v,
                    None => pares.push((k, v)),
                }
                espacios(b, i);
                match b.get(*i)? {
                    b',' => *i += 1,
                    b'}' => {
                        *i += 1;
                        return Some(J::Obj(pares));
                    }
                    _ => return None,
                }
            }
        }
        b'[' => {
            *i += 1;
            let mut l = Vec::new();
            espacios(b, i);
            if b.get(*i) == Some(&b']') {
                *i += 1;
                return Some(J::Lista(l));
            }
            loop {
                l.push(valor(b, i)?);
                espacios(b, i);
                match b.get(*i)? {
                    b',' => *i += 1,
                    b']' => {
                        *i += 1;
                        return Some(J::Lista(l));
                    }
                    _ => return None,
                }
            }
        }
        b'"' => cadena(b, i).map(|s| J::V(Value::String(s))),
        _ => {
            let inicio = *i;
            while *i < b.len() && !matches!(b[*i], b',' | b']' | b'}' | b' ' | b'\t' | b'\n' | b'\r') {
                *i += 1;
            }
            let t = std::str::from_utf8(&b[inicio..*i]).ok()?;
            if matches!(t, "NaN" | "Infinity" | "-Infinity") {
                return Some(J::Num(t.into()));
            }
            let v = serde_json::from_str::<Value>(t);
            if !t.starts_with(|c: char| c == '-' || c.is_ascii_digit()) {
                return v.ok().map(J::V);
            }
            if !t.contains(['.', 'e', 'E']) {
                // Un entero: serde_json confirma la forma; si no cabe en 64 bits se guarda como está escrito.
                return match v {
                    Ok(Value::Number(n)) if t != "-0" && n.is_f64() => Some(J::Num(t.into())),
                    Ok(_) if t == "-0" => Some(J::V(0.into())),
                    Ok(v) => Some(J::V(v)),
                    Err(e) if fuera_de_rango(&e) => Some(J::Num(t.into())),
                    Err(_) => None,
                };
            }
            match v {
                // `parse` redondea bien siempre; serde_json (sin float_roundtrip) puede fallar en la última cifra.
                Ok(_) => t.parse::<f64>().ok().map(|x| J::V(x.into())),
                Err(e) if fuera_de_rango(&e) => Some(J::Num(
                    if t.starts_with('-') {
                        "-Infinity"
                    } else {
                        "Infinity"
                    }
                    .into(),
                )),
                Err(_) => None,
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn como_python() {
        let o = obj([
            ("class", v("kitty")),
            ("pid", v(42)),
            ("size", v(json!([1920, 1080]))),
            ("x", v(json!(null))),
        ]);
        assert_eq!(
            dumps(&o, None),
            r#"{"class": "kitty", "pid": 42, "size": [1920, 1080], "x": null}"#
        );
        assert_eq!(
            dumps(&o, Some(1)),
            "{\n \"class\": \"kitty\",\n \"pid\": 42,\n \"size\": [\n  1920,\n  1080\n ],\n \"x\": null\n}"
        );
        assert_eq!(dumps(&J::Lista(vec![]), Some(1)), "[]");
        assert_eq!(dumps(&v(json!("ñandú")), None), "\"ñandú\"");
        assert_eq!(dumps(&v(json!(1.0)), None), "1.0");
    }

    #[test]
    fn cargar_guarda_el_orden() {
        let j = cargar(r#" {"b": 1, "a": [1, {"z": null, "y": "ñ\"x"}], "b": 2, "c": {}} "#).unwrap();
        assert_eq!(
            dumps(&j, None),
            r#"{"b": 2, "a": [1, {"z": null, "y": "ñ\"x"}], "c": {}}"#
        );
        assert!(cargar("{\"a\": }").is_none());
        assert!(cargar("[1, 2] x").is_none());
    }

    #[test]
    fn numeros_como_python() {
        let ida = |t: &str| cargar(t).map(|j| dumps(&j, None));
        for (t, r) in [
            ("1", "1"),
            ("-0", "0"),
            ("-0.0", "-0.0"),
            ("1e16", "1e+16"),
            ("1E5", "100000.0"),
            ("0.00001", "1e-05"),
            ("0.0001", "0.0001"),
            ("1.50", "1.5"),
            ("1e400", "Infinity"),
            ("NaN", "NaN"),
            ("123456789012345678901234567890", "123456789012345678901234567890"),
            ("9007199254740993", "9007199254740993"),
            ("2.1123733520507812", "2.1123733520507812"),
            ("8.292129516601562", "8.292129516601562"),
            ("1234567890123456.7", "1234567890123456.8"),
            ("0.1", "0.1"),
            ("120.0", "120.0"),
        ] {
            assert_eq!(ida(t).as_deref(), Some(r), "{t}");
        }
        for t in ["01", "1.", ".5", "+1", "-", "nan", "1e", "truex"] {
            assert_eq!(ida(t), None, "{t}");
        }
    }

    #[test]
    fn iguales_como_python() {
        let c = |t: &str| cargar(t).unwrap();
        assert!(c(r#"{"a":1,"b":[true]}"#) == c(r#"{"b":[1],"a":1.0}"#));
        assert!(c("1") != c("\"1\"") && c("null") != c("0") && c("[1]") != c("[1,2]"));
        assert_eq!(solo_ascii("\"ñ😀\""), "\"\\u00f1\\ud83d\\ude00\"");
        assert_eq!(
            dumps_con(&c(r#"{"a":[1]}"#), "\t"),
            "{\n\t\"a\": [\n\t\t1\n\t]\n}"
        );
        assert_eq!(
            dumps(&ordenado(&c(r#"{"b":{"z":1,"a":2},"a":0}"#)), None),
            r#"{"a": 0, "b": {"a": 2, "z": 1}}"#
        );
        let mut o = c(r#"{"a":1,"b":2}"#);
        o.poner("a", v(3));
        o.poner("c", v(4));
        assert_eq!(o.quitar("b"), Some(v(2)));
        assert_eq!(dumps(&o, None), r#"{"a": 3, "c": 4}"#);
    }
}

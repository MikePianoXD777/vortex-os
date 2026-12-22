//! `json.dumps` de Python (con `ensure_ascii=False`) para los objetos cuyo orden de claves importa: serde_json
//! (sin `preserve_order`) los ordenaría por nombre.

use serde_json::Value;

/// Un valor de JSON con las claves de los objetos en el orden en que se escriben.
#[derive(Debug, Clone)]
pub enum J {
    Obj(Vec<(String, J)>),
    Lista(Vec<J>),
    V(Value),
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
    let mut s = String::new();
    escribir(j, indent, 0, &mut s);
    s
}

fn escalar(v: &Value) -> String {
    match v {
        Value::Number(n) if n.is_f64() => crate::util::flotante(n.as_f64().unwrap_or(0.0)),
        otro => serde_json::to_string(otro).unwrap_or_default(),
    }
}

fn escribir(j: &J, indent: Option<usize>, nivel: usize, s: &mut String) {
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

fn separar(i: usize, indent: Option<usize>, nivel: usize, s: &mut String) {
    match indent {
        Some(n) => {
            if i > 0 {
                s.push(',');
            }
            s.push('\n');
            s.push_str(&" ".repeat(n * nivel));
        }
        None => {
            if i > 0 {
                s.push_str(", ");
            }
        }
    }
}

fn cerrar(indent: Option<usize>, nivel: usize, s: &mut String) {
    if let Some(n) = indent {
        s.push('\n');
        s.push_str(&" ".repeat(n * nivel));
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
            serde_json::from_slice::<Value>(&b[inicio..*i])
                .ok()
                .filter(|v| !v.is_object() && !v.is_array())
                .map(J::V)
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
}

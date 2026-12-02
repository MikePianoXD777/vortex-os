//! Programar con bloques: el catálogo, cómo se convierte un árbol de bloques en código de Vex y cómo un
//! programa de Vex se convierte en bloques.
//!
//! El lienzo (en QML) guarda los bloques como un árbol de JSON:
//!
//! ```json
//! [{"b": "si", "c": {"cond": "edad >= 18"}, "d": [{"b": "muestra", "c": {"valor": "\"adulto\""}}]}]
//! ```
//!
//! `b` = el id del bloque, `c` = lo escrito en cada hueco, `d` = los bloques de adentro y `s` = los del
//! «sino». Lo que no se escribió usa el valor de fábrica del bloque.

mod catalogo;
pub mod desde_codigo;

pub use catalogo::{BLOQUES, CATEGORIAS, RECETAS};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// La forma de un bloque: dónde puede ir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Forma {
    /// Una orden: va en una lista de bloques.
    Orden,
    /// Una orden con bloques adentro (si, mientras, para…).
    Envoltura,
    /// Como la envoltura, con un segundo hueco para el «sino».
    EnvolturaSino,
    /// Un valor: va dentro de un hueco de otro bloque.
    Valor,
    /// Un valor que es verdadero o falso.
    Logico,
    /// Algo que va fuera de todo, hasta arriba (constante, tipo).
    Definicion,
    /// Una función: va fuera de todo y tiene bloques adentro.
    DefinicionEnvoltura,
}

impl Forma {
    pub fn tiene_adentro(self) -> bool {
        matches!(
            self,
            Forma::Envoltura | Forma::EnvolturaSino | Forma::DefinicionEnvoltura
        )
    }
    pub fn es_valor(self) -> bool {
        matches!(self, Forma::Valor | Forma::Logico)
    }
    pub fn solo_arriba(self) -> bool {
        matches!(self, Forma::Definicion | Forma::DefinicionEnvoltura)
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Categoria {
    pub id: &'static str,
    pub nombre: &'static str,
    pub color: &'static str,
    pub icono: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct Bloque {
    pub id: &'static str,
    pub cat: &'static str,
    pub forma: Forma,
    pub texto: &'static str,
    pub codigo: &'static str,
    pub ayuda: &'static str,
}

/// Un pedazo de cómo se ve un bloque: letras o un hueco.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Parte {
    Letras { t: String },
    Hueco { campo: String, defecto: String },
}

impl Bloque {
    /// El texto del bloque partido en letras y huecos.
    pub fn partes(&self) -> Vec<Parte> {
        let mut v = Vec::new();
        let mut resto = self.texto;
        while let Some(i) = resto.find('«') {
            if i > 0 {
                v.push(Parte::Letras {
                    t: resto[..i].to_string(),
                });
            }
            let despues = &resto[i + '«'.len_utf8()..];
            let fin = despues.find('»').expect("hueco sin cerrar en el catálogo");
            let (campo, defecto) = despues[..fin].split_once('=').unwrap_or((&despues[..fin], ""));
            v.push(Parte::Hueco {
                campo: campo.to_string(),
                defecto: defecto.to_string(),
            });
            resto = &despues[fin + '»'.len_utf8()..];
        }
        if !resto.is_empty() {
            v.push(Parte::Letras { t: resto.to_string() });
        }
        v
    }

    /// Los huecos y su valor de fábrica.
    pub fn campos(&self) -> Vec<(String, String)> {
        self.partes()
            .into_iter()
            .filter_map(|p| match p {
                Parte::Hueco { campo, defecto } => Some((campo, defecto)),
                Parte::Letras { .. } => None,
            })
            .collect()
    }

    /// El código de este bloque con esos huecos llenos (las líneas, sin sangría de afuera).
    pub fn llenar(&self, valores: &BTreeMap<String, String>) -> Vec<String> {
        let campos = self.campos();
        let valor = |c: &str| -> String {
            let v = valores
                .get(c)
                .cloned()
                .or_else(|| campos.iter().find(|(n, _)| n == c).map(|(_, d)| d.clone()))
                .unwrap_or_default();
            // Un hueco es una sola línea.
            v.replace(['\n', '\r'], " ")
        };
        let mut salida = String::new();
        let mut resto = self.codigo;
        while let Some(i) = resto.find('«') {
            salida.push_str(&resto[..i]);
            let despues = &resto[i + '«'.len_utf8()..];
            let fin = despues.find('»').expect("hueco sin cerrar en el catálogo");
            let hueco = &despues[..fin];
            match hueco.split_once('|') {
                Some((c, "lineas")) => {
                    // Cada parte separada por comas en su línea, con la sangría de la línea del hueco.
                    let sangria: String = salida
                        .rsplit('\n')
                        .next()
                        .unwrap_or("")
                        .chars()
                        .take_while(|c| *c == ' ')
                        .collect();
                    let partes: Vec<String> = valor(c)
                        .split(',')
                        .map(|p| p.trim().to_string())
                        .filter(|p| !p.is_empty())
                        .collect();
                    salida.push_str(&partes.join(&format!("\n{sangria}")));
                }
                _ => salida.push_str(&valor(hueco)),
            }
            resto = &despues[fin + '»'.len_utf8()..];
        }
        salida.push_str(resto);
        salida.lines().map(String::from).collect()
    }
}

pub fn bloque(id: &str) -> Option<&'static Bloque> {
    BLOQUES.iter().find(|b| b.id == id)
}

/// Un bloque puesto en el lienzo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nodo {
    pub b: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub c: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub d: Vec<Nodo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub s: Vec<Nodo>,
}

impl Nodo {
    pub fn nuevo(b: &str, campos: &[(&str, &str)]) -> Nodo {
        Nodo {
            b: b.to_string(),
            c: campos
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..Nodo::default()
        }
    }
}

/// El código que salió de los bloques, con qué bloque escribió cada línea (para marcar en el lienzo el
/// bloque que tiene un error). La ruta de un bloque es como `0/d/2/s/0`: posición, adentro o sino…
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Generado {
    pub codigo: String,
    pub lineas: Vec<String>,
}

const SANGRIA: &str = "    ";

/// Convierte el árbol de bloques en un programa de Vex bien sangrado.
pub fn generar(nodos: &[Nodo]) -> Generado {
    let mut g = Generado::default();
    escribir_lista(nodos, 0, "", &mut g);
    g
}

fn linea(g: &mut Generado, nivel: usize, texto: &str, ruta: &str) {
    if texto.trim().is_empty() {
        g.codigo.push('\n');
    } else {
        g.codigo.push_str(&SANGRIA.repeat(nivel));
        g.codigo.push_str(texto);
        g.codigo.push('\n');
    }
    g.lineas.push(ruta.to_string());
}

/// Las líneas de un bloque, respetando los niveles que traen dentro (4 espacios = un nivel más).
fn lineas_con_sangria(g: &mut Generado, nivel: usize, lineas: &[String], ruta: &str) {
    for l in lineas {
        let extra = l.chars().take_while(|c| *c == ' ').count() / 4;
        linea(g, nivel + extra, l.trim_start(), ruta);
    }
}

fn escribir_lista(nodos: &[Nodo], nivel: usize, prefijo: &str, g: &mut Generado) {
    for (i, n) in nodos.iter().enumerate() {
        let ruta = if prefijo.is_empty() {
            i.to_string()
        } else {
            format!("{prefijo}/{i}")
        };
        escribir_nodo(n, nivel, &ruta, g);
    }
}

fn escribir_nodo(n: &Nodo, nivel: usize, ruta: &str, g: &mut Generado) {
    let Some(b) = bloque(&n.b) else {
        linea(g, nivel, &format!("// (bloque desconocido: {})", n.b), ruta);
        return;
    };
    let lineas = b.llenar(&n.c);
    if !b.forma.tiene_adentro() {
        lineas_con_sangria(g, nivel, &lineas, ruta);
        return;
    }
    // La cabeza (puede traer líneas que ya van adentro, como «cuenta hacia atrás»); el cuerpo siempre va
    // un nivel adentro.
    lineas_con_sangria(g, nivel, &lineas, ruta);
    escribir_lista(&n.d, nivel + 1, &format!("{ruta}/d"), g);
    if b.forma == Forma::EnvolturaSino {
        escribir_sino(&n.s, nivel, ruta, g);
    }
    linea(g, nivel, "}", ruta);
}

/// El «sino». Si adentro solo hay otro «si», se escribe como `} sino si … {` (sin anidar).
fn escribir_sino(s: &[Nodo], nivel: usize, ruta: &str, g: &mut Generado) {
    if let [unico] = s
        && let Some(b) = bloque(&unico.b)
        && (b.id == "si" || b.id == "si_sino")
    {
        let cabeza = b.llenar(&unico.c).join(" ");
        let ruta_si = format!("{ruta}/s/0");
        linea(g, nivel, &format!("}} sino {cabeza}"), &ruta_si);
        escribir_lista(&unico.d, nivel + 1, &format!("{ruta_si}/d"), g);
        if b.id == "si_sino" {
            escribir_sino(&unico.s, nivel, &ruta_si, g);
        }
        return;
    }
    linea(g, nivel, "} sino {", ruta);
    escribir_lista(s, nivel + 1, &format!("{ruta}/s"), g);
}

/// El catálogo como JSON para la ventana: categorías y bloques con sus partes.
pub fn catalogo_json() -> String {
    #[derive(Serialize)]
    struct B<'a> {
        id: &'a str,
        cat: &'a str,
        forma: Forma,
        partes: Vec<Parte>,
        ayuda: &'a str,
    }
    #[derive(Serialize)]
    struct R<'a> {
        id: &'a str,
        nombre: &'a str,
        ayuda: &'a str,
    }
    #[derive(Serialize)]
    struct C<'a> {
        categorias: &'a [Categoria],
        bloques: Vec<B<'a>>,
        recetas: Vec<R<'a>>,
    }
    let c = C {
        categorias: CATEGORIAS,
        bloques: BLOQUES
            .iter()
            .map(|b| B {
                id: b.id,
                cat: b.cat,
                forma: b.forma,
                partes: b.partes(),
                ayuda: b.ayuda,
            })
            .collect(),
        recetas: RECETAS
            .iter()
            .map(|(id, nombre, ayuda, _)| R { id, nombre, ayuda })
            .collect(),
    };
    serde_json::to_string(&c).unwrap_or_else(|_| "{}".into())
}

/// Los bloques de una receta (ya convertidos desde su código).
pub fn receta(id: &str) -> Option<Vec<Nodo>> {
    let (_, _, _, codigo) = RECETAS.iter().find(|r| r.0 == id)?;
    desde_codigo::convertir(codigo).ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn partes_y_campos() {
        let b = bloque("muestra_dos").unwrap();
        assert_eq!(
            b.partes(),
            vec![
                Parte::Letras { t: "muestra ".into() },
                Parte::Hueco {
                    campo: "a".into(),
                    defecto: "\"Tienes\"".into()
                },
                Parte::Letras { t: " y ".into() },
                Parte::Hueco {
                    campo: "b".into(),
                    defecto: "edad".into()
                },
            ]
        );
        assert_eq!(bloque("dado").unwrap().campos(), vec![]);
    }

    #[test]
    fn genera_con_sangria_y_sino_si() {
        let arbol = vec![
            Nodo::nuevo("crea", &[("nombre", "edad"), ("valor", "15")]),
            Nodo {
                b: "si_sino".into(),
                c: [("cond".to_string(), "edad >= 18".to_string())].into(),
                d: vec![Nodo::nuevo("muestra", &[("valor", "\"adulto\"")])],
                s: vec![Nodo {
                    b: "si_sino".into(),
                    c: [("cond".to_string(), "edad >= 13".to_string())].into(),
                    d: vec![Nodo::nuevo("muestra", &[("valor", "\"adolescente\"")])],
                    s: vec![Nodo::nuevo("muestra", &[("valor", "\"niño\"")])],
                }],
            },
            Nodo {
                b: "repite".into(),
                c: [("n".to_string(), "2".to_string())].into(),
                d: vec![Nodo::nuevo("muestra_cada", &[])],
                s: vec![],
            },
        ];
        let g = generar(&arbol);
        assert_eq!(
            g.codigo,
            "edad = 15\n\
             si edad >= 18 {\n    muestra(\"adulto\")\n\
             } sino si edad >= 13 {\n    muestra(\"adolescente\")\n\
             } sino {\n    muestra(\"niño\")\n}\n\
             para _vuelta en 1..=2 {\n    para _elemento en nombres {\n        muestra(\"• {_elemento}\")\n    }\n}\n"
        );
        assert_eq!(g.lineas.len(), g.codigo.lines().count());
        assert_eq!(g.lineas[1], "1");
        assert_eq!(g.lineas[4], "1/s/0/d/0");
        assert_eq!(g.lineas[6], "1/s/0/s/0");
        assert_eq!(g.lineas[10], "2/d/0");
    }

    #[test]
    fn campos_en_lineas_para_tipos() {
        let g = generar(&[Nodo::nuevo(
            "tipo",
            &[("nombre", "Punto"), ("campos", "x: Decimal, y: Decimal")],
        )]);
        assert_eq!(g.codigo, "tipo Punto {\n    x: Decimal\n    y: Decimal\n}\n");
    }

    #[test]
    fn huecos_de_una_linea_y_bloque_desconocido() {
        let g = generar(&[
            Nodo::nuevo("muestra", &[("valor", "1 +\n2")]),
            Nodo::nuevo("no_existe", &[]),
        ]);
        assert_eq!(g.codigo, "muestra(1 + 2)\n// (bloque desconocido: no_existe)\n");
    }

    #[test]
    fn el_json_del_catalogo_se_lee() {
        let v: serde_json::Value = serde_json::from_str(&catalogo_json()).unwrap();
        assert_eq!(v["categorias"].as_array().unwrap().len(), CATEGORIAS.len());
        assert_eq!(v["bloques"].as_array().unwrap().len(), BLOQUES.len());
        assert_eq!(v["bloques"][0]["partes"][1]["campo"], "valor");
    }
}

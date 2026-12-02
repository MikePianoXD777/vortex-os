//! Cada bloque del catálogo escribe Vex que compila (con su valor de fábrica), hay más de 200, y cada
//! receta se convierte en bloques y vuelve a ser un programa correcto.

use vortex_codify::bloques::{self, BLOQUES, CATEGORIAS, Forma, Nodo, RECETAS};

/// Lo que los valores de fábrica dan por hecho que existe.
const PRELUDIO: &str = "\
tipo Jugador {
    nombre: Texto
    vida: Entero
}
func saluda(quien) {
    muestra(quien)
}
func doble(n) {
    devuelve n * 2
}
func trabajo(numero: Entero, avisos: Canal[Texto]) {
    avisos.envia(\"listo {numero}\")
}
edad = 13
puntos = 0
precio = 9.5
nombre = \"Mike\"
frase = \"hola mundo\"
numeros = [3, 1, 2]
nombres = [\"Ana\", \"Luis\"]
edades = {\"Mike\": 13}
mensajes: Canal[Texto] = canal()
listo = falso
jugador = Jugador { nombre: \"Mike\", vida: 100 }
inicio = ahora_ms()
a = 1
b = 2
app = \"\"
";

/// El programa de prueba de un bloque: el preludio y el bloque donde tiene sentido.
fn programa(b: &bloques::Bloque) -> String {
    let n = Nodo {
        b: b.id.into(),
        ..Nodo::default()
    };
    let mut n = n;
    if b.forma.tiene_adentro() {
        n.d = vec![Nodo::nuevo("muestra", &[("valor", "1")])];
    }
    let codigo = |n: &Nodo| bloques::generar(std::slice::from_ref(n)).codigo;
    match b.id {
        // Van dentro de una función.
        "devuelve" | "si_devuelve" => {
            format!(
                "{PRELUDIO}func prueba(n) {{\n{}    devuelve n\n}}\nmuestra(prueba(3))\n",
                sangrar(&codigo(&n))
            )
        }
        "devuelve_nada" => format!(
            "{PRELUDIO}func prueba() {{\n{}}}\nprueba()\n",
            sangrar(&codigo(&n))
        ),
        // Van dentro de un ciclo.
        "rompe" | "sigue" | "si_rompe" | "si_sigue" => {
            format!(
                "{PRELUDIO}mientras puntos < 3 {{\n    puntos += 1\n{}}}\n",
                sangrar(&codigo(&n))
            )
        }
        // Una función con tipos tiene que devolver algo.
        "funcion_tipada" => {
            n.d = vec![Nodo::nuevo("devuelve", &[("v", "ancho * alto")])];
            format!("{PRELUDIO}{}muestra(area(2.0, 3.0))\n", codigo(&n))
        }
        _ if b.forma.es_valor() => {
            n.b = "muestra".into();
            n.c = [(
                "valor".to_string(),
                bloques::generar(&[Nodo {
                    b: b.id.into(),
                    ..Nodo::default()
                }])
                .codigo
                .trim_end()
                .to_string(),
            )]
            .into();
            format!("{PRELUDIO}{}", codigo(&n))
        }
        _ => format!("{PRELUDIO}{}", codigo(&n)),
    }
}

fn sangrar(c: &str) -> String {
    c.lines().map(|l| format!("    {l}\n")).collect()
}

#[test]
fn mas_de_200_bloques_y_todos_compilan() {
    assert!(BLOQUES.len() >= 200, "solo hay {} bloques", BLOQUES.len());
    let mut ids: Vec<&str> = BLOQUES.iter().map(|b| b.id).collect();
    ids.sort();
    let antes = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), antes, "hay ids repetidos");
    let mut fallos = Vec::new();
    for b in BLOQUES {
        assert!(
            CATEGORIAS.iter().any(|c| c.id == b.cat),
            "{}: categoría {}",
            b.id,
            b.cat
        );
        assert!(!b.ayuda.is_empty(), "{} sin ayuda", b.id);
        let p = programa(b);
        if let Err(d) = vex::revisar(&p) {
            fallos.push(format!(
                "── {} ──\n{}",
                b.id,
                vex::diag::mostrar(&d, "bloque", &p, false)
            ));
        }
    }
    assert!(
        fallos.is_empty(),
        "{} bloques no compilan:\n{}",
        fallos.len(),
        fallos.join("\n")
    );
}

#[test]
fn cada_categoria_tiene_bloques() {
    for c in CATEGORIAS {
        if c.id != "recetas" {
            assert!(
                BLOQUES.iter().filter(|b| b.cat == c.id).count() >= 5,
                "{} tiene pocos",
                c.id
            );
        }
    }
    assert!(BLOQUES.iter().any(|b| b.forma == Forma::EnvolturaSino));
}

#[test]
fn las_recetas_son_bloques_que_compilan() {
    assert!(RECETAS.len() >= 10);
    for (id, _, _, codigo) in RECETAS {
        assert!(vex::revisar(codigo).is_ok(), "la receta {id} no compila");
        let b = bloques::receta(id).unwrap();
        assert!(
            !b.iter().any(|n| n.b == "codigo"),
            "la receta {id} tiene un bloque de código suelto: {b:?}"
        );
        let g = bloques::generar(&b);
        if let Err(d) = vex::revisar(&g.codigo) {
            panic!("{id}:\n{}", vex::diag::mostrar(&d, id, &g.codigo, false));
        }
    }
}

/// Los ejemplos de Vex también se abren como bloques y siguen compilando.
#[test]
fn los_ejemplos_de_vex_pasan_a_bloques() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vex/ejemplos");
    let mut vistos = 0;
    for e in std::fs::read_dir(dir).unwrap() {
        let ruta = e.unwrap().path();
        if ruta.extension().is_none_or(|x| x != "vx") {
            continue;
        }
        let fuente = std::fs::read_to_string(&ruta).unwrap();
        let b = bloques::desde_codigo::convertir(&fuente).unwrap();
        let g = bloques::generar(&b);
        if let Err(d) = vex::revisar(&g.codigo) {
            panic!(
                "{}:\n{}",
                ruta.display(),
                vex::diag::mostrar(&d, "x", &g.codigo, false)
            );
        }
        vistos += 1;
    }
    assert!(vistos >= 9);
}

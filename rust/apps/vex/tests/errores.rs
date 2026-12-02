//! Los errores de compilación: que salgan, que señalen el lugar correcto y que den una buena pista.

mod comun;

use comun::error;

/// (programa, título del error, algo que tiene que decir el mensaje o la pista)
const CASOS: &[(&str, &str, &str)] = &[
    (
        "nombre = \"Mike\"\nmuestra(nombr)\n",
        "NOMBRE QUE NO CONOZCO",
        "«nombre»",
    ),
    (
        "edad = 13\nmuestra(\"tengo \" + edad)\n",
        "OPERACIÓN QUE NO CUADRA",
        "{edad}",
    ),
    (
        "si verdadero {\n  x = 5\n}\nmuestra(x)\n",
        "VARIABLE FUERA DE SU BLOQUE",
        "Créala antes del bloque",
    ),
    (
        "func suma(a, b) { devuelve a + b }\nmuestra(suma(1))\n",
        "CUÁNTOS VALORES",
        "suma(a, b)",
    ),
    (
        "x = 5\nfunc f() { devuelve x }\nmuestra(f())\n",
        "VARIABLE DE AFUERA",
        "Pásala como parámetro",
    ),
    (
        "fn main() {\n  let x: i32 = 5\n}\n",
        "TIPO QUE NO CONOZCO",
        "Entero",
    ),
    ("println!(\"hola\")\n", "ESTO ES DE RUST", "muestra"),
    (
        "func f(n) { devuelve f(n) }\nmuestra(f(1))\n",
        "NO SÉ QUÉ DEVUELVE",
        "-> Entero",
    ),
    ("x = 1\nsi x = 1 { }\n", "ALGO NO CUADRA AQUÍ", "=="),
    ("muestra \"hola\"\n", "FALTAN PARÉNTESIS", "muestra(…)"),
    ("si verdadero {\n muestra(1)\n", "FALTA CERRAR UNA LLAVE", "}"),
    ("x := 5\n", "ESTO ES DE GO", "x = …"),
    ("x = 5\nsi x { }\n", "CONDICIÓN QUE NO ES SÍ O NO", "x != 0"),
    ("l = []\n", "NO SÉ QUÉ GUARDA", "Lista[Entero]"),
    ("x = 5\nx = \"hola\"\n", "TIPOS QUE NO CUADRAN", "Entero"),
    ("muestra(\"hola)\n", "TEXTO SIN CERRAR", "\""),
    ("muestra(lagro([1]))\n", "FUNCIÓN QUE NO CONOZCO", "«largo»"),
    ("const PI = 3.14\nPI = 3\n", "NOMBRE OCUPADO", "constante"),
    (
        "func f(x) {\n si x > 0 { devuelve 1 }\n}\nmuestra(f(1))\n",
        "FALTA UN DEVUELVE",
        "devuelve",
    ),
    ("rompe\n", "FUERA DE UN BUCLE", "para"),
    (
        "tipo P { x: Entero }\np = P { y: 1 }\n",
        "CAMPO QUE NO EXISTE",
        "«x»",
    ),
    (
        "tipo P { x: Entero, y: Entero }\np = P { x: 1 }\n",
        "FALTAN CAMPOS",
        "y",
    ),
    (
        "l = [1, 2]\nmuestra(l.largo)\n",
        "ESTO NO TIENE CAMPOS",
        ".largo()",
    ),
    ("x = 1\nx == 2\n", "VALOR QUE NO SE USA", "x = …"),
    ("devuelve 5\n", "DEVUELVE FUERA DE UNA FUNCIÓN", "sal(0)"),
    ("x = 'a'\n", "SÍMBOLO QUE NO CONOZCO", "comillas dobles"),
    ("muestra(1 < 2 < 3)\n", "COMPARACIONES ENCADENADAS", "y"),
    (
        "lanza muestra(1)\n",
        "LANZA NECESITA UNA FUNCIÓN TUYA",
        "func tarea",
    ),
    ("x = 5\nx += 1.5\n", "OPERACIÓN QUE NO CUADRA", "0.0"),
    ("para i en 10 { }\n", "NO SE PUEDE RECORRER UN NÚMERO", "0..n"),
];

#[test]
fn cada_error_con_su_pista() {
    for (programa, titulo, debe_decir) in CASOS {
        let d = error(programa);
        let todo = format!("{} {}", d.mensaje, d.pista.clone().unwrap_or_default());
        assert_eq!(d.titulo, *titulo, "programa:\n{programa}\nmensaje: {todo}");
        assert!(
            todo.contains(debe_decir),
            "programa:\n{programa}\nesperaba «{debe_decir}» en: {todo}"
        );
    }
}

#[test]
fn el_error_senala_la_columna() {
    let fuente = "nombre = \"Mike\"\nmuestra(nombr)\n";
    let d = error(fuente);
    let dibujo = vex::diag::mostrar(&d, "hola.vx", fuente, false);
    assert!(dibujo.contains("hola.vx:2:9"), "{dibujo}");
    assert!(dibujo.contains("│         ^^^^^"), "{dibujo}");
}

#[test]
fn error_dentro_de_un_texto() {
    // Un error dentro de las llaves de un texto apunta adentro del texto.
    let fuente = "x = 1\nmuestra(\"vale {xx}\")\n";
    let d = error(fuente);
    assert_eq!(vex::diag::linea_columna(fuente, d.span.inicio), (2, 16));
}

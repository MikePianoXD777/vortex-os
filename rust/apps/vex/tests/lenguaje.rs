//! Cómo se comporta el lenguaje: lo que imprime cada cosa y los errores al correr.

mod comun;

use comun::{correr, salida};

#[test]
fn numeros_y_textos() {
    assert_eq!(
        salida("muestra(7 / 2, 7.0 / 2, 7 % 3, -7 / 2, 1 + 2 * 3, (1 + 2) * 3, 0.1 + 0.2, 2.0, 1e20)\n"),
        "3 3.5 1 -3 7 9 0.30000000000000004 2.0 1e+20\n"
    );
    assert_eq!(
        salida("x = 5\nmuestra(\"x vale {x}, el doble {x * 2}, {{llaves}}\")\n"),
        "x vale 5, el doble 10, {llaves}\n"
    );
    assert_eq!(
        salida("muestra(\"añoñú\".largo(), \"añoñú\".mayusculas(), \"añoñú\"[1], \"añoñú\".invierte())\n"),
        "5 AÑOÑÚ ñ úñoña\n"
    );
    assert_eq!(
        salida(
            "muestra(\"a,b,,c\".divide(\",\"), \" x  y \".divide(), \"abc\".busca(\"c\"), \"abc\".contiene(\"z\"))\n"
        ),
        "[\"a\", \"b\", \"\", \"c\"] [\"x\", \"y\"] 2 falso\n"
    );
}

#[test]
fn funciones_genericas() {
    // La misma función sin tipos sirve para Enteros, Decimales y Textos.
    let p = "func doble(x) { devuelve x + x }\nmuestra(doble(2), doble(1.5), doble(\"ja\"))\n";
    assert_eq!(salida(p), "4 3.0 jaja\n");
}

#[test]
fn recursion_y_tipos_de_retorno() {
    let p = "func fact(n) {\n si n <= 1 { devuelve 1 }\n devuelve n * fact(n - 1)\n}\nmuestra(fact(20))\n";
    assert_eq!(salida(p), "2432902008176640000\n");
}

#[test]
fn listas_y_mapas() {
    let p = r#"
l = [3, 1, 2]
l.agrega(0)
l.ordena()
l.inserta(0, 9)
muestra(l, l.saca(), l.quita(0), l, l[-1], l.parte(1, 3), l + [7])
m = {1: "uno", 2: "dos"}
m[3] = "tres"
m.quita(1)
muestra(m, m.llaves(), m.valores(), m.tiene(1))
matriz = [[1, 2], [3, 4]]
matriz[1][0] = 30
muestra(matriz, matriz[1][0])
banderas = [verdadero, falso]
banderas.agrega(verdadero)
banderas[1] = verdadero
muestra(banderas, banderas.contiene(falso))
"#;
    assert_eq!(
        salida(p),
        "[0, 1, 2] 3 9 [0, 1, 2] 2 [1, 2] [0, 1, 2, 7]\n{2: \"dos\", 3: \"tres\"} [2, 3] [\"dos\", \"tres\"] falso\n[[1, 2], [30, 4]] 30\n[verdadero, verdadero, verdadero] falso\n"
    );
}

#[test]
fn para_en_todas_sus_formas() {
    let p = r#"
para i, x en ["a", "b"] { escribe(i, x, "") }
para letra en "hey" { escribe(letra) }
m = {"x": 1}
para k, v en m { escribe(k, v) }
para i en 3..=1 { escribe("nunca") }
para i en 0..5 {
    si i == 1 { sigue }
    si i == 3 { rompe }
    escribe(i)
}
muestra()
"#;
    assert_eq!(salida(p), "0 a 1 b heyx 102\n");
}

#[test]
fn lanza_copia_lo_que_recibe() {
    // La tarea cambia SU copia de la lista; la del programa principal no cambia.
    let p = r#"
func cambia(l: Lista[Entero], listo: Canal[Logico]) {
    l.agrega(99)
    listo.envia(verdadero)
}
l = [1]
c: Canal[Logico] = canal()
lanza cambia(l, c)
c.recibe()
muestra(l)
"#;
    assert_eq!(salida(p), "[1]\n");
}

#[test]
fn muchas_tareas() {
    let p = r#"
func trabajo(n: Entero, c: Canal[Entero]) {
    c.envia(n * 2)
}
c: Canal[Entero] = canal()
para i en 0..2000 { lanza trabajo(i, c) }
total = 0
para i en 0..2000 { total += c.recibe() }
muestra(total)
"#;
    assert_eq!(salida(p), "3998000\n");
}

#[test]
fn canal_cerrado_en_un_para() {
    let p = r#"
func productor(c: Canal[Texto]) {
    para i en 0..3 { c.envia("dato {i}") }
    c.cierra()
}
c: Canal[Texto] = canal()
lanza productor(c)
para x en c { muestra(x) }
muestra("fin")
"#;
    assert_eq!(salida(p), "dato 0\ndato 1\ndato 2\nfin\n");
}

#[test]
fn entrada_del_teclado() {
    let s = correr(
        "nombre = lee_linea(\"¿Nombre? \")\nmuestra(\"Hola, {nombre}\")\n",
        "Mike\n",
    );
    assert_eq!(s.stdout, "¿Nombre? Hola, Mike\n");
}

#[test]
fn errores_al_correr() {
    let casos = [
        (
            "l = [1, 2, 3]\nmuestra(l[3])\n",
            "La lista tiene 3 elementos (del 0 al 2) y pediste el 3.",
        ),
        ("x = 0\nmuestra(5 / x)\n", "División entre cero."),
        (
            "m = {\"a\": 1}\nmuestra(m[\"b\"])\n",
            "El mapa no tiene la llave \"b\".",
        ),
        (
            "muestra(entero(\"doce\"))\n",
            "No pude convertir \"doce\" en un Entero",
        ),
        (
            "func f(n) -> Entero {\n si n < 0 { devuelve 0 }\n devuelve f(n + 1) + f(n + 2)\n}\nmuestra(f(0))\n",
            "se quedó sin pila",
        ),
        (
            "c: Canal[Entero] = canal()\nmuestra(c.recibe())\n",
            "se quedaría esperando para siempre",
        ),
        ("l: Lista[Entero] = []\nl.saca()\n", "la lista está vacía"),
    ];
    for (p, msg) in casos {
        let s = correr(p, "");
        assert_eq!(s.codigo, 1, "{p}");
        assert!(
            s.stderr.contains(msg),
            "en:\n{p}\nesperaba «{msg}» y salió:\n{}",
            s.stderr
        );
    }
    // El error dice la línea y la muestra.
    let s = correr("x = 1\nl = [1]\nmuestra(l[x + 5])\n", "");
    assert!(s.stderr.contains("prueba.vx:3"), "{}", s.stderr);
    assert!(s.stderr.contains("muestra(l[x + 5])"), "{}", s.stderr);
}

#[test]
fn sal_con_codigo() {
    let s = correr("muestra(\"antes\")\nsal(3)\nmuestra(\"después\")\n", "");
    assert_eq!((s.codigo, s.stdout.as_str()), (3, "antes\n"));
}

#[test]
fn archivos_y_procesos() {
    let dir = comun::carpeta().join("archivos");
    let d = dir.display();
    let p = format!(
        "crea_carpeta(\"{d}/a/b\")\nescribe_archivo(\"{d}/a/b/x.txt\", \"hola\")\nagrega_archivo(\"{d}/a/b/x.txt\", \" mundo\")\nmuestra(lee_archivo(\"{d}/a/b/x.txt\"), existe(\"{d}/a/b/x.txt\"), lista_carpeta(\"{d}/a\"))\nmuestra(ejecuta(\"echo uno; echo dos\").lineas(), sistema(\"exit 4\"))\n"
    );
    assert_eq!(salida(&p), "hola mundo verdadero [\"b\"]\n[\"uno\", \"dos\"] 4\n");
}

#[test]
fn ingles_y_espanol_juntos() {
    let p = "fn twice(x) { return x * 2 }\nvar total = 0\nfor i in 0..3 { si i > 0 and no false { total += twice(i) } }\nprint(total, len([1, 2]), \"ab\".upper())\n";
    assert_eq!(salida(p), "6 2 AB\n");
}

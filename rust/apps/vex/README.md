# Vex

El lenguaje de programación de Vortexine's: **fácil como Python, rápido como C**.

```vex
func fib(n) {
    si n < 2 { devuelve n }
    devuelve fib(n - 1) + fib(n - 2)
}
nombre = "Mike"
muestra("¡Hola, {nombre}! fib(30) = {fib(30)}")
```

```bash
vex corre hola.vx        # compila y corre
vex compila hola.vx      # crea el ejecutable ./hola
vex nuevo mi_programa    # una carpeta con un programa para empezar
vex tutorial             # aprende Vex en 20 minutos (TUTORIAL.md)
vex funciones            # la biblioteca completa
```

## Por qué es fácil

- **18 palabras clave**, y con 12 se programa casi todo. Cada una está en español y en inglés
  (`si`/`if`, `para`/`for`, `devuelve`/`return`…), y se pueden mezclar.
- **Sin tipos obligatorios**: `x = 5` crea la variable. Los parámetros sin tipo hacen genérica a la
  función (cada combinación de tipos se compila aparte, como las plantillas de C++). Lo que devuelve
  se adivina.
- **Sin `;`, sin `main`, sin `import`, sin punteros, sin null.** Un programa puede ser una sola línea.
- **Errores en español** que señalan el lugar exacto y dan una pista (estilo Elm). También reconocen
  costumbres de otros lenguajes (`println!`, `:=`, `i32`, `print "x"`) y explican cómo se hace en Vex.

## Por qué es rápido y seguro

- Vex se traduce a C y gcc lo compila con `-O2`: el mismo optimizador que usan los programas de C.
- La memoria se libera sola con **conteo de referencias** (como Swift): no hay un recolector que
  pause el programa. Los contadores son normales mientras hay un solo hilo y pasan a ser atómicos
  al lanzar la primera tarea.
- Las listas revisan sus límites, la división entre cero se detecta y una recursión infinita da un
  mensaje claro en vez de un «segmentation fault».
- **Tareas sin carreras de datos**: lo que se le pasa a `lanza` se copia (los textos se comparten
  porque nunca cambian), así que dos tareas nunca tocan la misma lista; se comunican por canales.

## Mediciones (01/12/2026)

Medido en la PC de Mike (i7-10700F, un solo núcleo con `nice 19`), el mejor de 3:

| Programa | Vex | Rust (`rustc -O`) | Go 1.27 |
|---|---|---|---|
| `fib(38)` recursivo | **0.052 s**, 2.1 MB | 0.100 s, 2.5 MB | 0.156 s, 1.7 MB |
| Criba de primos hasta 30 M | 0.221 s, **30.7 MB** | **0.187 s**, 31.0 MB | 0.219 s, 85.4 MB |
| Contar 2 M palabras en un mapa | 0.162 s, **2.6 MB** | **0.141 s**, 2.8 MB | 0.200 s, 7.1 MB |
| Tamaño del ejecutable | **14–18 KB** | 329–344 KB | 1.5 MB |

Vex le gana a Go en los tres y queda entre 0 y 18 % de Rust (en fib es el más rápido). Lo que
todavía no tiene es el ecosistema: Rust y Go traen miles de bibliotecas; Vex empieza con la suya.

## Cómo está hecho

`src/lexer.rs` → `src/parser.rs` (árbol) → `src/revisor.rs` (tipos y errores) → `src/generador.rs`
(C) → `src/compilador.rs` (gcc y la caché de `~/.cache/vex`, para que `vex corre` sea instantáneo la
segunda vez). `src/runtime.c` va pegado a cada programa; todo es `static`, así que gcc quita lo que
no se usa. El compilador no tiene dependencias externas.

Pruebas: `cargo test -p vex` (los ejemplos de `ejemplos/` contra su `.salida`, más de 30 mensajes
de error, el comportamiento del lenguaje y que cada ejemplo del tutorial compile).

# Vortexine's OS 4.10.0

**Programa en Vortexine's.** Llegan **Vex**, el lenguaje de programación de Vortexine's, y **Vortex Codify**,
un editor de código como Visual Studio Code para cualquier lenguaje, con guías para aprender y programación con
bloques.

## Vex: fácil como Python, rápido como C
```vex
nombre = lee_linea("¿Cómo te llamas? ")
para i en 1..=3 {
    muestra("¡Hola, {nombre}! Vuelta {i}")
}
```
- **18 palabras clave**, en español y en inglés (`si`/`if`, `para`/`for`…), y se pueden mezclar. Sin `;`, sin
  `main`, sin tipos obligatorios: un programa puede ser una sola línea.
- **Errores en español** que señalan el lugar exacto y dan una pista («¿Quisiste decir «nombre»?»). También
  reconocen costumbres de otros lenguajes y te dicen cómo se hace en Vex.
- **Rápido de verdad:** se traduce a C y lo compila gcc. En la PC de prueba le gana a Go en los tres programas
  medidos y queda muy cerca de Rust (en `fib` recursivo, el más rápido de los tres). Los ejecutables pesan unos
  15 KB.
- Listas, mapas, tus propios tipos, funciones, tareas al mismo tiempo en todos los núcleos, archivos y órdenes
  para tu escritorio (avisos, Hyprland).
- En la terminal: `vex nuevo mi_programa`, `vex corre hola.vx`, `vex compila hola.vx`, `vex tutorial` y
  `vex funciones`.

## Vortex Codify
Ábrelo desde el lanzador (o `vortex-codify CARPETA`). Los archivos `.vx` se abren con él.
- **Todos los lenguajes:** 42 con colores; Vex, Python, Rust, C, C++, Go, JavaScript, TypeScript, Java, Lua,
  Ruby, PHP, Bash y otros se corren con **F5**. Si a un lenguaje le falta su programa, Codify te dice qué
  instalar.
- **Vex de fábrica:** los errores se subrayan mientras escribes y se explican con una pista; te sugiere
  palabras; la salida sale abajo y ahí le contestas al programa.
- **Bloques:** 260 bloques en 15 categorías y 12 recetas (Adivina el número, FizzBuzz, Juego de la vida…). Se
  agregan con un clic o se arrastran, y a un lado ves el código de Vex que escriben, con el error marcado en su
  bloque. Pasa cualquier programa de Vex a bloques y los bloques al editor.
- **13 guías cortitas** para aprender Vex desde cero. Cada ejemplo se prueba con un clic y cada guía termina
  con un reto que Codify comprueba solo.
- Lo de un editor de verdad: explorador de archivos, pestañas, buscar y reemplazar, terminal, Ctrl+P para
  abrir archivos y acciones, y el diseño negro de Vortex.

## Cómo llega
Con `vortex actualizar` (vienen en el paquete vortex-rust; si no los tienes, instala `syntax-highlighting`, que
pesa 10 MB). Nada más cambia: el escritorio y tus apps siguen igual.

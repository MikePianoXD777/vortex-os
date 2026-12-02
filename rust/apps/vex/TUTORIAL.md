# Aprende Vex en 20 minutos

Vex es el lenguaje de programación de Vortexine's. Se escribe casi como se habla, y aun así tus
programas corren tan rápido como los de C o Rust.

Cada ejemplo de este tutorial se puede copiar tal cual a un archivo `.vx` y correr.

---

## 0. Tu primer programa

```bash
vex nuevo hola       # crea la carpeta hola/ con un programa adentro
cd hola
vex corre            # lo compila y lo corre
```

O escribe un archivo `hola.vx` con esto:

```vex
muestra("¡Hola, mundo!")
```

y córrelo con `vex corre hola.vx`. Si quieres el programa para usarlo cuando quieras (sin Vex),
`vex compila hola.vx` crea el ejecutable `./hola`.

---

## 1. Variables

Una variable es una caja con nombre. Se crea dándole un valor:

```vex
nombre = "Mike"        // un Texto
edad = 13              // un Entero
altura = 1.62          // un Decimal (lleva punto)
le_gusta_rust = verdadero

edad = edad + 1        // se le puede cambiar el valor
edad += 1              // lo mismo, más corto

muestra(nombre, edad, altura)
```

Para meter un valor dentro de un texto, ponlo entre llaves:

```vex
nombre = "Mike"
edad = 13
muestra("{nombre} tiene {edad} años y en 5 tendrá {edad + 5}")
```

> Una variable guarda siempre el mismo tipo de cosa: si empezó como número, no puede volverse
> texto. Vex te avisa si te equivocas.

---

## 2. Decidir: `si`

```vex
edad = 13
si edad >= 18 {
    muestra("Eres adulto")
} sino si edad >= 13 {
    muestra("Eres adolescente")
} sino {
    muestra("Eres niño")
}
```

Para comparar: `==` (igual), `!=` (distinto), `<`, `>`, `<=`, `>=`.
Para juntar condiciones: `y`, `o`, `no`.

```vex
edad = 13
tiene_permiso = verdadero
si edad > 12 y no tiene_permiso {
    muestra("pide permiso")
}
```

---

## 3. Repetir: `para` y `mientras`

```vex
para i en 1..=5 {          // del 1 al 5 (con ..= entra el 5; con .. no entra)
    muestra("vuelta {i}")
}

contador = 3
mientras contador > 0 {
    muestra(contador)
    contador -= 1
}
muestra("¡despegue!")
```

`rompe` sale del ciclo y `sigue` salta a la siguiente vuelta.

---

## 4. Listas

```vex
frutas = ["manzana", "pera"]
frutas.agrega("uva")

muestra(frutas[0])          // el primero (se cuenta desde 0)
muestra(frutas[-1])         // el último
muestra(frutas.largo())     // cuántos hay

para fruta en frutas {
    muestra("me gusta la {fruta}")
}

para i, fruta en frutas {   // también con su posición
    muestra("{i}: {fruta}")
}
```

Otras cosas que saben hacer las listas: `ordena()`, `invierte()`, `contiene(x)`, `saca()`,
`quita(posición)`, `suma()`, `max()`, `min()`.

Una lista vacía necesita que le digas qué va a guardar, porque Vex no lo puede adivinar:

```vex
nombres: Lista[Texto] = []
nombres.agrega("Cris")
muestra(nombres)
```

---

## 5. Funciones

Una función es un pedazo de programa con nombre que puedes usar muchas veces.

```vex
func saluda(nombre) {
    muestra("¡Hola, {nombre}!")
}

func cuadrado(n) {
    devuelve n * n
}

saluda("Mike")
muestra(cuadrado(7))
muestra(cuadrado(1.5))      // la misma función sirve para Enteros y Decimales
```

No hace falta escribir tipos: Vex los adivina. Si quieres, los puedes escribir (sirve para que
otros entiendan tu código, y Vex lo revisa aunque nadie llame la función):

```vex
func area(ancho: Decimal, alto: Decimal) -> Decimal {
    devuelve ancho * alto
}
muestra(area(2.0, 3.5))
```

> Las funciones no ven las variables del programa principal. Si una función necesita algo,
> pásaselo entre paréntesis.

---

## 6. Mapas (diccionarios)

Un mapa guarda pares llave → valor:

```vex
edades = {"Mike": 13, "Cris": 16}
edades["Fósil"] = 19

muestra(edades["Mike"])
si edades.tiene("Cris") {
    muestra("Cris está")
}
para nombre, edad en edades {
    muestra("{nombre} tiene {edad}")
}
```

Contar cosas es facilísimo: si la llave no existe, `+=` empieza en cero.

```vex
cuenta = {}
para palabra en "hola mundo hola".divide(" ") {
    cuenta[palabra] += 1
}
muestra(cuenta)              // {"hola": 2, "mundo": 1}
```

---

## 7. Tus propios tipos

```vex
tipo Jugador {
    nombre: Texto
    vida: Entero
}

func recibe_daño(j: Jugador, cuanto: Entero) {
    j.vida -= cuanto
}

mike = Jugador { nombre: "Mike", vida: 100 }
recibe_daño(mike, 30)
muestra("{mike.nombre} tiene {mike.vida} de vida")
muestra(mike)
```

---

## 8. Teclado, archivos y comandos

```vex
nombre = lee_linea("¿Cómo te llamas? ")
muestra("Mucho gusto, {nombre}")

escribe_archivo("/tmp/nota.txt", "hola desde Vex\n")
muestra(lee_archivo("/tmp/nota.txt"))

muestra(ejecuta("date"))                  // corre un comando y te da lo que escribe
muestra(lista_carpeta("/tmp").largo())
```

Para convertir: `entero("42")`, `decimal("2.5")`, `texto(42)`.

---

## 9. Hacer varias cosas al mismo tiempo

`lanza` corre una función en otro núcleo del procesador mientras tu programa sigue. Para que te
devuelva resultados, usa un **canal**: un tubo por el que se mandan valores.

```vex
func trabajo(numero: Entero, resultados: Canal[Texto]) {
    resultados.envia("terminé la tarea {numero}")
}

resultados: Canal[Texto] = canal()
para i en 1..=3 {
    lanza trabajo(i, resultados)
}
para i en 1..=3 {
    muestra(resultados.recibe())          // espera a que llegue algo
}
```

> Lo que le pasas a `lanza` se **copia**: cada tarea trabaja con lo suyo y nunca se pisan. Para
> comunicarse usan canales. Así no hay errores raros de «dos tareas cambiando lo mismo».

---

## 10. Funciones de Vortexine's

```vex
notifica("Vex", "¡Mi primer aviso!")                // un aviso en el escritorio
muestra(ventana_activa())                            // la ventana que tienes enfocada
muestra(espacio_actual())                            // en qué escritorio estás
hyprctl("dispatch workspace 2")                      // cualquier orden de Hyprland
```

---

## 11. Cuando algo sale mal

Vex te dice qué pasó, dónde y cómo arreglarlo:

```
── NOMBRE QUE NO CONOZCO ────────────────────────────── hola.vx:2:9

No conozco «nombr».

  2 │ muestra(nombr)
    │         ^^^^^

Pista: ¿Quisiste decir «nombre»?
```

Lee el título, mira las flechitas `^^^` y sigue la pista. Si el error pasa mientras el programa
corre (por ejemplo, pedir el elemento 10 de una lista de 3), sale como «ERROR AL CORRER» con la
línea donde pasó.

---

## Las palabras de Vex

Con las 12 primeras ya programas casi todo. Cada una se puede escribir en español o en inglés (y
mezclarlas).

| Español | English | Para qué |
|---|---|---|
| `si` | `if` | hacer algo solo si se cumple |
| `sino` | `else` | lo que pasa si no se cumple |
| `mientras` | `while` | repetir mientras se cumpla |
| `para` … `en` | `for` … `in` | repetir con cada elemento |
| `func` | `fn` | crear una función |
| `devuelve` | `return` | lo que regresa una función |
| `verdadero` / `falso` | `true` / `false` | sí y no |
| `y` / `o` / `no` | `and` / `or` / `not` | juntar condiciones |
| `rompe` | `break` | salir del ciclo |
| `sigue` | `continue` | saltar a la siguiente vuelta |
| `tipo` | `type` | crear tus propios tipos |
| `lanza` | `spawn` | correr algo al mismo tiempo |
| `var` | `let` | crear una variable (opcional) |
| `const` | `const` | un valor que nunca cambia |

Para ver todas las funciones que trae Vex: `vex funciones`.

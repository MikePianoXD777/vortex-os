//! Las guías de Vex: lecciones cortitas, cada una con un ejemplo para probar y un reto que Codify revisa
//! solo (corre tu programa y mira lo que escribe).

use serde::Serialize;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Paso {
    pub texto: &'static str,
    /// Un ejemplo para probar (vacío = solo texto).
    pub codigo: &'static str,
}

/// Un caso del reto: lo que se escribe en el teclado y lo que debe salir.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Caso {
    pub entrada: &'static str,
    /// Todos estos pedazos deben salir (en cualquier parte de la salida).
    pub debe_salir: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Guia {
    pub id: &'static str,
    pub titulo: &'static str,
    pub resumen: &'static str,
    pub pasos: &'static [Paso],
    pub reto: &'static str,
    /// Con qué empieza el editor del reto.
    pub inicial: &'static str,
    /// Palabras que el programa tiene que usar (para que el reto se resuelva como se pide).
    pub debe_usar: &'static [&'static str],
    pub casos: &'static [Caso],
    pub solucion: &'static str,
}

const fn p(texto: &'static str, codigo: &'static str) -> Paso {
    Paso { texto, codigo }
}

const fn caso(entrada: &'static str, debe_salir: &'static [&'static str]) -> Caso {
    Caso { entrada, debe_salir }
}

pub const GUIAS: &[Guia] = &[
    Guia {
        id: "hola",
        titulo: "Tu primer programa",
        resumen: "Haz que la computadora escriba lo que tú quieras.",
        pasos: &[
            p(
                "Un programa es una lista de órdenes que la computadora hace una por una, de arriba hacia abajo.",
                "",
            ),
            p(
                "La orden **muestra** escribe algo en la salida (el panel de abajo). Lo que va entre comillas es un *texto*.",
                "muestra(\"¡Hola, mundo!\")",
            ),
            p(
                "Puedes poner varias órdenes, una en cada línea. Presiona **Correr** (o F5) para ver qué pasa.",
                "muestra(\"Me gusta programar\")\nmuestra(\"Y esto es Vex\")",
            ),
        ],
        reto: "Haz que tu programa escriba: ¡Hola, Vortex!",
        inicial: "// Escribe tu programa aquí\n",
        debe_usar: &["muestra"],
        casos: &[caso("", &["¡Hola, Vortex!"])],
        solucion: "muestra(\"¡Hola, Vortex!\")\n",
    },
    Guia {
        id: "variables",
        titulo: "Cajas con nombre",
        resumen: "Guarda datos en variables para usarlos después.",
        pasos: &[
            p(
                "Una **variable** es una caja con nombre donde guardas un dato. Se crea con un igual.",
                "nombre = \"Mike\"\nedad = 13\nmuestra(nombre)\nmuestra(edad)",
            ),
            p(
                "Los números van sin comillas. Con ellos puedes hacer cuentas: + − * /.",
                "manzanas = 5\nmanzanas = manzanas + 3\nmuestra(manzanas)",
            ),
            p(
                "Para cambiar una variable un poquito hay atajos: **+=** suma y **-=** resta.",
                "puntos = 10\npuntos += 5\nmuestra(puntos)",
            ),
        ],
        reto: "Crea una variable con tu edad, súmale 10 y muestra el resultado.",
        inicial: "edad = 13\n",
        debe_usar: &["="],
        casos: &[caso("", &["23"])],
        solucion: "edad = 13\nedad += 10\nmuestra(edad)\n",
    },
    Guia {
        id: "llaves",
        titulo: "Texto con valores",
        resumen: "Mete el valor de una variable dentro de un texto.",
        pasos: &[
            p(
                "Dentro de un texto, lo que pongas entre **llaves { }** se cambia por su valor.",
                "nombre = \"Ana\"\nmuestra(\"Hola, {nombre}\")",
            ),
            p(
                "Entre las llaves también puedes hacer cuentas.",
                "precio = 20\nmuestra(\"Tres cuestan {precio * 3} pesos\")",
            ),
        ],
        reto: "Con ancho = 4 y alto = 5, muestra: El área es 20 (calculando el área, no escribiendo el 20).",
        inicial: "ancho = 4\nalto = 5\n",
        debe_usar: &["ancho * alto"],
        casos: &[caso("", &["El área es 20"])],
        solucion: "ancho = 4\nalto = 5\nmuestra(\"El área es {ancho * alto}\")\n",
    },
    Guia {
        id: "preguntar",
        titulo: "Preguntar",
        resumen: "Haz programas que platican con quien los usa.",
        pasos: &[
            p(
                "**lee_linea** espera a que la persona escriba algo y presione Enter. Lo que escribió se guarda en una variable.",
                "nombre = lee_linea(\"¿Cómo te llamas? \")\nmuestra(\"Mucho gusto, {nombre}\")",
            ),
            p(
                "Lo que se lee siempre es texto. Si quieres un número, conviértelo con **entero**.",
                "edad = entero(lee_linea(\"¿Cuántos años tienes? \"))\nmuestra(\"En 10 años tendrás {edad + 10}\")",
            ),
            p(
                "Cuando corras el programa, escribe tu respuesta en la cajita de abajo de la salida.",
                "",
            ),
        ],
        reto: "Pregunta el nombre de tu mejor amigo y salúdalo: Hola, (su nombre)!",
        inicial: "",
        debe_usar: &["lee_linea"],
        casos: &[caso("Cris\n", &["Hola, Cris"]), caso("Fósil\n", &["Hola, Fósil"])],
        solucion: "amigo = lee_linea(\"¿Cómo se llama tu mejor amigo? \")\nmuestra(\"Hola, {amigo}!\")\n",
    },
    Guia {
        id: "si",
        titulo: "Decidir con «si»",
        resumen: "Haz que tu programa tome decisiones.",
        pasos: &[
            p(
                "**si** hace algo solo cuando se cumple una condición. Lo que se hace va entre llaves.",
                "edad = 15\nsi edad >= 13 {\n    muestra(\"Ya eres adolescente\")\n}",
            ),
            p(
                "Con **sino** dices qué hacer cuando no se cumple.",
                "temperatura = 30\nsi temperatura > 25 {\n    muestra(\"Hace calor\")\n} sino {\n    muestra(\"Está fresco\")\n}",
            ),
            p(
                "Para comparar: == (igual), != (distinto), <, >, <=, >=. Para juntar: **y**, **o**, **no**.",
                "",
            ),
        ],
        reto: "Pregunta la edad. Si es 18 o más, muestra «Puedes votar»; si no, «Todavía no».",
        inicial: "edad = entero(lee_linea(\"¿Cuántos años tienes? \"))\n",
        debe_usar: &["si", "sino"],
        casos: &[
            caso("20\n", &["Puedes votar"]),
            caso("13\n", &["Todavía no"]),
            caso("18\n", &["Puedes votar"]),
        ],
        solucion: "edad = entero(lee_linea(\"¿Cuántos años tienes? \"))\nsi edad >= 18 {\n    muestra(\"Puedes votar\")\n} sino {\n    muestra(\"Todavía no\")\n}\n",
    },
    Guia {
        id: "para",
        titulo: "Repetir con «para»",
        resumen: "Haz que la computadora repita cosas por ti.",
        pasos: &[
            p(
                "**para** repite lo de adentro con cada número de un rango. **1..=5** quiere decir del 1 al 5.",
                "para i en 1..=5 {\n    muestra(\"Vuelta {i}\")\n}",
            ),
            p(
                "Con **..** (sin el igual) el último no entra: 0..3 es 0, 1 y 2.",
                "para i en 0..3 {\n    muestra(i)\n}",
            ),
        ],
        reto: "Muestra la tabla del 7: 7 × 1 = 7 hasta 7 × 10 = 70.",
        inicial: "",
        debe_usar: &["para"],
        casos: &[caso("", &["7 × 1 = 7", "7 × 5 = 35", "7 × 10 = 70"])],
        solucion: "para i en 1..=10 {\n    muestra(\"7 × {i} = {7 * i}\")\n}\n",
    },
    Guia {
        id: "mientras",
        titulo: "Repetir con «mientras»",
        resumen: "Repite hasta que algo cambie.",
        pasos: &[
            p(
                "**mientras** repite lo de adentro mientras la condición se cumpla. ¡Ojo: algo adentro tiene que cambiarla!",
                "vidas = 3\nmientras vidas > 0 {\n    muestra(\"Te quedan {vidas}\")\n    vidas -= 1\n}\nmuestra(\"Fin del juego\")",
            ),
            p(
                "**rompe** sale del ciclo antes de tiempo.",
                "n = 1\nmientras verdadero {\n    si n > 3 { rompe }\n    muestra(n)\n    n += 1\n}",
            ),
        ],
        reto: "Haz una cuenta regresiva del 5 al 1 y al final muestra ¡Despegue!",
        inicial: "n = 5\n",
        debe_usar: &["mientras"],
        casos: &[caso("", &["5\n4\n3\n2\n1\n¡Despegue!"])],
        solucion: "n = 5\nmientras n > 0 {\n    muestra(n)\n    n -= 1\n}\nmuestra(\"¡Despegue!\")\n",
    },
    Guia {
        id: "listas",
        titulo: "Listas",
        resumen: "Guarda muchas cosas en una sola variable.",
        pasos: &[
            p(
                "Una **lista** guarda varios valores en orden, entre corchetes.",
                "frutas = [\"mango\", \"pera\"]\nfrutas.agrega(\"uva\")\nmuestra(frutas)",
            ),
            p(
                "Cada elemento tiene una posición que empieza en **0**. Con [-1] sacas el último.",
                "frutas = [\"mango\", \"pera\", \"uva\"]\nmuestra(frutas[0])\nmuestra(frutas[-1])\nmuestra(frutas.largo())",
            ),
            p(
                "Con **para** recorres la lista completa.",
                "para fruta en [\"mango\", \"pera\"] {\n    muestra(\"Me gusta el {fruta}\")\n}",
            ),
        ],
        reto: "Haz una lista con 3 videojuegos, agrégale uno más y muestra cuántos hay.",
        inicial: "juegos = [\"Minecraft\", \"Roblox\", \"Fortnite\"]\n",
        debe_usar: &["agrega", "largo"],
        casos: &[caso("", &["4"])],
        solucion: "juegos = [\"Minecraft\", \"Roblox\", \"Fortnite\"]\njuegos.agrega(\"Zelda\")\nmuestra(juegos.largo())\n",
    },
    Guia {
        id: "funciones",
        titulo: "Tus propias órdenes",
        resumen: "Crea funciones para no repetir código.",
        pasos: &[
            p(
                "Una **función** es una orden nueva que inventas tú. Se crea con **func**.",
                "func saluda(quien) {\n    muestra(\"¡Hola, {quien}!\")\n}\nsaluda(\"Mike\")\nsaluda(\"Cris\")",
            ),
            p(
                "Con **devuelve** la función regresa un resultado.",
                "func cuadrado(n) {\n    devuelve n * n\n}\nmuestra(cuadrado(9))",
            ),
            p(
                "Una función no ve las variables de afuera: lo que necesite, pásaselo entre paréntesis.",
                "",
            ),
        ],
        reto: "Crea la función triple(n) que devuelva n por 3, y muestra triple(14).",
        inicial: "",
        debe_usar: &["func", "devuelve", "triple"],
        casos: &[caso("", &["42"])],
        solucion: "func triple(n) {\n    devuelve n * 3\n}\nmuestra(triple(14))\n",
    },
    Guia {
        id: "mapas",
        titulo: "Mapas",
        resumen: "Guarda datos por nombre, como un diccionario.",
        pasos: &[
            p(
                "Un **mapa** guarda pares **llave: valor**. Con la llave sacas el valor.",
                "edades = {\"Mike\": 13, \"Cris\": 16}\nmuestra(edades[\"Cris\"])\nedades[\"Ana\"] = 12\nmuestra(edades)",
            ),
            p(
                "Contar cosas es facilísimo: si la llave no existe, **+=** empieza en cero.",
                "votos = {}\npara v en [\"pizza\", \"tacos\", \"pizza\"] {\n    votos[v] += 1\n}\nmuestra(votos)",
            ),
        ],
        reto: "Cuenta cuántas veces sale cada palabra en \"sol luna sol estrella sol\" y muestra cuántas veces salió sol.",
        inicial: "frase = \"sol luna sol estrella sol\"\n",
        debe_usar: &["+="],
        casos: &[caso("", &["3"])],
        solucion: "frase = \"sol luna sol estrella sol\"\nconteo = {}\npara p en frase.divide(\" \") {\n    conteo[p] += 1\n}\nmuestra(conteo[\"sol\"])\n",
    },
    Guia {
        id: "tipos",
        titulo: "Tus propios tipos",
        resumen: "Junta varios datos en una sola cosa.",
        pasos: &[
            p(
                "Con **tipo** creas tu propia clase de cosa, con sus partes.",
                "tipo Jugador {\n    nombre: Texto\n    vida: Entero\n}\nmike = Jugador { nombre: \"Mike\", vida: 100 }\nmike.vida -= 30\nmuestra(\"{mike.nombre} tiene {mike.vida} de vida\")",
            ),
            p("Las partes se leen y se cambian con un punto: **mike.vida**.", ""),
        ],
        reto: "Crea el tipo Mascota (nombre y edad), crea a Firulais de 3 años y muestra: Firulais tiene 3 años",
        inicial: "",
        debe_usar: &["tipo", "Mascota"],
        casos: &[caso("", &["Firulais tiene 3 años"])],
        solucion: "tipo Mascota {\n    nombre: Texto\n    edad: Entero\n}\nm = Mascota { nombre: \"Firulais\", edad: 3 }\nmuestra(\"{m.nombre} tiene {m.edad} años\")\n",
    },
    Guia {
        id: "vortex",
        titulo: "Tu escritorio",
        resumen: "Controla Vortexine's desde tus programas.",
        pasos: &[
            p(
                "Vex trae funciones para tu escritorio: **notifica** manda un aviso, **ventana_activa** dice qué app usas y **espacio_actual** en qué escritorio estás.",
                "notifica(\"Vex\", \"¡Mi primer aviso!\")\nmuestra(ventana_activa())\nmuestra(espacio_actual())",
            ),
            p(
                "Con **hyprctl** le das cualquier orden a Hyprland, como cambiar de escritorio.",
                "hyprctl(\"dispatch workspace 2\")",
            ),
        ],
        reto: "Muestra en qué escritorio estás con el mensaje: Estoy en el escritorio (número)",
        inicial: "",
        debe_usar: &["espacio_actual"],
        casos: &[caso("", &["Estoy en el escritorio"])],
        solucion: "muestra(\"Estoy en el escritorio {espacio_actual()}\")\n",
    },
    Guia {
        id: "tareas",
        titulo: "Al mismo tiempo",
        resumen: "Usa todos los núcleos de tu procesador.",
        pasos: &[
            p(
                "**lanza** corre una función en otro núcleo mientras tu programa sigue. Para que te mande resultados, usa un **canal**.",
                "func trabajo(n: Entero, avisos: Canal[Texto]) {\n    avisos.envia(\"terminé la tarea {n}\")\n}\navisos: Canal[Texto] = canal()\npara i en 1..=3 {\n    lanza trabajo(i, avisos)\n}\npara i en 1..=3 {\n    muestra(avisos.recibe())\n}",
            ),
            p(
                "Lo que le pasas a **lanza** se copia: cada tarea trabaja con lo suyo y nunca se pisan.",
                "",
            ),
        ],
        reto: "Lanza 4 tareas que manden el cuadrado de su número por un canal, y muestra la suma de los 4 (1 + 4 + 9 + 16).",
        inicial: "",
        debe_usar: &["lanza", "canal"],
        casos: &[caso("", &["30"])],
        solucion: "func cuadrado(n: Entero, c: Canal[Entero]) {\n    c.envia(n * n)\n}\nc: Canal[Entero] = canal()\npara i en 1..=4 {\n    lanza cuadrado(i, c)\n}\nsuma = 0\npara i en 1..=4 {\n    suma += c.recibe()\n}\nmuestra(suma)\n",
    },
];

pub fn guia(id: &str) -> Option<&'static Guia> {
    GUIAS.iter().find(|g| g.id == id)
}

pub fn guias_json() -> String {
    serde_json::to_string(GUIAS).unwrap_or_else(|_| "[]".into())
}

/// Cómo le fue a un reto.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Resultado {
    pub bien: bool,
    /// Lo que se le dice a quien lo intentó (felicitación o qué falta).
    pub mensaje: String,
    /// Lo que escribió el programa en el caso que falló (o en el primero).
    pub salida: String,
}

fn mal(mensaje: impl Into<String>, salida: impl Into<String>) -> Resultado {
    Resultado {
        bien: false,
        mensaje: mensaje.into(),
        salida: salida.into(),
    }
}

/// Corre un ejecutable con `entrada`, con un límite de tiempo. Devuelve lo que escribió (stdout y
/// stderr juntos) o `None` si se pasó del tiempo.
fn correr_con_limite(exe: &std::path::Path, entrada: &str, limite: Duration) -> Option<String> {
    let mut hijo = Command::new(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    if let Some(mut e) = hijo.stdin.take() {
        let _ = e.write_all(entrada.as_bytes());
    }
    let leer = |s: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            if let Some(mut s) = s {
                let _ = s.read_to_end(&mut v);
            }
            v
        })
    };
    let out = leer(hijo.stdout.take().map(|s| Box::new(s) as _));
    let err = leer(hijo.stderr.take().map(|s| Box::new(s) as _));
    let inicio = Instant::now();
    loop {
        match hijo.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if inicio.elapsed() < limite => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = hijo.kill();
                let _ = hijo.wait();
                return None;
            }
        }
    }
    let mut s = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
    s.push_str(&String::from_utf8_lossy(&err.join().unwrap_or_default()));
    Some(s)
}

/// Revisa el reto de una guía: compila el programa, lo corre con cada caso y mira la salida.
pub fn comprobar(id: &str, codigo: &str) -> Resultado {
    comprobar_con_limite(id, codigo, Duration::from_secs(10))
}

fn comprobar_con_limite(id: &str, codigo: &str, limite: Duration) -> Resultado {
    let Some(g) = guia(id) else {
        return mal("No conozco esa guía.", "");
    };
    for palabra in g.debe_usar {
        if !codigo.contains(palabra) {
            return mal(
                format!("Casi: para este reto tu programa tiene que usar «{palabra}»."),
                "",
            );
        }
    }
    let exe = match vex::compilador::compilar_con_cache("reto.vx", codigo) {
        Ok(e) => e,
        Err(vex::compilador::Fallo::Programa(d)) => {
            return mal(
                "Tu programa tiene un error. Léelo con calma: dice dónde está y cómo arreglarlo.",
                vex::diag::mostrar(&d, "reto.vx", codigo, false),
            );
        }
        Err(vex::compilador::Fallo::Sistema(m)) => return mal(m, ""),
    };
    let mut primera = String::new();
    for (i, c) in g.casos.iter().enumerate() {
        let Some(salida) = correr_con_limite(&exe, c.entrada, limite) else {
            return mal(
                "Tu programa tardó demasiado: ¿hay un «mientras» que nunca termina?",
                "",
            );
        };
        if i == 0 {
            primera = salida.clone();
        }
        if let Some(falta) = c.debe_salir.iter().find(|p| !salida.contains(**p)) {
            let con = if c.entrada.trim().is_empty() {
                String::new()
            } else {
                format!(" (cuando escriben «{}»)", c.entrada.trim())
            };
            return mal(
                format!(
                    "Todavía no{con}: en la salida debería aparecer «{}».",
                    falta.replace('\n', "⏎")
                ),
                salida,
            );
        }
    }
    Resultado {
        bien: true,
        mensaje: "¡Lo lograste! 🎉".into(),
        salida: primera,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_guia_completa_y_su_solucion_pasa() {
        assert!(GUIAS.len() >= 12);
        for g in GUIAS {
            assert!(!g.pasos.is_empty() && !g.casos.is_empty(), "{}", g.id);
            for p in g.pasos {
                if !p.codigo.is_empty() {
                    assert!(
                        vex::revisar(p.codigo).is_ok(),
                        "{}: el ejemplo no compila:\n{}",
                        g.id,
                        p.codigo
                    );
                }
            }
            // `vortex` necesita Hyprland: solo se revisa que compile (sin Hyprland da 0 o un error).
            if g.id == "vortex" {
                assert!(vex::revisar(g.solucion).is_ok());
                continue;
            }
            let r = comprobar(g.id, g.solucion);
            assert!(r.bien, "{}: {} / {}", g.id, r.mensaje, r.salida);
        }
    }

    #[test]
    fn explica_lo_que_falta() {
        let r = comprobar("hola", "muestra(\"Hola\")\n");
        assert!(!r.bien && r.mensaje.contains("¡Hola, Vortex!"), "{r:?}");
        let r = comprobar("hola", "x = 1\n");
        assert!(r.mensaje.contains("muestra"));
        let r = comprobar(
            "si",
            "edad = entero(lee_linea(\"\"))\nsi edad > 18 {\n    muestra(\"Puedes votar\")\n} sino {\n    muestra(\"Todavía no\")\n}\n",
        );
        assert!(!r.bien && r.mensaje.contains("«18»"), "{r:?}");
        let r = comprobar("hola", "muestra(nombr)\n");
        assert!(r.salida.contains("NOMBRE QUE NO CONOZCO"));
        let r = comprobar_con_limite(
            "mientras",
            "mientras verdadero {\n    n = 1\n}\nmuestra(\"Despegue\")\n",
            Duration::from_secs(1),
        );
        assert!(r.mensaje.contains("tardó"), "{r:?}");
    }
}

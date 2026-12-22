# Plan: del bash a Rust

Los scripts de bash que quedan en `bin/`, qué hacen, cuánto cuesta pasarlos y en qué orden conviene. En la
tabla, «hecho» es que ya es de Rust. Líneas del bash, contadas con `wc -l`, comentarios incluidos: 7 983 en `bin/`, de las que 7 731
son de los 24 scripts de abajo y 252 de los 12 lanzadores ya hechos.

## Cómo se porta cada uno

El patrón ya está en `vortex-bench`, `vortex-mcp` y `vortex-ia`:

1. Leer el script completo y a quien lo llama (`bin/vortex`, QML, `config/hypr`, `install/`, `iso/`, el gestor).
2. Crate en `rust/apps/`, o un módulo de `vortex-utiles` si es chico. Mismas órdenes, textos, archivos y códigos de salida.
3. Correr su prueba de `pruebas/` contra el bash y contra el binario, y comparar, **antes** de borrar el bash.
4. `bin/vortex-X` queda como lanzador de `/usr/lib/vortex/vortex-X-rs`. Si falta el binario, lo dice y sale con 1.
5. Empaquetarlo en `packaging/vortex-rust/PKGBUILD`.

Si el script no tiene prueba, primero se le escribe una contra el bash.

## No todo conviene

Un script que solo llama a otros programas no gana nada en Rust. Vale la pena donde hay estado, JSON, tiempos o un
proceso que se queda corriendo. Además, lo que arregla el sistema o corre antes de que esté instalado `vortex-rust` no
puede depender de él: si ese paquete falla, tienen que seguir sirviendo.

## Los scripts

Dificultad: **baja** (un día o menos de cambios chicos, poco que romper), **media** (varios casos o programas
externos), **alta** (mucha superficie, root o arranque).

| Script | Líneas | Qué hace | Prueba | Dificultad | Orden |
|---|---:|---|---|---|---|
| `vortex-partida` | 208 | Resumen de la partida: temperaturas, FPS, tirones, clips e historial en CSV | `partida.sh` | media | hecho |
| `vortex-clips` | 166 | Los últimos 30 s: maneja gpu-screen-recorder y sigue al monitor enfocado | `clips.sh` | media | hecho |
| `vortex-disco` | 246 | Avisos de disco casi lleno y salud SMART | `disco.sh` | media | hecho |
| `vortex-guardados` | 236 | Copias de las partidas guardadas al abrir un juego, y restaurarlas | `guardados.sh` | media | hecho |
| `vortex-pantallas` | 66 | Pone cada monitor a su frecuencia más alta | `pantallas.sh` | baja | hecho (`vortex-escritorio`) |
| `vortex-cerrar-app` | 143 | Cierra una app completa: Flatpak, scope de systemd o árbol de procesos | `cerrar-app.sh` | media | hecho (`vortex-escritorio`) |
| `vortex-sesiones` | 235 | Guarda y reabre las apps de una sesión de trabajo en sus escritorios | `sesiones.sh` | media | hecho (`vortex-escritorio`) |
| `vortex-mods` | 294 | Mods de Minecraft: instancias, búsqueda e instalación desde Modrinth | `mods.sh` | media | hecho (`vortex-extras`) |
| `vortex-onedrive` | 234 | OneDrive como carpeta, con rclone; estado en JSON para el panel | `onedrive.sh` | media | hecho (`vortex-extras`) |
| `vortex-otaku` | 540 | Modo otaku: baja fondos de Wallhaven y cambia y devuelve los ajustes del shell | `otaku.sh` | media | hecho (`vortex-extras`) |
| `vortex-restore` | 253 | Puntos de restauración de la configuración, sobre un repo git aparte | `restore.sh` | alta | 4 |
| `vortex-arreglar` | 562 | «Algo no funciona»: revisa sonido, red, disco, pacman… y arregla lo que puede | `arreglar.sh` | alta | 4 |
| `vortex-reporte` | 147 | Junta el reporte del equipo y le quita usuario, IP, MAC y correos | `reporte.sh` | media | 4 |
| `vortex-android` | 364 | Juegos de Android con Waydroid: preparar, abrir, buscar, apagar solo | `android-*.sh` | alta | 5 |
| `vortex-camara` | 98 | Instala, quita y abre Vortexine's Camera | `vortex-camera.sh` | baja | 6 |
| `vortex-exe` | 102 | Instala, quita y abre Vortexine's Runner, y su motor (Proton) | `vortex-runner.sh` | baja | 6 |
| `vortex-captura` | 50 | Capturas de región, pantalla o ventana | no | baja | se queda |
| `vortex-texto` | 83 | Copia el texto de una zona de la pantalla (OCR con tesseract) | `texto.sh` | baja | se queda |
| `vortex-flatpaks` | 44 | Instala al arrancar los Flatpak elegidos en el instalador | no | baja | se queda |
| `vortex-os-release` | 27 | Pone el nombre del sistema en os-release (hook de pacman) | no | baja | se queda |
| `vortex-sesion` | 60 | Inicio de sesión: lo lanza greetd y entra a Hyprland | `sesiones.sh`, `inicio.sh` | alta | se queda |
| `vortex-limpiar` | 193 | Deja limpio un sistema que venía de otra distro (root) | no | alta | se queda |
| `vortex-firmar` | 167 | Secure Boot: firma kernels y systemd-boot (root, hook de pacman) | no | alta | se queda |
| `vortex` | 3213 | El comando principal: actualizar, configurar, modo juego, sonidos, fondos… (121 funciones) | muchas | muy alta | al final, por partes |

Los 16 que ya son lanzadores de Rust: `bench`, `bt-agente`, `dictar`, `enlace`, `gestor`, `ia`, `mcp`, `memoria`, `pdf`,
`qr`, `tareas`, `usb`, `partida`, `clips`, `disco` y `guardados`.

## Por qué ese orden

1. **Lo que corre mientras juegas.** `partida` y `clips` se quedan en segundo plano y dan vueltas cada pocos segundos
   lanzando `jq`, `hyprctl` y `sed`; `disco` y `guardados` los llama `vortex-gestor`, que ya es de Rust. Aquí es donde
   puede bajar el gasto (hay que medirlo antes y después) y todos tienen prueba.
   Hecho en `rust/apps/vortex-juegos`. Medido 50 s con el mismo escritorio falso, por minuto: `partida` pasó de
   428 ms de CPU y 355 procesos a 34 ms y 13 (12 son `nvidia-smi`), y `clips` de 311 ms y 228 procesos a
   13 ms y 2.
2. **Lo que habla con Hyprland.** Los tres leen el JSON de `hyprctl` y comparten código con el gestor.
3. **Lo que trata con JSON y la red.** `mods` y `otaku` son casi todo `jq` y `curl`.
4. **Los que tocan tu configuración.** `restore` y `arreglar` son los que usas cuando algo va mal: un error ahí cuesta
   caro. `reporte` llama a `arreglar`, así que va después.
5. **Android.** Mezcla root, Waydroid y trozos de Python; no se puede probar sin un equipo de verdad.
6. **Los instaladores de Camera y Runner.** Son casi iguales entre sí: un solo módulo para los dos.

## Los que se quedan en bash

- `captura`, `texto` y `flatpaks` son cadenas cortas de otros programas.
- `os-release`, `sesion`, `limpiar` y `firmar` corren como root o en el arranque. Si `vortex-rust` está roto o a medio
  actualizar, el equipo tiene que poder encender, entrar y firmar su kernel.
- Por lo mismo hay que decidir algo antes de portar `restore` y `arreglar`: `vortex emergencia` se usa desde una
  terminal cuando el escritorio no sirve. Una salida es dejar esa orden en bash y portar el resto.

## `bin/vortex`

No se reescribe de una vez. Ya delega muchas órdenes con `exec`; el camino es seguir así, sacando una orden a la vez a
un binario y dejando el `case` como despachador. Buenas primeras candidatas: `modo-juego`, `rendimiento`,
`sonidos`, `fondo` y `bateria`. `actualizar` va al final o se queda: es quien instala `vortex-rust`.

## El Python que hay dentro de estos scripts

- `vortex-android` (cinco usos): JSON, escapar texto de una URL, leer la lista de apps y un entorno de Python para el
  programa que instala las capas de Android. Lo último es de terceros y se queda.
- `vortex-otaku` (una): corre `config/fondos/otaku/generar.py` si no hay red ni fondo guardado.

# Miku en Rust

Miku entera: el comando, la ventana y la voz de fábrica. Reescritura de lo que era `apps/miku` en Python + PySide6, que ya
se retiró: el paquete `vortex-miku` no pide PySide6. `/usr/bin/vortex-miku` solo ejecuta `vortex-miku-rs`; si falta el
binario lo dice y sale con 1 (`VORTEX_MIKU_PYTHON` ya no hace nada). En `apps/miku` quedan sus datos y las dos voces que
siguen en Python.

| Crate | Qué es |
|---|---|
| `vortex-miku` (este) | El motor sin Qt y el comando. Binarios: `vortex-miku-rs` (el comando), `miku-aux` (servidor MCP de las acciones, permiso de internet y mejores momentos) y `vortex-dictar-rs` (Super+Shift+D). |
| `vortex-miku-qt` (`qt/`) | La ventana `miku-rs`: el panel de voz y el avatar (cxx-qt y QtWebEngine). |
| `vortex-miku-voz` (`voz/`) | `miku-voz`: la voz de fábrica, Supertonic 3 sobre onnxruntime. |

## Se queda en Python

- **Voz natural** (`voz_natural.py` y `vortex-miku natural`): PyTorch, Qwen3-TTS y qwentts.cpp en su propio entorno.
- **ElevenLabs** (`elevenlabs.py`, `voz_worker.py` y `vortex-miku elevenlabs`). Rust solo lee la clave y quita las etiquetas
  del texto. Es HTTP con curl: se podría portar. `voz_worker.py` conserva Supertonic en Python porque es la voz de
  respaldo cuando ElevenLabs falla (`VORTEX_MIKU_VOZ_PYTHON=1` la fuerza también como voz de fábrica).
- Las dos órdenes las atiende `vortex-miku-python`, que llama el comando de Rust; cuando cambia la voz le pide a este que
  vuelva a abrir a Miku (`vortex-miku-rs reabrir`: 0 = estaba abierta, 3 = cerrada).
- **La persona** (`persona/*.txt`), `voces.json` y **la página web** del avatar (`web/`, three.js y VRM) no son Python: son
  datos, y se quedan en `apps/miku`.

Nada de esto usa PySide6. El `.so` de onnxruntime que carga `miku-voz` viene en `python-onnxruntime-cpu`.

## Quien ya tenía la de Python

Todo sigue en su sitio, porque son los mismos archivos: `~/.config/vortex/miku.json`, las claves (el llavero o
`~/.config/vortex/*.clave`), sus notas en `Documentos/Miku`, y los modelos, la voz natural y el modelo 3D propio en
`~/.local/share/vortex/miku`. Super+O, el `.desktop`, Ajustes y `vortex-partida` ya llamaban a `vortex-miku`, y
`vortex-ollama.service` no cambia. Si la ventana de Python quedó abierta al actualizar, Super+O la cierra. El paquete pide
`vortex-rust>=0.1.0-45`: con uno más viejo, pacman no lo instala y sigue la Miku que había.

## Diferencias con la de Python

### Arreglado

Primero, las que se notaban:

- **«Mejores momentos» se caía al mandar el primer aviso.** `momentos::correr_con_limite` pedía siempre la entrada del
  programa que lanza, y `notify-send` va sin ella. Ningún otro aviso del crate tenía ese problema. Prueba:
  `tests/momentos.rs::con_avisos_termina_y_avisa_al_empezar_y_al_final`.
- **La visita con voz natural y GPU chica se quedaba sin voz.** `VORTEX_MIKU_VOZ` quería decir dos cosas: la voz con la que
  habla (el id, como en Python) y la ruta de `miku-voz`. Ahora la ruta es `VORTEX_MIKU_VOZ_BIN`; una ruta en
  `VORTEX_MIKU_VOZ` (con «/») sigue valiendo. Pruebas: `la_visita_con_gpu_chica_habla_con_la_voz_ligera`
  (`tests/asistente.rs`) y las de `sentir jugando` y `decir` (`tests/cli.rs`).
- **Una respuesta cortada a medias pasaba por completa** con la IA local, Gemini, ChatGPT y «otra»: se guardaba en la
  conversación, y una acción pedida a medias se corría. Ahora dice «Se cortó la respuesta de…». Es más estricto que
  Python, que solo lo nota si la conexión se rompe o se agota el tiempo: aquí también cuenta que falten bytes o el trozo
  final y, con los tres proveedores conocidos, que se cierre sin «[DONE]» ni `finish_reason`. De «otra» no se sabe si
  los manda, así que ahí un cierre limpio se acepta. Prueba:
  `tests/ia.rs::una_respuesta_cortada_no_pasa_por_completa`.
- **Los botones de la bienvenida del modo compañera no cabían** en el panel de solo voz: medían 682 px en un cuerpo de 392 y
  el «No» quedaba fuera, sin forma de llegar a él. Ahora pasan a otra fila. Prueba:
  `qt/tests/interfaz.rs::los_tres_botones_de_la_bienvenida_caben` (escalas 0.85, 1 y 1.5).

Y las que estaban anotadas como menores. Cada prueba falla con el código de antes:

| Qué | Ahora | Prueba |
|---|---|---|
| `nvidia-smi` colgado | 10 s y la visita va con la voz ligera | `cli::un_nvidia_smi_colgado_no_cuelga_la_visita` |
| `secret-tool` colgado | 5 s (10 al guardar) y se usa el archivo de la clave | `cli::un_llavero_colgado_no_cuelga_la_clave` |
| `hyprctl` y `xdg-user-dir` colgados al grabar | 5 s | `cli::grabar_no_se_cuelga_con_hyprctl_ni_xdg_user_dir` |
| `vortex claude activado` y `claude auth status` colgados | 10 s y se pregunta igual | `cerebro::un_auth_status_colgado_no_cuelga_la_pregunta` |
| `ffprobe` y la miniatura colgados | 60 s (falla y lo dice) y 120 s (sigue sin ella) | `momentos::ffprobe_o_la_miniatura_colgados_no_cuelgan_el_trabajo` |
| `systemctl` de Ollama colgado | 15 s (5 al parar) y levanta su `ollama serve` | `ia::el_ollama_propio_se_cierra_con_calma_y_luego_a_la_fuerza` |
| `ollama serve` propio | en su sesión; SIGTERM y, a los 2 s, SIGKILL | la misma |
| `claude` que no se va al cancelar | SIGKILL a los 2 s, aunque ya haya otra pregunta | `cerebro::cancelar_cierra_a_la_fuerza_a_un_claude_terco`, `la_pregunta_siguiente_no_salva_al_claude_terco` |
| `claude` vivo al cerrar a Miku | se espera a que se vaya antes de borrar la conversación | `cerebro::olvidar_espera_a_que_claude_se_vaya` |
| No puede leer o guardar sus notas | lo dice, sale con 1 y no avisa ni abre nada | `cli::si_no_puede_guardar_sus_notas_lo_dice_y_no_avisa` |
| Respuesta de Ollama que no es JSON | no cuenta como Ollama ni como modelo bajado | `ia::una_respuesta_de_ollama_que_no_es_json_no_vale` |
| Descarga de la IA local cortada | «Se cortó… Mira tu internet» | `ia::la_descarga_cortada_dice_que_fue_el_internet` |
| Clave pegada con caracteres invisibles | se quitan | `ia::la_clave_pegada_pierde_lo_que_no_se_ve` |
| Avisos largos (y permisos) en el panel | se leen desde el principio | `interfaz::el_panel_de_voz` |
| `VORTEX_MIKU_VISITA`, `_PREGUNTA`, `_COMPANERA`, `_VOZ`, `_CHAT` | no los heredan los hijos | `interfaz::los_hijos_no_heredan_los_encargos_del_comando` |
| Errores con «(os error 13)» | solo la causa | `cli::los_errores_del_sistema_no_traen_su_numero` |
| Al parar una grabación | contesta la ruta completa | `acciones::al_parar_una_grabacion_dice_donde_quedo` |
| Descarga redirigida a http | «redirección no permitida» | `descargas::una_redireccion_a_http_no_se_sigue_y_lo_dice` |
| La versión | la del paquete, una sola | `interfaz::la_version_es_la_del_paquete` |

De paso, dos cosas que salieron al probar: unas notas que están pero no se pueden leer ya no se pisan con unas nuevas
(`cli::unas_notas_que_no_se_pueden_leer_no_se_pisan`; la de Python también las pisaba si no tenía permiso), y un video
largo en el que no pasa nada ya no tumba «mejores momentos».

`VORTEX_MIKU_LIMITE_MAX=segundos` acorta esos tiempos límite: es para las pruebas.

### Se dejan

- **`oido`**: el texto de un error del micrófono trae el nombre de Rust y no el de Python. Los dos son un detalle técnico
  entre paréntesis; lo que hay que hacer se dice igual.
- **Los errores del sistema siguen en inglés** («Not a directory»), como en Python.
- **Sin límite a propósito**, como en Python: decir una frase con `vortex-miku decir` (la voz natural en la CPU tarda lo que
  tarda), analizar el sonido y el movimiento de un video largo, y el aviso con botón (espera a que lo cierres).

### A propósito distinto

- La misma frase con Supertonic no da los mismos bytes: el ruido inicial no es el de numpy. Sigue siendo repetible.
- El filtro de agudos rellena hasta una potencia de dos: cambia los primeros y últimos instantes del audio (0,05 como
  máximo); el resto es igual.
- El contexto de sentimientos pide además hablar «normal: sin «hmph»…», como la persona.
- Rust tiene cosas que Python no: el chat mini (`vortex-miku chat`) y el rótulo «Cámara» en el panel.

## Cómo se comparó con la de Python

El código de Python está en git, antes de este cambio (`git log -- apps/miku/miku/asistente.py`).

«Leído»: las dos versiones lado a lado. «Comparado»: nombres de función y textos con un script, sin leer cada línea.
«Medido»: mismas entradas al azar a las dos y misma salida (unos 16 800 casos entre todas las funciones).

| Python | Rust | Cómo se revisó |
|---|---|---|
| `asistente.py` | `asistente.rs` | leído; `emocion_de` medido |
| `app.py` | `qt/src/main.rs`, `interfaz.rs` | leído |
| `ui_panel.py`, `ui_avatar.py` | `Panel.qml`, `Avatar.qml`, `puente.rs` | leído |
| `colores.py` | `vortex_core::paleta`, `interfaz.rs` | leído en parte |
| `acciones_mcp.py` | `acciones.rs`, `mcp.rs`, `miku-aux` | leído en parte (abrir, comandos, grabar) |
| `cerebro.py` | `cerebro.rs` | leído; frases y errores medidos |
| `cerebro_abierto.py` | `cerebro_abierto.rs`, `mcp.rs` | leído |
| `ia.py` | `ia.rs`, `http.rs` | leído |
| `momentos.py` | `momentos.rs` | leído; mismo proyecto y mismos avisos con un video de mentira |
| `grabacion.py`, `camara.py` | `grabacion.rs`, `camara.rs` | leído; `pidio_camara` medido |
| `corazon.py` | `corazon.rs` | medido: hablar, responder, contexto, visitas, partidas, boda y los archivos que deja |
| `companera.py` | `companera.rs` | medido: frases de control, pausa, bitácora y motivos para no asomarse |
| `config.py` | `config.rs` | medido al leer, con valores mal puestos |
| `audio.py`, `motor_voz.py`, `voz_worker.py` (Supertonic) | crate `voz` | leído en parte (la síntesis con onnxruntime, no); texto, trozos, boca y sonido medidos. La voz real no se oyó aquí |
| `oido.py` | `oido.rs` | leído en parte; `limpiar` medido. Sin micrófono ni whisper reales |
| `descargas.py`, `permiso_web.py`, `rutas.py`, `voces.py` | `descargas.rs`, `permiso_web.rs`, `rutas.rs`, `voz.rs` | comparado |
| `vortex-miku-python` | `cli/` | `sentir` leído; el resto, comparado |

## Pruebas

```sh
cargo test -p vortex-miku -p vortex-miku-voz   # el motor, el comando y la voz, con programas y servidores falsos
cargo test -p vortex-miku-qt                   # la ventana, offscreen
python3 -I apps/miku/pruebas/natural.py        # lo que sigue en Python (desde la raíz del repo; pide numpy)
python3 -I apps/miku/pruebas/elevenlabs.py
```

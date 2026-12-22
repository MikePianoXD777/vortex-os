# Miku en Rust

Reescritura de `apps/miku` (Python + PySide6). El lanzador `/usr/bin/vortex-miku` abre esta si está instalada; con
`VORTEX_MIKU_PYTHON=1`, o si falta el binario, corre `vortex-miku-python`. **El Python sigue en el repo y en el
paquete**: aquí abajo está lo que falta para poder quitarlo.

| Crate | Qué es |
|---|---|
| `vortex-miku` (este) | El motor sin Qt y el comando. Binarios: `vortex-miku-rs` (el comando), `miku-aux` (servidor MCP de las acciones, permiso de internet y mejores momentos) y `vortex-dictar-rs` (Super+Shift+D). |
| `vortex-miku-qt` (`qt/`) | La ventana `miku-rs`: el panel de voz y el avatar (cxx-qt y QtWebEngine). |
| `vortex-miku-voz` (`voz/`) | `miku-voz`: la voz de fábrica, Supertonic 3 sobre onnxruntime. |

## Lo que hay que igualar

Diagnóstico de `apps/miku/miku/*.py` y `vortex-miku-python` contra estos crates. Nada de esto está arreglado todavía.

### Fallas que se notan

1. **«Mejores momentos» se cae al empezar.** `momentos::avisar` lanza `notify-send` con la entrada cerrada y
   `correr_con_limite` hace `h.stdin.take().unwrap()`: entra en pánico (código 101) después del primer aviso, y no se
   arma ningún proyecto. Reproducido con un `notify-send` falso; el de Python termina bien con el mismo video. La
   prueba `tests/momentos.rs` no lo ve porque corre con `VORTEX_MIKU_SIN_AVISOS=1`.
2. **La visita con voz natural y GPU chica se queda sin voz.** `VORTEX_MIKU_VOZ` significa dos cosas:
   `cli/sentir.rs::abrir_con` pone ahí el *id* de la voz ligera (`supertonic-f1`) y `voz.rs::voz_rust` lo lee como la
   *ruta* del binario `miku-voz`, así que intenta correr un programa que se llama «supertonic-f1». Visto en el código,
   no ejecutado. Hay que separar los nombres.
3. **Una respuesta cortada a medias pasa por completa** (`cerebro_abierto.rs::una_vuelta`): si la red se cae cuando ya
   había llegado texto, Python avisa «Se cortó la respuesta de…»; Rust solo avisa si no había llegado nada.
4. **Botones del panel de solo voz** (`Panel.qml`): van en un `Row` sin desplazamiento a los lados. Los tres de la
   bienvenida del modo compañera parecen no caber en el ancho del panel; en Python salía una barra. Falta medirlo.

### Diferencias menores

- **Panel**: baja al final con cualquier texto nuevo; en Python solo con las respuestas (los avisos largos se leían
  desde el principio).
- **Errores del sistema**: varios avisos traen «(os error 13)» en inglés; Python decía solo la causa.
- **`corazon`**: si no puede leer o guardar sus notas, Python lo dice y sale con 1; Rust calla y sale con 0.
- **Sin tiempo límite** en Rust: `nvidia-smi`, `vortex claude activado`, `claude auth status`, `secret-tool`,
  `xdg-user-dir`, `hyprctl` (al grabar), `ffprobe`, la miniatura de cada momento y `systemctl` de Ollama. Si uno se
  cuelga, se cuelga lo que lo llamó.
- **`cerebro`**: al cancelar solo manda SIGTERM; Python fuerza el cierre de `claude` si a los 2 s sigue vivo.
- **`ia`**: `limpiar_clave` no quita caracteres invisibles que no son de control (U+200B, por ejemplo); una respuesta de
  Ollama que no es JSON cuenta como buena; el `ollama serve` propio no va en su sesión aparte y se cierra con SIGKILL
  (Python: SIGTERM); si se corta la descarga del modelo dice «terminó a medias» y no «Se cortó… Mira tu internet».
- **`acciones`**: al parar una grabación contesta solo el nombre del archivo; Python daba la ruta completa.
- **`descargas`**: una redirección que no es segura se rechaza igual (curl), pero el mensaje es «sin conexión».
- **Entorno**: `VORTEX_MIKU_VISITA`, `_PREGUNTA`, `_COMPANERA` y `_VOZ` no se quitan del entorno al leerlas: las heredan
  los procesos hijos.
- **`oido`**: el texto de un error del micrófono trae el nombre de Rust y no el de Python.
- `interfaz::VERSION` dice 1.3.0 y `lib::VERSION`, 4.0.0.

### A propósito distinto (no hay que igualarlo)

- La misma frase con Supertonic no da los mismos bytes: el ruido inicial no es el de numpy. Sigue siendo repetible.
- El filtro de agudos rellena hasta una potencia de dos: cambia los primeros y últimos instantes del audio (0,05 como
  máximo); el resto es igual.
- El contexto de sentimientos pide además hablar «normal: sin «hmph»…», como la persona.
- Rust tiene cosas que Python no: el chat mini (`vortex-miku chat`) y el rótulo «Cámara» en el panel.

## Igualado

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
| `momentos.py` | `momentos.rs` | leído (falla 1) |
| `grabacion.py`, `camara.py` | `grabacion.rs`, `camara.rs` | leído; `pidio_camara` medido |
| `corazon.py` | `corazon.rs` | medido: hablar, responder, contexto, visitas, partidas, boda y los archivos que deja |
| `companera.py` | `companera.rs` | medido: frases de control, pausa, bitácora y motivos para no asomarse |
| `config.py` | `config.rs` | medido al leer, con valores mal puestos |
| `audio.py`, `motor_voz.py`, `voz_worker.py` (Supertonic) | crate `voz` | leído en parte (la síntesis con onnxruntime, no); texto, trozos, boca y sonido medidos. La voz real no se oyó aquí |
| `oido.py` | `oido.rs` | leído en parte; `limpiar` medido. Sin micrófono ni whisper reales |
| `descargas.py`, `permiso_web.py`, `rutas.py`, `voces.py` | `descargas.rs`, `permiso_web.rs`, `rutas.rs`, `voz.rs` | comparado |
| `vortex-miku-python` | `cli/` | `sentir` leído; el resto, comparado |

## Se queda en Python

- **Voz natural** (`voz_natural.py` y `vortex-miku natural`): PyTorch, Qwen3-TTS y qwentts.cpp en su propio entorno.
- **ElevenLabs** (`elevenlabs.py`, la parte de nube de `voz_worker.py` y `vortex-miku elevenlabs`). Rust solo lee la clave
  y quita las etiquetas del texto. Es HTTP con curl: se podría portar.
- **La persona** (`persona/*.txt`), `voces.json` y **la página web** del avatar (`web/`, three.js y VRM) no son Python:
  son datos que usan las dos versiones y se quedan en `apps/miku`.

Para quitar PySide6 basta con retirar la ventana de Python (`app.py`, `asistente.py`, `ui_*.py`, `colores.py`), después de
arreglar las cuatro fallas de arriba. Las voces de esta lista no usan PySide6. El `.so` de onnxruntime que carga `miku-voz`
viene hoy en `python-onnxruntime-cpu`.

## Pruebas

```sh
cargo test -p vortex-miku -p vortex-miku-voz   # el motor, el comando y la voz, con programas y servidores falsos
cargo test -p vortex-miku-qt                   # la ventana, offscreen
```

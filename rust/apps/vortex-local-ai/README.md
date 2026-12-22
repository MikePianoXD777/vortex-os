# Vortexine's Local AI en Rust (`vortex-local-ai-rs`)

Chat con modelos de IA que corren en tu PC (Ollama), el catálogo de modelos de Vortexine y un vault de notas
en Markdown como Obsidian, al que la IA le puede preguntar. **Es la app oficial**: el comando `vortex-local-ai`
(`apps/vortex-local-ai/vortex-local-ai`, paquete vortex-local-ai) ejecuta `/usr/lib/vortex/vortex-local-ai-rs`
(paquete vortex-rust). Ya no queda código de Python: se retiró cuando esta versión la igualó (abajo).

- `src/` — el **motor sin Qt** (`lib vortex_local_ai`), con `cargo test`. Lee y escribe los mismos archivos que
  la de Python (config, chats, índice de la memoria), así que los chats y el vault de antes siguen ahí.
- `qt/` — **la ventana** (cxx-qt): `ia`, `chat`, `modelos`, `boveda` y `colores` en el contexto de QML, con los
  mismos nombres que tenía `puente.py`. Sus **QML están en `qt/qml/`** (el paquete los instala en
  `/usr/share/vortex-local-ai-rs/qml`; `VORTEX_LOCAL_AI_QML` cambia la carpeta).

## Lo que había que igualar (de la app de Python)

**Motor (sin Qt):**
- [x] **Rutas** (`rutas.rs`): DATOS `~/.local/share/vortex-local-ai`, CACHE `~/.cache/vortex-local-ai`,
      el vault por defecto `~/Documentos/Vortexine Local AI`; `VORTEX_LOCAL_AI_HOME` para las pruebas.
- [x] **Cliente de Ollama** (`ollama.rs` y `http.rs`, por HTTP, con streaming): estado, modelos, bajar con
      avance, chat que llega mientras escribe y borrar. Si Ollama no corre, primero arranca
      `vortex-ollama.service` (el de Miku: los modelos de `~/.ollama` se comparten) y si no existe
      `ollama serve`. Errores en español claro. `VORTEX_LOCAL_AI_NO_ARRANCAR=1` para las pruebas.
- [x] **Catálogo** (`catalogo.rs`): los modelos recomendados, `vram_disponible()` (NVIDIA, AMD, Intel o CPU),
      `cabe()` («si», «justo» o «no»), `recomendado()` y la pregunta por el motor de `vortex-ia`.
- [x] **Vault** (`vault.rs`): carpetas de notas Markdown como Obsidian: [[enlaces]] (con #sección, ^bloque,
      |alias y ![[incrustados]]), #etiquetas anidadas, frontmatter con `tags` y `aliases`, retroenlaces y
      el grafo. Abre cualquier carpeta (también un vault de Obsidian) sin romperla.
- [x] **Memoria / «Preguntar a mi vault»** (`memoria.rs`): fragmentos de ~800 caracteres, embeddings con
      Ollama, índice en SQLite en CACHE, actualización incremental (fecha y hash), búsqueda por similitud
      coseno, `contexto()` y `mensajes_con_contexto()`.
- [x] **Chats** (`conversaciones.rs`): un JSON por chat en `DATOS/chats/<id>.json`; lista, abrir, guardar,
      borrar, título automático y pasar el chat a una nota del vault.

**Interfaz:** [x] los objetos que ve QML (`ia`, `chat`, `modelos`, `boveda`), con las mismas propiedades,
señales y slots que `puente.py`.

## Pruebas

```sh
cd rust && cargo test -p vortex-local-ai                                         # el motor
env -u WAYLAND_DISPLAY QT_QPA_PLATFORM=offscreen cargo test -p vortex-local-ai-qt   # la ventana
```

- `tests/motor.rs` (51), `tests/entorno.rs` y `tests/https.rs`: las 54 de `test_motor.py`, portadas (las que
  dependen de variables de entorno y de `vortex-ia`/`ollama` falsos van juntas en `entorno.rs`, en su propio
  proceso), y algunas más (errores traducidos, Ollama por HTTPS, el formato de los chats de Python).
- `qt/tests/interfaz.rs` (5): las 5 de `test_interfaz.py`, contra la ventana offscreen.
- Un servidor HTTP falso hace de Ollama en 127.0.0.1 (el `ollama` falso que se arranca solo usa `python3`, solo
  en la prueba). Nunca se toca el Ollama de verdad, `~/.ollama`, tus chats ni tu vault.

## Lo que queda para Mike (no se puede revisar aquí)
- Revisarla en Vortexine's OS de verdad (con Hyprland, Ollama y una tarjeta de video): las pruebas son offscreen.
- Las capturas lado a lado y la medida de indexar un vault de ~1 000 notas, contra la de Python, no se hicieron.

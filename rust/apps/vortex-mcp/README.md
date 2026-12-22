# vortex-mcp en Rust (`vortex-mcp-rs`)

El servidor MCP que conecta a Claude con Vortexine's OS. **Es el oficial**: `bin/vortex-mcp` (el comando que se
registra con «claude mcp add --scope user vortex -- vortex-mcp» y que copia «vortex» a /usr/local/bin) solo ejecuta
`/usr/lib/vortex/vortex-mcp-rs` (paquete vortex-rust). La versión de Python (0.3.1, ~3 000 líneas) se retiró.

## Lo que había que igualar (de la de Python)

- [x] **Protocolo** (`mcp.rs`): JSON-RPC 2.0 por líneas, las versiones 2025-11-25 a 2024-11-05, `initialize`
      (con las mismas instrucciones), `ping`, `tools/list` (las 31 herramientas en el mismo orden, con sus
      descripciones, parámetros y `readOnlyHint`), `tools/call` y los mismos errores (-32700, -32600, -32601,
      -32602, -32603). Una herramienta que falla responde `isError` y no tumba el servidor.
- [x] **Confirmaciones**: con un cuadro del cliente (elicitation) si sabe preguntar, si no con una notificación
      con botones (60 s); ningún argumento las salta. `mcp-cliente.json` para «vortex claude navegador».
- [x] **Escritorio** (`sistema.rs`): ver_pantalla (grim, la escala del monitor de Hyprland), ventana_activa,
      ventanas, portapapeles, historial_terminal (fish o ~/.bash_history), estado_sistema. Cada una avisa.
- [x] **Navegador** (`navegador.rs`, `ws.rs`, `herramientas_nav.rs`): Firefox por WebDriver BiDi y Brave,
      Chromium o Chrome por CDP, con un WebSocket propio; consola, red, descargas y los secretos que se ven pasar
      (cookies, cabeceras, contraseñas, almacenamiento) tapados en todo lo que sale; las 20 herramientas navegador_* (bajar y subir, en `archivos.rs`).
- [x] **Archivos** (`archivos.rs`, `comprimidos.rs`): la carpeta ~/Descargas/Claude (700), bajar por URL (curl,
      cada redirección revisada) o con un clic, subir (nunca de carpetas sensibles), leer texto/CSV/JSON/PDF/
      imágenes/comprimidos y extraer zip y tar (gz, xz, bz2, zst) sin «..», sin rutas absolutas y sin enlaces.
- [x] **«vortex-mcp navegador»** (`cli.rs`): abrir (perfil aparte, user.js, preferencias de Chromium), cerrar
      y estado, con los mismos textos.

Los textos fijos (el JavaScript que corre en las páginas, user.js, userChrome.css, las instrucciones y la lista
de herramientas) están en `textos.rs`, copiados tal cual del de Python.

## Pruebas

```sh
cd rust && cargo test -p vortex-mcp                 # unidades + tests/herramientas.rs (por JSON-RPC, con falsos)
pruebas/mcp-navegador.sh [firefox|brave]            # el navegador de verdad, headless, con un servidor de juguete
```

- `tests/herramientas.rs`: protocolo, escritorio (hyprctl, grim, wl-paste, fish y notify-send falsos), archivos
  (zip y tar hechos en la prueba, también maliciosos) y descargas contra un servidor HTTP de juguete. Con
  `VORTEX_MCP_PRUEBA_BIN` corre contra otro programa: así se comparó con el de Python (pasan las dos).
- `pruebas/mcp-navegador.py`: las 166 comprobaciones con Firefox 162 headless pasan, y con Chromium haciendo de
  Brave también (CDP).

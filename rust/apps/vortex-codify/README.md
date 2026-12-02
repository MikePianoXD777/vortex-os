# Vortex Codify

El editor de código de Vortexine's, al estilo de Visual Studio Code, escrito en Rust (cxx-qt) con la
interfaz en QML y la estética de la 4.0 (negro, blanco y grises).

- **Todos los lenguajes:** 42 con colores (KSyntaxHighlighting) y la mayoría se corren con F5: Vex,
  Python, Rust, C, C++, Go, JavaScript, TypeScript, Java, Kotlin, C#, Lua, Ruby, PHP, Bash, Zig y otros.
  Si falta el programa de un lenguaje, Codify dice qué paquete instalar.
- **Vex de fábrica:** errores en vivo, subrayados y explicados con una pista (los mismos de `vex`),
  sugerencias mientras escribes y salida en el panel de abajo, donde se le puede contestar al programa.
- **Bloques:** 260 bloques en 15 categorías y 12 recetas. Se arrastran o se agregan con un clic, y a un
  lado se ve el Vex que escriben, con el error marcado en su bloque. También pasa un archivo de Vex a
  bloques y los bloques al editor.
- **Guías:** 13 guías cortitas, cada una con un reto que Codify comprueba solo: corre tu programa y
  revisa lo que escribe.
- Explorador de archivos, pestañas, buscar y reemplazar, terminal, Ctrl+P para archivos y acciones.

## Cómo está hecho

| Parte | Qué hace |
|---|---|
| `src/` (crate `vortex-codify`) | El motor: lenguajes, proyecto, correr programas, asistente (errores y sugerencias), bloques (catálogo, generar Vex y pasar Vex a bloques) y guías. |
| `qt/` (crate `vortex-codify-qt`) | La ventana: el QObject `Codify` (`src/puente.rs`), el arranque en C++ (`cpp/arranque.cpp`) y los QML (`qml/`). |
| `datos/` | El resaltado de Vex (`vex.xml`) y el tema «Vortex Codify» para KSyntaxHighlighting. |
| `share/` | El `.desktop`, el ícono y el tipo de archivo `text/x-vex` (`*.vx`). |

## Correr y probar

```bash
cd rust && cargo run -p vortex-codify-qt -- CARPETA
cargo test -p vortex-codify
cargo test -p vortex-codify-qt   # abre la ventana sin pantalla (offscreen) y la recorre
```

Con `VORTEX_CODIFY_CAPTURAS=/carpeta`, la prueba de la ventana guarda capturas de cada paso.

## Dónde va al instalarse

| Archivo | Destino |
|---|---|
| `vortex-codify` (binario) | `/usr/bin/vortex-codify` |
| `qt/qml/*` | `/usr/share/vortex-codify/qml/` |
| `datos/org.kde.syntax-highlighting/syntax/vex.xml` | `/usr/share/org.kde.syntax-highlighting/syntax/vex.xml` |
| `datos/org.kde.syntax-highlighting/themes/vortex-codify.theme` | `/usr/share/org.kde.syntax-highlighting/themes/vortex-codify.theme` |
| `share/applications/vortex-codify.desktop` | `/usr/share/applications/` |
| `share/icons/hicolor/scalable/apps/vortex-codify.svg` | `/usr/share/icons/hicolor/scalable/apps/` |
| `share/mime/packages/vortex-vex.xml` | `/usr/share/mime/packages/` |

Necesita `qt6-declarative`, `syntax-highlighting` (KF6) y `gcc` (Vex compila a C).

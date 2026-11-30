# Vortex Web

El navegador de Vortexine's OS: Rust (gtk4-rs) sobre WebKitGTK 6, hecho para que una PC de 8 GB aguante
sus pestañas de siempre.

- `vortex-web` (este crate): el núcleo sin interfaz, con pruebas. Contiene:
  - `omnibox`: qué es dirección y qué es búsqueda.
  - `almacen`: historial y marcadores en SQLite, uno por cuenta.
  - `perfiles`: las cuentas.
  - `importar` y `galletas`: Firefox y la familia Chromium, con los perfiles de Brave y sus sesiones.
  - `bloqueo`: adblock-rust a reglas de WebKit.
  - `sueno`: cuándo dormir pestañas, según la RAM y `/proc/pressure/memory`.
  - `descargas` y `sesion`.
- `gtk/` (`vortex-web-gtk`, binario `vortex-web`): la ventana.

## Lo que ahorra memoria

- **Pestañas que se duermen.** Se guarda su historial de atrás y adelante, se suelta la página y al tocarla
  vuelve. El tiempo y cuántas quedan despiertas salen de la RAM (ver `sueno::politica_para`), y la presión de
  memoria adelanta el sueño. Nunca se duermen la que ves, las fijadas ni las que suenan.
- **Procesos compartidos.** Las pestañas van por grupos (`elegir_grupo`) con `related_view`. Con ≤ 17 GB se
  apaga `ProcessSwapOnCrossSiteNavigation` para que de verdad compartan proceso.
- **Límite de memoria por proceso web**, page cache apagado con ≤ 8,6 GB, y la pestaña nueva es un widget,
  no una página.
- Medido en la VM (5,9 GB) con Google, YouTube, WhatsApp Web, Discord y Wikipedia:

  | Navegador | Memoria (PSS) |
  |---|---|
  | Firefox 161 | 1,83 GB |
  | Vortex Web, todo despierto | 1,60 GB |
  | Vortex Web, inactivas dormidas | **411 MB** |

## Cuentas y Brave

Cada cuenta tiene su propia sesión de red: cookies, caché y almacenamiento aparte. Las cookies se guardan en
`perfiles/<id>/web/cookies.sqlite`: sin `set_persistent_storage`, WebKit las tiene solo en memoria.

«Traer de otro navegador» trae cada perfil de Brave, Chrome y los demás Chromium como una cuenta, con
marcadores, historial y sesiones. Las cookies van cifradas: la contraseña sale del llavero («Brave Safe
Storage», con `secret-tool`) o, si no hay llavero, de la clave fija `v10`. Las pruebas nunca tocan el llavero.

## Compilar y probar

```sh
cd rust && cargo test -p vortex-web            # el núcleo, sin WebKit
cargo build --release -p vortex-web-gtk        # necesita webkitgtk-6.0 y gtk4
```

Variables:

| Variable | Qué hace |
|---|---|
| `VORTEX_WEB_DATOS` | Cambia la carpeta de datos (`~/.local/share/vortex/web`). |
| `VORTEX_WEB_CACHE` | Cambia la carpeta de caché (`~/.cache/vortex/web`). |
| `VORTEX_WEB_DORMIR=N` | Duerme las pestañas a los N segundos; es para medir. |

El paquete está en `packaging/vortex-web`.

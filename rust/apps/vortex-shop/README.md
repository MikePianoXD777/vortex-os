# Vortexine's Shop en Rust

La tienda de Vortexine's OS. **Es la app oficial**: el comando `vortex-shop` (`apps/shop/vortex-shop`, paquete
vortex-shop) ejecuta `/usr/lib/vortex/vortex-shop-rs` (paquete vortex-rust). La de Python (`apps/shop`) se
retiró: ya no queda código de Python.

Dos crates:

- `vortex-shop` (este): el motor, Rust puro y sin Qt. Catálogo de Flathub (con `curl` y caché en disco),
  `flatpak` (instalar, quitar y actualizar con progreso real), apps propias (`vortex`), Android
  (`vortex-android`) y `tienda`, el estado que ve la interfaz con su cola de una sola vía.
- `vortex-shop-qt` (`qt/`): la ventana con cxx-qt =0.10.0. **Los QML son los mismos de la 4.0** (`qt/qml`;
  eran idénticos a los de Python al retirarla); el objeto `tienda` tiene las mismas propiedades, señales y
  slots que tenía `puente.py`, y `colores` es la paleta del fondo. vortex-rust los instala en
  `/usr/share/vortex-shop-rs/qml` (`VORTEX_SHOP_QML` cambia la carpeta).

## Qué está igual

Todo lo que tiene la de Python: inicio, categorías con «mostrar más», búsqueda, detalle, cola de
instalación, instaladas, actualizaciones (se revisan solas), apps propias (Camera, Runner), página «Juegos de
Android» (preparar, número de Google, Play Store), una sola ventana por persona (el mismo socket que la de
Python, así tampoco se abren las dos) y el enfoque en Hyprland. Las capturas offscreen salen **idénticas pixel
por pixel** a las de Python (solo difieren las animaciones en curso).

## Qué cambió al retirar la de Python

- La de Python instalaba con libflatpak (GObject) y, si fallaba, con la CLI de `flatpak`; esta usa siempre la
  CLI (con el mismo progreso real), así que el paquete ya no depende de python-gobject.
- Las pruebas de la ventana de la cola con clics reales (`ui_cola.py`), las de los colores en vivo
  (`ui_tema.py`) y las capturas (`ui_capturas.py`) no se portaron tal cual: la cola se prueba en el motor
  (`tests/tienda.rs`), la paleta en `vortex-core` y la ventana en `qt/tests/interfaz.rs`. Pendiente: rehacerlas
  con clics en la ventana de Rust.

## Cómo se prueba

Siempre sin ventanas reales, sin internet y sin tocar tu `flatpak`, tu `pacman` ni tu `vortex-android`
(programas falsos en un PATH temporal; HOME y XDG temporales; un Flathub falso en 127.0.0.1):

    rust/pruebas.sh                       # fmt + clippy -D warnings + test, con límite de memoria
    VORTEX_SHOP_CAPTURAS=/carpeta cargo test -p vortex-shop-qt   # además guarda las capturas

- `tests/motor.rs` (70 pruebas): catálogo, texto, ids, flatpak, apps propias y Android (`test_motor.py`).
- `tests/tienda.rs` (14): la tienda y su cola (`ui_cola.py`, `ui_android.py`, `ui_integracion.py` sin ventana).
- `qt/tests/interfaz.rs` (2): la ventana offscreen recorre Inicio, categoría, búsqueda, detalle, Instaladas,
  Actualizaciones, «Quitar» y Android, sin errores de QML; y sin red.
- `tests/flathub_real.rs` (`real_flathub.py`): la API de Flathub de verdad, solo lectura. Va con `--ignored`
  (necesita internet); la corre `pruebas/tienda.sh`.

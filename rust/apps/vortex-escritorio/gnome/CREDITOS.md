# El escritorio Windows 11 de Vortexine's OS: GNOME con el de Zorin OS

El estilo «Windows 11» de `vortex escritorio` corre sobre GNOME (proyecto GNOME) con el escritorio de
**Zorin OS** (Zorin OS Technologies Ltd.). Todo es software libre bajo la GPL; cada carpeta trae su licencia.

| Pieza | De dónde | Licencia |
|---|---|---|
| `extensiones/zorin-taskbar@zorinos.com` | Zorin Taskbar v74, <https://github.com/ZorinOS/zorin-taskbar> (commit 0f04cce), fork de Dash to Panel | GPL-2.0+ (`COPYING`) |
| `extensiones/zorin-menu@zorinos.com` | Zorin Menu 5.3.6, paquete `gnome-shell-extension-zorin-menu` del PPA de Zorin OS en Launchpad (`~zorinos/+archive/ubuntu/stable`) | GPL-2.0+ (`COPYING`, `COPYRIGHT-debian`) |
| `temas/ZorinGrey-Dark` | <https://github.com/ZorinOS/zorin-desktop-themes> (commit 1b4c77f) | GPL-2.0 (`LICENSE`) |
| `extensiones/vortex-windows@vortexine.org` | Vortexine's OS: al entrar muestra el escritorio, no la vista de actividades | MIT, como Vortex |

## Lo que cambió Vortexine's OS

- **Zorin Menu**, para GNOME 49–51: `shell-version` llega a 51 y, como GNOME 49 quitó `Clutter.PanAction` y
  `Clutter.ClickAction`, `widgets/baseMenuItem.js` y `widgets/widgets.js` usan `Clutter.PanGesture`,
  `Clutter.ClickGesture` y `Clutter.LongPressGesture` cuando no están las viejas. `widgets/searchEntry.js` ya
  no le pasa `null` a `contains()` (en GNOME 51 truena al cerrar el menú). El ícono de Zorin
  (`zorin-icon-symbolic.svg`) es el logo de Vortex.
- **Zorin Taskbar**: solo lee los ajustes de Zorin Tiling Shell si está instalada (antes dejaba un error en
  el registro cada vez que arrancaba).
- **ZorinGrey-Dark**: sin `gnome-shell-theme.gresource` (es para GDM, que Vortex no usa).
- Las traducciones (`po/es.po`) se compilan al empaquetar (`packaging/vortex-rust/PKGBUILD`).
- Los ajustes de fábrica (`windows.dconf`): Inicio y apps al centro, bandeja y reloj a la derecha, modo
  oscuro, íconos Papirus, letra Inter y el fondo negro de Vortex. Se cargan una sola vez; lo que cambies se
  queda.

El diseño de Windows 11 es de Microsoft; Vortexine's OS no usa nada de su código ni de sus imágenes.

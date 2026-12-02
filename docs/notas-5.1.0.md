# Vortexine's OS 5.1

Miku ya funciona en los cuatro escritorios, y tu mouse y tus monitores se quedan como los dejaste aunque
cambies de escritorio.

## Miku en Mac, Windows 11 y KDE Plasma

- **Miku sale en el menú de apps** de todos los escritorios (antes solo se abría con el atajo de Vortex Shell).
- **Super+O la abre en todos.** En Plasma (Mac y KDE) el atajo se pone en los atajos globales de KDE, y en
  GNOME (Windows 11) como atajo propio. GNOME traía Super+O para bloquear el giro de pantalla; ese pasa a la
  tecla de giro de las tablets. Si ya le habías puesto otro atajo a Miku, se respeta.
- **La compañera de escritorio** también sale en Plasma y en Windows 11. En GNOME, que no deja a las apps
  ponerse encima de todo como Hyprland y Plasma, se dibuja como ventana de X11 sin bordes, pegada a la barra
  de tareas, y solo recibe clics sobre la muñeca (lo demás pasa a lo que está detrás).

## Tu mouse y tus monitores, en todos los escritorios

- Al cambiar de escritorio, `vortex-escritorio` lee cómo dejaste el mouse (sensibilidad y aceleración: plana
  o adaptativa) y los monitores (resolución, Hz, posición, escala y cuál es el principal), y los pone en el
  escritorio al que vas. Se guarda en `~/.config/vortex/comunes.json`.
- **Vortex Shell:** se escriben en `~/.config/vortex/hypr-comunes.lua`, que Hyprland carga antes de tu
  `hypr-mio.lua`. Si tu `hypr-mio.lua` tenía otra sensibilidad u otros monitores, esas líneas se comentan
  (queda una copia en `hypr-mio.lua.antes`) para que no le ganen a lo que cambiaste en el otro escritorio.
- **Mac y KDE Plasma:** el mouse en `kcminputrc` (para cada mouse conectado) y los monitores con
  `kscreen-doctor` al entrar.
- **Windows 11 (GNOME):** el mouse en la configuración de GNOME y los monitores con `gdctl` al entrar, sin el
  diálogo de «¿Conservar esta configuración?» (que regresaba la pantalla a los 20 s si nadie le daba clic).
  También se escribe `~/.config/monitors.xml`, así que GNOME ya entra con tus monitores la siguiente vez.
- Probado en la VM: Vortex Shell → Windows 11 → Mac → Windows 11 → Vortex Shell, con otra resolución y otro
  mouse en cada paso.

# Vortexine's OS 5.1.1

## El modo oscuro ya no se pierde al regresar de Mac o KDE Plasma

- **Qué pasaba:** al entrar a un escritorio de Plasma (Mac o KDE), Plasma pasa su tema a las apps GTK:
  pone el sistema en modo claro (`color-scheme` en `prefer-light`) con íconos Papirus-Light, le agrega sus
  colores a `gtk.css` (`@import 'colors.css'`) y cambia `settings.ini` y `kdeglobals`. Al volver a Vortex
  Shell nadie lo regresaba, así que todo se quedaba en claro: Claude, Firefox, Nautilus, Dolphin, y el
  ajuste de modo oscuro de las apps que siguen al sistema no hacía nada.
- **Arreglo:** al salir de Vortex Shell, `vortex-escritorio` guarda su apariencia (modo oscuro, tema GTK,
  íconos, cursor, letras y color de acento, más `gtk.css`, `settings.ini`, `colors.css` de GTK 3 y 4 y
  `kdeglobals`) en `~/.config/vortex/apariencia-vortex/`. Al volver, la repone tal cual antes de que arranque
  Hyprland, y borra lo que Plasma creó y no había. Mac, KDE y Windows 11 siguen viéndose como antes; solo
  Vortex Shell recupera lo suyo.
- Si ya te pasó (antes de esta versión), la primera vuelta no tiene nada guardado: pon el modo oscuro una vez
  en Ajustes, o corre `gsettings set org.gnome.desktop.interface color-scheme prefer-dark`.
- Probado en la VM: Vortex Shell → Mac → Vortex Shell; en Mac todo quedó claro y al volver, todo igual que
  antes (archivos idénticos, `colors.css` borrado y el portal de nuevo en oscuro).

# Vortexine's OS 4.9.0

**Cuatro escritorios en uno.** Además de Vortex Shell, ahora puedes usar Vortexine's OS con el estilo de
**Mac**, de **Windows 11** o de **KDE Plasma**, todos con los colores de Vortex. Se cambia en **Ajustes →
Pantalla → Escritorio**, con un clic.

## Cambiar sin perder nada
- **Tus apps se guardan y se vuelven a abrir solas** en el otro escritorio. Si alguna tiene algo sin guardar, no
  se cambia hasta que lo guardes.
- **No te vuelve a pedir la contraseña:** cierra un escritorio y entra al otro en la misma sesión.
- Cada tarjeta dice **cuánta RAM usa** su escritorio (medida al entrar, sin apps) y de quién es el diseño.
- También desde la terminal: `vortex escritorio mac`, `windows`, `kde` o `vortex`. En la pantalla de inicio de
  sesión puedes elegir con cuál entrar.

## Los escritorios
- **Vortex Shell** (≈ 390 MB): el de siempre, de fábrica.
- **Mac** (≈ 485 MB): de vidrio (liquid glass), con la barra de menú arriba, el dock abajo, los botones redondos
  de las ventanas a la izquierda y una foto de niebla en Nueva Zelanda de fondo. Sobre KDE Plasma.
- **Windows 11** (≈ 480 MB): con el escritorio de **Zorin OS**: Inicio y apps al centro, su menú Inicio (con el
  logo de Vortex), la bandeja y el reloj a la derecha y el tema oscuro de Zorin. Sobre GNOME.
- **KDE Plasma** (≈ 470 MB): el Plasma oficial con los colores de Vortex.

Mac y KDE necesitan KDE Plasma (≈ 1 GB); Windows 11 necesita GNOME. La primera vez, el botón de la tarjeta lo
instala (o `vortex escritorio instalar kde` / `vortex escritorio instalar gnome`).

## Fondos para todos
Los fondos de fábrica de Vortex, y la nueva foto de niebla, se pueden elegir en cualquier escritorio: en Vortex
Shell desde Ajustes; en Mac, Windows y KDE desde sus propios ajustes de fondo. Cada escritorio recuerda el suyo.

## Créditos
- Mac: diseño de macOS (Apple), a la manera de WhiteSur de vinceliuice · foto de fondo: Michal Klajban
  (CC BY-SA 4.0).
- Windows 11: diseño de Windows 11 (Microsoft), con Zorin Taskbar, Zorin Menu y el tema ZorinGrey-Dark de
  Zorin OS Technologies (GPL), adaptados a la versión nueva de GNOME.
- KDE Plasma: la comunidad KDE. GNOME: el proyecto GNOME.

## Cómo llega
Con `vortex actualizar`. Para que Windows 11 (GNOME) pueda arrancar, el inicio de sesión ahora registra tu sesión
como Wayland, como lo hacen otros gestores de inicio; vale desde que reinicies la PC (si eliges Windows 11
antes, te avisa que reinicies una vez). Vortex Shell no cambia.

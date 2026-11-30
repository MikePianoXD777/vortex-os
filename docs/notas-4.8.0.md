# Vortexine's OS 4.8.0

**Vortex Web, el navegador de Vortexine's OS.** Hecho en Rust sobre WebKit, para que una PC de 8 GB aguante tus
pestañas de siempre. Desde esta versión es el navegador predeterminado: **Super+W** lo abre y los enlaces que
toques en otras apps se abren ahí.

## Ligero de verdad
- **Las pestañas que no usas se duermen solas** (según tu RAM y cuánta memoria queda) y despiertan al tocarlas.
  En nuestra prueba, con las mismas 5 páginas, Firefox gastaba 1,8 GB y Vortex Web 411 MB.
- **Bloqueo de anuncios y rastreadores** de serie, con las listas de Brave (EasyList, EasyPrivacy y la de
  español). Se ponen al día solas cada semana.
- **Modo ligero** (menú ☰, prendido solo en PCs de 8 GB o menos): quita avisos de cookies, burbujas de chat y
  videos pegados, y gasta menos memoria por pestaña. En PCs con tarjeta de video, YouTube va en H.264 para que el
  video lo mueva la tarjeta y no el procesador.

## Diseño compacto
Todo cabe en una sola fila: la pestaña en la que estás es la barra de direcciones. La **pestaña nueva** es un
tablero: tu saludo y la hora, tus sitios (agrega y quita los que quieras), cuánta memoria gasta el navegador,
**Seguir viendo** (el video que dejaste a medias en otra pestaña, con «Continuar» e «Imagen en imagen») y lo de
hoy.

## Tus cosas, de una vez
- **Varias cuentas**, cada una con sus sesiones, historial y marcadores: dos Google o dos WhatsApp a la vez.
  También hay ventana privada.
- **Trae todo de Brave y Firefox:** cada perfil de Brave como una cuenta, con marcadores, historial y tus
  sesiones abiertas (no tienes que volver a entrar), y tus contraseñas guardadas de Firefox y Brave.
- **Contraseñas:** las guarda cifradas, las llena solas y te deja elegir la cuenta.

## Para videos y para curiosos
- **Imagen en imagen en cualquier video** (Alt+P o el botón que sale al pasar el mouse): una ventanita fija
  abajo a la derecha que sigue sonando mientras haces otra cosa.
- **Ver código de la página** (Ctrl+U): el HTML como lo mandó el sitio y como quedó después de JavaScript, con
  colores, para copiar o guardar.
- **Vortex Scanner** (Ctrl+Shift+U o el menú ☰): escanea la página y guarda en Descargas una copia que se ve
  sin internet (con sus imágenes, estilos y letras), una captura de la página completa y un resumen de su
  diseño (colores, letras, medidas, cómo se adapta al cel y con qué está hecha) para replicarla.

## Cómo llega
`vortex actualizar` lo compila e instala una sola vez (tarda unos minutos y pide tu contraseña para instalar
WebKit). Si no se puede compilar, sigues con Firefox y no pierdes nada. Si lo quitas, no vuelve.

¿Prefieres otro navegador? Elígelo en sus ajustes como predeterminado, o en la terminal:
`xdg-settings set default-web-browser firefox.desktop`. Vortexine's no lo vuelve a cambiar. (Super+W sigue
abriendo Vortex Web; si lo desinstalas, abre Firefox.)

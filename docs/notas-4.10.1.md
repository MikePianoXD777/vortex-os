# Vortexine's OS 4.10.1

Arreglos de **Vortex Web**.

- **Con tarjeta NVIDIA, los videos ya se ven y todo va más rápido.** GTK dibujaba la ventana con Vulkan, y
  con el driver de NVIDIA no aceptaba las imágenes que manda la página: copiaba cada cuadro por el
  procesador (en 10 segundos de video, 308 veces la página entera). Ahora, con NVIDIA, dibuja con GL y no
  hay ninguna copia. Si tú ya elegiste otro con `GSK_RENDERER`, se respeta.
- **Ya puedes cerrar cualquier pestaña con el mouse.** La pestaña en la que estás (que es la barra de
  direcciones) tiene su X al final de la barra, y las pestañas dormidas enseñan la X al pasar el mouse.
- **Abrir archivos con Vortex Web:** sale en «Abrir con» para PDF (con su visor), SVG, imágenes, HTML y XML.

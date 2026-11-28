# Vortexine's OS 4.6

Ocho cosas útiles para todos los días. Ninguna se queda corriendo de fondo: cada una se despierta cuando
hace falta, hace lo suyo y se cierra. No gastan RAM mientras no las usas.

## Nuevo

### Descargas ordenadas

Lo que bajas se acomoda solo en carpetas dentro de **Descargas**: Imágenes, Videos, Música, Documentos,
Instaladores y Comprimidos. Espera 2 minutos sin cambios antes de mover algo, para que nunca se lleve una
descarga a medias ni el archivo que acabas de abrir. Lo que no reconoce se queda donde está. Si no lo
quieres: `vortex descargas-ordenadas off`.

### «Convertir» en el clic derecho

En el administrador de archivos, selecciona fotos → clic derecho → **Convertir** → a PNG, JPG o WebP (más
ligero). Selecciona audio o video para sacar **solo el audio en MP3**. Selecciona varios PDF y elige
**Unir los PDF en uno**. El original siempre se queda.

### Volver atrás si una actualización sale mal

Cada `vortex actualizar` guarda antes una copia instantánea de tu sistema (con btrfs, ocupa casi nada).
Si algo se rompe, al prender la PC elige en el menú **«Vortexine's OS (como estaba el…, antes de
actualizar)»** y entras a tu sistema como estaba. Si te quieres quedar así, en una terminal:
`vortex volver-atras`. Tus archivos personales no se tocan en ningún caso.

### Aviso cuando una app se cierra de golpe

Si una app se cierra sola, te avisa: «Firefox se cerró de golpe». Con un botón creas un reporte para
quien te ayuda. Solo avisa de las apps que abres tú, y una vez por hora como mucho.

### Firmware al día

Una vez al mes revisa si hay firmware nuevo para tu BIOS, tu SSD, el mouse o el dock, y te avisa con un
botón para instalarlo. También a mano: `vortex firmware`.

### Comparte tu Wi-Fi con un QR

En el panel de red, junto a tu Wi-Fi, toca **Compartir (QR)**. También está en el lanzador como
**Compartir Wi-Fi**. Lo escaneas con la cámara del cel y se conecta sin escribir la contraseña.

### Pegar limpio: Super+Shift+V

Pega lo que copiaste como texto simple: sin el formato de la página, sin espacios invisibles y sin los
rastreadores de los enlaces (`?utm_source=…`, `fbclid`, el `si=` de YouTube…). Lo limpio se queda en el
portapapeles.

### Menos anuncios en todo el sistema

Vortexine's usa el DNS de AdGuard, que bloquea anuncios y rastreadores en el navegador, las apps y los
juegos, sin nada instalado en tu PC. Si alguna página o el Wi-Fi de un hotel no carga:
`vortex dns normal`. Para volver a encenderlo: `vortex dns sin-anuncios`.

## Arreglos

- La limpieza de la semana también revisa los instaladores y comprimidos viejos que «Descargas ordenadas»
  dejó en sus carpetas.
- `vortex diagnostico` hace lo mismo que `vortex reporte`.

## Para actualizar

```
vortex actualizar
```

Pide tu contraseña para encender el DNS sin anuncios y la revisión del firmware. Al terminar, el shell se
reinicia solo. El primer snapshot se hace en la siguiente actualización.

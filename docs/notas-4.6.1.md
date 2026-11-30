# Vortexine's OS 4.6.1

Una actualización para las PCs con poca memoria: que no se congelen y que no haya que reiniciarlas a mano.

## Arreglado

### Tu PC ya no se queda congelada cuando se acaba la memoria

Con 8 GB o menos, abrir el navegador con muchas pestañas, Discord y otra app pesada podía llenar la memoria.
El aviso «Te estás quedando sin memoria» salía, pero si no le dabas clic a tiempo la PC se quedaba trabada
minutos y había que reiniciarla a mano.

- **Ahora, si la PC ya se está trabando por falta de memoria, Vortexine's cierra la app que más memoria usa**
  y te avisa cuál fue y cuánto usaba. Nunca cierra la app que estás usando ni tus juegos o sus lanzadores
  (Steam, Minecraft, Prism, Heroic…).
- En las PCs con menos de 12 GB, cuando falta memoria, las apps que tienes de fondo ceden **el triple** que
  antes. Así queda más memoria libre para la que estás usando, y al volver a ellas abren igual de rápido.

### Las PCs de 4 y 6 GB arrancan con el perfil ligero

Si tu PC tiene menos de 6 GB de RAM y nunca elegiste un perfil de rendimiento, se pone el perfil **Bajo** una
sola vez y te avisa. Son menos efectos y menos memoria, y el sistema va más fluido. Lo cambias cuando quieras en
**Ajustes → Pantalla → Rendimiento** o con `vortex rendimiento ultra`; si ya habías elegido uno, no se toca.

### La copia de antes de actualizar ya no puede dejar la PC sin arrancar

La copia del sistema que se hace antes de `vortex actualizar` también guarda una copia del kernel en la
partición de arranque. Ahora solo se hace si ahí caben esa copia **y** el kernel nuevo de la actualización,
con margen. Si no caben, se avisa y la actualización sigue sin esa copia, para que la partición nunca se
llene a medias.

## Para actualizar

```
vortex actualizar
```

Al terminar, el shell se reinicia solo.

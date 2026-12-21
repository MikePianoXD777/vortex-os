# Vortexine's OS 5.1.7

## Vortexine's Lite

- Para discos chicos: todo igual, pero **sin Vortex Studio ni Android** (unos 4 GB menos).
- En una PC ya instalada: `vortex lite`. Si tenías Android, antes te pregunta, porque se borran sus apps y
  sus datos. Al terminar te dice cuánto espacio quedó libre.
- `vortex completa` lo regresa: Vortex Studio llega con la próxima actualización y Android se instala la
  primera vez que lo abras. `vortex lite estado` dice cuál tienes.
- Al instalar con `install.sh`: `./install.sh --lite`.

## Vortexine's ocupa menos disco, para todos

- **Caché de pacman:** guarda solo la última versión de cada paquete y nada de los que quitaste (antes, 3
  versiones de todo: en una PC llegó a 25 GB). Se limpia al actualizar y cada semana.
- **Caché de compilación:** la que hace rápido `vortex actualizar` se queda, pero su tope baja de 25 GB a
  6 GB. Una compilación completa ocupa unos 2 GB.

## El aviso de actualizaciones, bien

- **Un solo aviso a la vez:** el nuevo reemplaza al que estaba. Antes quedaban avisos viejos en pantalla y
  su botón «Actualizar» ya no hacía nada.
- Al terminar `vortex actualizar` se cierra el aviso, y solo vuelve si de verdad falta algo.
- **Si fallan los paquetes del sistema, se dice:** el aviso lo avisa y la terminal te dice dónde quedó lo
  que pasó.
- Cada actualización queda guardada en `~/.local/state/vortex/actualizar.log` (y la anterior en
  `actualizar.log.1`), para saber por qué falló sin repetirla.

## Conteo anónimo de PCs

- Una vez por semana cada PC avisa «una PC más» con la versión y si es gratis o Reimagined. Nada más: ni
  quién eres, ni qué PC es, ni tu IP. `vortex conteo apagar` lo apaga. Detalles en
  [POLITICAS-DE-USO.md](../POLITICAS-DE-USO.md#conteo-anónimo-de-pcs).

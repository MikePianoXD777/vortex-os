# Vortexine's OS 5.1.3

## Con Vortex Reimagined, `vortex actualizar` ya no choca con sus paquetes

- Con Reimagined activado, el shell y `vortex-rust` llegan ya hechos desde su repo (con pacman), igual que
  Reimagined. `vortex actualizar` ya no los vuelve a construir desde el código público: antes los habría
  bajado de versión en cada actualización.
- `vortex actualizar` instala todo lo que trae el repo de Reimagined, no solo el paquete principal.
- El aviso «Hay actualizaciones» tampoco cuenta esos paquetes como pendientes.

Para quien no tenga Reimagined no cambia nada.

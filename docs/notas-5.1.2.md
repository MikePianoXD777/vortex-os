# Vortexine's OS 5.1.2

## Activa Vortex Reimagined desde Ajustes

Vortex Reimagined es la edición de paga de Vortexine's OS (15 USD en
[ko-fi.com/blackneus](https://ko-fi.com/blackneus/shop)). Esta versión trae lo necesario para activarla; lo
de Reimagined no viene aquí: llega ya compilado, del servidor, solo a las PCs con licencia.

- **Ajustes › General:** una tarjeta nueva con lo que trae Reimagined, el botón para comprarla y el campo
  para pegar tu clave. Al darle «Activar» se pide tu contraseña una vez, se revisa la clave con el servidor,
  se baja e instala Reimagined y queda activado. Si no te interesa, «Ahora no» la esconde 30 días.
- **En la terminal:** `vortex reimagined activar` (te pide la clave sin mostrarla) y `vortex reimagined estado`.
- **Cómo se protege:** la clave nunca va en un argumento (se pasa por la entrada), el token de tu PC se
  guarda solo para root (`/etc/vortex-reimagined/token`), la llave del repo solo se acepta si su huella es
  la de Vortexine's, y la lista de paquetes y el paquete se revisan con su firma y su sha256 antes de instalar.
- **Una clave = una PC.** Si formateas o cambias de PC, la clave se puede mover sola una vez cada 30 días.
- Con Reimagined instalado, `vortex actualizar` también baja e instala sus versiones nuevas.

Para quien no tenga Reimagined no cambia nada más.

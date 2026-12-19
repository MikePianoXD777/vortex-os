# Servidor del conteo anónimo

Un Worker de Cloudflare en Rust que cuenta cuántas PCs usan Vortexine's, sin saber quién. Lo que manda cada
PC y cómo se apaga está en [POLITICAS-DE-USO.md](../../POLITICAS-DE-USO.md#conteo-anónimo-de-pcs); el cliente
es `vortex-utiles conteo` (`rust/apps/vortex-utiles/src/conteo.rs`).

- `POST /contar` con `{"semana":"2026-W51","version":"5.1.7","edicion":"gratis"}`: suma uno a esa fila. Si
  trae cualquier otro dato, una semana que no es la de hoy o una edición que no existe, se tira.
- `GET /resumen` con `authorization: Bearer ADMIN_TOKEN`: todas las filas. En la PC de Mike,
  `vortex conteo ver` las enseña por semana (lee el token de `~/.config/vortex/conteo/llave-admin`).

**Qué se guarda:** solo la tabla de `schema.sql` (semana, versión, edición y cuántas). La IP solo la usa el
limitador de Cloudflare, en memoria, para frenar a quien mande de más; no se escribe en ningún lado.

## Ponerlo en línea (una vez, con la cuenta de Cloudflare de Vortexine's)

```bash
cd servidor/conteo
npx wrangler@4 d1 create vortex-conteo          # copia el database_id que da a wrangler.toml
npx wrangler@4 d1 execute vortex-conteo --remote --file schema.sql
openssl rand -hex 32 | tee ~/.config/vortex/conteo/llave-admin | npx wrangler@4 secret put ADMIN_TOKEN
chmod 600 ~/.config/vortex/conteo/llave-admin
npx wrangler@4 deploy
```

Necesita `worker-build` (`cargo install worker-build`) y el target `wasm32-unknown-unknown`.

## Pruebas

```bash
cargo test                                            # la lógica, sin Cloudflare
cargo clippy --target wasm32-unknown-unknown          # que compile lo de Cloudflare
```

#!/usr/bin/env bash
# vortex-captura con grim, wl-copy y compañía de mentira: guarda, no pisa y, si no se puede
# guardar, la imagen igual queda en el portapapeles.
set -euo pipefail
raiz="$(cd "$(dirname "$0")/.." && pwd)"
t="$(mktemp -d)"
trap 'rm -rf "$t"' EXIT
mkdir -p "$t/bin" "$t/run" "$t/fotos"
printf '#!/bin/sh\nfor a; do destino="$a"; done\necho png >"$destino"\n' >"$t/bin/grim"
printf '#!/bin/sh\ncat >"%s/portapapeles"\n' "$t" >"$t/bin/wl-copy"
printf '#!/bin/sh\necho "$@" >>"%s/avisos"\n' "$t" >"$t/bin/notify-send"
printf '#!/bin/sh\necho "%s/fotos"\n' "$t" >"$t/bin/xdg-user-dir"
printf '#!/bin/sh\necho "[]"\n' >"$t/bin/hyprctl"
chmod +x "$t"/bin/*
correr() { PATH="$t/bin:$PATH" XDG_RUNTIME_DIR="$t/run" HOME="$t" bash "$raiz/bin/vortex-captura" pantalla; }
falla() { echo "captura: $1" >&2; exit 1; }

correr; correr; correr
[[ "$(ls "$t/fotos/Capturas" | wc -l)" == 3 ]] || falla "una captura pisó a otra"
[[ -z "$(ls "$t/run")" ]] || falla "quedó el temporal"

rm -rf "$t/fotos" "$t/portapapeles" "$t/avisos"
: >"$t/fotos" # «Imágenes» no se puede usar como carpeta
correr
[[ -s "$t/portapapeles" ]] || falla "sin poder guardar, no quedó en el portapapeles"
grep -q "no se guardó" "$t/avisos" || falla "no avisó que no se guardó"
echo "captura: bien"

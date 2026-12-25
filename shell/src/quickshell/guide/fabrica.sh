#!/usr/bin/env bash
# Los ajustes de fábrica, como los deja install/usuario.sh: los del shell más la semilla de Vortex.
# Lo usa «Restablecer esta página»; sale con 1 si no encuentra alguno (antes que inventar: el de
# serpantinum solo trae «No molestar» encendido).
base="$(dirname "$(readlink -f "$0")")/../../../config/serpantinum/settings.json"
# Igual que bin/vortex: instalado es una copia en /usr/local/bin, y la ruta del repo está en /etc/vortex-release
repo="$(readlink -f "$(command -v vortex)" 2>/dev/null)"
repo="${repo%/bin/*}"
[[ -f "$repo/install.sh" ]] ||
  repo="$(sed -n 's/^VORTEX_REPO="\(.*\)"$/\1/p' "${VORTEX_RELEASE:-/etc/vortex-release}" 2>/dev/null)"
semilla="$repo/config/serpantinum/semilla.json"
[[ -f "$base" && -f "$semilla" ]] || exit 1
# En una PC sin batería nunca se suspende sola
suspender=false
compgen -G '/sys/class/power_supply/BAT*' >/dev/null && suspender=true
jq -s --argjson suspender "$suspender" '(.[0] * .[1]) | .idle.actions.suspend.enabled = $suspender' "$base" "$semilla"

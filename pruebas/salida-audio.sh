#!/usr/bin/env bash
# shellcheck disable=SC2016
# Prueba de Super+Shift+B (vortex-utiles salida) con pactl y notify-send falsos: no toca tu sonido.
#
#   pruebas/salida-audio.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${VORTEX_RUST_BIN:-${CARGO_TARGET_DIR:-$AQUI/rust/target}/debug}/vortex-utiles"
[[ -x "$BIN" ]] || (cd "$AQUI/rust" && cargo build -q -p vortex-utiles) || exit 1
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-salida.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
probar() { if eval "$2"; then printf '  ok  %s\n' "$1"; else printf '  MAL %s\n' "$1"; FALLOS=$((FALLOS + 1)); fi; }

mkdir -p "$T/bin" "$T/run" "$T/config"
# pactl falso: la salida puesta y su puerto viven en archivos; cada orden queda anotada.
cat >"$T/bin/pactl" <<'FALSO'
#!/bin/bash
T="$(dirname "$(dirname "$0")")"
case "$*" in
  "-f json list sinks")
    puerto="$(cat "$T/puerto")"
    printf '[{"index":1,"name":"easyeffects_sink","properties":{}},{"index":2,"name":"alsa_output.pci","properties":{"device.api":"alsa","device.description":"Audio interno"},"active_port":"%s","ports":[{"name":"analog-output-speaker","description":"Speakers","availability":"availability unknown"},{"name":"analog-output-headphones","description":"Headphones","availability":"%s"}]}%s]' \
      "$puerto" "$(cat "$T/enchufados")" "$(cat "$T/extra")" ;;
  "-f json list sink-inputs") printf '[{"index":7,"sink":2},{"index":8,"sink":1}]' ;;
  get-default-sink) cat "$T/defecto" ;;
  set-default-sink\ *) echo "$2" >"$T/defecto"; echo "$*" >>"$T/ordenes" ;;
  set-sink-port\ *) echo "$3" >"$T/puerto"; echo "$*" >>"$T/ordenes" ;;
  *) echo "$*" >>"$T/ordenes" ;;
esac
FALSO
cat >"$T/bin/notify-send" <<'FALSO'
#!/bin/bash
T="$(dirname "$(dirname "$0")")"
echo "$*" | tr '\n' ' ' >>"$T/avisos"; echo >>"$T/avisos"
echo 41
FALSO
printf '#!/bin/bash\necho "$*" >>"$(dirname "$(dirname "$0")")/cerrados"\n' >"$T/bin/gdbus"
chmod +x "$T/bin/"*
empezar() {
  echo alsa_output.pci >"$T/defecto"; echo analog-output-speaker >"$T/puerto"
  echo available >"$T/enchufados"; : >"$T/extra"; : >"$T/ordenes"; : >"$T/avisos"; rm -f "${T:?}/run/"*
}
atajo() {
  env HOME="$T" XDG_CONFIG_HOME="$T/config" XDG_RUNTIME_DIR="$T/run" LANG=es_MX.UTF-8 LC_ALL=es_MX.UTF-8 \
    SERPANTINUM_DIR="$AQUI/shell/src" PATH="$T/bin:$PATH" "$BIN" salida
}
BT=',{"index":3,"name":"bluez_output.AA","properties":{"device.api":"bluez5","device.description":"WH-1000XM4","device.form_factor":"headset"}}'

echo "== Bocinas y audífonos en la misma tarjeta"
empezar; atajo
probar "pasa a los audífonos" 'grep -qx "set-sink-port alsa_output.pci analog-output-headphones" "$T/ordenes"'
probar "sin cambiar de aparato" '! grep -q set-default-sink "$T/ordenes"'
probar "avisa cuál quedó, en español" 'grep -q "Audífonos Audio interno · Headphones" "$T/avisos"'
atajo
probar "otra vez: regresa a las bocinas" '[[ "$(cat "$T/puerto")" == analog-output-speaker ]]'
probar "antes del segundo aviso se cierra el primero" 'grep -q "CloseNotification 41$" "$T/cerrados"'

echo "== Con audífonos Bluetooth además"
empezar; echo "$BT" >"$T/extra"; echo analog-output-headphones >"$T/puerto"; atajo
probar "de los de cable pasa a los Bluetooth" 'grep -qx "set-default-sink bluez_output.AA" "$T/ordenes"'
probar "se lleva lo que suena" 'grep -qx "move-sink-input 7 bluez_output.AA" "$T/ordenes"'
probar "lo del ecualizador se queda donde está" '! grep -q "move-sink-input 8" "$T/ordenes"'

echo "== Solo hay una"
empezar; echo "not available" >"$T/enchufados"; atajo
probar "lo dice" 'grep -q "Bocinas Es la única salida de sonido" "$T/avisos"'
probar "no cambia de aparato" '! grep -q set-default-sink "$T/ordenes"'

echo
if ((FALLOS)); then echo "Fallaron pruebas."; exit 1; fi
echo "Todo bien"

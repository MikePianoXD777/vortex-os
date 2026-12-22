#!/usr/bin/env bash
# shellcheck disable=SC2015,SC2034
# Prueba de vortex-pantallas: cada monitor a su frecuencia más alta. hyprctl falso y HOME temporal: no toca
# ninguna pantalla de verdad.
#
#   pruebas/pantallas.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VP="$AQUI/bin/vortex-pantallas"
# El binario de Rust que prueba: el compilado en rust/target (VORTEX_RUST_BIN=… prueba otro). Si falta, se compila.
export VORTEX_RUST_BIN="${VORTEX_RUST_BIN:-${CARGO_TARGET_DIR:-$AQUI/rust/target}/debug}"
[[ -x "$VORTEX_RUST_BIN/vortex-pantallas-rs" ]] || (cd "$AQUI/rust" && cargo build -q -p vortex-escritorio) || exit 1
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-pantallas.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
probar() { if eval "$2"; then bien "$1"; else mal "$1"; fi; }

mkdir -p "$T/bin" "$T/home/.config/vortex" "$T/home/.config/serpantinum"
# hyprctl falso: los monitores salen de $T/monitores.json; los «eval» quedan en $T/registro.
cat >"$T/bin/hyprctl" <<F
#!/bin/sh
[ -e "$T/caido" ] && exit 1
case "\$*" in
  *"monitors all -j"*) cat "$T/monitores.json" ;;
  *) for a in "\$@"; do ultimo="\$a"; done; echo "\$ultimo" >>"$T/registro"
     case "\$ultimo" in *FALLA-1*) exit 1 ;; esac ;;
esac
F
chmod +x "$T/bin/hyprctl"
export PATH="$T/bin:$PATH" HOME="$T/home" HYPRLAND_INSTANCE_SIGNATURE=falso
unset XDG_CONFIG_HOME
MIO="$HOME/.config/vortex/hypr-mio.lua"
COMUNES="$HOME/.config/vortex/hypr-comunes.lua"
AJUSTES="$HOME/.config/serpantinum/settings.json"
correr() { : >"$T/registro"; "$VP" "$@" >"$T/salida" 2>"$T/err"; rc=$?; }

# Con el formato de Hyprland: escala con dos decimales y los Hz con texto.
cat >"$T/monitores.json" <<'J'
[
 {"id":0,"name":"DP-1","width":2560,"height":1440,"refreshRate":59.95100,"scale":1.00,"disabled":false,
  "availableModes":["2560x1440@59.95Hz","2560x1440@143.99Hz","2560x1440@120.00Hz","3840x2160@240.00Hz","1920x1080@239.76Hz","raro"]},
 {"id":1,"name":"HDMI-A-1","width":1920,"height":1080,"refreshRate":60.00000,"scale":1.25,"disabled":false,
  "availableModes":["1920x1080@60.00Hz","1920x1080@59.94Hz","1280x720@120.00Hz"]},
 {"id":2,"name":"DP-2","width":1920,"height":1080,"refreshRate":60.00000,"scale":1.00,"disabled":false,
  "availableModes":["1920x1080@60.00Hz","1920x1080@240.00Hz","1920x1080@360.00Hz","1920x1080@480.10Hz"]},
 {"id":3,"name":"DP-3","width":1920,"height":1080,"refreshRate":60.00000,"scale":1.00,"disabled":true,
  "availableModes":["1920x1080@165.00Hz"]},
 {"id":4,"name":"DP-4","width":1920,"height":1080,"refreshRate":60.00000,"scale":1.50,"disabled":false,
  "availableModes":["1920x1080@360.00Hz","1920x1080@480.00Hz"]},
 {"id":5,"name":"DP-5","width":1366,"height":768,"refreshRate":60.00000,"scale":1.00,"disabled":false,
  "availableModes":["1920x1080@75.00Hz"]},
 {"id":6,"name":"raro\" }) os.execute(\"x","width":1920,"height":1080,"refreshRate":60.00000,"scale":1.00,"disabled":false,
  "availableModes":["1920x1080@144.00Hz"]}
]
J

echo "== --probar"
correr --probar
probar "dice el modo de cada uno, con su resolución de ahora" "[[ \"\$(cat '$T/salida')\" == 'DP-1 → 2560x1440@143.99 (escala 1.00)
HDMI-A-1 → 1920x1080@60.00 (escala 1.25)
DP-2 → 1920x1080@240.00 (escala 1.00)
DP-4 → 1920x1080@480.00 (escala 1.50)' ]]"
probar "y no cambia nada" "((rc == 0)) && [[ ! -s '$T/registro' ]]"

echo "== ajustar"
correr
probar "pone el modo con la orden de Lua de Hyprland" "grep -qxF 'hl.monitor({ output = \"DP-1\", mode = \"2560x1440@143.99\", position = \"auto\", scale = 1.00 })' '$T/registro'"
probar "hasta 240 Hz si los hay; si no, el más alto" "grep -q '\"DP-2\", mode = \"1920x1080@240.00\"' '$T/registro' && grep -q '\"DP-4\", mode = \"1920x1080@480.00\"' '$T/registro'"
probar "el que ya está en su modo no se toca" "! grep -q HDMI-A-1 '$T/registro'"
probar "ni el apagado, ni el que no trae modos de su resolución, ni un nombre raro" "[[ \$(wc -l <'$T/registro') == 3 ]]"
probar "termina bien y callado" "((rc == 0)) && [[ ! -s '$T/salida' && ! -s '$T/err' ]]"

echo "== lo que elegiste manda"
echo '{"display":{"monitors":{"DP-1":{"framerate":60},"DP-2":{"scale":1},"DP-4":{"mode":"1920x1080"}}}}' >"$AJUSTES"
correr
probar "respeta lo elegido en Ajustes → Pantalla (frecuencia o modo; la escala sola no cuenta)" "[[ \$(wc -l <'$T/registro') == 1 ]] && grep -q DP-2 '$T/registro'"
correr --probar
probar "--probar dice todos igual" "[[ \$(wc -l <'$T/salida') == 4 ]]"
echo '{ roto' >"$AJUSTES"
correr
probar "con settings.json roto, ajusta todos" "[[ \$(wc -l <'$T/registro') == 3 ]]"
rm -f "$AJUSTES"
echo '  hl.monitor ({ output = "DP-1" })' >"$MIO"
correr
probar "con hl.monitor en hypr-mio.lua no toca nada" "((rc == 0)) && [[ ! -s '$T/registro' ]]"
correr --probar
probar "pero --probar sí lo dice" "[[ \$(wc -l <'$T/salida') == 4 ]]"
echo '-- hl.monitor({ output = "DP-1" })' >"$MIO"
correr
probar "un hl.monitor comentado no cuenta" "[[ \$(wc -l <'$T/registro') == 3 ]]"
mv "$MIO" "$COMUNES"; echo 'hl.monitor({})' >"$COMUNES"
correr
probar "tampoco toca nada si vienen de otro escritorio (hypr-comunes.lua)" "[[ ! -s '$T/registro' ]]"
rm -f "$COMUNES"

echo "== cuando algo falla"
sed 's/DP-1/FALLA-1/' "$T/monitores.json" >"$T/m2" && mv "$T/m2" "$T/monitores.json"
correr
probar "si Hyprland no lo acepta, lo dice, sigue con los demás y sale bien" "((rc == 0)) && [[ \"\$(cat '$T/err')\" == 'vortex-pantallas: no pude poner FALLA-1 en 2560x1440@143.99' && \$(wc -l <'$T/registro') == 3 ]]"
echo 'no es json' >"$T/monitores.json"
correr
probar "una respuesta que no se entiende no rompe nada" "((rc == 0)) && [[ ! -s '$T/registro' ]]"
touch "$T/caido"
correr
probar "sin Hyprland sale bien y callado" "((rc == 0)) && [[ ! -s '$T/salida' && ! -s '$T/err' ]]"

echo
if ((FALLOS)); then echo "Fallaron $FALLOS"; exit 1; fi
echo "Todas las pruebas pasaron."

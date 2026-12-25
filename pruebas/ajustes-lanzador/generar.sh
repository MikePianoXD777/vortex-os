#!/usr/bin/env bash
# Rehace shell/src/quickshell/launcher/ajustes.json, la lista con la que el lanzador encuentra los Ajustes.
# Córrelo cuando se agregue o se quite un ajuste (prueba.js avisa). Abre una copia del shell en un sway
# sin pantalla, con su propia carpeta personal: no toca tus ajustes. Tarda unos 3 minutos.
#   bash pruebas/ajustes-lanzador/generar.sh        (pide: quickshell sway jq python)
set -euo pipefail
aqui="$(cd "$(dirname "$0")" && pwd)"; repo="$(cd "$aqui/../.." && pwd)"
t="$(mktemp -d)"; trap 'rm -rf "$t"' EXIT
mkdir -p "$t"/{copia,home/.config/serpantinum,home/.local/state/serpantinum,run}; chmod 700 "$t/run"
cp -R "$repo/shell" "$repo/config" "$repo/bin" "$t/copia/"; python3 "$aqui/parche.py" "$t/copia"
touch "$t/home/.local/state/serpantinum/first_launch.done"
jq -s '(.[0]*.[1])|.general.language="clave"|.idle.enabled=false|.display.monitors={}' "$repo/shell/config/serpantinum/settings.json" \
  "$repo/config/serpantinum/semilla.json" >"$t/home/.config/serpantinum/settings.json"
printf 'output HEADLESS-1 resolution 1920x1080\n' >"$t/sway"
cat >"$t/dentro" <<'D'
sway -c "$1/sway" >/dev/null 2>&1 & w=$!
for _ in $(seq 100); do s="$(ls "$XDG_RUNTIME_DIR" | grep -m1 '^wayland-[0-9]*$')" && break; sleep .1; done
export WAYLAND_DISPLAY="$s"
quickshell -p "$MAIN_QML" >"$1/log.txt" 2>&1 & q=$!
sleep 8; bash "$SERPANTINUM_DIR/scripts/qs_manager.sh" open settings
for _ in $(seq 900); do grep -q LISTO "$1/log.txt" && break; kill -0 $q || break; sleep 1; done
sleep 4; find "$HOME" -name search_index.json -exec cp {} "$1/indice.json" \;
kill $q $w
D
env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE HOME="$t/home" XDG_CONFIG_HOME="$t/home/.config" XDG_CACHE_HOME="$t/home/.cache" \
  XDG_STATE_HOME="$t/home/.local/state" XDG_DATA_HOME="$t/home/.local/share" XDG_RUNTIME_DIR="$t/run" WLR_BACKENDS=headless WLR_RENDERER=pixman \
  WLR_LIBINPUT_NO_DEVICES=1 QT_QPA_PLATFORM=wayland SERPANTINUM_DIR="$t/copia/shell/src" MAIN_QML="$t/copia/shell/src/quickshell/Shell.qml" \
  dbus-run-session -- bash "$t/dentro" "$t" >/dev/null 2>&1 || true
[ -s "$t/indice.json" ] || { echo "No salió el índice; esto dijo el shell:"; tail -20 "$t/log.txt"; exit 1; }
python3 "$aqui/juntar.py" "$t" "$repo"

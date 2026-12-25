#!/usr/bin/env bash
# Contestar un mensaje desde el aviso (notifications/Notification.qml): abre el shell en un sway sin pantalla, con
# su propia carpeta y su propio D-Bus, manda un aviso que acepta respuesta, le pica al campo, escribe y da Enter.
# La app tiene que recibir el texto. El que no la acepta no lleva campo (se ve en que el servidor no contesta nada).
#   pruebas/contestar-aviso.sh      (pide: quickshell sway wtype gdbus dbus-monitor jq; si falta algo, se salta)
set -uo pipefail
aqui="$(cd "$(dirname "$0")" && pwd)"; repo="$(cd "$aqui/.." && pwd)"
for p in quickshell sway wtype gdbus dbus-monitor jq python3; do command -v "$p" >/dev/null || { echo "  --  falta $p: se salta"; exit 0; }; done
t="$(mktemp -d)"; trap 'rm -rf "$t"' EXIT
mkdir -p "$t"/{home/.config/serpantinum,home/.local/state/serpantinum,run}; chmod 700 "$t/run"; touch "$t/home/.local/state/serpantinum/first_launch.done"
jq -s '(.[0]*.[1])|.idle.enabled=false|.weatherAlerts.enabled=false|.notifications.sound=false' "$repo/shell/config/serpantinum/settings.json" \
  "$repo/config/serpantinum/semilla.json" >"$t/home/.config/serpantinum/settings.json"
printf 'output HEADLESS-1 resolution 1366x768\n' >"$t/sway"
cat >"$t/dentro" <<'D'
t="$1"; aqui="$2"
sway -c "$t/sway" >/dev/null 2>&1 & w=$!
for _ in $(seq 100); do s="$(ls "$XDG_RUNTIME_DIR" | grep -m1 '^wayland-[0-9]*$')" && break; sleep .1; done
export WAYLAND_DISPLAY="$s"
quickshell -p "$MAIN_QML" >"$t/log.txt" 2>&1 & q=$!
N=(-d org.freedesktop.Notifications -o /org/freedesktop/Notifications)
for _ in $(seq 40); do gdbus call --session "${N[@]}" -m org.freedesktop.Notifications.GetCapabilities >"$t/puede" 2>/dev/null && break; sleep 1; done
sleep 5; dbus-monitor --session "type='signal',interface='org.freedesktop.Notifications'" >"$t/bus" 2>&1 & m=$!
gdbus call --session "${N[@]}" -m org.freedesktop.Notifications.Notify Telegram 0 "" Ana "¿Jugamos?" "['inline-reply','Responder']" "{}" 0 >/dev/null
sleep 3; printf 'mueve 1180 110\nclic\nespera 1\n' | python3 -I "$aqui/raton.py" 1366 768 & r=$!
sleep 1.8; wtype -s 200 "va, a las 5" -s 800 -k Return; sleep 1.5; wait $r
kill $m $q $w
D
env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE HOME="$t/home" XDG_CONFIG_HOME="$t/home/.config" XDG_CACHE_HOME="$t/home/.cache" \
  XDG_STATE_HOME="$t/home/.local/state" XDG_DATA_HOME="$t/home/.local/share" XDG_RUNTIME_DIR="$t/run" WLR_BACKENDS=headless WLR_RENDERER=pixman \
  WLR_LIBINPUT_NO_DEVICES=1 QT_QPA_PLATFORM=wayland SERPANTINUM_DIR="$repo/shell/src" MAIN_QML="$repo/shell/src/quickshell/Shell.qml" \
  timeout 100 dbus-run-session -- bash "$t/dentro" "$t" "$aqui" >/dev/null 2>&1
fallos=0; probar() { if grep -q "$2" "$t/$3" 2>/dev/null; then echo "  ok  $1"; else echo "  MAL $1"; fallos=1; fi; }
probar "el shell dice que se puede contestar" "inline-reply" puede
probar "la app recibe lo que se escribió" 'string "va, a las 5"' bus
probar "y el aviso se cierra" "member=NotificationClosed" bus
[ $fallos = 0 ] && echo "Todo bien" || { tail -5 "$t/log.txt"; exit 1; }

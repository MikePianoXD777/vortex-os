#!/usr/bin/env bash
# shellcheck disable=SC2015
# Prueba de «el bloqueo sobrevive a que el shell se caiga o se reinicie» (4.2).
#  - serpantinumd (lanzar_quickshell): si quickshell muere y queda la marca «locked», lo vuelve a abrir,
#    hasta 5 veces en 2 minutos. Sin la marca, solo si se cayó solo, y a la tercera en un minuto se rinde y avisa.
#  - Lock.qml: al arrancar ya no borra la marca; si existe, vuelve a bloquear.
#
# Sin pantalla ni quickshell de verdad: la función se saca del daemon y corre con setsid y quickshell
# falsos en una carpeta temporal. No toca tu shell ni el /tmp/serpantinumd.* del daemon que ya corre.
#
#   pruebas/bloqueo-reinicio.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-bloqueo.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }

{ echo 't() { echo "$1"; }'; sed -n '/^hay_compositor() {/,/^}/p; /^lanzar_quickshell() {/,/^}/p' "$AQUI/shell/bin/serpantinumd"; } >"$T/funcion.sh"
grep -q 'lanzar_quickshell' "$T/funcion.sh" || { echo "  MAL no encontré lanzar_quickshell en serpantinumd"; exit 1; }

mkdir -p "$T/bin" "$T/run/lock"
printf '#!/bin/sh\nexec "$@"\n' >"$T/bin/setsid"
# quickshell falso: cuenta cuántas veces arrancó; si existe $T/quitar-en-N, quita la marca en esa vuelta.
cat >"$T/bin/quickshell" <<EOS
#!/bin/sh
n=\$(( \$(cat "$T/veces" 2>/dev/null || echo 0) + 1 ))
echo \$n >"$T/veces"
[ -f "$T/quitar-en-\$n" ] && rm -f "$T/run/lock/locked"
[ -f "$T/bien-en-\$n" ] && exit 0
exit "\$(cat "$T/sale" 2>/dev/null || echo 139)"
EOS
# hyprctl falso: contesta mientras exista $T/hyprland y anota los avisos
cat >"$T/bin/hyprctl" <<EOS
#!/bin/sh
[ "\$1" = notify ] && echo "\$*" >>"$T/avisos"
[ -f "$T/hyprland" ]
EOS
touch "$T/hyprland"
chmod +x "$T/bin/"*

correr() {
  rm -f "$T/veces"
  rm -f "$T/avisos"
  XDG_RUNTIME_DIR="$T/run" WAYLAND_DISPLAY=wayland-prueba HYPRLAND_INSTANCE_SIGNATURE=prueba QS_RUN_DIR="$T/run" MAIN_QML=/no/existe PATH="$T/bin:$PATH" SERPANTINUM_RESPAWN_PAUSA=0 \
    timeout 20 bash -c "source '$T/funcion.sh'; lanzar_quickshell" 2>"$T/err"
  echo $? >"$T/rc"
}

veces() { if [[ "$(cat "$T/veces")" == "$1" ]]; then bien "$2"; else mal "$2: arrancó $(cat "$T/veces") veces"; fi; }

echo "== se cierra sin estar bloqueado"
rm -f "$T/run/lock/locked"
python3 -c 'import socket, sys; socket.socket(socket.AF_UNIX).bind(sys.argv[1])' "$T/run/wayland-prueba"
for rc in 0 1 130 137 143; do echo $rc >"$T/sale"; correr; veces 1 "si sale con $rc (normal, o lo mataron) no lo vuelve a abrir"; done
for rc in 255 134 139; do
  echo $rc >"$T/sale"; touch "$T/bien-en-2"; correr; rm -f "$T/bien-en-2"
  veces 2 "si se cayó solo ($rc) lo abre otra vez"
done
[[ ! -e "$T/avisos" ]] && bien "sin molestar con un aviso" || mal "avisó por una sola caída"
echo 255 >"$T/sale"; correr; veces 3 "a la tercera caída en un minuto deja de insistir"
grep -q 'notify .*daemon.crashed' "$T/avisos" 2>/dev/null && bien "y lo avisa" || mal "no avisó"
rm -f "$T/hyprland"; correr; veces 1 "si Hyprland ya no contesta (cerraste sesión) no lo abre"; touch "$T/hyprland"
rm -f "$T/run/wayland-prueba"; correr; veces 1 "sin compositor tampoco"
rm -f "$T/sale"

echo "== se cae con la pantalla bloqueada y al volver se desbloquea"
touch "$T/run/lock/locked" "$T/quitar-en-2"; correr; rm -f "$T/quitar-en-2"
[[ "$(cat "$T/veces")" == 2 ]] && bien "lo abre otra vez y se queda" || mal "arrancó $(cat "$T/veces") veces"
grep -q 'lo vuelvo a abrir' "$T/err" && bien "lo dice en el log" || mal "log: $(cat "$T/err")"

echo "== truena siempre al arrancar con la pantalla bloqueada"
touch "$T/run/lock/locked"; correr
[[ "$(cat "$T/veces")" == 6 ]] && bien "se rinde después de 5 intentos" || mal "arrancó $(cat "$T/veces") veces"
[[ "$(cat "$T/rc")" == 1 ]] && bien "y sale con error" || mal "rc=$(cat "$T/rc")"

echo "== Lock.qml"
L="$AQUI/shell/src/quickshell/lock/Lock.qml"
inicio="$(sed -n '/Component.onCompleted: {/,/^    }/p' "$L")"
! grep -q '"rm"' <<<"$inicio" && bien "al arrancar ya no borra la marca" || mal "onCompleted todavía la borra"
grep -q 'relockProbe.running = true' <<<"$inicio" && bien "al arrancar busca la marca" || mal "no la busca"
! grep -q 'Component.onDestruction' "$L" && bien "al cerrarse no borra la marca" || mal "onDestruction sigue"
grep -q '"test", "-f"' <<<"$(grep -A4 'id: relockProbe' "$L")" && bien "revisa el archivo «locked»" || mal "relockProbe raro"
grep -q 'root.lockStatic()' <<<"$(grep -A6 'id: relockTimer' "$L")" && bien "y bloquea (sin captura)" || mal "relockTimer no bloquea"
FMT=/usr/lib/qt6/bin/qmlformat   # el de Qt 6: /usr/bin/qmlformat puede ser el de Qt 5
[[ -x "$FMT" ]] || FMT="$(command -v qmlformat6 || command -v qmlformat)"
if [[ -x "$FMT" ]]; then
  "$FMT" "$L" >/dev/null 2>"$T/fmt" && bien "Lock.qml se lee sin errores de sintaxis" || mal "sintaxis: $(head -3 "$T/fmt")"
fi

echo
((FALLOS == 0)) && echo "Todo bien" || { echo "$FALLOS fallos"; exit 1; }

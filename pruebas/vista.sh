#!/usr/bin/env bash
# La vista de ventanas (Alt+Tab y Super+Tab):
#   1. Vista.js con node: qué ventanas salen, el orden, el acomodo (de 1 a 120, sin encimarse ni salirse), el
#      filtro, las flechas y la tira de escritorios;
#   2. Vista.qml de verdad en un sway sin pantalla, con ventanas de mentira (vista/VistaDatos.qml): abre, filtra
#      con el teclado, va, cierra, aguanta que se cierren ventanas y al cerrarse no deja nada cargado.
# Lo que hace Hyprland (las teclas, el orden por uso, enfocar) se prueba en pruebas/atajos.lua.
#   pruebas/vista.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FALLOS=0
bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }

echo "== La lógica (Vista.js)"
if command -v node >/dev/null; then
  node "$AQUI/pruebas/vista/logica.js" "$AQUI/shell/src/quickshell/vista/Vista.js" || FALLOS=$((FALLOS + 1))
else
  echo "  --  sin node: se salta"
fi

echo "== El dibujo (Vista.qml)"
for p in quickshell sway wtype jq dbus-run-session; do
  command -v $p >/dev/null || { echo "  --  sin $p: se salta"; exit $((FALLOS > 0)); }
done
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-vista.XXXXXX")"
trap 'rm -rf "$T"' EXIT
mkdir -p "$T"/{copia,run,home/.config/serpantinum,home/.local/state/serpantinum}; chmod 700 "$T/run"
cp -R "$AQUI/shell" "$T/copia/"
Q="$T/copia/shell/src/quickshell"
cp "$AQUI/pruebas/vista/VistaDatos.qml" "$Q/vista/"; cp "$AQUI/pruebas/vista/Prueba.qml" "$Q/"
jq -s '(.[0]*.[1])|.display.monitors={}' "$AQUI/shell/config/serpantinum/settings.json" "$AQUI/config/serpantinum/semilla.json" \
  >"$T/home/.config/serpantinum/settings.json"
printf 'output HEADLESS-1 resolution 1920x1080\n' >"$T/sway"
node "$AQUI/pruebas/vista/logica.js" --ventanas 8 >"$T/ventanas.json"
cat >"$T/dentro" <<'D'
sway -c "$T/sway" >"$T/sway.log" 2>&1 & W=$!
for _ in $(seq 100); do s="$(ls "$XDG_RUNTIME_DIR" | grep -m1 '^wayland-[0-9]*$')" && break; sleep .1; done
export WAYLAND_DISPLAY="$s" VISTA_FALSA="$(cat "$T/ventanas.json")"
quickshell -p "$Q/Prueba.qml" >"$T/log" 2>&1 & P=$!
ipc() { quickshell ipc --pid $P call prueba "$@" 2>/dev/null; }
# hasta QUÉ: espera a que el estado cumpla el filtro de jq (5 s).
hasta() { for _ in $(seq 50); do ipc estado | jq -e "$1" >/dev/null 2>&1 && return 0; sleep .1; done; ipc estado >>"$T/ultimo"; return 1; }
probar() { if eval "$2"; then echo "  ok  $1"; else echo "  MAL $1"; echo x >>"$T/fallos"; fi; }
teclas() { wtype -s 120 "$@"; sleep .15; }
for _ in $(seq 100); do ipc estado | grep -q cargada && break; sleep .2; done
probar "sin abrirla no hay nada cargado" "hasta '.cargada==false'"
ipc alternar
probar "Super+Tab la abre con todas las ventanas" "hasta '.asentada and (.visibles|length)==8 and .p==1'"
probar "empieza en la ventana activa" "hasta '.elegida==\"0xa000\"'"
probar "trae la tira de escritorios, con uno vacío para estrenar" "hasta '.escritorios==4'"
probar "ocupa toda la pantalla" "hasta '.ancho==1920 and .alto==1080'"
teclas -k Tab; probar "Tab pasa a la que sigue" "hasta '.elegida!=\"0xa000\"'"
teclas thunar; probar "escribir filtra por app" "hasta '.texto==\"thunar\" and (.visibles|length)==1 and .elegida==.visibles[0]'"
teclas zzz; probar "sin coincidencias no truena" "hasta '.abierta and (.visibles|length)==0'"
teclas -k Return; probar "Enter sin nada escogido no la cierra" "hasta '.abierta'"
teclas -k BackSpace -s 40 -k BackSpace -s 40 -k BackSpace; probar "borrar las regresa" "hasta '(.visibles|length)==1'"
teclas -k Return
probar "Enter va a la escogida" "for _ in 1 2 3 4 5 6 7 8 9 10; do grep -q 'VISTA enfocar 0xa002' '$T/log' && break; sleep .1; done; grep -q 'VISTA enfocar 0xa002' '$T/log'"
probar "se cierra y suelta las ventanas en el momento" "hasta '.visible==false and (.ids|length)==0'"
probar "y poco después no queda nada cargado" "hasta '.cargada==false'"
ipc alternar; hasta '.asentada' || true
probar "al volver a abrirla empieza otra vez en la ventana activa" "hasta '.elegida==\"0xa000\"'"
ipc cerrarVentana 0xa000
probar "si se cierra la escogida, pasa a otra y las demás se acomodan" "hasta '(.ids|length)==7 and .elegida!=\"0xa000\" and .elegida!=\"\"'"
teclas -k Escape; probar "Esc la cierra" "hasta '.visible!=true'"
ipc alt 0xa003,0xa001,0xa002 1
probar "Alt+Tab respeta el orden por uso y a quién va" "hasta '.asentada and .ids[0:3]==[\"0xa003\",\"0xa001\",\"0xa002\"] and .elegida==\"0xa001\" and .escritorios==0'"
ipc paso 0xa002; ipc ir 0xa002
probar "al soltar Alt se va" "hasta '.visible!=true'"
for i in $(seq 25); do ipc alternar; done; sleep .6
probar "abrir y cerrar 25 veces seguidas queda bien (abierta)" "hasta '.abierta and .asentada and (.ids|length)==7'"
ipc alternar; ipc animado false; hasta '.visible!=true' || true; ipc alternar
probar "sin animaciones aparece en su lugar de un salto" "hasta '.p==1 and .asentada'"
ipc alternar; probar "…y se va igual" "hasta '.visible!=true'"
probar "ningún aviso de QML de la vista" "! grep -E 'WARN|ERROR' '$T/log' | grep -E '@vista/|VistaController'"
[ -s "$T/fallos" ] && { echo "--- estado al fallar"; cat "$T/ultimo" 2>/dev/null | cut -c1-600; grep -i "vista\|TypeError" "$T/log" | head; }
kill $P $W
D
env -u WAYLAND_DISPLAY -u DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" XDG_CACHE_HOME="$T/home/.cache" \
  XDG_STATE_HOME="$T/home/.local/state" XDG_DATA_HOME="$T/home/.local/share" XDG_RUNTIME_DIR="$T/run" WLR_BACKENDS=headless WLR_RENDERER=pixman \
  WLR_LIBINPUT_NO_DEVICES=1 LIBGL_ALWAYS_SOFTWARE=1 QT_QPA_PLATFORM=wayland SERPANTINUM_DIR="$T/copia/shell/src" T="$T" Q="$Q" \
  timeout 120 dbus-run-session -- bash "$T/dentro" 2>/dev/null
[ -s "$T/log" ] || mal "el shell de prueba no arrancó"
[ -s "$T/fallos" ] && FALLOS=$((FALLOS + $(wc -l <"$T/fallos")))
if ((FALLOS)); then echo "Fallaron $FALLOS pruebas de la vista."; exit 1; fi
echo "Todo bien"

#!/usr/bin/env bash
# shellcheck disable=SC2015
# Prueba de «Dictar» (2.7, bin/vortex-dictar, que ejecuta vortex-dictar-rs): el oído de verdad con un pw-record y un
# whisper-cli falsos (el audio es un tono y el texto lo pone la prueba), wtype, wl-copy, notify-send y gdbus falsos.
# No abre el micrófono ni escribe en tu escritorio. Con whisper de verdad: VORTEX_MIKU_ENTRADA=voz.wav vortex-dictar.
#
#   pruebas/dictar.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VD="$AQUI/bin/vortex-dictar"
# bin/vortex-dictar solo ejecuta el binario de Rust: se usa el de la compilación de desarrollo
# (VORTEX_RUST_BIN=… prueba otro). Si falta, se compila.
export VORTEX_RUST_BIN="${VORTEX_RUST_BIN:-${CARGO_TARGET_DIR:-$AQUI/rust/target}/debug}"
[[ -x "$VORTEX_RUST_BIN/vortex-dictar-rs" ]] || (cd "$AQUI/rust" && cargo build -q -p vortex-miku --bin vortex-dictar-rs) || exit 1
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-dictar.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
probar() { if eval "$2"; then bien "$1"; else mal "$1"; fi; }

mkdir -p "$T/bin" "$T/datos/vortex/miku/oido" "$T/run"
cat >"$T/bin/notify-send" <<FIN
#!/bin/sh
printf '%s\n' "\$*" >>"$T/avisos"
echo 7
FIN
cat >"$T/bin/gdbus" <<FIN
#!/bin/sh
echo cerrar >>"$T/avisos"
FIN
cat >"$T/bin/wl-copy" <<FIN
#!/bin/sh
shift
printf '%s' "\$*" >"$T/copiado"
FIN
# El micrófono: medio segundo callado y, si hay algo que decir, un segundo de tono y silencio (o, con
# PRUEBA_ESPERAR, el tono sin fin: solo lo corta la segunda pulsación).
cat >"$T/bin/pw-record" <<FIN
#!/bin/sh
[ -n "\${PRUEBA_TEXTO+si}" ] || exec cat "$T/nada.pcm"
cat "$T/voz.pcm"
[ -n "\$PRUEBA_ESPERAR" ] || exec cat "$T/nada.pcm"
: >"\$PRUEBA_ESPERAR"
exec sleep 15
FIN
cat >"$T/bin/whisper" <<FIN
#!/bin/sh
cat | wc -c >"$T/oido"
printf '%s\n' "\$PRUEBA_TEXTO"
FIN
chmod +x "$T/bin/"*
python3 - "$T" <<'FIN'
import array, math, sys
tono = lambda s, a: array.array("h", (int(a * math.sin(i * 0.4)) for i in range(int(16000 * s)))).tobytes()
open(sys.argv[1] + "/voz.pcm", "wb").write(tono(0.5, 20) + tono(1, 9000))
open(sys.argv[1] + "/nada.pcm", "wb").write(tono(12, 20))
FIN
cat >"$T/modelos.json" <<'FIN'
{"oido": {"nombre": "Oído", "archivos": [
  {"ruta": "ggml-small-q5_1.bin", "url": "http://127.0.0.1:1/m", "bytes": 2, "sha256": "x"}]}}
FIN
printf ab >"$T/datos/vortex/miku/oido/ggml-small-q5_1.bin"
export PATH="$T/bin:$PATH" XDG_RUNTIME_DIR="$T/run" XDG_DATA_HOME="$T/datos" HOME="$T"
export VORTEX_MIKU_MANIFIESTO="$T/modelos.json" VORTEX_MIKU_WHISPER="$T/bin/whisper"
unset VORTEX_MIKU_ENTRADA
correr() { rm -f "$T/avisos" "$T/escrito" "$T/copiado"; env "$@" "$VD"; }
con_wtype() {
  cat >"$T/bin/wtype" <<FIN
#!/bin/sh
shift
printf '%s' "\$*" >"$T/escrito"
printf '%s' "\$LC_ALL" >"$T/idioma"
exit ${1:-0}
FIN
  chmod +x "$T/bin/wtype"
}

con_wtype
correr LC_ALL=C PRUEBA_TEXTO="Hola, ¿cómo estás? -- con guiones"
probar "wtype siempre recibe UTF-8 (sin él falla con los acentos)" "[[ \$(cat '$T/idioma') == C.UTF-8 ]]"
probar "escribe lo dictado, con acentos y signos" "[[ \$(cat '$T/escrito') == 'Hola, ¿cómo estás? -- con guiones' ]]"
probar "avisa una sola cosa a la vez (cierra la anterior)" "grep -q '^cerrar\$' '$T/avisos' && grep -q 'Te escucho' '$T/avisos'"
probar "no deja el candado" "[[ ! -e '$T/run/vortex-dictar.pid' ]]"

correr PRUEBA_TEXTO=""
probar "sin palabras no escribe nada" "[[ ! -e '$T/escrito' ]] && grep -q 'No te oí' '$T/avisos'"

correr A=1
probar "si nadie habla, lo dice" "[[ ! -e '$T/escrito' ]] && grep -q 'No te oí' '$T/avisos'"

con_wtype 1
correr PRUEBA_TEXTO="no hay teclado virtual"
probar "si no se puede escribir, queda en el portapapeles" \
  "[[ \$(cat '$T/copiado') == 'no hay teclado virtual' ]] && grep -q 'portapapeles' '$T/avisos'"

rm -f "$T/bin/wtype"
correr PRUEBA_TEXTO="sin wtype"
probar "sin wtype, también al portapapeles" "[[ \$(cat '$T/copiado') == 'sin wtype' ]]"
con_wtype

correr VORTEX_MIKU_WHISPER="$T/no-hay" PRUEBA_TEXTO="x"
probar "sin whisper explica qué falta" "[[ ! -e '$T/escrito' ]] && grep -q 'No encuentro el oído' '$T/avisos'"

correr XDG_DATA_HOME="$T/sin-modelo" PRUEBA_TEXTO="x"
probar "si no se puede bajar el modelo, dice por qué" \
  "[[ ! -e '$T/escrito' ]] && grep -q 'No se pudo bajar el modelo .*rechazó la conexión' '$T/avisos'"

# Apretar el atajo otra vez corta la grabación y se escribe lo que iba
rm -f "$T/avisos" "$T/escrito" "$T/grabando"
PRUEBA_ESPERAR="$T/grabando" PRUEBA_TEXTO="cortado a mano" "$VD" &
PID=$!
for _ in {1..50}; do [[ -e "$T/grabando" ]] && break; sleep 0.1; done
"$VD"
wait "$PID"
probar "la segunda pulsación corta y no abre otro dictado" "[[ \$(cat '$T/escrito') == 'cortado a mano' ]] && [[ \$(grep -c 'Te escucho' '$T/avisos') == 1 ]]"

echo 999999 >"$T/run/vortex-dictar.pid"
correr PRUEBA_TEXTO="tras un candado viejo"
probar "un candado viejo no estorba" "[[ \$(cat '$T/escrito') == 'tras un candado viejo' ]]"

probar "la barra no toma el teclado virtual de wtype por el tuyo (se quedaba en «ER»)" \
  "[[ \$(grep -c 'root.esVirtual(' '$AQUI/shell/src/quickshell/singletons/system/KeyboardLayout.qml') == 2 ]]"
probar "Super+Shift+D está en Hyprland y en la hoja de atajos" \
  "grep -q 'SUPER + SHIFT + D.*vortex-dictar' '$AQUI/config/hypr/hyprland.lua' && grep -q 'SUPER + SHIFT + D' '$AQUI/shell/src/assets/atajos.json'"

echo
if ((FALLOS)); then echo "Fallaron $FALLOS"; exit 1; fi
echo "Todas las pruebas pasaron."

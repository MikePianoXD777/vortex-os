#!/usr/bin/env bash
# Prueba de bin/vortex-terminal (Super+T): kitty falso que abre, que solo abre con el procesador o que no abre.
#
#   pruebas/terminal.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FALLOS=0
probar() { if "${@:2}"; then printf '  ok  %s\n' "$1"; else printf '  MAL %s\n' "$1"; FALLOS=$((FALLOS + 1)); fi; }
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-terminal.XXXXXX")"
trap 'rm -rf "$T"' EXIT
mkdir -p "$T/bin" "$T/run"
cat >"$T/bin/kitty" <<'K'
#!/usr/bin/env bash
echo "${LIBGL_ALWAYS_SOFTWARE:-0} $*" >>"$T/kitty.log"
case "$MODO" in
  bien) exit 0 ;;
  tarde) sleep 1.2; exit 1 ;;
  soft) [[ "${LIBGL_ALWAYS_SOFTWARE:-}" == 1 ]] && exit 0 ;;
esac
echo "kitty requires working OpenGL 3.1 drivers" >&2; exit 1
K
printf '#!/usr/bin/env bash\necho "$*" >>"$T/avisos"\n' >"$T/bin/notify-send"
printf '#!/usr/bin/env bash\ncat "$T/dmesg"\n' >"$T/bin/dmesg"
chmod +x "$T/bin"/*; : >"$T/dmesg"
correr() { # correr MODO [args]
  local modo="$1"; shift; rm -f "$T/kitty.log" "$T/avisos"
  env -i T="$T" MODO="$modo" PATH="$T/bin:/usr/bin:/bin" XDG_RUNTIME_DIR="$T/run" VORTEX_TERMINAL_PRONTO=1 bash "$AQUI/bin/vortex-terminal" "$@" >/dev/null 2>&1
}
veces() { [[ "$(wc -l <"$T/kitty.log")" == "$1" ]]; }

correr bien --title "hola mundo"
probar "si kitty abre, se llama una vez y con sus argumentos" grep -qx "0 --title hola mundo" "$T/kitty.log"
probar "y nada más" veces 1
probar "sin avisos" test ! -e "$T/avisos"
correr soft
probar "sin OpenGL: abre dibujando con el procesador" grep -qx "1 " "$T/kitty.log"
probar "sin molestar con avisos" test ! -e "$T/avisos"
correr tarde
probar "si ya había abierto y terminó con error, no abre otra" veces 1
correr nunca
probar "si no abre de ninguna forma, avisa con la razón" grep -q "OpenGL 3.1" "$T/avisos"
echo "[ 5.0] SQUASHFS error: Unable to read data" >"$T/dmesg"; correr nunca
probar "con errores de lectura, dice que es la USB o el disco" grep -q "grábala otra vez" "$T/avisos"
probar "no deja archivos temporales" test -z "$(ls -A "$T/run")"
for f in bin/vortex install/30-escritorio.sh; do
  probar "$f instala vortex-terminal" grep -qE '^(COMANDOS_VORTEX|for comando).* vortex-terminal' "$AQUI/$f"
done
((FALLOS == 0)) || { echo "$FALLOS fallos"; exit 1; }
echo "todo bien"

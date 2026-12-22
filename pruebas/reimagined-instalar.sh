#!/usr/bin/env bash
# Prueba de reimagined_instalar() de bin/vortex con pacman y sudo falsos: los paquetes de Reimagined se piden con el
# prefijo de su repo (para que el repo [vortex] viejo de la ISO no los baje de versión) y, si pacman falla, queda
# marcado para no reiniciar el shell. No toca tu pacman.
#
#   pruebas/reimagined-instalar.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-reimagined-instalar.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
probar() { if eval "$2"; then bien "$1"; else mal "$1"; fi; }

mkdir -p "$T/bin"
cat >"$T/bin/pacman" <<'FALSO'
#!/usr/bin/env bash
if [[ "$1" == -Slq ]]; then printf 'vortex-reimagined\nvortex-shell\nvortex-rust\n'; exit 0; fi
echo "pacman $*" >>"$LOG"
[[ -e "$FALLA" ]] && exit 1
exit 0
FALSO
printf '#!/usr/bin/env bash\nexec "$@"\n' >"$T/bin/sudo"
chmod +x "$T/bin/pacman" "$T/bin/sudo"
export LOG="$T/log" FALLA="$T/falla"
aviso() { echo "AVISO: $*" >>"$T/avisos"; }
eval "$(sed -n '/^reimagined_instalar() {/,/^}/p' "$AQUI/bin/vortex")"

echo "== reimagined_instalar"
REIMAGINED_BAJADO=1 REIMAGINED_FALLO=0
PATH="$T/bin:$PATH" reimagined_instalar
probar "pide cada paquete con el prefijo vortex-reimagined/" 'grep -q "pacman -S --needed --noconfirm vortex-reimagined/vortex-reimagined vortex-reimagined/vortex-shell vortex-reimagined/vortex-rust" "$T/log"'
probar "ninguno va sin prefijo" '! grep -qE " (vortex-shell|vortex-rust)( |$)" "$T/log"'
probar "si todo sale bien no marca fallo" '[[ "$REIMAGINED_FALLO" == 0 ]]'
: >"$T/falla"
PATH="$T/bin:$PATH" reimagined_instalar
probar "si pacman falla, avisa y marca el fallo" '[[ "$REIMAGINED_FALLO" == 1 && -s "$T/avisos" ]]'
# shellcheck disable=SC2034  # las lee reimagined_instalar, que entra con eval
REIMAGINED_BAJADO=0 REIMAGINED_FALLO=0; : >"$T/log"
PATH="$T/bin:$PATH" reimagined_instalar
probar "si no se bajó nada, no corre pacman" '[[ ! -s "$T/log" ]]'
((FALLOS == 0)) && echo "Todo bien." || { echo "FALLÓ ($FALLOS)"; exit 1; }

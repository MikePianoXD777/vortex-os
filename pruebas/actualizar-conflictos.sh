#!/usr/bin/env bash
# Pruebas de «vortex actualizar» cuando pacman se niega por archivos que ya están en el disco sin que nadie los tenga
# anotados (le pasó a Mike del 10 al 22/12/2026), y cuando los repositorios van a medias. Con pacman y paru falsos y
# lo que pacman escribió de verdad: no actualiza nada.
#
#   pruebas/actualizar-conflictos.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-conflictos-prueba.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
probar() { local n="$1"; shift; if "$@"; then bien "$n"; else mal "$n"; fi; }
no() { ! "$@"; }

# Solo estas funciones de bin/vortex (el resto es el comando completo).
sed -n '/^conflictos_sin_dueno() {/,/^cmd_actualizar() {/p' "$AQUI/bin/vortex" | sed '$d' >"$T/funciones.sh"
mkdir -p "$T/bin"
# pacman falso: $T/instalados (uno por línea) y $T/duenos (rutas que sí tienen dueño).
cat >"$T/bin/pacman" <<FALSO
#!/usr/bin/env bash
orden="\$1"; shift
case "\$orden" in
  -Q) for p in "\$@"; do grep -qx -- "\$p" "$T/instalados" || exit 1; done ;;
  -Qqo) r=1; for f in "\$@"; do grep -qxF -- "\$f" "$T/duenos" && { echo otro; r=0; }; done; exit \$r ;;
esac
FALSO
cat >"$T/bin/paru" <<FALSO
#!/usr/bin/env bash
printf '%s\n' "\$@" >"$T/paru.log"
FALSO
chmod +x "$T/bin/"*
export PATH="$T/bin:$PATH"
printf 'neovim\ngo\nprocps-ng\n' >"$T/instalados"; : >"$T/duenos"
# shellcheck disable=SC1091
source "$T/funciones.sh"

# Con terminal (script) y contestando $2; sin él, sin terminal.
correr() {
  rm -f "$T/paru.log"
  if [[ -n "${2:-}" ]]; then
    printf '%s\n' "$2" | script -qec "bash -c 'source $T/funciones.sh; arreglar_actualizacion $1'" /dev/null >"$T/salida" 2>&1
  else
    arreglar_actualizacion "$1" >"$T/salida" 2>&1 </dev/null
  fi
}
dice() { grep -qF -- "$1" "$T/salida"; }

echo "== Archivos sin anotar =="
printf '\033[1;31merror:\033[0m no se pudo realizar la operación (archivos en conflicto)\r\n%s\r\n%s\r\n%s\r\n%s\r\nOcurrieron errores, por lo que no se actualizarán los paquetes\r\n' \
  'go: /usr/lib/go/lib/fips140/v1.26.0.txt existe en el sistema de archivos' \
  'neovim: /usr/share/nvim/runtime/syntax/tolk.vim existe en el sistema de archivos' \
  'neovim: /usr/share/nvim/raro [a],b*.vim existe en el sistema de archivos' \
  'procps-ng: /usr/lib/libproc2.so.1.0.3 existe en el sistema de archivos' >"$T/es.log"
probar "saca los 4 archivos (con colores y retornos de la terminal)" test "$(conflictos_sin_dueno "$T/es.log" | wc -l)" = 4
sed 's/existe en el sistema de archivos/exists in filesystem/' "$T/es.log" >"$T/en.log"
probar "también en inglés" test "$(conflictos_sin_dueno "$T/en.log" | wc -l)" = 4
probar "sin terminal no toca nada" no correr "$T/es.log"
probar "(y dice cómo arreglarlo)" dice "en una terminal"
probar "(y no llamó a paru)" test ! -e "$T/paru.log"
probar "si dices que no, no toca nada" no correr "$T/es.log" n
probar "(y no llamó a paru)" test ! -e "$T/paru.log"
probar "si dices que sí, termina de actualizar" correr "$T/es.log" s
probar "(dice de qué paquetes son)" dice "go neovim procps-ng"
probar "(solo reemplaza esos archivos: 4)" test "$(grep -c -- '^--overwrite$' "$T/paru.log")" = 4
probar "(nunca «*»)" no grep -qxF -- '*' "$T/paru.log"
probar "(escapa los signos raros y la coma)" grep -qxF -- '/usr/share/nvim/raro \[a\]?b\*.vim' "$T/paru.log"

echo "== Lo que no se debe tocar =="
{ cat "$T/es.log"; echo 'go: /usr/lib/go/x existe en el sistema de archivos (pertenece a gcc-go)'; } >"$T/dueno.log"
probar "si pacman dice que uno es de otro paquete" no correr "$T/dueno.log" s
probar "(no llamó a paru)" test ! -e "$T/paru.log"
echo /usr/lib/libproc2.so.1.0.3 >"$T/duenos"
probar "si uno sí tiene dueño" no correr "$T/es.log" s
probar "(no llamó a paru)" test ! -e "$T/paru.log"
: >"$T/duenos"
for ruta in /etc/passwd /usr/local/bin/mio /usr/share/../../etc/shadow; do
  echo "neovim: $ruta existe en el sistema de archivos" >"$T/fuera.log"
  probar "no toca $ruta" no correr "$T/fuera.log" s
done
echo 'nuevo: /usr/bin/nuevo existe en el sistema de archivos' >"$T/nuevo.log"
probar "si el paquete no lo tienes instalado" no correr "$T/nuevo.log" s
probar "(no llamó a paru)" test ! -e "$T/paru.log"

echo "== Repositorios a medias =="
echo ':: no se pudo satisfacer la dependencia «libprotobuf.so=37.0.0-64», necesaria para el paquete «libphonenumber»' >"$T/dep.log"
probar "no insiste" no correr "$T/dep.log" s
probar "dice que no es tu PC y que esperes" dice "vuelve a intentarlo mañana"
echo 'error: no hay internet' >"$T/otro.log"
probar "otro error: no inventa nada" no correr "$T/otro.log"
probar "(y se queda callado)" test ! -s "$T/salida"

echo
if ((FALLOS)); then echo "$FALLOS fallos"; exit 1; fi
echo "Todo bien"

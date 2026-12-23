#!/usr/bin/env bash
# Prueba de cómo «vortex actualizar» encuentra y repara programas con archivos vacíos o que ya no están, con un
# sistema de mentiras (pacman y sudo falsos): no toca tu PC.
#
#   pruebas/reparar-paquetes.sh
# shellcheck disable=SC2034  # las variables las usan las funciones de bin/vortex
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-reparar.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
probar() { if eval "$2"; then printf '  ok  %s\n' "$1"; else printf '  MAL %s\n' "$1"; FALLOS=$((FALLOS + 1)); fi; }

RAIZ="$T/raiz" AVISOS_ESTADO="$T/estado" XDG_CACHE_HOME="$T/cache"
mkdir -p "$RAIZ/usr/bin" "$RAIZ/opt" "$RAIZ/var/cache/pacman/pkg" "$AVISOS_ESTADO"
instalar() { # PAQUETE ARCHIVO...
  local p="$1" d; shift
  d="$RAIZ/var/lib/pacman/local/$p-1-1"
  mkdir -p "$d"; echo "%NAME%" >"$d/desc"; printf '%s\n' "$@" >"$d/files"
  { echo '#mtree'; printf '.%s size=5\n' "$@"; } | gzip >"$d/mtree"
  : >"$RAIZ/var/cache/pacman/pkg/$p-1-1-x86_64.pkg.tar.zst"; echo x >>"$RAIZ/var/cache/pacman/pkg/$p-1-1-x86_64.pkg.tar.zst"
}
pacman() {
  local d p f
  case "$1" in
    -Qkq) for d in "$RAIZ"/var/lib/pacman/local/*/; do
        p="$(basename "$d")"; while read -r f; do [[ -e "$RAIZ$f" ]] || echo "${p%-1-1} $f"; done <"$d/files"
      done ;;
    -Qo) shift; for f in "$@"; do echo "$f is owned by $(basename "$(dirname "$(grep -lxF -- "$f" "$RAIZ"/var/lib/pacman/local/*/files | head -1)")" -1-1) 1-1"; done ;;
    -Q) echo "$2 1-1" ;;
    -U) p="$(basename "${*: -1}")"; echo "$p" >>"$T/instalados"; p="${p%-1-1-*}"
      [[ "$p" == terco ]] || while read -r f; do mkdir -p "$(dirname "$RAIZ$f")"; echo sano >"$RAIZ$f"; done <"$RAIZ/var/lib/pacman/local/$p-1-1/files" ;;
  esac
}
sudo() { "$@"; }
es_propio() { [[ "$1" == vortex-* ]]; }
de_reimagined() { return 1; }
REPARADOS=() SIN_REPARAR=()
for f in archivos_vacios archivos_faltantes paquetes_danados reinstalar_mismo reparar_archivos; do
  eval "$(sed -n "/^$f() {/,/^}/p" "$AQUI/bin/vortex")"
done

instalar quickshell /usr/bin/quickshell /usr/share/quickshell/icono.svg
instalar zsh /usr/bin/zsh
instalar terco /usr/lib/terco/nunca
instalar vortex-shop /usr/bin/vortex-shop
echo sano >"$RAIZ/usr/bin/zsh"
: >"$T/instalados"
probar "encuentra el programa que ya no está" "paquetes_danados | grep -qP '^quickshell\t/usr/bin/quickshell$'"
probar "un ícono que alguien quitó no cuenta" "! paquetes_danados | grep -q icono.svg"
probar "el sano no sale" "! paquetes_danados | grep -q zsh"
: >"$RAIZ/usr/bin/zsh"
probar "uno vacío sí" "paquetes_danados | grep -qP '^zsh\t/usr/bin/zsh$'"
reparar_archivos >"$T/salida" 2>&1
probar "reinstala los dos" "[[ -s '$RAIZ/usr/bin/quickshell' && -s '$RAIZ/usr/bin/zsh' && \"\${REPARADOS[*]}\" == *quickshell*zsh* ]]"
probar "los de Vortexine's los reconstruye su paso" "! grep -q vortex-shop '$T/instalados'"
: >"$T/instalados"
reparar_archivos >/dev/null 2>&1
probar "si uno sigue igual tras reinstalarlo, no se repite cada vez" "[[ ! -s '$T/instalados' ]]"

echo
((FALLOS == 0)) && echo "Todo bien" || { echo "$FALLOS fallos"; exit 1; }

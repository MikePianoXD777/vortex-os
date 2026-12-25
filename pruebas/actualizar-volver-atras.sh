#!/usr/bin/env bash
# «vortex actualizar» regresa el código a la versión instalada cuando la nueva no compila (volver_atras): sin tocar
# nunca cambios tuyos que no estén guardados. Pasaba sin internet: el respaldo de cambios se hace al traer el código.
#
#   pruebas/actualizar-volver-atras.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-volver.XXXXXX")"
trap 'rm -rf "$T"' EXIT
fallos=0
probar() { if eval "$2"; then echo "  ok  $1"; else echo "  MAL $1"; fallos=$((fallos + 1)); fi; }
export HOME="$T/casa" XDG_STATE_HOME="$T/estado" XDG_CACHE_HOME="$T/cache" GIT_CONFIG_GLOBAL="$T/gitconfig"
mkdir -p "$HOME" "$T/bin"
git config --global user.name x; git config --global user.email x@x; git config --global init.defaultBranch main

# El vortex-rust instalado es el 1-1; el código nuevo pide el 1-2
printf '#!/bin/sh\n[ "$1 $2" = "-Q vortex-rust" ] && echo "vortex-rust 1-1"\n' >"$T/bin/pacman"
chmod +x "$T/bin/pacman"

# Solo las funciones, con un repo de mentira en VORTEX_DIR
{
  sed -n '/^git_vortex() {/,/^}/p; /^git_leer() {/p; /^cambios_codigo() {/,/^}/p' "$AQUI/bin/vortex"
  sed -n '/^rust_de_commit() {/,/^}/p; /^commit_de_lo_instalado() {/,/^}/p; /^volver_atras() {/,/^}/p' "$AQUI/bin/vortex"
  echo 'asentar() { :; }'
} >"$T/funciones"

nuevo() { # crea publicado + clon: A (rust 1-1, instalado) y B (rust 1-2, el que no compiló)
  rm -rf "$T/publicado" "$T/repo" "$T/estado"
  git init -q "$T/publicado"
  mkdir -p "$T/publicado/packaging/vortex-rust"
  printf 'pkgver=1\npkgrel=1\n' >"$T/publicado/packaging/vortex-rust/PKGBUILD"
  echo viejo >"$T/publicado/archivo"
  git -C "$T/publicado" add -A; git -C "$T/publicado" commit -qm A
  printf 'pkgver=1\npkgrel=2\n' >"$T/publicado/packaging/vortex-rust/PKGBUILD"
  echo nuevo >"$T/publicado/archivo"
  git -C "$T/publicado" commit -qam B
  git clone -q "$T/publicado" "$T/repo"
}
volver() { PATH="$T/bin:$PATH" VORTEX_DIR="$T/repo" AVISOS_ESTADO="$T/estado" bash -c '. "$0"; volver_atras' "$T/funciones"; }

echo "== Sin cambios tuyos"
nuevo
probar "regresa al código que va con lo instalado" 'volver && [[ "$(cat "$T/repo/archivo")" == viejo ]]'
probar "la segunda vez ya no hay nada que regresar" 'volver'

echo "== Con cambios tuyos sin guardar"
nuevo; echo "lo mío" >"$T/repo/archivo"
probar "un archivo cambiado: no toca nada y lo dice" '! volver && [[ "$(cat "$T/repo/archivo")" == "lo mío" ]]'
nuevo; echo "suelto" >"$T/repo/nota.txt"
probar "un archivo suelto se queda" 'volver; [[ "$(cat "$T/repo/nota.txt")" == suelto ]]'
nuevo; echo "mi commit" >"$T/repo/archivo"; git -C "$T/repo" commit -qam mio
probar "un commit sin publicar: main no se mueve" '! volver && [[ "$(git -C "$T/repo" log -1 --format=%s)" == mio ]]'

echo
((fallos == 0)) && echo "Todo bien" || { echo "FALLARON $fallos"; exit 1; }

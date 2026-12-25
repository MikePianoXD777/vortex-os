#!/usr/bin/env bash
# Prueba de «cada app abre donde la dejaste» (recordar_ventanas.lua) con un Hyprland falso en Lua.
#
#   pruebas/ventanas-recordadas.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-ventanas.XXXXXX")"
trap 'rm -rf "$T"' EXIT
echo "== recordar_ventanas.lua"
if lua "$AQUI/pruebas/ventanas-recordadas.lua" "$AQUI" "$T"; then
  echo "Todo bien"
else
  echo "Fallaron pruebas."
  exit 1
fi

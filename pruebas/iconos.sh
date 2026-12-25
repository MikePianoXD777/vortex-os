#!/usr/bin/env bash
# Ningún panel arma «image://icon/NOMBRE» por su cuenta: si el ícono no existe, Quickshell pinta un cuadro morado y
# negro que cuenta como cargado, y el dibujo de repuesto no sale. Se pide con AppMatcher.icono(), que da "" si falta.
#   pruebas/iconos.sh
qs="$(cd "$(dirname "$0")/.." && pwd)/shell/src/quickshell"
malos="$(grep -rnE '"image://icon/" ?\+' "$qs" --include=*.qml)"
if [[ -n "$malos" ]]; then echo "  MAL usan image://icon/ sin revisar que exista:"; echo "$malos"; exit 1; fi
grep -q 'Quickshell.iconPath(ic, true)' "$qs/singletons/system/AppMatcher.qml" || { echo "  MAL AppMatcher.icono ya no revisa si existe"; exit 1; }
echo "  ok  todos los íconos se revisan antes de pintarse"

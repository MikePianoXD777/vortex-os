#!/usr/bin/env bash
# La casilla de contraseña (bloqueo y permisos): no se puede enseñar en el bloqueo, «ver» no se guarda, no se
# copia ni se corta, y en el bloqueo tampoco se pega.
#
# Como bloqueo-teclas.sh (QML real y Quickshell de mentira). Con Xvfb se prueban además la selección primaria y
# el clic central, que sin pantalla no existen.
#
#   pruebas/bloqueo-contrasena.sh [carpeta de quickshell]
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
QS="${1:-$AQUI/shell/src/quickshell}"
RUNNER=/usr/lib/qt6/bin/qmltestrunner
[[ -x "$RUNNER" ]] || RUNNER="$(command -v qmltestrunner6 || command -v qmltestrunner)"
if [[ ! -x "$RUNNER" ]]; then
  if [[ "${CI:-}" == true ]]; then
    echo "  ERROR: falta qmltestrunner (qt6-declarative) en CI" >&2
    exit 1
  fi
  echo "  --  falta qmltestrunner (qt6-declarative): se salta"
  exit 0
fi
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-bloqueo-contrasena.XXXXXX")"
trap 'rm -rf "$T"' EXIT

cp -R "$AQUI/pruebas/bloqueo/." "$T/"
mkdir -p "$T"/q/{lock/redactor/elements,reusables/inputs,polkit}
copiar() { sed -E 's/^import Quickshell(\.|$)/import FalsoQs\1/' "$QS/$1" >"$T/q/$2"; }
for f in Lock LockScreen LockSurface LockDashboard LockClock LockPowerControls; do
  copiar "lock/$f.qml" "lock/$f.qml"
done
copiar lock/redactor/elements/LockPasswordElement.qml lock/redactor/elements/LockPasswordElement.qml
copiar reusables/inputs/PasswordInput.qml reusables/inputs/PasswordInput.qml
copiar reusables/behavior/Suave.qml reusables/Suave.qml
copiar polkit/Polkit.qml polkit/Polkit.qml
sed -i "/WlrLayershell/d; /^import QtQuick.Effects/d; /layer.enabled: true/,/^        }$/d; /^    anchors {$/,/^    }$/d" "$T/q/polkit/Polkit.qml"
copiar polkit/PolkitService.qml polkit/PolkitService.qml

pantalla=(env QT_QPA_PLATFORM=offscreen)
command -v xvfb-run >/dev/null && pantalla=(xvfb-run -a env QT_QPA_PLATFORM=xcb)
env -u WAYLAND_DISPLAY -u DISPLAY QT_QUICK_BACKEND=software QML_DISABLE_DISK_CACHE=1 QT_FORCE_STDERR_LOGGING=1 HOME="$T" \
  timeout 200 "${pantalla[@]}" "$RUNNER" -import "$T/imports" -input "$T/q/contrasena" 2>&1 |
  grep -vE "^(Config: |QINFO|\*\*\*\*)"
exit "${PIPESTATUS[0]}"

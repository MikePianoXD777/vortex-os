#!/usr/bin/env bash
# Prueba de la pantalla de bloqueo (shell/src/quickshell/lock/) y del diálogo de permisos (polkit/).
#
# Solo Qt (qmltestrunner, sin pantalla): no abre quickshell, no bloquea nada ni toca el PAM de verdad. Los
# archivos QML son los reales, copiados; Quickshell (PAM, bloqueo de Wayland, procesos, polkit) y los
# singletons del shell van de mentira (pruebas/bloqueo/).
#
# Comprueba: la tecla que despierta, teclear de corrido, la cortina de entrada, monitores que entran y
# salen, contraseña mala, cuenta bloqueada (faillock), PAM colgado o con error, volver de suspender a media
# revisión, el bloqueo negado por el compositor y que la contraseña no se quede guardada.
#
#   pruebas/bloqueo-teclas.sh [carpeta de quickshell]
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
QS="${1:-$AQUI/shell/src/quickshell}"
# El de Qt 6 primero: con qt5-declarative instalado, /usr/bin/qmltestrunner es el de Qt 5.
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
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-bloqueo-teclas.XXXXXX")"
trap 'rm -rf "$T"' EXIT

cp -R "$AQUI/pruebas/bloqueo/." "$T/"
mkdir -p "$T"/q/{lock/redactor/elements,reusables/inputs,polkit}   # git no guarda carpetas vacías
# El Quickshell de verdad le ganaría al de mentira: en la copia, sus imports van a «FalsoQs».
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

env -u WAYLAND_DISPLAY -u DISPLAY QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
  QML_DISABLE_DISK_CACHE=1 QT_FORCE_STDERR_LOGGING=1 HOME="$T" timeout 200 "$RUNNER" -import "$T/imports" -input "$T/q/pruebas" 2>&1 |
  grep -vE "^(Config: |QINFO|\*\*\*\*)"
exit "${PIPESTATUS[0]}"

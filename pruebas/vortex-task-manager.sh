#!/usr/bin/env bash
# Pruebas de Vortexine Task Manager (2.3): el motor (procesos, rendimiento, servicios, con /proc y /sys falsos) y
# la ventana sin pantalla (cargo test). Solo finaliza procesos que lanza ella misma.
#
#   pruebas/vortex-task-manager.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$AQUI/rust" || exit 1
env -u WAYLAND_DISPLAY QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
  cargo test -p vortex-task-manager -p vortex-task-manager-qt "$@"

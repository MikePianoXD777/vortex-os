#!/usr/bin/env bash
# Pruebas de Vortexine Shared (2.7): el motor y el servicio con un sendme falso, y la ventana sin pantalla
# (cargo test; nunca toca la red, el cortafuegos ni los avisos del escritorio).
#
#   pruebas/vortex-shared.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$AQUI/rust" || exit 1
env -u WAYLAND_DISPLAY QT_QPA_PLATFORM=offscreen cargo test -p vortex-shared -p vortex-shared-qt "$@"

#!/usr/bin/env bash
# Pruebas de Vortexine Video: el motor y la ventana sin pantalla (cargo test), sin abrir tu cámara.
# (La prueba con una cámara de verdad, la vieja pruebas/vortex-video-camara.py, se fue con el Python: falta
# rehacerla contra vortex-video-rs.)
#
#   pruebas/vortex-video.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$AQUI/rust" || exit 1
env -u WAYLAND_DISPLAY QT_QPA_PLATFORM=offscreen cargo test -p vortex-video -p vortex-video-qt "$@"

#!/usr/bin/env bash
# shellcheck disable=SC2015  # bien() y mal() nunca fallan
# El shell no trabaja cuando no hay nada que ver:
#  - el ecualizador abierto en silencio no cuenta como «algo sonando» (cava no corre por él),
#  - un título largo se desliza de pixel en pixel con un Timer, no a la frecuencia del monitor, y para si no se ve,
#  - con una ventana a pantalla completa, la barra no pide el visualizador ni desliza el título.
# Usa node y qml6 sin pantalla: no abre quickshell ni ventanas.
#
#   pruebas/shell-reposo.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
Q="$AQUI/shell/src/quickshell"
fallos=0
bien() { printf '  ok  %s\n' "$1"; }
mal() { printf '  MAL %s\n' "$1"; fallos=$((fallos + 1)); }
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-reposo.XXXXXX")"
trap 'rm -rf "$T"' EXIT

echo "Sonido"
if command -v node >/dev/null; then
  sed -n '/function computeHasActiveStream(list)/,/^    }/p' "$Q/singletons/audio/Audio.qml" >"$T/activo.js"
  cat >>"$T/activo.js" <<'EOF'
const n = (p) => ({ audio: { muted: false, volume: 1 }, properties: Object.assign({ "media.class": "Stream/Output/Audio" }, p) });
const eq = n({ "node.name": "vortex_eq_salida" });
const ee = n({ "application.id": "com.github.wwmm.easyeffects" });
const musica = n({ "application.name": "Vortex Player", "pulse.corked": "false" });
const pausa = n({ "application.name": "Vortex Player", "pulse.corked": "true" });
const caso = (l, v, t) => console.log((computeHasActiveStream(l) === v ? "ok " : "MAL ") + t);
caso([eq], false, "el ecualizador solo no es sonido");
caso([ee], false, "EasyEffects solo no es sonido");
caso([eq, pausa], false, "ecualizador y música en pausa: silencio");
caso([eq, musica], true, "ecualizador y música: suena");
caso([n({})], true, "una app de PipeWire sin «corked» cuenta");
EOF
  while read -r r t; do [[ $r == ok ]] && bien "$t" || mal "$t"; done < <(node "$T/activo.js" || echo "MAL node falló")
else
  echo "  --  falta node: se salta"
fi

echo "Barra a pantalla completa"
grep -q 'tapada: .*isFullscreenActive' "$Q/bar/faces/vis/VisFace.qml" && grep -q 'isVisVisible:.*!tapada' "$Q/bar/faces/vis/VisFace.qml" \
  && bien "el visualizador de la barra se suelta" || mal "el visualizador sigue con la barra tapada"
grep -q 'active:.*root.isPlaying.*isFullscreenActive' "$Q/bar/faces/media/MediaFace.qml" \
  && bien "el título de la canción se queda quieto" || mal "el título sigue deslizándose con la barra tapada"

echo "Título largo"
QML="$(command -v qml6 || echo /usr/lib/qt6/bin/qml)"
if [[ -x "$QML" ]]; then
  mkdir -p "$T/reusables/display"
  cp "$Q/reusables/display/MarqueeText.qml" "$T/reusables/display/"
  printf 'singleton ThemeBackend 1.0 ThemeBackend.qml\nsingleton Caching 1.0 Caching.qml\n' >"$T/qmldir"
  printf 'pragma Singleton\nimport QtQuick\nQtObject { property color text: "white"; property string fontFamily: "Sans" }\n' >"$T/ThemeBackend.qml"
  printf 'pragma Singleton\nimport QtQuick\nQtObject { property string serpantinumDir: "/nonexistent" }\n' >"$T/Caching.qml"
  cat >"$T/prueba.qml" <<'EOF'
import QtQuick
import "reusables/display"
Item {
    id: raiz
    property int cambios: 0
    function caso(v, t) { console.log("R " + (v ? "ok " : "MAL ") + t); }
    MarqueeText {
        id: m
        width: 60; height: 20
        text: "Un título de canción bastante largo que no cabe en la barra"
        speed: 30; pauseDuration: 100
        onScrollProgressChanged: raiz.cambios++
    }
    Timer {
        interval: 1100; running: true
        onTriggered: {
            raiz.caso(m.isRunning && m.scrollProgress > 0, "un título largo se desliza");
            raiz.caso(raiz.cambios > 15 && raiz.cambios <= 40, "un paso por pixel, unos 30 por segundo (" + raiz.cambios + " en 1 s)");
            m.visible = false;
            raiz.caso(!m.isRunning, "escondido no trabaja");
            m.visible = true;
            raiz.caso(m.isRunning && m.scrollProgress === 0, "al volver empieza desde el principio");
            m.active = false;
            raiz.caso(!m.isRunning && m.scrollProgress === 0, "apagado se queda quieto");
            Qt.quit();
        }
    }
}
EOF
  n=0
  while read -r _ r t; do
    n=$((n + 1))
    [[ $r == ok ]] && bien "$t" || mal "$t"
  done < <(env -u WAYLAND_DISPLAY -u DISPLAY QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_FORCE_STDERR_LOGGING=1 timeout 30 "$QML" "$T/prueba.qml" 2>&1 | grep -o 'R .*')
  ((n == 5)) || mal "la prueba de QML no terminó"
else
  echo "  --  falta qml6: se salta"
fi

((fallos == 0)) && echo "Todo bien" || { echo "$fallos fallos"; exit 1; }

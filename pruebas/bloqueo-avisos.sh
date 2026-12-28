#!/usr/bin/env bash
# Con la pantalla bloqueada, los avisos se leen, se despliegan y se descartan, pero no aceptan ni abren nada,
# y los widgets del bloqueo (salvo la música) no reciben clics.
# Solo Qt (qmltestrunner, sin pantalla): el cuadro de avisos del bloqueo y las tarjetas son los reales, con
# los singletons de mentira de pruebas/bloqueo/.
#
#   pruebas/bloqueo-avisos.sh [carpeta de quickshell]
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
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-bloqueo-avisos.XXXXXX")"
trap 'rm -rf "$T"' EXIT

cp -R "$AQUI/pruebas/bloqueo/imports" "$T/"
mkdir -p "$T/q/lock/redactor/elements" "$T/q/pruebas"
cp "$AQUI"/pruebas/bloqueo/q/{Caching,Config,I18n,Scaler,Sounds,ThemeBackend}.qml "$T/q/"
cp -R "$QS/reusables" "$QS/notifications" "$T/q/"
rm "$T"/q/notifications/Notification{Manager,Center,Popups}.qml   # el de verdad es un servidor de D-Bus
cp "$QS/lock/redactor/elements/LockNotificationsElement.qml" "$T/q/lock/redactor/elements/"
find "$T/q/reusables" "$T/q/notifications" "$T/q/lock" -name '*.qml' -exec sed -i -E 's/^import Quickshell(\.|$)/import FalsoQs\1/' {} +
sed -i '/^    RetainableLock {/,/^    }/d' "$T/q/notifications/Notification.qml"   # es de Quickshell
sed -i 's/^QtObject {$/&\n    function faded(c) { return c; }\n    property color tenue: "#888888"/' "$T/q/ThemeBackend.qml"
# El desenfoque del fondo necesita Quickshell y shaders: aquí van vacíos.
cat >"$T/q/reusables/display/WallpaperBlur.qml" <<'Q'
import QtQuick
Item { property real radius; property bool standalone; property bool surfaceEnabled; property var screenOverride; property bool useSnapshot }
Q
cat >"$T/q/reusables/display/GlassFill.qml" <<'Q'
import QtQuick
Item { property real radius; property color tintColor; property real tintAmount; property real press; property real pulse; property real shadow; property real tintStrength; property real rim
  property real frost; property real saturation; property real thickness; property bool allowed; property bool forceClear; property bool active: false }
Q
# El de verdad declara ScriptModel, Process y compañía; aquí solo hace falta que las tarjetas carguen.
cat >"$T/q/AppMatcher.qml" <<'Q'
pragma Singleton
import QtQuick
QtObject { function icono(n) { return ""; } }
Q
cat >"$T/q/NotificationManager.qml" <<'Q'
pragma Singleton
import QtQuick
QtObject {
    property ListModel groupedHistory: ListModel {}
    property var liveNotifs: ({})
    function markAsRead(u) {}
    function markGroupRead(k) {}
    function dismissNotification(u) {}
    function dismissGroup(k) {}
    function clearNotifications() {}
}
Q
{
  for s in AppMatcher Caching Config I18n NotificationManager Scaler Sounds ThemeBackend; do
    echo "singleton $s 1.0 $s.qml"
  done
} >"$T/q/qmldir"

cat >"$T/q/pruebas/tst_avisos.qml" <<'Q'
import QtQuick
import QtTest
import "../"
import "../lock/redactor/elements"
import "../reusables"

Item {
    id: escena
    width: 420
    height: 500

    property var hecho: []

    // Como LockScreen: lo que las tarjetas miran para saber que están detrás del candado.
    QtObject {
        id: pantalla
        property var surface: ({ screen: null })
        property bool esBloqueo: true
        function s(v) { return v; }
    }

    Component { id: cuadro; LockNotificationsElement { anchors.fill: parent } }
    Component { id: panel; NotificationBox { anchors.fill: parent } }   // el del panel del sistema

    function buscar(nodo, prueba) {
        if (!nodo) return null;
        if (prueba(nodo)) return nodo;
        const hijos = nodo.children || [];
        for (let i = 0; i < hijos.length; i++) {
            const r = buscar(hijos[i], prueba);
            if (r) return r;
        }
        return nodo.contentItem ? buscar(nodo.contentItem, prueba) : null;
    }

    TestCase {
        name: "AvisosBloqueados"
        when: windowShown

        function initTestCase() {
            const accion = id => ({ identifier: id, text: id, invoke: () => { escena.hecho = escena.hecho.concat(id); } });
            NotificationManager.liveNotifs = ({ 1: {
                hints: {}, hasInlineReply: true, actions: [accion("default"), accion("aceptar")],
                sendInlineReply: t => {}, close: () => {}
            } });
            const cuerpo = "¿Apago la PC? Tienes veinte segundos para contestar antes de que pase algo.";
            const ahora = Date.now();
            NotificationManager.groupedHistory.append({
                groupKey: "a", displayName: "Prueba", count: 1,
                latestSummary: "Permitir", latestBody: cuerpo, latestTimestamp: ahora,
                itemsJson: JSON.stringify([{ uid: 1, appName: "Prueba", summary: "Permitir", body: cuerpo,
                    urgency: 2, read: true, image: "", timestamp: ahora,
                    actionsJson: JSON.stringify([{ id: "default", text: "Abrir" }, { id: "aceptar", text: "Aceptar" }]) }])
            });
        }

        function tarjeta(bloqueada) {
            failOnWarning(/ReferenceError:/);
            const c = createTemporaryObject(bloqueada ? cuadro : panel, escena);
            // Como en el bloqueo: el contexto llega con el cuadro ya creado (LockLayoutView, onLoaded).
            if (bloqueada) c.ctx = pantalla;
            let t = null;
            tryVerify(() => { t = escena.buscar(c, n => n.sePuedeContestar !== undefined && n.model !== undefined && n.model !== null); return t !== null; });
            wait(100);
            return t;
        }

        function test_bloqueado_no_hace_nada() {
            escena.hecho = [];
            const t = tarjeta(true);
            compare(t.botones.length, 0, "no enseña botones de acción");
            verify(!t.sePuedeContestar, "no se contesta sin contraseña");
            mouseClick(t, t.width / 2, 12);
            compare(escena.hecho.length, 0, "picar la tarjeta no invoca la acción principal");
            verify(t.expanded, "pero sí se despliega");
        }

        // Sin candado (el panel del sistema) todo sigue como antes.
        function test_sin_candado_si() {
            escena.hecho = [];
            const t = tarjeta(false);
            compare(t.botones.length, 1);
            mouseClick(t, t.width / 2, 12);
            compare(escena.hecho[0], "default");
        }
    }
}
Q

# Los widgets puestos en el bloqueo (abren páginas, notas o Ajustes) no reciben clics; la música sí.
mkdir -p "$T/q/lock/redactor/caras" "$T/q/widgets"
cp "$QS/lock/redactor/LockLayoutView.qml" "$T/q/lock/redactor/"
echo 'module widgets' >"$T/q/widgets/qmldir"
printf 'singleton LockElementRegistry 1.0 LockElementRegistry.qml\nsingleton LockLayoutStore 1.0 LockLayoutStore.qml\n' >"$T/q/lock/redactor/qmldir"
cat >"$T/q/lock/redactor/LockElementRegistry.qml" <<'Q'
pragma Singleton
import QtQuick
QtObject {
    function isScaled(t) { return false; }
    function isWidget(t) { return t.indexOf("widget:") === 0; }
    function widgetKey(t) { return t.substring(7); }
    function faceSource(t, v) { return Qt.resolvedUrl("caras/Cara.qml"); }
}
Q
cat >"$T/q/lock/redactor/LockLayoutStore.qml" <<'Q'
pragma Singleton
import QtQuick
QtObject {
    property var standardKeys: []
    property ListModel modelo: ListModel {
        ListElement { itype: "widget:github"; ix: 0; iy: 0; iw: 100; ih: 100 }
        ListElement { itype: "widget:music"; ix: 100; iy: 0; iw: 100; ih: 100 }
    }
    function modelFor(s) { return modelo; }
}
Q
cat >"$T/q/lock/redactor/caras/Cara.qml" <<'Q'
import QtQuick
MouseArea { onClicked: (m) => { const p = mapToItem(null, m.x, m.y); escena.hecho = escena.hecho.concat(p.x < 100 ? "github" : "musica"); } }
Q
cat >"$T/q/pruebas/tst_widgets.qml" <<'Q'
import QtQuick
import QtTest
import "../lock/redactor"

Item {
    id: escena
    width: 200
    height: 100
    property var hecho: []
    QtObject { id: pantalla; property bool esBloqueo: true }

    LockLayoutView { id: vista; anchors.fill: parent }

    TestCase {
        name: "WidgetsBloqueados"
        when: windowShown
        function picar() {
            escena.hecho = [];
            wait(100);
            mouseClick(escena, 50, 50);
            mouseClick(escena, 150, 50);
            return escena.hecho.join(",");
        }
        function test_solo_la_musica_con_candado() {
            vista.ctx = null;
            compare(picar(), "github,musica");
            vista.ctx = pantalla;
            compare(picar(), "musica");
        }
    }
}
Q

grep -q 'property bool esBloqueo: true' "$QS/lock/LockScreen.qml" || { echo "  MAL LockScreen no se declara esBloqueo"; exit 1; }
env -u WAYLAND_DISPLAY -u DISPLAY QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
  QML_DISABLE_DISK_CACHE=1 QT_FORCE_STDERR_LOGGING=1 HOME="$T" timeout 100 "$RUNNER" -import "$T/imports" -input "$T/q/pruebas" 2>&1 |
  grep -vE "^(Config: |QINFO|\*\*\*\*)"
exit "${PIPESTATUS[0]}"

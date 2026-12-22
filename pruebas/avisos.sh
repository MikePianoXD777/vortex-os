#!/usr/bin/env bash
# Avisos: prueba el gestor de verdad (NotificationManager.qml) con un servidor de avisos de mentira,
# sin quickshell ni ventanas: ráfagas, reemplazos, tope del historial y limpieza de textos.
set -euo pipefail
raiz="$(cd "$(dirname "$0")/.." && pwd)"
qs="$raiz/shell/src/quickshell/notifications"
corredor=/usr/lib/qt6/bin/qmltestrunner
[[ -x "$corredor" ]] || corredor="$(command -v qmltestrunner6 || true)"
[[ -x "$corredor" ]] || { echo "avisos: falta qmltestrunner, se salta"; exit 0; }

t="$(mktemp -d)"
trap 'rm -rf "$t"' EXIT
mkdir -p "$t/imp/Quickshell/Services/Notifications" "$t/prueba"

cat >"$t/imp/Quickshell/qmldir" <<'Q'
module Quickshell
singleton DesktopEntries 1.0 DesktopEntries.qml
Q
cat >"$t/imp/Quickshell/DesktopEntries.qml" <<'Q'
pragma Singleton
import QtQml
QtObject {
    function byId(id) { return null; }
    function heuristicLookup(n) { return null; }
}
Q
cat >"$t/imp/Quickshell/Services/Notifications/qmldir" <<'Q'
module Quickshell.Services.Notifications
NotificationServer 1.0 NotificationServer.qml
Q
cat >"$t/imp/Quickshell/Services/Notifications/NotificationServer.qml" <<'Q'
import QtQuick
Item {
    property bool bodySupported
    property bool actionsSupported
    property bool imageSupported
    objectName: "servidor"
    signal notification(var n)
}
Q

sed '/^pragma Singleton/d' "$qs/NotificationManager.qml" >"$t/prueba/Gestor.qml"
cp "$qs/Texto.js" "$t/prueba/"

cat >"$t/prueba/tst_avisos.qml" <<'Q'
import QtQuick
import QtTest
import "Texto.js" as Texto

Item {
    Gestor { id: g }

    Component {
        id: aviso
        QtObject {
            property string appName: "Chat"
            property string summary: ""
            property string body: ""
            property string appIcon: ""
            property string image: ""
            property string desktopEntry: ""
            property var actions: []
            property var hints: ({})
            property int urgency: 1
            property bool tracked: false
            signal closed()
            function dismiss() { closed(); }
        }
    }

    TestCase {
        name: "Avisos"

        function servidor() {
            for (let i = 0; i < g.children.length; i++)
                if (g.children[i].objectName === "servidor") return g.children[i];
            return null;
        }
        function mandar(props) {
            let n = aviso.createObject(this, props);
            servidor().notification(n);
            return n;
        }
        function init() {
            g.clearNotifications();
            g.isStartup = false;
        }

        function test_rafaga_no_pierde_mensajes() {
            mandar({ summary: "Ana", body: "uno" });
            mandar({ summary: "Luis", body: "dos" });
            mandar({ summary: "Luis", body: "tres" });
            compare(g.globalNotificationHistory.count, 3);
            mandar({ summary: "Luis", body: "tres" });
            compare(g.globalNotificationHistory.count, 3, "el repetido al instante no entra");
        }

        function test_reemplazo_actualiza() {
            let n = mandar({ summary: "Ana", body: "hola" });
            n.body = "hola, ¿estás?";
            wait(20);
            compare(g.globalNotificationHistory.get(0).body, "hola, ¿estás?");
            compare(g.activePopupsModel.get(0).body, "hola, ¿estás?");
            // Con la ventana ya ida, un mensaje nuevo vuelve a salir.
            g.activePopupsModel.clear();
            n.body = "oye";
            wait(20);
            compare(g.activePopupsModel.count, 1);
            compare(g.globalNotificationHistory.count, 1);
        }

        function test_avance_no_reaparece() {
            let n = mandar({ summary: "Descarga", body: "10 %", hints: { "value": 10 } });
            g.activePopupsModel.clear();
            n.body = "20 %";
            wait(20);
            compare(g.activePopupsModel.count, 0);
            compare(g.globalNotificationHistory.get(0).body, "20 %");
        }

        function test_cerrado_por_la_app_se_quita() {
            let n = mandar({ summary: "Llamada", body: "x" });
            n.closed();
            compare(g.globalNotificationHistory.count, 0);
            compare(g.activePopupsModel.count, 0);
        }

        function test_tope_conserva_urgentes() {
            mandar({ summary: "Batería", body: "crítica", urgency: 2 });
            for (let i = 0; i < 130; i++) mandar({ summary: "m" + i, body: "b" });
            compare(g.globalNotificationHistory.count, g.historyLimit);
            compare(g.globalNotificationHistory.get(g.historyLimit - 1).summary, "Batería");
        }

        function test_texto_enorme_se_recorta() {
            mandar({ summary: "s".repeat(5000), body: "b".repeat(200000) });
            verify(g.globalNotificationHistory.get(0).summary.length <= Texto.TOPE_TITULO + 1);
            verify(g.globalNotificationHistory.get(0).body.length <= Texto.TOPE_CUERPO + 1);
        }

        function test_marcas() {
            compare(Texto.formato("a < b y <3"), "a &lt; b y &lt;3");
            compare(Texto.formato("<b>Ana</b>\n&amp; Luis"), "<b>Ana</b><br>&amp; Luis");
            compare(Texto.formato('<img src="http://x/y.png" alt="foto"> <a href="http://x">liga</a>'), "foto liga");
            compare(Texto.plano("<i>uno</i>\ndos &amp; tres"), "uno dos & tres");
        }
    }
}
Q

env -u WAYLAND_DISPLAY -u DISPLAY QT_FORCE_STDERR_LOGGING=1 QT_QPA_PLATFORM=offscreen "$corredor" -import "$t/imp" -input "$t/prueba"

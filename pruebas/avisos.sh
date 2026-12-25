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
# Picarle a un aviso nunca escoge por ti su primer botón (podía ser «Apagar»): solo la acción «default» de la app.
if grep -rn 'actions\[0\]' "$(dirname "${BASH_SOURCE[0]}")/../shell/src/quickshell/notifications" --include=*.qml; then
  echo "  MAL un aviso ejecuta su primer botón al picarle"; exit 1
fi

mkdir -p "$t/imp/Quickshell/Services/Notifications" "$t/prueba"

printf 'singleton I18n 1.0 I18n.qml\n' >"$t/qmldir"
printf 'pragma Singleton\nimport QtQml\nQtObject { function t(clave, respaldo) { return clave; } }\n' >"$t/I18n.qml"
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
    property bool inlineReplySupported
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
    SignalSpy { id: resumen; target: g; signalName: "resumenPartida" }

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

        // Un aviso del clima rompía el agrupado: el centro de avisos se quedaba vacío hasta reiniciar
        function test_el_clima_no_vacia_el_centro() {
            mandar({ appName: "Weather", summary: "Lluvia fuerte", body: "en 20 minutos" });
            mandar({ summary: "Ana", body: "hola" });
            compare(g.groupedHistory.count, 2);
            compare(g.activePopupsModel.count, 2);
            compare(g.groupedHistory.get(1).displayName, "notifications.types.weather.title");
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

        // «Llegaron N avisos mientras jugabas»
        function test_resumen_de_la_partida() {
            resumen.clear();
            mandar({ summary: "antes", body: "de jugar" });
            g.jugando = true;
            mandar({ summary: "Ana", body: "uno" });
            mandar({ summary: "Luis", body: "dos" });
            mandar({ summary: "Batería", body: "urgente: sí se ve", urgency: 2 });
            g.jugando = true; // otro «on» a media partida no reinicia la cuenta
            let visto = mandar({ summary: "Eva", body: "lo abriste" });
            g.markAsRead(g.globalNotificationHistory.get(0).uid);
            mandar({ summary: "Sol", body: "se quitó" }).dismiss();
            g.jugando = false;
            compare(resumen.count, 1);
            compare(resumen.signalArguments[0][0], 2);
            compare(g.activePopupsModel.count, 2, "solo quedan el de antes y el urgente");
        }

        function test_sin_avisos_no_hay_resumen() {
            resumen.clear();
            g.jugando = true;
            g.jugando = false;
            g.jugando = true;
            mandar({ summary: "Ana", body: "uno" });
            g.sysPanelOpen = true; // abriste el centro: ya lo viste
            g.sysPanelOpen = false;
            g.jugando = false;
            compare(resumen.count, 0);
            mandar({ summary: "fuera de partida", body: "x" });
            g.jugando = true;
            g.jugando = false;
            compare(resumen.count, 0, "lo de antes no cuenta");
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

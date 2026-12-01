#!/usr/bin/env bash
# Prueba de Ajustes → Pantalla → Escritorio (shell/src/quickshell/guide/display/DisplayDesktopSection.qml), 4.8.
#
# Solo Qt (qmltestrunner, sin pantalla): no abre quickshell ni toca tu escritorio. El archivo QML es el real,
# copiado (sus imports de Quickshell cambian a uno de mentira); las piezas del shell (SettingsBlob, SettingsRow,
# ThemeBackend, I18n) van de mentira. El Process falso anota cada comando y contesta el JSON de
# «vortex-escritorio estilos». Comprueba: salen las 4 tarjetas en el orden de Mike (Vortex Shell, Mac,
# Windows 11, KDE Plasma) con su RAM y su crédito; la que está en uso dice «En uso» y no se puede elegir;
# tocar una pide confirmar y el botón llama a «vortex-escritorio cambiar <clave>»; sin Plasma, el botón
# ofrece instalarlo (abre una terminal). Con VORTEX_CAPTURA=archivo.png guarda cómo se ve.
#
#   pruebas/escritorio-ajustes.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SECCION="$AQUI/shell/src/quickshell/guide/display/DisplayDesktopSection.qml"
# El de Qt 6 primero: /usr/bin/qmltestrunner puede ser el de Qt 5 (qt5-declarative) y ese sale sin decir nada.
RUNNER="$( { [[ -x /usr/lib/qt6/bin/qmltestrunner ]] && echo /usr/lib/qt6/bin/qmltestrunner; } || command -v qmltestrunner6 || command -v qmltestrunner)"
if [[ ! -x "$RUNNER" ]]; then
  echo "  --  falta qmltestrunner (qt6-declarative): se salta"
  exit 0
fi
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-escritorio-ajustes.XXXXXX")"
trap 'rm -rf "$T"' EXIT

Q="$T/q"
mkdir -p "$Q/guide/display" "$Q/reusables/guide" "$T/imports/FalsoQs/Io"
sed -e 's/^import Quickshell$/import FalsoQs/' -e 's/^import Quickshell\.Io$/import FalsoQs.Io/' "$SECCION" >"$Q/guide/display/DisplayDesktopSection.qml"
grep -q '^import FalsoQs.Io$' "$Q/guide/display/DisplayDesktopSection.qml" || { echo "  MAL la sección ya no importa Quickshell.Io como antes"; exit 1; }

printf 'singleton I18n 1.0 I18n.qml\nsingleton ThemeBackend 1.0 ThemeBackend.qml\n' >"$Q/qmldir"
printf 'pragma Singleton\nimport QtQuick\nQtObject { function t(k, d) { return d || k; } }\n' >"$Q/I18n.qml"
cat >"$Q/ThemeBackend.qml" <<'EOF'
pragma Singleton
import QtQuick
QtObject {
    property color base: "#000000"; property color crust: "#000000"; property color mantle: "#000000"
    property color surface0: "#121212"; property color surface1: "#1c1c1c"; property color surface2: "#2a2a2a"
    property color text: "#ffffff"; property color subtext0: "#bdbdbd"; property color subtext1: "#e0e0e0"
    property color overlay1: "#7a7a7a"; property color mauve: "#ffffff"
    property real borderRadius: 12
    property string fontFamily: "Inter"
}
EOF
printf 'module reusables\n' >"$Q/reusables/qmldir"
printf 'SettingsBlob 1.0 SettingsBlob.qml\nSettingsRow 1.0 SettingsRow.qml\n' >"$Q/reusables/guide/qmldir"
cat >"$Q/reusables/guide/SettingsBlob.qml" <<'EOF'
import QtQuick
import QtQuick.Layouts
import "../../"
Rectangle {
    default property alias content: col.data
    color: Qt.alpha(ThemeBackend.surface0, 0.4)
    radius: 12
    implicitHeight: col.implicitHeight
    ColumnLayout { id: col; anchors.left: parent.left; anchors.right: parent.right; spacing: 0 }
}
EOF
cat >"$Q/reusables/guide/SettingsRow.qml" <<'EOF'
import QtQuick
import QtQuick.Layouts
import "../../"
Item {
    property var rootObj
    property string settingId
    property string icon
    property bool wrapText
    property string title
    property string description
    property string searchKeywords
    Layout.fillWidth: true
    implicitHeight: 64
    Text { x: 16; y: 12; text: parent.icon + "   " + parent.title; color: ThemeBackend.text; font.pixelSize: 15; font.weight: Font.DemiBold; font.family: "Inter" }
    Text { x: 16; y: 34; width: parent.width - 32; text: parent.description; color: ThemeBackend.subtext0; font.pixelSize: 11; elide: Text.ElideRight; font.family: "Inter" }
}
EOF

printf 'module FalsoQs\nsingleton Quickshell 1.0 Quickshell.qml\n' >"$T/imports/FalsoQs/qmldir"
cat >"$T/imports/FalsoQs/Quickshell.qml" <<'EOF'
pragma Singleton
import QtQuick
QtObject {
    property var lanzados: []
    function execDetached(c) { lanzados = lanzados.concat([c.join(" ")]); }
}
EOF
printf 'module FalsoQs.Io\nProcess 1.0 Process.qml\nStdioCollector 1.0 StdioCollector.qml\nsingleton Registro 1.0 Registro.qml\n' >"$T/imports/FalsoQs/Io/qmldir"
cat >"$T/imports/FalsoQs/Io/Registro.qml" <<'EOF'
pragma Singleton
import QtQuick
QtObject {
    property var comandos: []
    property string respuesta: ""
}
EOF
printf 'import QtQuick\nQtObject { property string text: ""; signal streamFinished() }\n' >"$T/imports/FalsoQs/Io/StdioCollector.qml"
cat >"$T/imports/FalsoQs/Io/Process.qml" <<'EOF'
import QtQuick
QtObject {
    id: p
    property var command: []
    property bool running: false
    property var stdout: null
    onRunningChanged: {
        if (!running) return;
        Registro.comandos = Registro.comandos.concat([p.command.join(" ")]);
        if (p.stdout) { p.stdout.text = Registro.respuesta; p.stdout.streamFinished(); }
        Qt.callLater(function() { p.running = false; });
    }
}
EOF

cat >"$T/tst_escritorio.qml" <<EOF
import QtQuick
import QtTest
import FalsoQs
import FalsoQs.Io
import "q/guide/display"

Rectangle {
    id: raiz
    width: 760; height: 560
    color: "#000000"
    property alias tab: tab
    Item {
        id: tab
        visible: true
        property var rootObj: QtObject { function s(v) { return v; } }
    }
    Loader { id: cargador; x: 20; y: 20; width: 720; active: false
        sourceComponent: DisplayDesktopSection { tab: raiz.tab } }

    function json(plasma, actual, gnome) {
        const e = [
            { clave: "vortex", nombre: "Vortex Shell", descripcion: "El de fábrica: mosaico, islas, Miku y todo lo de Vortexine's OS", credito: "Vortexine's OS: Hyprland y Vortex Shell sobre Serpantinum (Quickshell)", mb: 640 },
            { clave: "mac", nombre: "Mac", descripcion: "Barra de menú arriba, dock abajo y botones redondos, en blanco y negro puro", credito: "Diseño de macOS (Apple), a la manera de WhiteSur de vinceliuice · sobre KDE Plasma (comunidad KDE)", mb: 910 },
            { clave: "windows", nombre: "Windows 11", descripcion: "Íconos al centro, menú Inicio flotante y centro de acciones, con los colores de Vortex", credito: "Diseño de Windows 11 (Microsoft), a la manera de Win11OS de yeyushengfan258 y de Wubuntu · sobre KDE Plasma (comunidad KDE)", mb: 905 },
            { clave: "kde", nombre: "KDE Plasma", descripcion: "El Plasma oficial, con su panel de fábrica y los colores de Vortex", credito: "KDE Plasma, de la comunidad KDE (KDE e.V.)", mb: 1100 }
        ];
        // Mac y KDE van sobre Plasma; Windows 11, sobre GNOME (el escritorio de Zorin OS).
        for (const x of e) {
            const base = x.clave === "windows" ? "gnome" : (x.clave === "vortex" ? "" : "kde");
            const hay = base === "" || (base === "kde" ? plasma : !!gnome);
            x.disponible = hay;
            x.falta = hay ? null : base;
            x.falta_nombre = hay ? null : (base === "kde" ? "KDE Plasma" : "GNOME");
            x.actual = x.clave === actual; x.elegido = x.actual;
        }
        return JSON.stringify({ estilos: e, plasma: plasma, gnome: !!gnome, ahora_mb: 712 });
    }

    TestCase {
        name: "Escritorio"
        when: windowShown

        function buscar(item, texto) {
            if (item.text !== undefined && String(item.text).indexOf(texto) >= 0 && item.visible) return item;
            for (let i = 0; i < item.children.length; i++) {
                const r = buscar(item.children[i], texto);
                if (r) return r;
            }
            return null;
        }

        function test_1_tarjetas_ram_y_creditos() {
            Registro.respuesta = raiz.json(true, "vortex");
            cargador.active = true;
            tryVerify(function() { return cargador.item && cargador.item.estilos.length === 4; }, 3000);
            compare(Registro.comandos[0], "vortex-escritorio estilos");
            const s = cargador.item;
            compare(s.estilos.map(function(e) { return e.clave; }).join(","), "vortex,mac,windows,kde");
            verify(buscar(s, "En uso"), "la que se usa dice En uso");
            verify(buscar(s, "≈ 910 MB de RAM"), "sale la RAM de Mac");
            verify(buscar(s, "≈ 1.1 GB de RAM"), "más de 1 GB sale en GB");
            verify(buscar(s, "ahora 712 MB"), "en la que se usa, lo de ahora");
            verify(buscar(s, "WhiteSur de vinceliuice"), "crédito de Mac");
            verify(buscar(s, "Win11OS de yeyushengfan258"), "crédito de Windows 11");
            verify(buscar(s, "comunidad KDE (KDE e.V.)"), "crédito de KDE");
        }

        function test_2_cambiar_pide_confirmar() {
            const s = cargador.item;
            verify(!buscar(s, "Cambiar a Mac"), "sin tocar no hay botón");
            s.marcado = "mac";
            wait(50);
            const b = buscar(s, "Cambiar a Mac");
            verify(b, "al tocar Mac sale Cambiar a Mac");
            if (raiz.captura !== "") {
                const listo = { hecho: false };
                raiz.grabToImage(function(r) { r.saveToFile(raiz.captura); listo.hecho = true; });
                tryVerify(function() { return listo.hecho; }, 3000);
            }
            mouseClick(b.parent);
            tryVerify(function() { return Registro.comandos.some(function(c) { return c.indexOf("vortex-escritorio cambiar") >= 0 && c.endsWith(" mac"); }); }, 2000);
            compare(s.marcado, "");
        }

        function test_3_sin_plasma_ofrece_instalarlo() {
            Registro.respuesta = raiz.json(false, "vortex");
            cargador.item.refreshState();
            tryVerify(function() { return !cargador.item.plasma; }, 2000);
            cargador.item.marcado = "mac";
            wait(50);
            const b = buscar(cargador.item, "Instalar KDE Plasma");
            verify(b, "sin Plasma el botón ofrece instalarlo");
            mouseClick(b.parent);
            verify(Quickshell.lanzados.length === 1 && Quickshell.lanzados[0].indexOf("vortex escritorio instalar") >= 0
                   && /vortex kde$/.test(Quickshell.lanzados[0]), Quickshell.lanzados.join("|"));
        }

        function test_4_windows_sin_gnome_ofrece_gnome() {
            Quickshell.lanzados = [];
            Registro.respuesta = raiz.json(true, "vortex", false);
            cargador.item.refreshState();
            tryVerify(function() { return cargador.item.plasma; }, 2000);
            cargador.item.marcado = "windows";
            wait(50);
            const b = buscar(cargador.item, "Instalar GNOME");
            verify(b, "Windows 11 sin GNOME ofrece instalar GNOME");
            verify(!buscar(cargador.item, "Instalar GNOME (≈ 1 GB)"), "el ≈ 1 GB es solo de KDE Plasma");
            mouseClick(b.parent);
            verify(Quickshell.lanzados.length === 1 && /vortex gnome$/.test(Quickshell.lanzados[0]), Quickshell.lanzados.join("|"));
        }
    }
    property string captura: "${VORTEX_CAPTURA:-}"
}
EOF

salida="$(env -u WAYLAND_DISPLAY QT_QPA_PLATFORM=offscreen "$RUNNER" -import "$T/imports" -input "$T/tst_escritorio.qml" 2>&1)"
echo "$salida" | grep -E "^(PASS|FAIL|Totals)|QWARN|qml:" | grep -v "^PASS   : Escritorio::(initTestCase|cleanupTestCase)"
echo "$salida" | grep -q "^Totals: .* 0 failed" || { echo "$salida" | tail -20; exit 1; }
echo "Todo bien."

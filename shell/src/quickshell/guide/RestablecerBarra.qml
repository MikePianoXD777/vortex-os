import QtQuick
import Quickshell
import Quickshell.Io
import "../"
import "../reusables"
import "Restablecer.js" as Restablecer

// El botón «Restablecer esta página», abajo de cada página que tiene ajustes, con «Deshacer» un rato.
Item {
    id: barra
    required property var popup

    readonly property var pagina: {
        let m = popup.currentTabModel;
        if (m && popup.hasSubTabs) m = m.subtabs[popup.currentSubTab];
        return m || null;
    }
    readonly property var rutas: (pagina && pagina.ajustes) || []

    property var antes: null        // lo que había antes de restablecer, para «Deshacer»
    property var rutasHechas: []
    property string aviso: ""

    visible: rutas.length > 0
    height: visible ? popup.s(48) : 0

    function olvidar() { antes = null; aviso = ""; caduca.stop(); }
    onPaginaChanged: olvidar()

    function restablecer() {
        if (!Config.dataReady || !Config.leido || fabrica.running) return;
        fabrica.rutas = rutas;
        fabrica.running = true;
    }

    function deshacer() {
        if (antes === null) return;
        aplicar(Restablecer.calcular(Config.rawSettings, antes, rutasHechas), rutasHechas);
        olvidar();
    }

    function aplicar(nuevo, hechas) {
        Config.replaceSettings(nuevo);
        // El tema, además, se manda a las apps (como al escoger uno)
        if (hechas.indexOf("theme") !== -1) {
            let t = Config.getSetting("theme", {});
            AppTheming.requestColorSchemeSync();
            if (t.matugen === true) {
                if (Matugen.lastWallpaper) Matugen.generate(Matugen.lastWallpaper, t.mode, t.schemeType);
            } else if (t.colors) {
                ThemeBackend.applyColorObject(t.colors);
                Matugen.generateFromStatic(t.colors, t.mode);
            }
        }
        popup.reloadTab(popup.currentSlot);
    }

    Process {
        id: fabrica
        property var rutas: []
        command: ["bash", Caching.qsDir + "/guide/fabrica.sh"]
        stdout: StdioCollector { id: salida }
        onExited: exitCode => {
            let de = null;
            try { de = exitCode === 0 ? JSON.parse(salida.text) : null; } catch (e) {}
            barra.olvidar();
            if (!de) {
                barra.aviso = I18n.t("guide.reset.failed", "The factory settings couldn't be read");
            } else {
                let actual = JSON.parse(JSON.stringify(Config.rawSettings || {}));
                let nuevo = Restablecer.calcular(actual, de, rutas);
                if (Restablecer.igual(actual, nuevo)) {
                    barra.aviso = I18n.t("guide.reset.already", "Already as it came");
                } else {
                    barra.antes = actual;
                    barra.rutasHechas = rutas;
                    barra.aviso = I18n.t("guide.reset.done", "Page reset");
                    barra.aplicar(nuevo, rutas);
                }
            }
            caduca.restart();
        }
    }

    Timer {
        id: caduca
        interval: 15000
        onTriggered: barra.olvidar()
    }

    Row {
        anchors.right: I18n.rtl ? undefined : parent.right
        anchors.left: I18n.rtl ? parent.left : undefined
        anchors.verticalCenter: parent.verticalCenter
        anchors.margins: popup.s(12)
        layoutDirection: I18n.layoutDirection
        spacing: popup.s(10)

        Text {
            anchors.verticalCenter: parent.verticalCenter
            visible: barra.aviso !== ""
            text: barra.aviso
            font.family: ThemeBackend.fontFamily
            font.pixelSize: barra.popup.s(12)
            color: ThemeBackend.subtext0
        }

        ClickButton {
            height: barra.popup.s(32)
            buttonText: barra.antes !== null ? I18n.t("guide.reset.undo", "Undo") : I18n.t("guide.reset.button", "Reset this page")
            buttonIcon: barra.antes !== null ? "󰕌" : "󰦛"
            accentColor: barra.antes !== null ? ThemeBackend.mauve : ThemeBackend.surface0
            textColor: barra.antes !== null ? ThemeBackend.crust : ThemeBackend.text
            cornerRadius: ThemeBackend.borderRadius
            horizontalPadding: barra.popup.s(14)
            iconFontSize: barra.popup.s(15)
            textFontSize: barra.popup.s(12)
            onClicked: barra.antes !== null ? barra.deshacer() : barra.restablecer()
        }
    }
}

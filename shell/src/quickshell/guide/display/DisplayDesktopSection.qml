import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import "../../"
import "../../reusables"
import "../../reusables/guide"

// Vortex 4.8: el escritorio (Mike, 30/11/2026). Vortex Shell (el de fábrica) o uno de los tres estilos con la
// estética de Vortex: Mac (vidrio, liquid glass) y KDE Plasma sobre el Plasma de verdad, y Windows 11 sobre
// GNOME con el escritorio de Zorin OS.
// Cada tarjeta dice cuánta RAM usa (medida recién entrado, sin apps) y de quién es el diseño. Al cambiar,
// «vortex-escritorio cambiar X» guarda y cierra tus apps, entra al otro escritorio sin pedir la contraseña y
// las vuelve a abrir. Los datos salen de «vortex-escritorio estilos» (JSON).
SettingsBlob {
    id: section
    required property var tab
    readonly property var rootObj: tab.rootObj
    function s(v) { return section.rootObj.s(v); }

    property var estilos: []
    property bool plasma: false
    property int ahoraMb: 0
    // La tarjeta que se tocó (pide confirmar antes de cambiar: se cierran las apps).
    property string marcado: ""
    readonly property bool busy: cambiarProc.running

    function refreshState() {
        stateProc.running = false;
        stateProc.running = true;
    }

    function cambiar(clave) {
        if (cambiarProc.running) return;
        section.marcado = "";
        // En su propia sesión: el escritorio se cierra a media orden y no debe cortarla.
        cambiarProc.command = ["bash", "-c", "setsid -w vortex-escritorio cambiar \"$1\" </dev/null >/dev/null 2>&1", "vortex", clave];
        cambiarProc.running = true;
    }

    // Instala el escritorio que le falta al estilo («kde» o «gnome», de «vortex-escritorio estilos»).
    function instalar(clave, nombre) {
        Quickshell.execDetached(["kitty", "--title", "Instalar " + nombre, "-e", "bash", "-c",
            "vortex escritorio instalar \"$1\"; echo; read -rp 'Pica Enter para cerrar…'", "vortex", clave]);
    }

    function textoMb(mb) {
        if (!mb || mb <= 0) return I18n.t("guide.display.desktop.unmeasured", "RAM sin medir");
        if (mb >= 1024) return "≈ " + (mb / 1024).toFixed(1) + " GB " + I18n.t("guide.display.desktop.ram", "de RAM");
        return "≈ " + mb + " MB " + I18n.t("guide.display.desktop.ram", "de RAM");
    }

    Process {
        id: stateProc
        command: ["vortex-escritorio", "estilos"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const d = JSON.parse(text);
                    section.estilos = d.estilos || [];
                    section.plasma = !!d.plasma;
                    section.ahoraMb = d.ahora_mb || 0;
                } catch (e) {
                    section.estilos = [];
                }
            }
        }
    }

    Process {
        id: cambiarProc
        onRunningChanged: {
            if (!running) section.refreshState();
        }
    }

    Component.onCompleted: section.refreshState()

    Connections {
        target: section.tab
        function onVisibleChanged() {
            if (section.tab.visible) section.refreshState();
            else section.marcado = "";
        }
    }

    SettingsRow {
        rootObj: section.tab.rootObj
        settingId: "desktop_style"
        icon: "󰍹"
        wrapText: true
        title: I18n.t("guide.display.desktop.title", "Escritorio")
        description: section.busy ? I18n.t("guide.display.desktop.working", "Guardando tus apps y cambiando de escritorio…")
                                  : I18n.t("guide.display.desktop.desc", "Vortex Shell, Mac, Windows 11 o KDE Plasma. Al cambiar, tus apps se guardan y se vuelven a abrir solas, sin volver a poner tu contraseña")
        searchKeywords: "escritorio desktop estilo kde plasma windows 11 mac macos vortex shell cambiar entorno ram consumo"
    }

    GridLayout {
        Layout.fillWidth: true
        Layout.leftMargin: section.s(14)
        Layout.rightMargin: section.s(14)
        Layout.bottomMargin: section.s(14)
        columns: width > section.s(620) ? 4 : 2
        columnSpacing: section.s(10)
        rowSpacing: section.s(10)
        visible: section.estilos.length > 0

        Repeater {
            model: section.estilos

            Rectangle {
                id: tarjeta
                required property var modelData
                readonly property bool enUso: modelData.actual
                readonly property bool marcada: section.marcado === modelData.clave
                readonly property bool puede: modelData.disponible
                Layout.fillWidth: true
                Layout.preferredWidth: section.s(150)
                Layout.alignment: Qt.AlignTop
                implicitHeight: col.implicitHeight + section.s(20)
                radius: ThemeBackend.borderRadius
                color: zona.containsMouse && !tarjeta.enUso ? ThemeBackend.surface1 : ThemeBackend.surface0
                border.width: tarjeta.enUso || tarjeta.marcada || tarjeta.activeFocus ? section.s(2) : 1
                border.color: tarjeta.enUso || tarjeta.marcada || tarjeta.activeFocus ? ThemeBackend.text : ThemeBackend.surface2
                Behavior on color { ColorAnimation { duration: 140 } }
                Behavior on border.color { ColorAnimation { duration: 140 } }

                // Con el teclado: Enter (o espacio) la marca y el segundo Enter hace lo del botón.
                function actuar() {
                    if (tarjeta.puede) section.cambiar(tarjeta.modelData.clave);
                    else if (tarjeta.modelData.falta) {
                        section.marcado = "";
                        section.instalar(tarjeta.modelData.falta, tarjeta.modelData.falta_nombre);
                    }
                }
                activeFocusOnTab: !tarjeta.enUso && !section.busy
                Keys.onPressed: (event) => {
                    if (event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter && event.key !== Qt.Key_Space) return;
                    event.accepted = true;
                    if (event.isAutoRepeat || tarjeta.enUso || section.busy) return;
                    if (tarjeta.marcada) tarjeta.actuar();
                    else section.marcado = tarjeta.modelData.clave;
                }

                MouseArea {
                    id: zona
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: tarjeta.enUso ? Qt.ArrowCursor : Qt.PointingHandCursor
                    enabled: !section.busy
                    onClicked: {
                        if (tarjeta.enUso) return;
                        section.marcado = tarjeta.marcada ? "" : tarjeta.modelData.clave;
                    }
                }

                ColumnLayout {
                    id: col
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: section.s(10)
                    spacing: section.s(6)

                    MiniEscritorio {
                        Layout.fillWidth: true
                        Layout.preferredHeight: width * 9 / 16
                        clave: tarjeta.modelData.clave
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: section.s(6)
                        Text {
                            Layout.fillWidth: true
                            text: tarjeta.modelData.nombre
                            color: ThemeBackend.text
                            font.family: ThemeBackend.fontFamily
                            font.pixelSize: section.s(13)
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                        }
                        Rectangle {
                            visible: tarjeta.enUso
                            implicitWidth: etiqueta.implicitWidth + section.s(12)
                            implicitHeight: section.s(18)
                            radius: height / 2
                            color: ThemeBackend.text
                            Text {
                                id: etiqueta
                                anchors.centerIn: parent
                                text: I18n.t("guide.display.desktop.in_use", "En uso")
                                color: ThemeBackend.base
                                font.family: ThemeBackend.fontFamily
                                font.pixelSize: section.s(10)
                                font.weight: Font.DemiBold
                            }
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: tarjeta.modelData.descripcion
                        color: ThemeBackend.subtext0
                        font.family: ThemeBackend.fontFamily
                        font.pixelSize: section.s(11)
                        wrapMode: Text.WordWrap
                    }

                    // Cuánto consume: lo medido recién entrado y, en el que usas, lo de ahora.
                    Text {
                        Layout.fillWidth: true
                        text: "󰍛  " + section.textoMb(tarjeta.modelData.mb)
                              + (tarjeta.enUso && section.ahoraMb > 0 ? "  ·  " + I18n.t("guide.display.desktop.now", "ahora") + " " + section.ahoraMb + " MB" : "")
                        color: ThemeBackend.text
                        font.family: ThemeBackend.fontFamily
                        font.pixelSize: section.s(11)
                        font.weight: Font.Medium
                        wrapMode: Text.WordWrap
                    }

                    // El crédito de cada diseño.
                    Text {
                        Layout.fillWidth: true
                        text: tarjeta.modelData.credito
                        color: ThemeBackend.overlay1
                        font.family: ThemeBackend.fontFamily
                        font.pixelSize: section.s(9.5)
                        wrapMode: Text.WordWrap
                    }

                    // Confirmar (o instalar su escritorio si falta: KDE Plasma o GNOME).
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.topMargin: section.s(2)
                        visible: tarjeta.marcada
                        implicitHeight: section.s(30)
                        radius: ThemeBackend.borderRadius
                        color: botonZona.containsMouse ? ThemeBackend.subtext1 : ThemeBackend.text
                        Text {
                            anchors.centerIn: parent
                            text: tarjeta.puede
                                  ? I18n.t("guide.display.desktop.switch", "Cambiar a") + " " + tarjeta.modelData.nombre
                                  : I18n.t("guide.display.desktop.install", "Instalar") + " " + (tarjeta.modelData.falta_nombre || "")
                                    + (tarjeta.modelData.falta === "kde" ? " (≈ 1 GB)" : "")
                            color: ThemeBackend.base
                            font.family: ThemeBackend.fontFamily
                            font.pixelSize: section.s(11)
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            id: botonZona
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: tarjeta.actuar()
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        visible: tarjeta.marcada && tarjeta.puede
                        text: I18n.t("guide.display.desktop.confirm_note", "Se cierran tus apps (si algo no está guardado, no se cambia) y vuelven a abrirse en el otro escritorio.")
                        color: ThemeBackend.subtext0
                        font.family: ThemeBackend.fontFamily
                        font.pixelSize: section.s(9.5)
                        wrapMode: Text.WordWrap
                    }
                }
            }
        }
    }

    // Un dibujito de cada escritorio, con los mismos colores que tiene de verdad.
    component MiniEscritorio: Rectangle {
        id: mini
        property string clave: "vortex"
        readonly property real u: width / 160
        radius: 6 * u
        color: "#000000"
        clip: true
        border.width: 1
        border.color: ThemeBackend.surface2

        // Vortex Shell: islas arriba y ventanas en mosaico.
        Item {
            anchors.fill: parent
            visible: mini.clave === "vortex"
            Row {
                x: 6 * mini.u; y: 5 * mini.u; spacing: 3 * mini.u
                Repeater { model: [14, 30, 14]; Rectangle { width: modelData * mini.u; height: 7 * mini.u; radius: height / 2; color: "#1c1c1c" } }
            }
            Rectangle { x: 108 * mini.u; y: 5 * mini.u; width: 46 * mini.u; height: 7 * mini.u; radius: height / 2; color: "#1c1c1c" }
            Rectangle { x: 6 * mini.u; y: 17 * mini.u; width: 72 * mini.u; height: 67 * mini.u; radius: 3 * mini.u; color: "#121212"; border.color: "#ffffff"; border.width: 1 }
            Rectangle { x: 82 * mini.u; y: 17 * mini.u; width: 72 * mini.u; height: 31 * mini.u; radius: 3 * mini.u; color: "#121212"; border.color: "#2a2a2a"; border.width: 1 }
            Rectangle { x: 82 * mini.u; y: 52 * mini.u; width: 72 * mini.u; height: 32 * mini.u; radius: 3 * mini.u; color: "#121212"; border.color: "#2a2a2a"; border.width: 1 }
        }
        // Mac: su fondo de bosque con niebla, barra de menú y dock de vidrio, ventana blanca con botones redondos.
        Item {
            anchors.fill: parent
            visible: mini.clave === "mac"
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#c9cfd3" }
                    GradientStop { position: 0.45; color: "#e6e8ea" }
                    GradientStop { position: 0.62; color: "#2f4a36" }
                    GradientStop { position: 0.8; color: "#d5d9dc" }
                    GradientStop { position: 1.0; color: "#1e3326" }
                }
            }
            Image {
                anchors.fill: parent
                source: "file:///usr/share/vortex/escritorios/fondo-mac.jpg"
                sourceSize.width: 320
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
            Rectangle { width: parent.width; height: 6 * mini.u; color: Qt.rgba(1, 1, 1, 0.55) }
            Rectangle { x: 4 * mini.u; y: 1.5 * mini.u; width: 18 * mini.u; height: 3 * mini.u; radius: 1; color: "#000000" }
            Rectangle { x: 134 * mini.u; y: 1.5 * mini.u; width: 22 * mini.u; height: 3 * mini.u; radius: 1; color: "#000000" }
            Rectangle {
                x: 30 * mini.u; y: 14 * mini.u; width: 100 * mini.u; height: 50 * mini.u; radius: 4 * mini.u; color: "#ffffff"
                Row {
                    x: 4 * mini.u; y: 3 * mini.u; spacing: 2 * mini.u
                    Repeater { model: 3; Rectangle { width: 4 * mini.u; height: width; radius: width / 2; color: "#000000" } }
                }
            }
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                y: 73 * mini.u; width: 96 * mini.u; height: 13 * mini.u; radius: 5 * mini.u
                color: Qt.rgba(1, 1, 1, 0.5); border.color: Qt.rgba(1, 1, 1, 0.7); border.width: 1
                Row {
                    anchors.centerIn: parent; spacing: 2 * mini.u
                    Repeater {
                        model: ["#4aa3ff", "#9b8cff", "#ff9f0a", "#30d158", "#ff375f", "#64d2ff", "#bf5af2", "#ffd60a", "#8e8e93"]
                        Rectangle { width: 7.5 * mini.u; height: width; radius: 2 * mini.u; color: modelData }
                    }
                }
            }
        }
        // Windows 11: barra abajo con los íconos al centro y el menú Inicio flotante.
        Item {
            anchors.fill: parent
            visible: mini.clave === "windows"
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                y: 18 * mini.u; width: 66 * mini.u; height: 58 * mini.u; radius: 4 * mini.u; color: "#121212"; border.color: "#2a2a2a"; border.width: 1
                Rectangle { x: 5 * mini.u; y: 5 * mini.u; width: 56 * mini.u; height: 6 * mini.u; radius: height / 2; color: "#1c1c1c" }
                Grid {
                    x: 7 * mini.u; y: 16 * mini.u; columns: 6; spacing: 3 * mini.u
                    Repeater { model: 12; Rectangle { width: 6 * mini.u; height: width; radius: 1.5 * mini.u; color: "#2a2a2a" } }
                }
            }
            Rectangle {
                y: parent.height - height; width: parent.width; height: 10 * mini.u; color: "#121212"
                Row {
                    anchors.centerIn: parent; spacing: 3 * mini.u
                    Repeater {
                        model: 6
                        Rectangle { width: 6 * mini.u; height: width; radius: 1.5 * mini.u; color: index === 0 ? "#ffffff" : (index === 2 ? "#e0e0e0" : "#5c5c5c") }
                    }
                }
                Rectangle { anchors.right: parent.right; anchors.rightMargin: 4 * mini.u; anchors.verticalCenter: parent.verticalCenter; width: 14 * mini.u; height: 4 * mini.u; radius: 1; color: "#bdbdbd" }
            }
        }
        // KDE Plasma: panel flotante abajo (menú, tareas, bandeja y reloj) y ventanas con barra de título.
        Item {
            anchors.fill: parent
            visible: mini.clave === "kde"
            Rectangle {
                x: 14 * mini.u; y: 12 * mini.u; width: 84 * mini.u; height: 52 * mini.u; radius: 3 * mini.u; color: "#121212"; border.color: "#2a2a2a"; border.width: 1
                Rectangle { width: parent.width; height: 7 * mini.u; radius: 3 * mini.u; color: "#1c1c1c" }
            }
            Rectangle {
                x: 62 * mini.u; y: 24 * mini.u; width: 84 * mini.u; height: 48 * mini.u; radius: 3 * mini.u; color: "#121212"; border.color: "#7a7a7a"; border.width: 1
                Rectangle { width: parent.width; height: 7 * mini.u; radius: 3 * mini.u; color: "#2a2a2a" }
                Row {
                    anchors.right: parent.right; anchors.rightMargin: 3 * mini.u; y: 2 * mini.u; spacing: 2 * mini.u
                    Repeater { model: 3; Rectangle { width: 3 * mini.u; height: width; radius: width / 2; color: "#ffffff" } }
                }
            }
            Rectangle {
                x: 4 * mini.u; y: parent.height - height - 3 * mini.u; width: parent.width - 8 * mini.u; height: 10 * mini.u; radius: 3 * mini.u; color: "#121212"; border.color: "#2a2a2a"; border.width: 1
                Rectangle { x: 3 * mini.u; anchors.verticalCenter: parent.verticalCenter; width: 6 * mini.u; height: width; radius: width / 2; color: "#ffffff" }
                Row {
                    x: 13 * mini.u; anchors.verticalCenter: parent.verticalCenter; spacing: 2 * mini.u
                    Repeater { model: 3; Rectangle { width: 7 * mini.u; height: 6 * mini.u; radius: 1.5 * mini.u; color: index === 1 ? "#ffffff" : "#5c5c5c" } }
                }
                Rectangle { anchors.right: parent.right; anchors.rightMargin: 4 * mini.u; anchors.verticalCenter: parent.verticalCenter; width: 14 * mini.u; height: 4 * mini.u; radius: 1; color: "#bdbdbd" }
            }
        }
    }
}

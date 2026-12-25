import QtQuick
import "../"

// Un escritorio de la tira: su dibujo en chico, con cada ventana en su lugar, y su nombre abajo.
Item {
    id: raiz

    required property var modelData
    required property int index
    required property var panel
    readonly property var lugar: panel.tarjetaEscritorio(index)
    readonly property bool actual: modelData.actual === true

    x: lugar.x
    y: lugar.y
    width: lugar.w
    height: lugar.h

    Rectangle {
        anchors.fill: parent
        radius: raiz.panel.s(12)
        color: zona.containsMouse ? ThemeBackend.surface1 : ThemeBackend.surface0
        border.width: 1
        border.color: raiz.actual ? ThemeBackend.overlay1 : ThemeBackend.surface2
        Behavior on color { ColorAnimation { duration: 120 } }
        clip: true

        Text {
            anchors.centerIn: parent
            visible: raiz.modelData.nuevo === true
            text: "󰐕"
            font.family: ThemeBackend.iconFont
            font.pixelSize: raiz.panel.s(22)
            color: zona.containsMouse ? ThemeBackend.text : ThemeBackend.tenue
        }

        Repeater {
            model: raiz.panel.ventanasDe(raiz.modelData.id)
            Rectangle {
                id: chica
                required property var modelData
                readonly property var imagen: raiz.panel.miniaturaDe(modelData.id)
                readonly property bool hay: imagen !== null && imagen.hay
                x: modelData.x
                y: modelData.y
                width: Math.max(2, modelData.w)
                height: Math.max(2, modelData.h)
                radius: Math.min(raiz.panel.s(5), width / 4, height / 4)
                color: ThemeBackend.surface2
                border.width: 1
                border.color: ThemeBackend.crust
                VistaRecorte {
                    anchors.fill: parent
                    de: chica.imagen
                    radio: chica.radius
                }
                VistaIcono {
                    anchors.centerIn: parent
                    visible: !chica.hay
                    width: Math.min(raiz.panel.s(24), parent.width * 0.6, parent.height * 0.6)
                    height: width
                    source: parent.modelData.icono
                }
            }
        }
    }

    // El de ahora, como en la barra: una pastilla llena.
    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.bottom
        anchors.topMargin: raiz.panel.s(6)
        width: Math.max(raiz.panel.s(30), nombre.implicitWidth + raiz.panel.s(16))
        height: raiz.panel.s(18)
        radius: height / 2
        color: raiz.actual ? ThemeBackend.mauve : "transparent"
        Text {
            id: nombre
            anchors.centerIn: parent
            text: raiz.modelData.nombre
            textFormat: Text.PlainText
            font.family: ThemeBackend.fontFamily
            font.pixelSize: raiz.panel.s(11)
            font.weight: raiz.actual ? Font.Bold : Font.Medium
            color: raiz.actual ? ThemeBackend.crust : ThemeBackend.subtext0
        }
    }

    MouseArea {
        id: zona
        anchors.fill: parent
        anchors.bottomMargin: -raiz.panel.s(26)
        hoverEnabled: true
        enabled: raiz.panel.abierta
        cursorShape: Qt.PointingHandCursor
        onClicked: raiz.panel.irEscritorio(raiz.modelData.id)
    }
}

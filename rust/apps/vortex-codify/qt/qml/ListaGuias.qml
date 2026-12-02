// La lista de guías para aprender Vex, en orden, con una palomita en las que ya hiciste.
import QtQuick
import QtQuick.Controls.Basic

Rectangle {
    id: raiz
    property var guias: []
    property var hechas: []
    property string actual: ""
    signal abrir(string id)
    color: Tema.panel

    Column {
        id: cabeza
        x: 16
        y: 16
        width: parent.width - 32
        spacing: 6
        Text { text: "APRENDE VEX"; color: Tema.suave; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 0.8 }
        Text {
            text: raiz.hechas.length + " de " + raiz.guias.length + " guías hechas"
            color: Tema.texto
            font.pixelSize: 14
            font.weight: Font.DemiBold
        }
        Rectangle {
            width: parent.width
            height: 5
            radius: 3
            color: Tema.tarjeta
            Rectangle {
                width: raiz.guias.length ? parent.width * raiz.hechas.length / raiz.guias.length : 0
                height: parent.height
                radius: 3
                color: Tema.resalte
                Behavior on width { NumberAnimation { duration: 300; easing.type: Easing.OutCubic } }
            }
        }
    }
    ListView {
        anchors.top: cabeza.bottom
        anchors.topMargin: 14
        anchors.bottom: parent.bottom
        x: 10
        width: parent.width - 20
        clip: true
        spacing: 4
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: BarraScroll {}
        model: raiz.guias
        delegate: Rectangle {
            id: fila
            required property var modelData
            required property int index
            readonly property bool hecha: raiz.hechas.indexOf(modelData.id) >= 0
            readonly property bool abierta: raiz.actual === modelData.id
            width: ListView.view.width
            height: 54
            radius: 9
            color: abierta ? Tema.tarjetaHover : (zona.containsMouse ? Tema.tarjeta : "transparent")
            Behavior on color { ColorAnimation { duration: Tema.duracion } }
            Rectangle {
                x: 10
                anchors.verticalCenter: parent.verticalCenter
                width: 26
                height: 26
                radius: 13
                color: fila.hecha ? Tema.resalte : "transparent"
                border.color: fila.hecha ? Tema.resalte : Tema.bordeFuerte
                Text {
                    anchors.centerIn: parent
                    text: fila.hecha ? "✓" : String(fila.index + 1)
                    color: fila.hecha ? Tema.sobreResalte : Tema.suave
                    font.pixelSize: 12
                    font.weight: Font.Bold
                }
            }
            Column {
                x: 46
                width: parent.width - 54
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                Text { width: parent.width; text: fila.modelData.titulo; color: Tema.texto; font.pixelSize: 13; font.weight: Font.DemiBold; elide: Text.ElideRight }
                Text { width: parent.width; text: fila.modelData.resumen; color: Tema.tenue; font.pixelSize: 11; elide: Text.ElideRight }
            }
            MouseArea {
                id: zona
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: raiz.abrir(fila.modelData.id)
            }
        }
    }
}

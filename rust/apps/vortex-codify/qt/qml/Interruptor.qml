// Un interruptor de encendido/apagado con su texto.
import QtQuick

Item {
    id: raiz
    property string texto: ""
    property string detalle: ""
    property bool encendido: false
    signal cambiado(bool encendido)

    width: parent ? parent.width : 300
    height: Math.max(36, col.implicitHeight + 8)

    Column {
        id: col
        anchors.left: parent.left
        anchors.right: palanca.left
        anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        spacing: 2
        Text { width: parent.width; text: raiz.texto; color: Tema.texto; font.pixelSize: 13; wrapMode: Text.WordWrap }
        Text { width: parent.width; visible: text !== ""; text: raiz.detalle; color: Tema.tenue; font.pixelSize: 11; wrapMode: Text.WordWrap }
    }
    Rectangle {
        id: palanca
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: 38
        height: 22
        radius: 11
        color: raiz.encendido ? Tema.resalte : Tema.tarjetaHover
        border.color: raiz.encendido ? Tema.resalte : Tema.bordeFuerte
        Behavior on color { ColorAnimation { duration: Tema.duracion } }
        Rectangle {
            width: 16
            height: 16
            radius: 8
            y: 3
            x: raiz.encendido ? parent.width - width - 3 : 3
            color: raiz.encendido ? Tema.sobreResalte : Tema.suave
            Behavior on x { NumberAnimation { duration: Tema.duracion; easing.type: Easing.OutCubic } }
        }
    }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            raiz.encendido = !raiz.encendido
            raiz.cambiado(raiz.encendido)
        }
    }
}

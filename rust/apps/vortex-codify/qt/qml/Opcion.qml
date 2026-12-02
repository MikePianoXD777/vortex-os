// Una opción de MenuCodify.qml.
import QtQuick

Rectangle {
    id: raiz
    property string texto: ""
    property string icono: ""
    property string atajo: ""
    property bool peligro: false
    /// El MenuCodify que la contiene (para cerrarlo al elegir).
    property var menu: null
    signal clic()
    width: parent ? parent.width : 200
    height: 30
    radius: 6
    color: area.containsMouse ? Tema.tarjetaHover : "transparent"
    Icono {
        id: ico
        x: 9
        anchors.verticalCenter: parent.verticalCenter
        nombre: raiz.icono
        visible: raiz.icono !== ""
        width: 15
        height: 15
        color: raiz.peligro ? Tema.peligro : Tema.suave
    }
    Text {
        x: 32
        anchors.verticalCenter: parent.verticalCenter
        text: raiz.texto
        color: raiz.peligro ? Tema.peligro : Tema.texto
        font.pixelSize: 13
    }
    Text {
        anchors.right: parent.right
        anchors.rightMargin: 10
        anchors.verticalCenter: parent.verticalCenter
        text: raiz.atajo
        color: Tema.tenue
        font.pixelSize: 11
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            if (raiz.menu)
                raiz.menu.close()
            raiz.clic()
        }
    }
}

// Botón de texto. `primario` = blanco con letras negras (el resalte de la 4.0); si no, gris oscuro.
import QtQuick

Rectangle {
    id: raiz
    property string texto: ""
    property string icono: ""
    property bool primario: false
    property bool peligro: false
    property bool chico: false
    property bool habilitado: true
    signal clic()

    implicitHeight: chico ? 28 : 34
    implicitWidth: fila.implicitWidth + (chico ? 20 : 28)
    radius: chico ? Tema.radioChico : 8
    opacity: habilitado ? 1 : 0.4
    color: primario ? (area.pressed ? "#d4d4d4" : area.containsMouse ? "#ececec" : Tema.resalte)
                    : (area.pressed ? "#262626" : area.containsMouse ? Tema.tarjetaHover : Tema.tarjeta)
    border.width: primario ? 0 : 1
    border.color: peligro ? Tema.peligro : Tema.borde
    Behavior on color { ColorAnimation { duration: Tema.duracion } }

    Row {
        id: fila
        anchors.centerIn: parent
        spacing: 7
        Icono {
            visible: raiz.icono !== ""
            nombre: raiz.icono
            width: raiz.chico ? 14 : 16
            height: width
            anchors.verticalCenter: parent.verticalCenter
            color: raiz.primario ? Tema.sobreResalte : (raiz.peligro ? Tema.peligro : Tema.texto)
        }
        Text {
            text: raiz.texto
            visible: text !== ""
            anchors.verticalCenter: parent.verticalCenter
            font.pixelSize: raiz.chico ? 12 : 13
            font.weight: Font.DemiBold
            color: raiz.primario ? Tema.sobreResalte : (raiz.peligro ? Tema.peligro : Tema.texto)
        }
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: raiz.habilitado ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: if (raiz.habilitado) raiz.clic()
    }
}

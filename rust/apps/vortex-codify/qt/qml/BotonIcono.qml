// Botón cuadrado con un ícono y su globito de ayuda.
import QtQuick
import QtQuick.Controls.Basic

Rectangle {
    id: raiz
    property string icono: ""
    property string ayuda: ""
    property bool activo: false
    property int tam: 30
    property color colorIcono: activo ? Tema.texto : (area.containsMouse ? Tema.texto : Tema.suave)
    signal clic()

    width: tam
    height: tam
    radius: Tema.radioChico
    color: activo ? Tema.tarjetaHover : (area.pressed ? "#222" : area.containsMouse ? Tema.tarjeta : "transparent")
    Behavior on color { ColorAnimation { duration: Tema.duracion } }

    Icono {
        anchors.centerIn: parent
        nombre: raiz.icono
        width: Math.round(raiz.tam * 0.55)
        height: width
        color: raiz.colorIcono
        trazo: 1.8
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: raiz.clic()
    }
    ToolTip {
        visible: area.containsMouse && raiz.ayuda !== ""
        delay: 450
        text: raiz.ayuda
        contentItem: Text { text: raiz.ayuda; color: Tema.texto; font.pixelSize: 12 }
        background: Rectangle { color: Tema.tarjeta; border.color: Tema.bordeFuerte; radius: 6 }
    }
}

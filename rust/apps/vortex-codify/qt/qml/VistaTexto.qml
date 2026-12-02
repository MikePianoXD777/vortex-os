// Texto largo de solo lectura (la salida y la terminal), con letra de código y que baja solo al final.
import QtQuick
import QtQuick.Controls.Basic

Item {
    id: raiz
    property string texto: ""
    property string vacio: ""
    property bool pegado: true
    function alFinal() { if (pegado) Qt.callLater(function () { flick.contentY = Math.max(0, flick.contentHeight - flick.height) }) }

    Flickable {
        id: flick
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 4
        contentWidth: width
        contentHeight: vista.implicitHeight + 10
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: BarraScroll {}
        onMovementEnded: raiz.pegado = contentY >= contentHeight - height - 4
        TextEdit {
            id: vista
            width: flick.width - 12
            readOnly: true
            selectByMouse: true
            wrapMode: TextEdit.WrapAnywhere
            textFormat: TextEdit.PlainText
            text: raiz.texto
            color: "#dcdcdc"
            selectionColor: Tema.seleccion
            font.family: Tema.mono
            font.pixelSize: Tema.tamanoCodigo - 2
            topPadding: 4
        }
    }
    Text {
        visible: raiz.texto === ""
        x: 14
        y: 8
        width: parent.width - 28
        text: raiz.vacio
        color: Tema.tenue
        font.pixelSize: 13
        wrapMode: Text.WordWrap
    }
}

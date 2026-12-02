// Un hueco de un bloque: se escribe adentro (es código de Vex) o se le suelta un bloque redondo (valor).
import QtQuick

Rectangle {
    id: h
    property var lienzo: null
    property string ruta: ""
    property string campo: ""
    property string valor: ""
    property bool editable: true
    readonly property bool activo: entrada.activeFocus

    function insertar(codigo) {
        entrada.text = codigo
        h.lienzo.ponerCampo(h.ruta, h.campo, codigo)
        entrada.forceActiveFocus()
        entrada.cursorPosition = codigo.length
    }

    width: Math.max(24, entrada.contentWidth + 18)
    height: 26
    radius: 13
    color: "#000000"
    border.width: activo || zonaSoltar.containsDrag ? 1.5 : 1
    border.color: activo || zonaSoltar.containsDrag ? Tema.resalte : "#3a3a3a"
    Behavior on width { NumberAnimation { duration: 80 } }

    TextInput {
        id: entrada
        anchors.verticalCenter: parent.verticalCenter
        x: 9
        width: Math.max(6, contentWidth + 1)
        text: h.valor
        readOnly: !h.editable
        selectByMouse: true
        color: "#ffffff"
        selectionColor: Tema.seleccion
        font.family: Tema.mono
        font.pixelSize: 13
        onTextEdited: h.lienzo.ponerCampo(h.ruta, h.campo, text)
        onActiveFocusChanged: if (activeFocus && h.lienzo) h.lienzo.huecoActivo = h
        Keys.onReturnPressed: focus = false
        Keys.onEscapePressed: focus = false
    }
    MouseArea {
        visible: !h.editable
        anchors.fill: parent
        acceptedButtons: Qt.NoButton
    }
    DropArea {
        id: zonaSoltar
        enabled: h.editable
        anchors.fill: parent
        anchors.margins: -5
        keys: ["valor"]
        onDropped: function (drop) {
            h.insertar(h.lienzo.codigoDeValor(drop.source.carga.b))
            drop.accept()
        }
    }
}

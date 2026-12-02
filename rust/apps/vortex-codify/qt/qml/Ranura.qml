// El espacio entre dos bloques: crece y muestra una línea blanca cuando le acercas un bloque.
import QtQuick

DropArea {
    id: r
    property var lienzo: null
    property string rutaLista: ""
    property int indice: 0
    property bool ultima: false
    property bool vacia: false
    keys: ["bloque"]
    width: 260
    height: containsDrag ? 36 : (vacia ? (rutaLista === "" ? 0 : 30) : (ultima ? 16 : 6))
    Behavior on height { NumberAnimation { duration: 90; easing.type: Easing.OutCubic } }

    Rectangle {
        visible: r.containsDrag
        anchors.verticalCenter: parent.verticalCenter
        width: 220
        height: 26
        radius: 8
        color: "#14ffffff"
        border.color: Tema.resalte
        border.width: 1.5
    }
    Text {
        visible: r.vacia && !r.containsDrag && r.rutaLista !== ""
        anchors.verticalCenter: parent.verticalCenter
        x: 4
        text: "suelta bloques aquí"
        color: Tema.tenue
        font.pixelSize: 11
        font.italic: true
    }
    onDropped: function (drop) {
        r.lienzo.soltar(r.rutaLista, r.indice, drop.source.carga)
        drop.accept()
    }
}

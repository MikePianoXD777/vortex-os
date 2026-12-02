// El texto de un bloque con sus huecos, en una fila que se acomoda.
import QtQuick

Row {
    id: fila
    property var partes: []
    property var nodo: null
    property string ruta: ""
    property var lienzo: null
    property bool editable: true
    property color colorTexto: Tema.texto
    spacing: 5
    Repeater {
        model: fila.partes
        delegate: Loader {
            required property var modelData
            anchors.verticalCenter: parent ? parent.verticalCenter : undefined
            sourceComponent: modelData.campo === undefined ? letras : hueco
            Component {
                id: letras
                Text {
                    text: modelData.t.trim()
                    visible: text !== ""
                    color: fila.colorTexto
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
            }
            Component {
                id: hueco
                HuecoBloque {
                    lienzo: fila.lienzo
                    ruta: fila.ruta
                    campo: modelData.campo
                    editable: fila.editable
                    valor: fila.nodo && fila.nodo.c && fila.nodo.c[modelData.campo] !== undefined ? fila.nodo.c[modelData.campo] : modelData.defecto
                }
            }
        }
    }
}

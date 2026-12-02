// Una lista de bloques (la de hasta arriba o la de adentro de un «si», un «para»…). Entre cada bloque hay
// una ranura donde se puede soltar otro.
import QtQuick

Column {
    id: lista
    property var nodos: []
    property string rutaLista: ""
    property var lienzo: null
    spacing: 0

    Repeater {
        model: lista.nodos ? lista.nodos.length : 0
        delegate: Column {
            id: elemento
            required property int index
            spacing: 0
            Ranura {
                lienzo: lista.lienzo
                rutaLista: lista.rutaLista
                indice: elemento.index
            }
            BloqueVista {
                lienzo: lista.lienzo
                nodo: lista.nodos[elemento.index]
                ruta: (lista.rutaLista === "" ? "" : lista.rutaLista + "/") + elemento.index
            }
        }
    }
    Ranura {
        lienzo: lista.lienzo
        rutaLista: lista.rutaLista
        indice: lista.nodos ? lista.nodos.length : 0
        ultima: true
        vacia: !lista.nodos || lista.nodos.length === 0
    }
}

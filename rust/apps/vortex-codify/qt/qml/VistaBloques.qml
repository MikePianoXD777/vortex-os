// La pestaña de bloques: la paleta a la izquierda, el lienzo y su código a la derecha, y el «fantasma»
// (la copia del bloque que sigue al mouse al arrastrar) encima de todo.
import QtQuick

Item {
    id: vista
    property alias lienzo: lienzo
    property var catalogo: ({ categorias: [], bloques: [], recetas: [] })

    PaletaBloques {
        id: paleta
        width: 310
        height: parent.height
        catalogo: vista.catalogo
        lienzo: lienzo
    }
    Lienzo {
        id: lienzo
        x: paleta.width
        width: parent.width - paleta.width
        height: parent.height
        catalogo: vista.catalogo
        fantasma: fantasma
    }

    Rectangle {
        id: fantasma
        property var carga: ({})
        property var def: ({ partes: [], forma: "Orden", cat: "" })
        property color colorTira: Tema.resalte
        readonly property bool valor: lienzo.esValor(def.forma)
        visible: false
        z: 100
        width: partesFantasma.implicitWidth + 30
        height: Math.max(36, partesFantasma.implicitHeight + 10)
        radius: valor ? height / 2 : 9
        color: "#1d1d1d"
        border.color: Tema.resalte
        border.width: 1.5
        opacity: 0.92
        Drag.hotSpot.x: 20
        Drag.hotSpot.y: 18
        Drag.keys: ["bloque"]
        Rectangle {
            visible: !fantasma.valor
            x: 1
            y: 1
            width: 5
            height: parent.height - 2
            radius: 4
            color: fantasma.colorTira
        }
        PartesBloque {
            id: partesFantasma
            x: fantasma.valor ? 14 : 16
            anchors.verticalCenter: parent.verticalCenter
            partes: fantasma.def.partes
            nodo: fantasma.carga && fantasma.carga.tipo === "mover" ? lienzo.nodoEn(lienzo.arbol, fantasma.carga.ruta) : null
            editable: false
            lienzo: lienzo
        }
    }
}

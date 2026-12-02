// Un bloque puesto en el lienzo: su cabeza (con los huecos), y si es un «si», «para», «función»… los
// bloques de adentro (y los del «sino»). Se arrastra para moverlo; al pasar el mouse salen sus botones.
import QtQuick

Column {
    id: bv
    property var nodo: null
    property string ruta: ""
    property var lienzo: null
    readonly property var def: lienzo.defDe(nodo ? nodo.b : "")
    readonly property color colorCat: lienzo.colorDe(def.cat)
    readonly property bool seleccionado: lienzo.seleccion === ruta
    readonly property bool conError: lienzo.rutaError !== "" && lienzo.rutaError === ruta
    readonly property bool envoltura: lienzo.tieneAdentro(def.forma)
    readonly property bool conSino: def.forma === "EnvolturaSino"
    readonly property bool valor: lienzo.esValor(def.forma)
    spacing: 0

    Item {
        width: cabeza.width + (herramientas.visible ? herramientas.width + 8 : 0)
        height: cabeza.height
        Rectangle {
            id: cabeza
            width: partesFila.implicitWidth + 32
            height: Math.max(38, partesFila.implicitHeight + 12)
            radius: bv.valor ? height / 2 : 9
            color: zona.containsMouse || bv.seleccionado ? "#1d1d1d" : "#141414"
            border.width: bv.conError || bv.seleccionado ? 1.5 : 1
            border.color: bv.conError ? Tema.peligro : bv.seleccionado ? Tema.resalte : "#2a2a2a"
            Behavior on color { ColorAnimation { duration: Tema.duracion } }
            Rectangle {
                visible: !bv.valor
                x: 1
                y: 1
                width: 5
                height: parent.height - 2
                radius: 4
                color: bv.colorCat
            }
            MouseArea {
                id: zona
                anchors.fill: parent
                hoverEnabled: true
                preventStealing: true
                cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                drag.target: bv.lienzo.fantasma
                drag.threshold: 6
                onPressed: function (m) {
                    bv.lienzo.prepararArrastre(zona, m, { tipo: "mover", ruta: bv.ruta, b: bv.nodo.b }, bv.def)
                }
                onPositionChanged: bv.lienzo.moverArrastre(zona)
                onReleased: {
                    if (!bv.lienzo.soltarArrastre())
                        bv.lienzo.seleccion = bv.ruta
                }
            }
            PartesBloque {
                id: partesFila
                x: bv.valor ? 14 : 17
                anchors.verticalCenter: parent.verticalCenter
                partes: bv.def.partes
                nodo: bv.nodo
                ruta: bv.ruta
                lienzo: bv.lienzo
            }
        }
        Row {
            id: herramientas
            visible: zona.containsMouse || bv.seleccionado || zonaHerr.hovered
            anchors.left: cabeza.right
            anchors.leftMargin: 6
            anchors.verticalCenter: cabeza.verticalCenter
            spacing: 1
            HoverHandler { id: zonaHerr }
            BotonIcono { icono: "flechaArriba"; tam: 24; ayuda: "Subir"; onClic: bv.lienzo.moverUno(bv.ruta, -1) }
            BotonIcono { icono: "flechaAbajo"; tam: 24; ayuda: "Bajar"; onClic: bv.lienzo.moverUno(bv.ruta, 1) }
            BotonIcono { icono: "copiar"; tam: 24; ayuda: "Duplicar"; onClic: bv.lienzo.duplicar(bv.ruta) }
            BotonIcono { icono: "basura"; tam: 24; ayuda: "Quitar"; colorIcono: Tema.peligro; onClic: bv.lienzo.quitar(bv.ruta) }
        }
    }

    // Lo de adentro.
    Row {
        visible: bv.envoltura
        Rectangle {
            width: 5
            height: interior.height + 6
            radius: 3
            color: bv.colorCat
            opacity: 0.5
            x: 1
        }
        Item { width: 16; height: 1 }
        Loader {
            id: interior
            source: bv.envoltura ? "ListaBloques.qml" : ""
            onLoaded: item.lienzo = bv.lienzo
        }
        Binding { target: interior.item; property: "nodos"; value: bv.nodo && bv.nodo.d ? bv.nodo.d : []; when: interior.status === Loader.Ready }
        Binding { target: interior.item; property: "rutaLista"; value: bv.ruta + "/d"; when: interior.status === Loader.Ready }
    }
    // El «sino».
    Rectangle {
        visible: bv.conSino
        width: 74
        height: 26
        radius: 8
        color: "#141414"
        border.color: "#2a2a2a"
        Rectangle { x: 1; y: 1; width: 5; height: parent.height - 2; radius: 4; color: bv.colorCat }
        Text { x: 16; anchors.verticalCenter: parent.verticalCenter; text: "sino"; color: Tema.texto; font.pixelSize: 13; font.weight: Font.Medium }
    }
    Row {
        visible: bv.conSino
        Rectangle { width: 5; height: interiorSino.height + 6; radius: 3; color: bv.colorCat; opacity: 0.5; x: 1 }
        Item { width: 16; height: 1 }
        Loader {
            id: interiorSino
            source: bv.conSino ? "ListaBloques.qml" : ""
            onLoaded: item.lienzo = bv.lienzo
        }
        Binding { target: interiorSino.item; property: "nodos"; value: bv.nodo && bv.nodo.s ? bv.nodo.s : []; when: interiorSino.status === Loader.Ready }
        Binding { target: interiorSino.item; property: "rutaLista"; value: bv.ruta + "/s"; when: interiorSino.status === Loader.Ready }
    }
    // El pie que cierra el bloque.
    Rectangle {
        visible: bv.envoltura
        width: 74
        height: 14
        radius: 7
        color: "#141414"
        border.color: "#2a2a2a"
        Rectangle { x: 1; y: 1; width: 5; height: parent.height - 2; radius: 3; color: bv.colorCat }
    }
}

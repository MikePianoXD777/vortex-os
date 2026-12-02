// La paleta de bloques: buscar, las categorías (con su color) y los bloques de la que esté elegida. Un clic
// pone el bloque en el lienzo; también se pueden arrastrar. En «Recetas» están los programas completos.
import QtQuick
import QtQuick.Controls.Basic

Rectangle {
    id: paleta
    property var catalogo: ({ categorias: [], bloques: [], recetas: [] })
    property var lienzo: null
    property string categoria: "salida"
    property string busqueda: ""
    color: Tema.panel

    readonly property var visibles: {
        var b = busqueda.trim().toLowerCase()
        if (categoria === "recetas" && b === "")
            return []
        return catalogo.bloques.filter(function (x) {
            if (b === "")
                return x.cat === categoria
            var t = x.partes.map(function (p) { return p.t !== undefined ? p.t : p.defecto }).join(" ") + " " + x.ayuda + " " + x.id
            return t.toLowerCase().indexOf(b) >= 0
        })
    }
    readonly property var recetasVisibles: {
        var b = busqueda.trim().toLowerCase()
        if (categoria !== "recetas" && b === "")
            return []
        return catalogo.recetas.filter(function (r) {
            return b === "" || (r.nombre + " " + r.ayuda).toLowerCase().indexOf(b) >= 0
        })
    }
    function nombreCat(id) {
        for (var i = 0; i < catalogo.categorias.length; i++)
            if (catalogo.categorias[i].id === id)
                return catalogo.categorias[i].icono + "  " + catalogo.categorias[i].nombre
        return id
    }

    Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Tema.borde }

    Column {
        id: cabeza
        x: 14
        y: 14
        width: parent.width - 28
        spacing: 12
        Campo {
            id: buscar
            width: parent.width
            placeholderText: "Buscar entre " + paleta.catalogo.bloques.length + " bloques…"
            onTextChanged: paleta.busqueda = text
        }
        Flow {
            width: parent.width
            spacing: 6
            visible: paleta.busqueda === ""
            Repeater {
                model: paleta.catalogo.categorias
                delegate: Rectangle {
                    id: chip
                    required property var modelData
                    readonly property bool activa: paleta.categoria === modelData.id
                    width: filaChip.implicitWidth + 18
                    height: 26
                    radius: 13
                    color: activa ? Tema.resalte : (zonaChip.containsMouse ? Tema.tarjetaHover : Tema.tarjeta)
                    border.color: activa ? Tema.resalte : Tema.borde
                    Behavior on color { ColorAnimation { duration: Tema.duracion } }
                    Row {
                        id: filaChip
                        anchors.centerIn: parent
                        spacing: 6
                        Rectangle {
                            width: 8
                            height: 8
                            radius: 4
                            color: chip.modelData.color
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Text {
                            text: chip.modelData.nombre
                            color: chip.activa ? Tema.sobreResalte : Tema.texto
                            font.pixelSize: 12
                            font.weight: Font.Medium
                        }
                    }
                    MouseArea {
                        id: zonaChip
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: paleta.categoria = chip.modelData.id
                    }
                }
            }
        }
        Text {
            text: paleta.busqueda !== "" ? (paleta.visibles.length + paleta.recetasVisibles.length) + " resultados" : paleta.nombreCat(paleta.categoria)
            color: Tema.suave
            font.pixelSize: 12
            font.weight: Font.DemiBold
        }
    }

    ListView {
        id: lista
        anchors.top: cabeza.bottom
        anchors.topMargin: 10
        anchors.bottom: parent.bottom
        x: 14
        width: parent.width - 20
        clip: true
        spacing: 7
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: BarraScroll {}
        model: paleta.recetasVisibles.length + paleta.visibles.length
        footer: Item { height: 20; width: 1 }

        delegate: Loader {
            id: fila
            required property int index
            readonly property bool esReceta: index < paleta.recetasVisibles.length
            readonly property var dato: esReceta ? paleta.recetasVisibles[index] : paleta.visibles[index - paleta.recetasVisibles.length]
            width: lista.width - 10
            sourceComponent: esReceta ? tarjetaReceta : miniBloque

            Component {
                id: miniBloque
                Item {
                    id: mini
                    readonly property var def: fila.dato
                    readonly property bool valor: paleta.lienzo.esValor(def.forma)
                    width: fila.width
                    height: caja.height
                    Rectangle {
                        id: caja
                        width: Math.min(fila.width, partes.implicitWidth + 30)
                        height: Math.max(34, partes.implicitHeight + 10)
                        radius: mini.valor ? height / 2 : 8
                        color: zona.containsMouse ? "#1d1d1d" : "#141414"
                        border.color: zona.containsMouse ? "#444444" : "#262626"
                        clip: true
                        Behavior on color { ColorAnimation { duration: Tema.duracion } }
                        Rectangle {
                            visible: !mini.valor
                            x: 1
                            y: 1
                            width: 5
                            height: parent.height - 2
                            radius: 4
                            color: paleta.lienzo.colorDe(mini.def.cat)
                        }
                        Rectangle {
                            visible: mini.valor
                            x: 9
                            anchors.verticalCenter: parent.verticalCenter
                            width: 7
                            height: 7
                            radius: 4
                            color: paleta.lienzo.colorDe(mini.def.cat)
                        }
                        PartesBloque {
                            id: partes
                            x: mini.valor ? 21 : 15
                            anchors.verticalCenter: parent.verticalCenter
                            partes: mini.def.partes
                            editable: false
                            lienzo: paleta.lienzo
                        }
                    }
                    MouseArea {
                        id: zona
                        anchors.fill: caja
                        hoverEnabled: true
                        preventStealing: true
                        cursorShape: Qt.OpenHandCursor
                        drag.target: paleta.lienzo.fantasma
                        drag.threshold: 6
                        onPressed: function (m) {
                            paleta.lienzo.prepararArrastre(zona, m, { tipo: "nuevo", b: mini.def.id }, mini.def)
                        }
                        onPositionChanged: paleta.lienzo.moverArrastre(zona)
                        onReleased: {
                            if (!paleta.lienzo.soltarArrastre())
                                paleta.lienzo.agregar(mini.def.id)
                        }
                    }
                    ToolTip {
                        visible: zona.containsMouse && mini.def.ayuda !== "" && !paleta.lienzo.fantasma.visible
                        delay: 500
                        text: mini.def.ayuda
                        contentItem: Text { text: mini.def.ayuda; color: Tema.texto; font.pixelSize: 12; wrapMode: Text.WordWrap }
                        background: Rectangle { color: Tema.tarjeta; border.color: Tema.bordeFuerte; radius: 6 }
                    }
                }
            }
            Component {
                id: tarjetaReceta
                Rectangle {
                    width: fila.width
                    height: colReceta.implicitHeight + 20
                    radius: 10
                    color: zonaR.containsMouse ? Tema.tarjetaHover : Tema.tarjeta
                    border.color: zonaR.containsMouse ? "#444444" : Tema.borde
                    Behavior on color { ColorAnimation { duration: Tema.duracion } }
                    Column {
                        id: colReceta
                        x: 12
                        y: 10
                        width: parent.width - 24
                        spacing: 3
                        Text { text: "📜 " + fila.dato.nombre; color: Tema.texto; font.pixelSize: 13; font.weight: Font.DemiBold }
                        Text { width: parent.width; text: fila.dato.ayuda; color: Tema.suave; font.pixelSize: 12; wrapMode: Text.WordWrap }
                    }
                    MouseArea {
                        id: zonaR
                        anchors.fill: parent
                        hoverEnabled: true
                        preventStealing: true
                        cursorShape: Qt.PointingHandCursor
                        drag.target: paleta.lienzo.fantasma
                        drag.threshold: 6
                        onPressed: function (m) {
                            paleta.lienzo.prepararArrastre(zonaR, m, { tipo: "receta", id: fila.dato.id },
                                                           { id: fila.dato.id, cat: "recetas", forma: "Orden", partes: [{ t: "📜 " + fila.dato.nombre }] })
                        }
                        onPositionChanged: paleta.lienzo.moverArrastre(zonaR)
                        onReleased: {
                            if (!paleta.lienzo.soltarArrastre())
                                paleta.lienzo.cargarReceta(fila.dato.id)
                        }
                    }
                }
            }
        }
    }
}

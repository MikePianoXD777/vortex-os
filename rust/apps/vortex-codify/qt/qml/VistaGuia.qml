// Una guía: la explicación paso a paso (con ejemplos que se pueden probar) y, al final, un reto con su
// propio editor que Codify comprueba solo (corre tu programa y revisa lo que escribe).
import QtQuick
import QtQuick.Controls.Basic

Rectangle {
    id: vg
    property var guia: null
    property int numero: 1
    property int total: 1
    property bool hecha: false
    property bool comprobando: false
    property var resultado: null
    property bool verSolucion: false
    signal correr(string codigo)
    signal superada(string id)
    signal siguiente()
    color: Tema.fondo

    function reiniciar() {
        resultado = null
        verSolucion = false
        comprobando = false
        if (guia)
            editorReto.cargarTexto(guia.inicial)
    }
    function codigoReto() { return editorReto.texto }
    onGuiaChanged: reiniciar()
    Component.onCompleted: reiniciar()

    Connections {
        target: codify
        function onGuiaComprobada(json) {
            var r = JSON.parse(json)
            if (!vg.guia || r.id !== vg.guia.id)
                return
            vg.comprobando = false
            vg.resultado = r
            if (r.bien)
                vg.superada(r.id)
        }
    }

    Flickable {
        id: hoja
        anchors.fill: parent
        contentHeight: columna.implicitHeight + 80
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: BarraScroll {}

        Column {
            id: columna
            width: Math.min(parent.width - 64, 760)
            anchors.horizontalCenter: parent.horizontalCenter
            y: 36
            spacing: 22

            Column {
                width: parent.width
                spacing: 8
                Text {
                    text: "GUÍA " + vg.numero + " DE " + vg.total + (vg.hecha ? "  ·  ✓ HECHA" : "")
                    color: vg.hecha ? Tema.exito : Tema.suave
                    font.pixelSize: 11
                    font.weight: Font.Bold
                    font.letterSpacing: 0.8
                }
                Text {
                    width: parent.width
                    text: vg.guia ? vg.guia.titulo : ""
                    color: Tema.texto
                    font.pixelSize: 30
                    font.weight: Font.Bold
                    wrapMode: Text.WordWrap
                }
                Text {
                    width: parent.width
                    text: vg.guia ? vg.guia.resumen : ""
                    color: Tema.suave
                    font.pixelSize: 15
                    wrapMode: Text.WordWrap
                }
            }

            Repeater {
                model: vg.guia ? vg.guia.pasos : []
                delegate: Row {
                    id: paso
                    required property var modelData
                    required property int index
                    width: columna.width
                    spacing: 16
                    Rectangle {
                        width: 30
                        height: 30
                        radius: 15
                        color: Tema.tarjeta
                        border.color: Tema.bordeFuerte
                        Text { anchors.centerIn: parent; text: String(paso.index + 1); color: Tema.texto; font.pixelSize: 13; font.weight: Font.Bold }
                    }
                    Column {
                        width: parent.width - 46
                        spacing: 10
                        Text {
                            width: parent.width
                            text: paso.modelData.texto
                            textFormat: Text.MarkdownText
                            color: Tema.texto
                            font.pixelSize: 15
                            lineHeight: 1.35
                            wrapMode: Text.WordWrap
                        }
                        BloqueCodigo {
                            visible: paso.modelData.codigo !== ""
                            width: parent.width
                            codigo: paso.modelData.codigo
                            onCorrer: function (c) { vg.correr(c) }
                            onUsar: function (c) { editorReto.cargarTexto(c + "\n"); editorReto.enfocar() }
                        }
                    }
                }
            }

            // El reto.
            Rectangle {
                width: parent.width
                height: colReto.implicitHeight + 40
                radius: 16
                color: Tema.panel
                border.color: vg.resultado && vg.resultado.bien ? "#2f6b45" : Tema.bordeFuerte
                Column {
                    id: colReto
                    x: 20
                    y: 20
                    width: parent.width - 40
                    spacing: 14
                    Row {
                        spacing: 10
                        Icono { nombre: "trofeo"; width: 22; height: 22; color: Tema.aviso; anchors.verticalCenter: parent.verticalCenter }
                        Text { text: "Tu reto"; color: Tema.texto; font.pixelSize: 18; font.weight: Font.Bold; anchors.verticalCenter: parent.verticalCenter }
                    }
                    Text {
                        width: parent.width
                        text: vg.guia ? vg.guia.reto : ""
                        color: Tema.texto
                        font.pixelSize: 15
                        wrapMode: Text.WordWrap
                    }
                    Rectangle {
                        width: parent.width
                        height: 220
                        radius: 10
                        color: Tema.fondo
                        border.color: Tema.borde
                        clip: true
                        Editor {
                            id: editorReto
                            anchors.fill: parent
                            anchors.margins: 1
                            nombre: "reto.vx"
                            leng: ({ id: "vex", nombre: "Vex", resaltado: "Vex", corre: true, falta: "", comentario: "//" })
                        }
                    }
                    Row {
                        spacing: 8
                        Boton { icono: "play"; texto: "Correr"; onClic: vg.correr(editorReto.texto) }
                        Boton {
                            primario: true
                            icono: "visto"
                            texto: vg.comprobando ? "Revisando…" : "Comprobar"
                            habilitado: !vg.comprobando
                            onClic: {
                                vg.comprobando = true
                                vg.resultado = null
                                codify.comprobarGuia(vg.guia.id, editorReto.texto)
                            }
                        }
                        Boton {
                            icono: "ojo"
                            texto: vg.verSolucion ? "Ocultar solución" : "Ver solución"
                            onClic: vg.verSolucion = !vg.verSolucion
                        }
                    }
                    // Cómo le fue.
                    Rectangle {
                        visible: vg.resultado !== null
                        width: parent.width
                        height: colRes.implicitHeight + 24
                        radius: 10
                        color: vg.resultado && vg.resultado.bien ? "#0b1a10" : "#140a0a"
                        border.color: vg.resultado && vg.resultado.bien ? "#2f6b45" : "#5c2626"
                        Column {
                            id: colRes
                            x: 14
                            y: 12
                            width: parent.width - 28
                            spacing: 8
                            Text {
                                width: parent.width
                                text: vg.resultado ? (vg.resultado.bien ? "🎉 " : "🤔 ") + vg.resultado.mensaje : ""
                                color: Tema.texto
                                font.pixelSize: 14
                                font.weight: Font.DemiBold
                                wrapMode: Text.WordWrap
                            }
                            Text {
                                width: parent.width
                                visible: vg.resultado !== null && !vg.resultado.bien && vg.resultado.salida !== ""
                                text: vg.resultado ? "Tu programa escribió:\n" + vg.resultado.salida : ""
                                color: Tema.suave
                                font.family: Tema.mono
                                font.pixelSize: 12
                                wrapMode: Text.WrapAnywhere
                                maximumLineCount: 12
                                elide: Text.ElideRight
                            }
                            Boton {
                                visible: vg.resultado !== null && vg.resultado.bien && vg.numero < vg.total
                                primario: true
                                icono: "derecha"
                                texto: "Siguiente guía"
                                onClic: vg.siguiente()
                            }
                        }
                    }
                    BloqueCodigo {
                        visible: vg.verSolucion
                        width: parent.width
                        codigo: vg.guia ? vg.guia.solucion.trim() : ""
                        onCorrer: function (c) { vg.correr(c) }
                        onUsar: function (c) { editorReto.cargarTexto(c + "\n") }
                    }
                }
            }
        }
    }
}

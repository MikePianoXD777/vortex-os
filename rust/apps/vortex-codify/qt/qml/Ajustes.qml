// Los ajustes de Codify (pocos: todo funciona sin tocarlos) y qué lenguajes se pueden correr en este equipo.
import QtQuick
import QtQuick.Controls.Basic

Popup {
    id: raiz
    property int tamano: 15
    property bool autocompletar: true
    property bool revisarEnVivo: true
    property var lenguajes: []
    signal tamanoCambiado(int tamano)

    anchors.centerIn: Overlay.overlay
    width: 560
    height: Math.min(640, (parent ? parent.height : 700) - 80)
    modal: true
    focus: true
    padding: 0
    Overlay.modal: Rectangle { color: "#a0000000" }
    background: Rectangle { color: Tema.tarjeta; border.color: Tema.bordeFuerte; radius: 16 }
    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 120 } }
    onOpened: lenguajes = JSON.parse(codify.lenguajes())

    contentItem: Item {
        Row {
            x: 24
            y: 22
            spacing: 10
            Icono { nombre: "ajustes"; width: 20; height: 20; color: Tema.texto; anchors.verticalCenter: parent.verticalCenter }
            Text { text: "Ajustes"; color: Tema.texto; font.pixelSize: 18; font.weight: Font.Bold }
        }
        BotonIcono { x: parent.width - width - 14; y: 16; icono: "cerrar"; onClic: raiz.close() }

        Flickable {
            anchors.fill: parent
            anchors.topMargin: 64
            anchors.bottomMargin: 16
            contentHeight: col.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: BarraScroll {}
            Column {
                id: col
                x: 24
                width: parent.width - 48
                spacing: 14

                Text { text: "EDITOR"; color: Tema.suave; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 0.8 }
                Item {
                    width: parent.width
                    height: 36
                    Text { anchors.verticalCenter: parent.verticalCenter; text: "Tamaño de la letra del código"; color: Tema.texto; font.pixelSize: 13 }
                    Row {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6
                        BotonIcono { icono: "abajo"; ayuda: "Más chica (Ctrl+-)"; onClic: raiz.tamanoCambiado(Math.max(10, raiz.tamano - 1)) }
                        Text { width: 34; horizontalAlignment: Text.AlignHCenter; anchors.verticalCenter: parent.verticalCenter; text: raiz.tamano; color: Tema.texto; font.pixelSize: 14; font.weight: Font.DemiBold }
                        BotonIcono { icono: "arriba"; ayuda: "Más grande (Ctrl++)"; onClic: raiz.tamanoCambiado(Math.min(32, raiz.tamano + 1)) }
                    }
                }
                Interruptor {
                    texto: "Sugerir palabras mientras escribes"
                    detalle: "Ctrl+Espacio las pide cuando quieras."
                    encendido: raiz.autocompletar
                    onCambiado: function (e) { raiz.autocompletar = e }
                }
                Interruptor {
                    texto: "Revisar Vex mientras escribes"
                    detalle: "Subraya los errores y explica cómo arreglarlos."
                    encendido: raiz.revisarEnVivo
                    onCambiado: function (e) { raiz.revisarEnVivo = e }
                }

                Item { width: 1; height: 6 }
                Text { text: "LENGUAJES"; color: Tema.suave; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 0.8 }
                Text {
                    width: parent.width
                    text: "Todos tienen colores. Los que tienen ▶ se pueden correr en este equipo; a los demás les falta su programa (se instala con pacman)."
                    color: Tema.tenue
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
                Flow {
                    width: parent.width
                    spacing: 6
                    Repeater {
                        model: raiz.lenguajes
                        delegate: Rectangle {
                            required property var modelData
                            width: filaL.implicitWidth + 18
                            height: 28
                            radius: 14
                            color: Tema.campo
                            border.color: modelData.corre ? Tema.bordeFuerte : Tema.borde
                            Row {
                                id: filaL
                                anchors.centerIn: parent
                                spacing: 6
                                PuntoLenguaje { nombre: "a." + modelData.extension; anchors.verticalCenter: parent.verticalCenter }
                                Text { text: modelData.nombre; color: modelData.corre ? Tema.texto : Tema.tenue; font.pixelSize: 12 }
                                Text { visible: modelData.corre; text: "▶"; color: Tema.exito; font.pixelSize: 9; anchors.verticalCenter: parent.verticalCenter }
                            }
                        }
                    }
                }
            }
        }
    }
}

// La pestaña de bienvenida: el logo, qué se puede hacer y las carpetas recientes.
import QtQuick
import QtQuick.Controls.Basic

Rectangle {
    id: raiz
    property var recientes: []
    signal abrirCarpeta()
    signal abrirReciente(string ruta)
    signal nuevoProyecto()
    signal nuevoArchivo()
    signal bloques()
    signal guias()

    color: Tema.fondo

    Flickable {
        anchors.fill: parent
        contentHeight: columna.implicitHeight + 120
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: BarraScroll {}

        Column {
            id: columna
            width: Math.min(parent.width - 80, 860)
            anchors.horizontalCenter: parent.horizontalCenter
            y: Math.max(40, (raiz.height - implicitHeight) / 2 - 30)
            spacing: 34

            Row {
                spacing: 22
                Image {
                    source: "logo.svg"
                    width: 84
                    height: 84
                    sourceSize.width: 168
                    sourceSize.height: 168
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    Text {
                        text: "Vortex Codify"
                        color: Tema.texto
                        font.pixelSize: 38
                        font.weight: Font.Bold
                        font.letterSpacing: -0.8
                    }
                    Text {
                        text: "Programa en cualquier lenguaje. Aprende con Vex. Arma con bloques."
                        color: Tema.suave
                        font.pixelSize: 15
                    }
                }
            }

            Grid {
                columns: width > 640 ? 2 : 1
                width: parent.width
                columnSpacing: 12
                rowSpacing: 12
                Repeater {
                    model: [
                        { id: "proyecto", icono: "mas", titulo: "Proyecto nuevo de Vex", texto: "Una carpeta con un programa listo para correr." },
                        { id: "carpeta", icono: "carpeta", titulo: "Abrir carpeta", texto: "Trabaja en un proyecto que ya tienes (Ctrl+O)." },
                        { id: "bloques", icono: "bloques", titulo: "Programar con bloques", texto: "Arrastra bloques y mira el código de Vex que escriben." },
                        { id: "guias", icono: "guias", titulo: "Aprende Vex", texto: "13 guías cortitas con retos que Codify revisa solo." },
                        { id: "archivo", icono: "notaNueva", titulo: "Archivo nuevo", texto: "Una hoja en blanco para cualquier lenguaje (Ctrl+N)." }
                    ]
                    delegate: Rectangle {
                        required property var modelData
                        width: (columna.width - 12) / (columna.width > 640 ? 2 : 1)
                        height: 78
                        radius: 14
                        color: zona.containsMouse ? Tema.tarjetaHover : Tema.tarjeta
                        border.color: zona.containsMouse ? Tema.bordeFuerte : Tema.borde
                        Behavior on color { ColorAnimation { duration: Tema.duracion } }
                        Rectangle {
                            x: 16
                            anchors.verticalCenter: parent.verticalCenter
                            width: 42
                            height: 42
                            radius: 11
                            color: modelData.id === "proyecto" ? Tema.resalte : "#202020"
                            Icono {
                                anchors.centerIn: parent
                                nombre: modelData.icono
                                width: 21
                                height: 21
                                color: modelData.id === "proyecto" ? Tema.sobreResalte : Tema.texto
                            }
                        }
                        Column {
                            x: 74
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 90
                            spacing: 3
                            Text { text: modelData.titulo; color: Tema.texto; font.pixelSize: 15; font.weight: Font.DemiBold }
                            Text { width: parent.width; text: modelData.texto; color: Tema.suave; font.pixelSize: 12; elide: Text.ElideRight }
                        }
                        MouseArea {
                            id: zona
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                switch (modelData.id) {
                                case "proyecto": raiz.nuevoProyecto(); break
                                case "carpeta": raiz.abrirCarpeta(); break
                                case "bloques": raiz.bloques(); break
                                case "guias": raiz.guias(); break
                                case "archivo": raiz.nuevoArchivo(); break
                                }
                            }
                        }
                    }
                }
            }

            Column {
                visible: raiz.recientes.length > 0
                width: parent.width
                spacing: 6
                Text { text: "RECIENTES"; color: Tema.tenue; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 1 }
                Repeater {
                    model: raiz.recientes.slice(0, 6)
                    delegate: Rectangle {
                        required property var modelData
                        width: columna.width
                        height: 34
                        radius: 8
                        color: zonaR.containsMouse ? Tema.tarjeta : "transparent"
                        Row {
                            x: 10
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 10
                            Icono { nombre: "carpeta"; width: 16; height: 16; color: Tema.suave; anchors.verticalCenter: parent.verticalCenter }
                            Text { text: modelData.substring(modelData.lastIndexOf("/") + 1); color: Tema.texto; font.pixelSize: 13 }
                            Text { text: modelData; color: Tema.tenue; font.pixelSize: 12 }
                        }
                        MouseArea { id: zonaR; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: raiz.abrirReciente(modelData) }
                    }
                }
            }

            Column {
                width: parent.width
                spacing: 8
                Text { text: "ATAJOS"; color: Tema.tenue; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 1 }
                Flow {
                    width: parent.width
                    spacing: 8
                    Repeater {
                        model: [["F5", "Correr"], ["Ctrl+S", "Guardar"], ["Ctrl+Shift+P", "Comandos"], ["Ctrl+P", "Buscar archivo"],
                                ["Ctrl+/", "Comentar"], ["Ctrl+F", "Buscar"], ["Ctrl+B", "Panel lateral"], ["Ctrl+J", "Panel de abajo"],
                                ["Ctrl+Espacio", "Sugerencias"], ["Ctrl + / −", "Tamaño de letra"]]
                        delegate: Rectangle {
                            required property var modelData
                            height: 28
                            width: filaA.implicitWidth + 18
                            radius: 7
                            color: Tema.tarjeta
                            border.color: Tema.borde
                            Row {
                                id: filaA
                                anchors.centerIn: parent
                                spacing: 8
                                Text { text: modelData[0]; color: Tema.texto; font.family: Tema.mono; font.pixelSize: 11 }
                                Text { text: modelData[1]; color: Tema.suave; font.pixelSize: 12 }
                            }
                        }
                    }
                }
            }
        }
    }
}

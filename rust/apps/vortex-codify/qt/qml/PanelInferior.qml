// El panel de abajo: la Salida de lo que corres (con una cajita para escribirle al programa), los
// Problemas del archivo y una Terminal sencilla (cada línea corre en la carpeta del proyecto).
import QtQuick
import QtQuick.Controls.Basic

Rectangle {
    id: raiz
    property string pestana: "salida"
    property string textoSalida: ""
    property string textoTerminal: ""
    property var problemas: []
    property bool corriendo: false
    property bool terminalOcupada: false
    property string estado: ""
    signal irAProblema(var p)
    signal cerrar()

    readonly property int maximo: 200000
    function agregar(canal, texto) {
        if (canal === "terminal") {
            textoTerminal = (textoTerminal + texto).slice(-maximo)
            vistaTerminal.alFinal()
        } else {
            textoSalida = (textoSalida + texto).slice(-maximo)
            vistaSalida.alFinal()
        }
    }
    function limpiar() {
        if (pestana === "terminal") textoTerminal = ""; else textoSalida = ""
    }
    function mostrar(p) {
        pestana = p
        if (p === "terminal") campoTerminal.forceActiveFocus()
        else if (p === "salida" && corriendo) campoEntrada.forceActiveFocus()
    }
    function enfocarEntrada() { campoEntrada.forceActiveFocus() }

    color: Tema.panel
    Rectangle { width: parent.width; height: 1; color: Tema.borde }

    Row {
        id: pestanas
        x: 10
        y: 1
        height: 36
        spacing: 2
        Repeater {
            model: [
                { id: "salida", texto: "Salida" },
                { id: "problemas", texto: "Problemas" + (raiz.problemas.length ? "  " + raiz.problemas.length : "") },
                { id: "terminal", texto: "Terminal" }
            ]
            delegate: Item {
                required property var modelData
                width: etiqueta.implicitWidth + 22
                height: 36
                Text {
                    id: etiqueta
                    anchors.centerIn: parent
                    text: modelData.texto
                    color: raiz.pestana === modelData.id ? Tema.texto : Tema.tenue
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    font.letterSpacing: 0.4
                }
                Rectangle {
                    visible: raiz.pestana === modelData.id
                    anchors.bottom: parent.bottom
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: etiqueta.implicitWidth
                    height: 2
                    radius: 1
                    color: Tema.resalte
                }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: raiz.mostrar(modelData.id) }
            }
        }
    }
    Row {
        anchors.right: parent.right
        anchors.rightMargin: 8
        y: 4
        spacing: 2
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: raiz.estado
            color: Tema.tenue
            font.pixelSize: 11
            rightPadding: 8
        }
        BotonIcono { icono: "basura"; tam: 28; ayuda: "Limpiar"; onClic: raiz.limpiar() }
        BotonIcono { icono: "cerrar"; tam: 28; ayuda: "Cerrar el panel (Ctrl+J)"; onClic: raiz.cerrar() }
    }

    // ── Salida ────────────────────────────────────────────────────────────────────────────────
    Item {
        visible: raiz.pestana === "salida"
        anchors.fill: parent
        anchors.topMargin: 38
        VistaTexto {
            id: vistaSalida
            anchors.fill: parent
            anchors.bottomMargin: filaEntrada.visible ? 44 : 0
            texto: raiz.textoSalida
            vacio: "Aquí sale lo que escriben tus programas. Córrelos con ▶ (o F5)."
        }
        Row {
            id: filaEntrada
            visible: raiz.corriendo
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 6
            x: 10
            spacing: 6
            Text { text: "›"; color: Tema.texto; font.pixelSize: 18; anchors.verticalCenter: parent.verticalCenter }
            Campo {
                id: campoEntrada
                width: raiz.width - 140
                implicitHeight: 30
                mono: true
                placeholderText: "Escribe aquí lo que te pide tu programa y presiona Enter"
                Keys.onReturnPressed: {
                    raiz.agregar("correr", text + "\n")
                    codify.entrada(text)
                    text = ""
                }
            }
            Boton { chico: true; peligro: true; icono: "detener"; texto: "Detener"; onClic: codify.detener() }
        }
    }

    // ── Problemas ─────────────────────────────────────────────────────────────────────────────
    ListView {
        visible: raiz.pestana === "problemas"
        anchors.fill: parent
        anchors.topMargin: 38
        clip: true
        model: raiz.problemas
        ScrollBar.vertical: BarraScroll {}
        delegate: Rectangle {
            required property var modelData
            width: ListView.view.width
            height: col.implicitHeight + 14
            color: zona.containsMouse ? Tema.tarjeta : "transparent"
            Icono { x: 14; y: 9; nombre: "alerta"; width: 15; height: 15; color: Tema.peligro }
            Column {
                id: col
                x: 38
                y: 7
                width: parent.width - 52
                spacing: 2
                Text {
                    text: modelData.titulo + "   línea " + modelData.linea + ", columna " + modelData.columna
                    color: Tema.peligro
                    font.pixelSize: 11
                    font.weight: Font.Bold
                }
                Text { width: parent.width; text: modelData.mensaje; color: Tema.texto; font.pixelSize: 13; wrapMode: Text.WordWrap }
                Text {
                    width: parent.width
                    visible: modelData.pista !== ""
                    text: "Pista: " + modelData.pista
                    color: Tema.suave
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
            }
            MouseArea { id: zona; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: raiz.irAProblema(modelData) }
        }
        Text {
            visible: raiz.problemas.length === 0
            anchors.centerIn: parent
            text: "✓  Sin problemas en este archivo"
            color: Tema.tenue
            font.pixelSize: 13
        }
    }

    // ── Terminal ──────────────────────────────────────────────────────────────────────────────
    Item {
        visible: raiz.pestana === "terminal"
        anchors.fill: parent
        anchors.topMargin: 38
        VistaTexto {
            id: vistaTerminal
            anchors.fill: parent
            anchors.bottomMargin: 44
            texto: raiz.textoTerminal
            vacio: "Escribe un comando abajo (por ejemplo: ls, git status, cargo build). Corre en la carpeta del proyecto."
        }
        Row {
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 6
            x: 10
            spacing: 6
            Text { text: "$"; color: Tema.texto; font.family: Tema.mono; font.pixelSize: 15; anchors.verticalCenter: parent.verticalCenter }
            Campo {
                id: campoTerminal
                property var historial: []
                property int posHistorial: -1
                width: raiz.width - (raiz.terminalOcupada ? 140 : 50)
                implicitHeight: 30
                mono: true
                placeholderText: "comando"
                Keys.onReturnPressed: {
                    if (text.trim() === "") return
                    historial.push(text)
                    posHistorial = historial.length
                    // Antes de mandar: así sale «Detener» (el «cd» lo apaga enseguida).
                    raiz.terminalOcupada = true
                    codify.terminal(text)
                    text = ""
                }
                Keys.onUpPressed: if (posHistorial > 0) { posHistorial--; text = historial[posHistorial] }
                Keys.onDownPressed: {
                    if (posHistorial < historial.length - 1) { posHistorial++; text = historial[posHistorial] }
                    else { posHistorial = historial.length; text = "" }
                }
            }
            Boton { visible: raiz.terminalOcupada; chico: true; peligro: true; icono: "detener"; texto: "Detener"; onClic: codify.detenerTerminal() }
        }
    }
}

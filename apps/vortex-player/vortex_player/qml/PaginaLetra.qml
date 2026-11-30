// 2.4: la letra de lo que suena, como en Spotify: del color de la portada, la línea que suena en blanco,
// las que pasaron tenues y las que vienen oscuras. Se recorre sola al ritmo de la canción; clic en una
// línea salta ahí. Sin tiempos (la de YouTube Music) se muestra completa para leerla.
// Arriba, «Original · Traducción · Pronunciación»: la traducción al español o el romaji van debajo de cada línea,
// más chicos y tenues (solo salen los modos que existen para esa canción; el modo elegido se recuerda).
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Rectangle {
    id: raiz
    signal cerrar()
    property string colorPortada: ""
    readonly property var letra: vp.letra
    readonly property int actual: visible && letra.sincronizada ? vp.lineaActual(rep.posicion) : -1
    readonly property var trad: vp.letraTrad
    readonly property bool hayTrad: !!trad.hayTraduccion
    readonly property bool hayRomaji: !!trad.hayRomaji
    readonly property string modoElegido: vp.ajustes.letra_modo || "original"
    // el modo que de verdad se ve: si el elegido no existe para esta canción, el original
    readonly property string modo: modoElegido === "traduccion" && hayTrad ? "traduccion"
        : modoElegido === "pronunciacion" && hayRomaji ? "pronunciacion" : "original"
    function subtitulo(i) {
        var l = modo === "traduccion" ? trad.traduccion : modo === "pronunciacion" ? trad.romaji : null
        return l && i < l.length ? (l[i] || "") : ""
    }
    // la traducción se pide cuando se ve la letra (de la caché si ya está; si no, en un hilo)
    onVisibleChanged: if (visible) vp.traducirLetra()
    Connections {
        target: vp
        function onLetraChanged() { if (raiz.visible) vp.traducirLetra() }
    }
    color: colorPortada || Tema.realceFuerte
    Behavior on color { ColorAnimation { duration: 600 } }

    function refrescarColor() { colorPortada = vp.colorDe(rep.cancion.ruta || "") }
    Component.onCompleted: refrescarColor()
    Connections {
        target: rep
        function onCambioCancion() { raiz.refrescarColor() }
    }
    Connections {
        target: vp
        function onPortadaLista(r) { if (r === rep.cancion.ruta) raiz.refrescarColor() }
    }

    Rectangle { anchors.fill: parent; color: "black"; opacity: 0.12 }   // un poco más oscuro, para el texto blanco

    BotonIcono {
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.margins: 18
        z: 2
        icono: "cerrar"
        ayuda: "Cerrar la letra"
        onClicked: raiz.cerrar()
    }

    // el selector de modo (solo si hay algo más que el original)
    Rectangle {
        objectName: "selectorLetra"
        visible: raiz.hayTrad || raiz.hayRomaji || raiz.trad.estado === "cargando"
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.margins: 18
        z: 2
        height: 36
        width: filaModos.implicitWidth + 12
        radius: 18
        color: Qt.rgba(0, 0, 0, 0.28)
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.18)
        Row {
            id: filaModos
            anchors.centerIn: parent
            spacing: 2
            Repeater {
                model: [
                    { id: "original", t: "Original", hay: true },
                    { id: "traduccion", t: "Traducción", hay: raiz.hayTrad },
                    { id: "pronunciacion", t: "Pronunciación", hay: raiz.hayRomaji }
                ]
                Rectangle {
                    required property var modelData
                    visible: modelData.hay
                    width: visible ? t.implicitWidth + 24 : 0
                    height: 28
                    radius: 14
                    color: raiz.modo === modelData.id ? "white" : (z.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : "transparent")
                    Behavior on color { ColorAnimation { duration: 140 } }
                    Text { id: t; anchors.centerIn: parent; text: modelData.t; font.pixelSize: 13; font.weight: Font.DemiBold; color: raiz.modo === modelData.id ? "#111" : "white" }
                    MouseArea { id: z; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: vp.ponerModoLetra(modelData.id) }
                }
            }
            Text {
                visible: raiz.trad.estado === "cargando" && !raiz.hayTrad && !raiz.hayRomaji
                anchors.verticalCenter: parent.verticalCenter
                text: "Traduciendo…"
                color: Qt.rgba(1, 1, 1, 0.7)
                font.pixelSize: 13
                leftPadding: 10
                rightPadding: 10
            }
        }
    }

    ListView {
        id: lista
        anchors.fill: parent
        anchors.leftMargin: Math.max(40, (parent.width - 900) / 2)
        anchors.rightMargin: anchors.leftMargin
        topMargin: 60
        bottomMargin: parent.height * 0.5
        clip: true
        spacing: 14
        model: raiz.letra.lineas
        currentIndex: raiz.actual
        // La línea que suena se queda a un tercio de la altura; el recorrido va animado
        highlightRangeMode: raiz.letra.sincronizada && raiz.actual >= 0 ? ListView.ApplyRange : ListView.NoHighlightRange
        preferredHighlightBegin: height * 0.28
        preferredHighlightEnd: height * 0.28 + 60
        highlightMoveDuration: 550
        highlightMoveVelocity: -1
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        delegate: Item {
            id: linea
            required property var modelData
            required property int index
            readonly property string sub: raiz.subtitulo(index)
            width: ListView.view.width
            implicitHeight: col.implicitHeight
            height: implicitHeight
            scale: index === raiz.actual ? 1.03 : 1
            transformOrigin: Item.Left
            Behavior on scale { NumberAnimation { duration: 300; easing.type: Easing.OutBack } }
            Column {
                id: col
                width: parent.width
                spacing: 4
                Text {
                    width: parent.width
                    text: linea.modelData.texto || (raiz.letra.sincronizada ? "♪" : "")
                    wrapMode: Text.WordWrap
                    font.pixelSize: 30
                    font.weight: Font.Bold
                    color: !raiz.letra.sincronizada || index === raiz.actual ? "white"
                        : index < raiz.actual ? Qt.rgba(1, 1, 1, 0.55) : Qt.rgba(0, 0, 0, 0.55)
                    Behavior on color { ColorAnimation { duration: 350 } }
                }
                Text {
                    visible: linea.sub !== ""
                    width: parent.width
                    text: linea.sub
                    wrapMode: Text.WordWrap
                    font.pixelSize: 19
                    font.weight: Font.Medium
                    font.italic: raiz.modo === "pronunciacion"
                    color: !raiz.letra.sincronizada || index === raiz.actual ? Qt.rgba(1, 1, 1, 0.78)
                        : index < raiz.actual ? Qt.rgba(1, 1, 1, 0.36) : Qt.rgba(0, 0, 0, 0.42)
                    Behavior on color { ColorAnimation { duration: 350 } }
                }
            }
            MouseArea {
                anchors.fill: parent
                enabled: raiz.letra.sincronizada && linea.modelData.ms >= 0
                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                hoverEnabled: true
                onClicked: rep.buscar(linea.modelData.ms / 1000)
            }
        }
    }

    ColumnLayout {
        anchors.centerIn: parent
        visible: !raiz.letra.lineas || raiz.letra.lineas.length === 0
        spacing: 10
        Icono { Layout.alignment: Qt.AlignHCenter; Layout.preferredWidth: 46; Layout.preferredHeight: 46; nombre: "letra"; color: "white"; trazo: 1.5 }
        Text {
            Layout.alignment: Qt.AlignHCenter
            text: !rep.cancion.ruta ? "Toca una canción para ver su letra"
                : raiz.letra.buscando ? "Buscando la letra…"
                : raiz.letra.error ? raiz.letra.error
                : "No encontré la letra de esta canción"
            color: "white"
            font.pixelSize: 20
            font.weight: Font.DemiBold
        }
    }
}

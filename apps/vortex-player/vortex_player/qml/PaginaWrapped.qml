// Tu 2026 (Wrapped): tu año en pantallas tipo historias, a pantalla completa dentro de la ventana. Arriba, la
// barra de progreso; pasan solas cada ~6 s, un clic a la derecha adelanta, a la izquierda regresa, Esc sale.
// El fondo es la portada de la canción de cada pantalla (muy desenfocada, como el fondo vivo) y cada cosa
// entra con su animación. Al final, «Tocar tu top 2026» arma la playlist y la toca.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Effects
import QtQuick.Layouts

Item {
    id: raiz
    objectName: "paginaWrapped"
    property bool abierto: false
    signal cerrar()
    readonly property var w: vp.wrappedDatos
    readonly property bool hayDatos: !!w.anio && (w.minutos > 0 || (w.topCanciones || []).length > 0)
    readonly property int total: hayDatos ? 8 : 1
    property int pantalla: 0
    property real progreso: 0
    property real t: 0                    // la entrada de lo que se ve: 0 → 1
    property bool pausado: false
    readonly property int duracionPantalla: 6000
    readonly property var canciones: w.topCanciones || []
    readonly property var artistas: w.topArtistas || []

    visible: opacity > 0
    opacity: abierto ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: 320; easing.type: Easing.OutCubic } }
    onAbiertoChanged: {
        if (abierto) { pantalla = 0; progreso = 0; entrada.restart(); avance.restart() ; fondo.poner(rutaDe(0)) }
        else avance.stop()
    }
    onPantallaChanged: { progreso = 0; entrada.restart(); avance.restart(); fondo.poner(rutaDe(pantalla)) }

    function irAPantalla(i) { pantalla = Math.max(0, Math.min(total - 1, i)) }
    function siguiente() { if (pantalla < total - 1) pantalla++; else progreso = 1 }
    function anterior() { if (pantalla > 0) pantalla-- ; else { progreso = 0; avance.restart() } }

    // la portada que le toca a cada pantalla
    function rutaDe(p) {
        var c = canciones, a = artistas
        if (p === 0 || p === 2 || p === 1) return c.length > 0 ? c[0].ruta : ""
        if (p === 3) return c.length > 1 ? c[1].ruta : (c.length > 0 ? c[0].ruta : "")
        if (p === 4) return a.length > 0 && a[0].ruta ? a[0].ruta : (c.length > 2 ? c[2].ruta : (c.length > 0 ? c[0].ruta : ""))
        if (p === 5) return c.length > 3 ? c[3].ruta : (c.length > 0 ? c[0].ruta : "")
        if (p === 6) return c.length > 4 ? c[4].ruta : (c.length > 0 ? c[0].ruta : "")
        return c.length > 0 ? c[0].ruta : ""
    }
    // el avance de un elemento de la pantalla (k de n), con la salida suave
    function paso(k) {
        var p = Math.max(0, Math.min(1, (t - k * 0.11) / 0.55))
        return 1 - Math.pow(1 - p, 3)
    }
    function entero(n) { return Math.round(n).toLocaleString(Qt.locale("es_MX"), "f", 0) }
    function momentoDelDia() {
        var h = w.horaTop
        if (w.nocturno) return "Eres de noche"
        if (h >= 5 && h < 12) return "Eres de mañanas"
        if (h >= 12 && h < 20) return "Eres de tardes"
        return "Eres de noche"
    }

    NumberAnimation { id: entrada; target: raiz; property: "t"; from: 0; to: 1; duration: 1500; easing.type: Easing.Linear }
    NumberAnimation {
        id: avance
        target: raiz
        property: "progreso"
        from: 0; to: 1
        duration: raiz.duracionPantalla
        running: false
        paused: raiz.pausado
        onFinished: if (raiz.pantalla < raiz.total - 1) raiz.pantalla++
    }

    // --- el fondo: la portada muy desenfocada, con fundido entre pantallas ---
    Rectangle { anchors.fill: parent; color: "#050505" }
    Item {
        id: fondo
        anchors.fill: parent
        clip: true
        property bool usaB: false
        function poner(ruta) {
            var u = ruta ? vp.portada(ruta) : ""
            if (u === "") { a.opacity = 0; b.opacity = 0; return }
            if (usaB) { a.fuente = u; a.opacity = 1; b.opacity = 0 } else { b.fuente = u; b.opacity = 1; a.opacity = 0 }
            usaB = !usaB
        }
        component Capa: Item {
            id: capa
            property string fuente: ""
            property real fase: 0
            anchors.fill: parent
            opacity: 0
            Behavior on opacity { NumberAnimation { duration: 900; easing.type: Easing.InOutQuad } }
            Item {
                width: 128; height: 128
                anchors.centerIn: parent
                scale: Math.max(capa.width, capa.height) * 1.7 / 128
                layer.enabled: capa.fuente !== "" && GraphicsInfo.api !== GraphicsInfo.Software
                layer.smooth: true
                layer.effect: MultiEffect { blurEnabled: true; blurMax: 48; blur: 1.0; saturation: 0.75; brightness: 0.06 }
                Image { anchors.fill: parent; source: capa.fuente; fillMode: Image.PreserveAspectCrop; sourceSize.width: 64; sourceSize.height: 64; asynchronous: true; cache: true }
                RotationAnimation on rotation { running: raiz.visible && raiz.abierto; loops: Animation.Infinite; from: capa.fase; to: capa.fase + 360; duration: 70000 }
            }
        }
        Capa { id: a; fase: 20 }
        Capa { id: b; fase: 200 }
        Rectangle { anchors.fill: parent; color: Qt.rgba(0, 0, 0, 0.38) }
        Rectangle { anchors.fill: parent; gradient: Gradient { GradientStop { position: 0; color: Qt.rgba(0, 0, 0, 0.35) } GradientStop { position: 0.3; color: "transparent" } GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0.45) } } }
    }

    // --- clic: izquierda regresa, derecha adelanta ---
    MouseArea {
        anchors.fill: parent
        onPressed: raiz.pausado = true
        onReleased: raiz.pausado = false
        onCanceled: raiz.pausado = false
        onClicked: (m) => { if (m.x < width * 0.28) raiz.anterior(); else raiz.siguiente() }
    }

    // --- las pantallas ---
    Item {
        anchors.fill: parent
        anchors.topMargin: 56
        anchors.bottomMargin: 24
        anchors.leftMargin: 40
        anchors.rightMargin: 40

        // sin datos todavía
        ColumnLayout {
            visible: !raiz.hayDatos
            anchors.centerIn: parent
            spacing: 12
            Icono { Layout.alignment: Qt.AlignHCenter; Layout.preferredWidth: 64; Layout.preferredHeight: 64; nombre: "chispa"; color: "white" }
            Text { Layout.alignment: Qt.AlignHCenter; text: "Tu año apenas empieza"; color: "white"; font.pixelSize: 40; font.weight: Font.ExtraBold }
            Text { Layout.alignment: Qt.AlignHCenter; text: "Escucha un poco más de música y aquí verás tu año."; color: Qt.rgba(1, 1, 1, 0.75); font.pixelSize: 18 }
        }

        // 0 · portada del año
        Item {
            anchors.fill: parent
            visible: raiz.hayDatos && raiz.pantalla === 0
            Column {
                anchors.centerIn: parent
                spacing: 14
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "TU"
                    color: Qt.rgba(1, 1, 1, 0.85)
                    font.pixelSize: 34; font.weight: Font.Bold; font.letterSpacing: 14
                    opacity: raiz.paso(0); transform: Translate { y: (1 - raiz.paso(0)) * 50 }
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: raiz.w.anio || ""
                    color: "white"
                    font.pixelSize: 230; font.weight: Font.Black; font.letterSpacing: -8
                    opacity: raiz.paso(1)
                    scale: 0.55 + 0.45 * raiz.paso(1)
                    transform: Translate { y: (1 - raiz.paso(1)) * 90 }
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: "en Vortex Player"
                    color: Qt.rgba(1, 1, 1, 0.85)
                    font.pixelSize: 26; font.weight: Font.DemiBold
                    opacity: raiz.paso(3); transform: Translate { y: (1 - raiz.paso(3)) * 30 }
                }
            }
        }

        // 1 · minutos
        Item {
            anchors.fill: parent
            visible: raiz.hayDatos && raiz.pantalla === 1
            Column {
                anchors.centerIn: parent
                spacing: 8
                width: parent.width
                Text {
                    width: parent.width; horizontalAlignment: Text.AlignHCenter
                    text: "Este año escuchaste"
                    color: Qt.rgba(1, 1, 1, 0.85); font.pixelSize: 26; font.weight: Font.DemiBold
                    opacity: raiz.paso(0); transform: Translate { y: (1 - raiz.paso(0)) * 40 }
                }
                Text {
                    objectName: "wMinutos"
                    width: parent.width; horizontalAlignment: Text.AlignHCenter
                    text: raiz.entero((raiz.w.minutos || 0) * raiz.paso(1))
                    color: "white"; font.pixelSize: 190; font.weight: Font.Black; font.letterSpacing: -6
                    font.features: { "tnum": 1 }
                    opacity: raiz.paso(1)
                    scale: 0.8 + 0.2 * raiz.paso(1)
                }
                Text {
                    width: parent.width; horizontalAlignment: Text.AlignHCenter
                    text: "minutos de música"
                    color: "white"; font.pixelSize: 38; font.weight: Font.Bold
                    opacity: raiz.paso(3); transform: Translate { y: (1 - raiz.paso(3)) * 30 }
                }
                Text {
                    width: parent.width; horizontalAlignment: Text.AlignHCenter
                    topPadding: 12
                    text: "en " + (raiz.w.dias || 0) + (raiz.w.dias === 1 ? " día" : " días") + " distintos · " + raiz.entero(raiz.w.distintas || 0) + " canciones diferentes"
                    color: Qt.rgba(1, 1, 1, 0.78); font.pixelSize: 20
                    opacity: raiz.paso(5)
                }
            }
        }

        // 2 · tu canción n.º 1
        Item {
            anchors.fill: parent
            visible: raiz.hayDatos && raiz.pantalla === 2
            Row {
                anchors.centerIn: parent
                spacing: 56
                Item {
                    width: 330; height: 330
                    anchors.verticalCenter: parent.verticalCenter
                    opacity: raiz.paso(0)
                    scale: 0.6 + 0.4 * raiz.paso(0)
                    rotation: (1 - raiz.paso(0)) * -14
                    Rectangle { anchors.fill: parent; anchors.topMargin: 16; anchors.leftMargin: -6; anchors.rightMargin: -6; anchors.bottomMargin: -16; radius: 20; color: Qt.rgba(0, 0, 0, 0.45) }
                    Portada { anchors.fill: parent; radio: 16; ruta: raiz.canciones.length > 0 ? raiz.canciones[0].ruta : "" }
                }
                Column {
                    width: Math.max(300, raiz.width - 80 - 330 - 56 - 80)
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8
                    Text { text: "TU CANCIÓN N.º 1"; color: Qt.rgba(1, 1, 1, 0.8); font.pixelSize: 16; font.weight: Font.Bold; font.letterSpacing: 4; opacity: raiz.paso(1); transform: Translate { x: (1 - raiz.paso(1)) * -60 } }
                    Text { width: parent.width; text: raiz.canciones.length > 0 ? raiz.canciones[0].titulo : ""; color: "white"; font.pixelSize: 60; font.weight: Font.Black; font.letterSpacing: -1.5; wrapMode: Text.WordWrap; maximumLineCount: 3; elide: Text.ElideRight; opacity: raiz.paso(2); transform: Translate { x: (1 - raiz.paso(2)) * -90 } }
                    Text { width: parent.width; text: raiz.canciones.length > 0 ? raiz.canciones[0].artista : ""; color: Qt.rgba(1, 1, 1, 0.88); font.pixelSize: 26; font.weight: Font.DemiBold; elide: Text.ElideRight; opacity: raiz.paso(3); transform: Translate { x: (1 - raiz.paso(3)) * -60 } }
                    Text { topPadding: 14; text: raiz.canciones.length > 0 ? "La escuchaste " + raiz.canciones[0].veces + (raiz.canciones[0].veces === 1 ? " vez" : " veces") : ""; color: "white"; font.pixelSize: 30; font.weight: Font.Bold; opacity: raiz.paso(5); scale: 0.8 + 0.2 * raiz.paso(5); transformOrigin: Item.Left }
                }
            }
        }

        // 3 · top 5 canciones
        Item {
            anchors.fill: parent
            visible: raiz.hayDatos && raiz.pantalla === 3
            Column {
                anchors.centerIn: parent
                width: Math.min(parent.width, 820)
                spacing: 12
                Text { text: "Tus 5 canciones del año"; color: "white"; font.pixelSize: 44; font.weight: Font.Black; font.letterSpacing: -1; opacity: raiz.paso(0); transform: Translate { y: (1 - raiz.paso(0)) * 30 } bottomPadding: 10 }
                Repeater {
                    model: raiz.canciones.slice(0, 5)
                    Rectangle {
                        required property var modelData
                        required property int index
                        width: parent.width; height: 74
                        radius: 16
                        color: Qt.rgba(1, 1, 1, 0.11)
                        border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.16)
                        opacity: raiz.paso(index + 1)
                        transform: Translate { x: (1 - raiz.paso(index + 1)) * 140 }
                        RowLayout {
                            anchors.fill: parent; anchors.leftMargin: 18; anchors.rightMargin: 20; spacing: 16
                            Text { text: index + 1; color: "white"; font.pixelSize: 34; font.weight: Font.Black; Layout.preferredWidth: 36; horizontalAlignment: Text.AlignHCenter }
                            Portada { Layout.preferredWidth: 52; Layout.preferredHeight: 52; radio: 8; ruta: modelData.ruta }
                            ColumnLayout {
                                Layout.fillWidth: true; spacing: 0
                                Text { Layout.fillWidth: true; text: modelData.titulo; color: "white"; font.pixelSize: 20; font.weight: Font.Bold; elide: Text.ElideRight }
                                Text { Layout.fillWidth: true; text: modelData.artista; color: Qt.rgba(1, 1, 1, 0.75); font.pixelSize: 14; elide: Text.ElideRight }
                            }
                            Text { text: modelData.veces + (modelData.veces === 1 ? " vez" : " veces"); color: Qt.rgba(1, 1, 1, 0.8); font.pixelSize: 15; font.weight: Font.DemiBold }
                        }
                    }
                }
            }
        }

        // 4 · top 5 artistas
        Item {
            anchors.fill: parent
            visible: raiz.hayDatos && raiz.pantalla === 4
            Column {
                anchors.centerIn: parent
                spacing: 34
                width: parent.width
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: "Tus artistas del año"; color: "white"; font.pixelSize: 44; font.weight: Font.Black; font.letterSpacing: -1; opacity: raiz.paso(0); transform: Translate { y: (1 - raiz.paso(0)) * 30 } }
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 30
                    Repeater {
                        model: raiz.artistas.slice(0, 5)
                        Column {
                            required property var modelData
                            required property int index
                            spacing: 10
                            opacity: raiz.paso(index + 1)
                            scale: 0.6 + 0.4 * raiz.paso(index + 1)
                            transform: Translate { y: (1 - raiz.paso(index + 1)) * 80 }
                            Item {
                                width: index === 0 ? 190 : 140; height: width
                                anchors.horizontalCenter: parent.horizontalCenter
                                Rectangle { anchors.fill: parent; anchors.topMargin: 8; radius: width / 2; color: Qt.rgba(0, 0, 0, 0.4) }
                                Portada { anchors.fill: parent; radio: width / 2; ruta: modelData.ruta || "" }
                                Text { anchors.right: parent.right; anchors.bottom: parent.bottom; text: index + 1; color: "white"; font.pixelSize: 26; font.weight: Font.Black; style: Text.Outline; styleColor: Qt.rgba(0, 0, 0, 0.6) }
                            }
                            Text { width: index === 0 ? 190 : 140; horizontalAlignment: Text.AlignHCenter; text: modelData.artista; color: "white"; font.pixelSize: index === 0 ? 22 : 17; font.weight: Font.Bold; elide: Text.ElideRight }
                            Text { width: index === 0 ? 190 : 140; horizontalAlignment: Text.AlignHCenter; text: Tema.minutos(modelData.minutos); color: Qt.rgba(1, 1, 1, 0.75); font.pixelSize: 14 }
                        }
                    }
                }
            }
        }

        // 5 · tu mes
        Item {
            anchors.fill: parent
            visible: raiz.hayDatos && raiz.pantalla === 5
            Column {
                anchors.centerIn: parent
                width: parent.width
                spacing: 6
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: "Tu mes con más música fue"; color: Qt.rgba(1, 1, 1, 0.85); font.pixelSize: 26; font.weight: Font.DemiBold; opacity: raiz.paso(0); transform: Translate { y: (1 - raiz.paso(0)) * 40 } }
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: (raiz.w.mesNombre || "").toUpperCase(); color: "white"; font.pixelSize: 140; font.weight: Font.Black; font.letterSpacing: -3; opacity: raiz.paso(1); scale: 0.7 + 0.3 * raiz.paso(1) }
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: Tema.minutos(raiz.w.mesTopMinutos || 0) + " de música"; color: "white"; font.pixelSize: 28; font.weight: Font.Bold; opacity: raiz.paso(3) }
                // los 12 meses
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    topPadding: 30
                    spacing: 12
                    Repeater {
                        model: raiz.w.minutosPorMes || []
                        Column {
                            required property var modelData
                            required property int index
                            spacing: 6
                            readonly property real maximo: Math.max(1, Math.max.apply(null, raiz.w.minutosPorMes || [1]))
                            Item {
                                width: 34; height: 120
                                Rectangle {
                                    anchors.bottom: parent.bottom
                                    width: parent.width
                                    height: Math.max(4, 120 * (modelData / parent.parent.maximo) * raiz.paso(2 + index * 0.35))
                                    radius: 8
                                    color: index + 1 === raiz.w.mesTop ? "white" : Qt.rgba(1, 1, 1, 0.38)
                                }
                            }
                            Text { width: 34; horizontalAlignment: Text.AlignHCenter; text: ["E", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"][index]; color: index + 1 === raiz.w.mesTop ? "white" : Qt.rgba(1, 1, 1, 0.6); font.pixelSize: 14; font.weight: Font.Bold }
                        }
                    }
                }
            }
        }

        // 6 · tu hora
        Item {
            anchors.fill: parent
            visible: raiz.hayDatos && raiz.pantalla === 6
            Column {
                anchors.centerIn: parent
                width: parent.width
                spacing: 8
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: "Tu hora favorita para escuchar"; color: Qt.rgba(1, 1, 1, 0.85); font.pixelSize: 26; font.weight: Font.DemiBold; opacity: raiz.paso(0); transform: Translate { y: (1 - raiz.paso(0)) * 40 } }
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: raiz.w.horaTexto || ""; color: "white"; font.pixelSize: 190; font.weight: Font.Black; font.letterSpacing: -5; opacity: raiz.paso(1); scale: 0.7 + 0.3 * raiz.paso(1) }
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: raiz.momentoDelDia(); color: "white"; font.pixelSize: 46; font.weight: Font.Bold; opacity: raiz.paso(3); transform: Translate { y: (1 - raiz.paso(3)) * 30 } }
            }
        }

        // 7 · el resumen
        Item {
            anchors.fill: parent
            visible: raiz.hayDatos && raiz.pantalla === 7
            Column {
                anchors.centerIn: parent
                width: Math.min(parent.width, 780)
                spacing: 16
                Text { text: "Tu " + (raiz.w.anio || "") + ", en resumen"; color: "white"; font.pixelSize: 44; font.weight: Font.Black; font.letterSpacing: -1; opacity: raiz.paso(0); transform: Translate { y: (1 - raiz.paso(0)) * 30 } }
                Grid {
                    width: parent.width
                    columns: 2
                    spacing: 12
                    Repeater {
                        model: [
                            { t: "Minutos", v: raiz.entero(raiz.w.minutos || 0) },
                            { t: "Tu canción n.º 1", v: raiz.canciones.length > 0 ? raiz.canciones[0].titulo : "—" },
                            { t: "Tu artista n.º 1", v: raiz.artistas.length > 0 ? raiz.artistas[0].artista : "—" },
                            { t: "Tu mes", v: (raiz.w.mesNombre || "—").charAt(0).toUpperCase() + (raiz.w.mesNombre || "—").slice(1) + (raiz.w.horaTexto ? " · " + raiz.w.horaTexto : "") }
                        ]
                        Rectangle {
                            required property var modelData
                            required property int index
                            width: (parent.width - 12) / 2; height: 96
                            radius: 18
                            color: Qt.rgba(1, 1, 1, 0.12)
                            border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.18)
                            opacity: raiz.paso(index + 1)
                            scale: 0.9 + 0.1 * raiz.paso(index + 1)
                            Column {
                                anchors.fill: parent; anchors.margins: 16; spacing: 4
                                Text { text: modelData.t; color: Qt.rgba(1, 1, 1, 0.75); font.pixelSize: 13; font.weight: Font.DemiBold; font.letterSpacing: 1 }
                                Text { width: parent.width; text: modelData.v; color: "white"; font.pixelSize: 28; font.weight: Font.Black; elide: Text.ElideRight }
                            }
                        }
                    }
                }
                Row {
                    spacing: 12
                    topPadding: 8
                    opacity: raiz.paso(5)
                    Boton { objectName: "tocarTop"; text: "Tocar tu top " + (raiz.w.anio || ""); icono: "play"; grande: true; onClicked: { vp.tocarTop(); raiz.cerrar() } }
                    Boton { text: "Volver a verlo"; tipo: "secundario"; grande: true; onClicked: raiz.irAPantalla(0) }
                }
            }
        }
    }

    // --- la barra de progreso (arriba) y cerrar ---
    Row {
        id: barras
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 18
        anchors.rightMargin: 70
        spacing: 6
        Repeater {
            model: raiz.total
            Rectangle {
                required property int index
                width: (barras.width - (raiz.total - 1) * 6) / raiz.total
                height: 4
                radius: 2
                color: Qt.rgba(1, 1, 1, 0.28)
                Rectangle {
                    height: parent.height; radius: 2
                    color: "white"
                    width: parent.width * (index < raiz.pantalla ? 1 : index === raiz.pantalla ? raiz.progreso : 0)
                }
            }
        }
    }
    BotonIcono {
        objectName: "cerrarWrapped"
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.margins: 12
        icono: "cerrar"; tam: 36; ayuda: "Salir (Esc)"
        onClicked: raiz.cerrar()
    }
    Shortcut { sequence: "Escape"; enabled: raiz.abierto; onActivated: raiz.cerrar() }
    Shortcut { sequence: "Right"; enabled: raiz.abierto; onActivated: raiz.siguiente() }
    Shortcut { sequence: "Left"; enabled: raiz.abierto; onActivated: raiz.anterior() }
}

// Inicio (lo primero al abrir, como en Spotify): saludo por hora, chips, tus recientes en cuadrícula 4×2 y
// los estantes «Hecho para ti», «Tus playlists» y «Lo nuevo de tus artistas». Todo sale de lo que el puente ya
// da (playlists, mezcla del día, «Para ti», novedades); cada bloque entra con una animación suave.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Flickable {
    id: raiz
    signal abrirPlaylist(int pid)
    signal irA(string pagina)

    contentHeight: columna.implicitHeight + 56
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    ScrollBar.vertical: ScrollBar {}

    property string filtro: "todo"      // todo | musica | playlists | artistas
    readonly property bool hayMusica: vp.totales.cuantas > 0 || vp.playlists.length > 0
    readonly property int ancho: Math.min(raiz.width - 56, 1400)

    readonly property string saludo: {
        var h = new Date().getHours()
        var s = h >= 5 && h < 12 ? "Buenos días" : h >= 12 && h < 19 ? "Buenas tardes" : "Buenas noches"
        var n = vp.nube && vp.nube.nombre ? String(vp.nube.nombre).split(" ")[0] : ""
        return n ? s + ", " + n : s
    }

    // --- lo de «recientes»: me gusta, la mezcla del día y las playlists (luego, lo último que tocaste) ---
    function recientes() {
        var r = [], pl = vp.playlists || []
        for (var i = 0; i < pl.length; i++)
            if (pl[i].meGusta) r.push({ tipo: "playlist", id: pl[i].id, nombre: pl[i].nombre, rutas: pl[i].portadas || [], meGusta: true })
        if (raiz.filtro !== "playlists" && vp.mezcla.cuantas > 0)
            r.push({ tipo: "mezcla", id: -2, nombre: "Tu mezcla del día", rutas: vp.mezcla.portadas || [], meGusta: false })
        for (var j = 0; j < pl.length; j++)
            if (!pl[j].meGusta) r.push({ tipo: "playlist", id: pl[j].id, nombre: pl[j].nombre, rutas: pl[j].portadas || [], meGusta: false })
        if (r.length < 8 && vp.totales.cuantas > 0)
            r.push({ tipo: "biblioteca", id: -1, nombre: "Tus canciones", rutas: vp.totales.primera ? [vp.totales.primera] : [], meGusta: false })
        return r.slice(0, 8)
    }
    function tocarReciente(c) {
        if (c.tipo === "mezcla") vp.tocarMezcla()
        else { vp.verPlaylist(c.id); if (rep.aleatorio) rep.alternarAleatorio(); vp.tocar(0) }
    }
    function abrirReciente(c) {
        if (c.tipo === "mezcla") vp.tocarMezcla()
        else raiz.abrirPlaylist(c.id)
    }

    Component.onCompleted: { vp.recomendarParaTi(false); vp.revisarNovedades() }

    // Un bloque de la página: entra subiendo y apareciendo, cada uno un poco después del anterior.
    component Bloque: ColumnLayout {
        id: bloque
        property int orden: 0
        Layout.fillWidth: true
        opacity: 0
        transform: Translate { id: sube; y: 22 }
        ParallelAnimation {
            running: true
            PauseAnimation { duration: 60 + bloque.orden * 90 }
            NumberAnimation { target: bloque; property: "opacity"; to: 1; duration: 420; easing.type: Easing.OutCubic }
            NumberAnimation { target: sube; property: "y"; to: 0; duration: 520; easing.type: Easing.OutCubic }
        }
    }

    component Chip: Rectangle {
        id: chip
        property string texto: ""
        property bool elegido: false
        signal pulsado()
        implicitHeight: 34
        implicitWidth: t.implicitWidth + 32
        radius: 17
        color: elegido ? Tema.texto : zonaChip.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : Qt.rgba(1, 1, 1, 0.09)
        Behavior on color { ColorAnimation { duration: 140 } }
        Text { id: t; anchors.centerIn: parent; text: chip.texto; color: chip.elegido ? Tema.fondo : Tema.texto; font.pixelSize: 13; font.weight: Font.DemiBold }
        MouseArea { id: zonaChip; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: chip.pulsado() }
    }

    // Una tarjeta de estante: portada cuadrada (o redonda), título, subtítulo y el botón de tocar al pasar el ratón.
    component Tarjeta: Rectangle {
        id: tarj
        property var rutas: []
        property string url: ""
        property bool meGusta: false
        property string titulo: ""
        property string detalle: ""
        signal tocar()
        signal abrir()
        implicitWidth: 172
        implicitHeight: 238
        radius: 12
        color: zonaTarj.containsMouse ? Tema.tarjetaHover : "transparent"
        Behavior on color { ColorAnimation { duration: 160 } }
        MouseArea { id: zonaTarj; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: tarj.abrir() }
        Column {
            x: 12; y: 12
            width: parent.width - 24
            spacing: 8
            Item {
                width: parent.width; height: width
                scale: zonaTarj.containsMouse ? 1.0 : 0.985
                Behavior on scale { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
                Rectangle { anchors.fill: parent; anchors.topMargin: 6; radius: 9; color: Qt.rgba(0, 0, 0, 0.28) }
                Mosaico { visible: tarj.url === ""; anchors.fill: parent; radio: 8; rutas: tarj.rutas; meGusta: tarj.meGusta }
                Portada { visible: tarj.url !== ""; anchors.fill: parent; radio: 8; url: tarj.url }
                BotonIcono {
                    anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 8
                    opacity: zonaTarj.containsMouse ? 1 : 0
                    visible: opacity > 0
                    transform: Translate { y: zonaTarj.containsMouse ? 0 : 8; Behavior on y { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } } }
                    Behavior on opacity { NumberAnimation { duration: 180 } }
                    icono: "play"; relleno: true; tam: 44; ayuda: "Tocar"
                    onClicked: tarj.tocar()
                }
            }
            Text { width: parent.width; text: tarj.titulo; color: Tema.texto; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
            Text { width: parent.width; text: tarj.detalle; color: Tema.suave; font.pixelSize: 12; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight }
        }
    }

    component Estante: Item {
        id: estante
        property string titulo: ""
        property string subtitulo: ""
        default property alias tarjetas: fila.data
        Layout.fillWidth: true
        implicitHeight: 40 + 246
        Column {
            anchors.fill: parent
            spacing: 6
            Row {
                spacing: 12
                Text { text: estante.titulo; color: Tema.texto; font.pixelSize: 23; font.weight: Font.Bold }
                Text { visible: estante.subtitulo !== ""; anchors.bottom: parent.bottom; anchors.bottomMargin: 3; text: estante.subtitulo; color: Tema.tenue; font.pixelSize: 12 }
            }
            Flickable {
                width: parent.width; height: 246
                contentWidth: fila.width
                flickableDirection: Flickable.HorizontalFlick
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                Row { id: fila; spacing: 4 }
            }
        }
    }

    ColumnLayout {
        id: columna
        x: 28
        y: 32
        width: raiz.ancho
        spacing: 22

        // --- saludo y chips ---
        Bloque {
            orden: 0
            spacing: 16
            Text { text: raiz.saludo; color: Tema.texto; font.pixelSize: 36; font.weight: Font.ExtraBold; font.letterSpacing: -0.6 }
            RowLayout {
                spacing: 8
                Repeater {
                    model: [{ id: "todo", t: "Todo" }, { id: "musica", t: "Música" }, { id: "playlists", t: "Playlists" }, { id: "artistas", t: "Artistas" }]
                    Chip { required property var modelData; texto: modelData.t; elegido: raiz.filtro === modelData.id; onPulsado: raiz.filtro = modelData.id }
                }
            }
        }

        // --- la biblioteca está vacía ---
        Bloque {
            orden: 1
            visible: !raiz.hayMusica
            Cristal {
                Layout.fillWidth: true
                implicitHeight: 190
                radio: 20
                solido: Tema.tarjeta
                ColumnLayout {
                    anchors.centerIn: parent
                    spacing: 10
                    Text { Layout.alignment: Qt.AlignHCenter; text: "Aquí empieza tu música"; color: Tema.texto; font.pixelSize: 22; font.weight: Font.Bold }
                    Text { Layout.alignment: Qt.AlignHCenter; text: "Agrega tus archivos o busca canciones para bajarlas."; color: Tema.suave; font.pixelSize: 14 }
                    Boton { Layout.alignment: Qt.AlignHCenter; Layout.topMargin: 6; text: "Buscar música"; icono: "buscar"; grande: true; onClicked: raiz.irA("agregar") }
                }
            }
        }

        // --- «Tu resumen» de la semana (una vez por semana) ---
        Bloque {
            orden: 1
            visible: !!vp.resumen.aviso && raiz.filtro !== "artistas"
            Cristal {
                Layout.fillWidth: true
                implicitHeight: 76
                radio: 16
                solido: Tema.tarjeta
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { vp.resumenVisto(); raiz.irA("ajustes") } }
                RowLayout {
                    anchors.fill: parent; anchors.leftMargin: 20; anchors.rightMargin: 16
                    spacing: 14
                    Icono { Layout.preferredWidth: 26; Layout.preferredHeight: 26; nombre: "resumen"; color: Tema.texto }
                    ColumnLayout {
                        Layout.fillWidth: true; spacing: 2
                        Text { text: "Tu resumen de la semana pasada ya está"; color: Tema.texto; font.pixelSize: 15; font.weight: Font.DemiBold }
                        Text { text: "Mira cuánto escuchaste y qué fue lo que más."; color: Tema.suave; font.pixelSize: 12 }
                    }
                    Boton { text: "Verlo"; tipo: "secundario"; onClicked: { vp.resumenVisto(); raiz.irA("ajustes") } }
                }
            }
        }

        // --- recientes: 4×2 ---
        Bloque {
            orden: 1
            visible: raiz.hayMusica && (raiz.filtro === "todo" || raiz.filtro === "playlists")
            Grid {
                id: cuadricula
                Layout.fillWidth: true
                columns: raiz.ancho < 760 ? 2 : 4
                spacing: 10
                readonly property real anchoTile: (width - spacing * (columns - 1)) / columns
                Repeater {
                    model: raiz.recientes()
                    delegate: Rectangle {
                        id: tile
                        required property var modelData
                        width: cuadricula.anchoTile
                        height: 60
                        radius: 10
                        color: zonaTile.containsMouse ? Tema.tarjetaHover : Tema.tarjeta
                        border.width: Tema.vidrio ? 1 : 0
                        border.color: Qt.rgba(1, 1, 1, 0.08)
                        clip: true
                        Behavior on color { ColorAnimation { duration: 140 } }
                        MouseArea { id: zonaTile; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: raiz.abrirReciente(tile.modelData) }
                        RowLayout {
                            anchors.fill: parent
                            spacing: 14
                            Mosaico { Layout.preferredWidth: 60; Layout.preferredHeight: 60; radio: 0; rutas: tile.modelData.rutas; meGusta: tile.modelData.meGusta }
                            Text { Layout.fillWidth: true; text: tile.modelData.nombre; color: Tema.texto; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
                        }
                        BotonIcono {
                            anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                            opacity: zonaTile.containsMouse ? 1 : 0
                            Behavior on opacity { NumberAnimation { duration: 160 } }
                            visible: opacity > 0
                            icono: "play"; relleno: true; tam: 36; ayuda: "Tocar"
                            onClicked: raiz.tocarReciente(tile.modelData)
                        }
                    }
                }
            }
        }

        // --- Hecho para ti: la mezcla del día y lo que sugiere «Para ti» ---
        Bloque {
            orden: 2
            visible: (vp.mezcla.cuantas > 0 || vp.paraTi.length > 0) && (raiz.filtro === "todo" || raiz.filtro === "musica")
            Estante {
                titulo: "Hecho para ti"
                Tarjeta {
                    visible: vp.mezcla.cuantas > 0
                    rutas: vp.mezcla.portadas || []
                    titulo: "Tu mezcla del día"
                    detalle: vp.mezcla.cuantas + " canciones · lo que más escuchas" + (vp.mezcla.nuevas ? " y " + vp.mezcla.nuevas + " parecidas" : "")
                    onTocar: vp.tocarMezcla()
                    onAbrir: vp.tocarMezcla()
                }
                Repeater {
                    model: vp.paraTi
                    Tarjeta {
                        required property var modelData
                        required property int index
                        url: modelData.portada || ""
                        titulo: modelData.titulo
                        detalle: [modelData.artistas, "Para ti"].filter(x => x).join(" · ")
                        onTocar: vp.escucharParaTi(index)
                        onAbrir: vp.escucharParaTi(index)
                    }
                }
            }
        }

        // --- Tus playlists ---
        Bloque {
            orden: 3
            visible: vp.playlists.length > 0 && (raiz.filtro === "todo" || raiz.filtro === "playlists")
            Estante {
                titulo: "Tus playlists"
                Repeater {
                    model: vp.playlists
                    Tarjeta {
                        required property var modelData
                        rutas: modelData.portadas || []
                        meGusta: !!modelData.meGusta
                        titulo: modelData.nombre
                        detalle: (modelData.url ? "Importada" : "Playlist") + " · " + modelData.canciones + (modelData.canciones === 1 ? " canción" : " canciones")
                        onTocar: raiz.tocarReciente({ tipo: "playlist", id: modelData.id })
                        onAbrir: raiz.abrirPlaylist(modelData.id)
                    }
                }
            }
        }

        // --- Lo nuevo de tus artistas ---
        Bloque {
            orden: 4
            visible: vp.novedades.length > 0 && raiz.filtro !== "playlists"
            Estante {
                titulo: "Lo nuevo de tus artistas"
                Repeater {
                    model: vp.novedades
                    Tarjeta {
                        required property var modelData
                        url: modelData.portada || ""
                        titulo: modelData.titulo
                        detalle: [modelData.tipo, modelData.anio || "", modelData.artista].filter(x => x).join(" · ")
                        onTocar: vp.lanzamiento(modelData.id, "tocar")
                        onAbrir: vp.lanzamiento(modelData.id, "tocar")
                    }
                }
            }
        }

        // --- «Artistas» todavía solo muestra lo nuevo de ellos: si no hay, un aviso amable ---
        Bloque {
            orden: 2
            visible: raiz.filtro === "artistas" && vp.novedades.length === 0
            Text { Layout.fillWidth: true; text: "Cuando escuches más música, aquí salen tus artistas y lo nuevo de ellos."; color: Tema.suave; font.pixelSize: 14; wrapMode: Text.WordWrap }
        }
    }
}

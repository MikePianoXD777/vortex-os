// Inicio (lo primero al abrir, como en Spotify): saludo por hora (con tu nombre), chips que filtran, tus
// recientes en cuadrícula 4×2 (lo último que tocaste) y los estantes «Hecho para ti», «Tus artistas», «Tus más
// escuchadas», «Tus playlists» y «Lo nuevo de tus artistas», más la tarjeta de Tu 2026 en diciembre y enero.
// Todo sale de `vp.inicio` y de lo que el puente ya da; cada bloque entra con una animación suave.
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
        var n = vp.inicio && vp.inicio.nombre ? String(vp.inicio.nombre) : ""
        return n ? s + ", " + n : s
    }

    // --- lo de «recientes»: lo último que tocaste (lo guarda el motor); los chips lo filtran ---
    function pasaFiltro(c) {
        if (raiz.filtro === "todo") return true
        if (raiz.filtro === "playlists") return c.tipo === "playlist" || c.tipo === "megusta" || c.tipo === "mezcla"
        if (raiz.filtro === "artistas") return c.tipo === "artista" || c.tipo === "radio"
        return c.tipo !== "playlist" && c.tipo !== "megusta" && c.tipo !== "artista"   // música
    }
    function recientes() {
        var r = (vp.inicio && vp.inicio.recientes) ? vp.inicio.recientes : []
        var salida = []
        for (var i = 0; i < r.length; i++) if (pasaFiltro(r[i])) salida.push(r[i])
        return salida.slice(0, 8)
    }
    function tocarReciente(c) {
        vp.tocarReciente(c.tipo, String(c.id))
    }
    function abrirReciente(c) {
        if (c.tipo === "playlist" || c.tipo === "megusta") raiz.abrirPlaylist(parseInt(c.id))
        else if (c.tipo === "artista") Nav.artista(c.id, "")
        else if (c.tipo === "album") {
            if (String(c.id).indexOf("MPREb") === 0) Nav.album(c.id, c.nombre, "")
            else { var p = String(c.id).split("|"); Nav.album("", p[0], p.length > 1 ? p[1] : "") }
        } else vp.tocarReciente(c.tipo, String(c.id))
    }
    readonly property var artistasInicio: (vp.inicio && vp.inicio.artistas) ? vp.inicio.artistas : []
    readonly property var masEscuchadas: (vp.inicio && vp.inicio.masEscuchadas) ? vp.inicio.masEscuchadas : []
    readonly property bool hayWrapped: !!(vp.inicio && vp.inicio.wrapped && vp.inicio.wrapped.disponible)

    Component.onCompleted: { vp.refrescarInicio(); vp.recomendarParaTi(false); vp.revisarNovedades() }
    onVisibleChanged: if (visible) vp.refrescarInicio()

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

        // --- Tu 2026 (en diciembre y enero) ---
        Bloque {
            orden: 1
            visible: raiz.hayWrapped && raiz.filtro === "todo"
            Cristal {
                objectName: "tarjetaWrapped"
                Layout.fillWidth: true
                implicitHeight: 110
                radio: 20
                solido: Tema.tarjeta
                clip: true
                Rectangle {   // un brillo de color que se mueve despacio
                    anchors.fill: parent
                    radius: 20
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: Qt.rgba(Tema.violeta.r, Tema.violeta.g, Tema.violeta.b, 0.38) }
                        GradientStop { position: 0.55; color: Qt.rgba(Tema.azul.r, Tema.azul.g, Tema.azul.b, 0.10) }
                        GradientStop { position: 1; color: "transparent" }
                    }
                }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Nav.wrapped() }
                RowLayout {
                    anchors.fill: parent; anchors.leftMargin: 26; anchors.rightMargin: 22
                    spacing: 18
                    Icono { Layout.preferredWidth: 38; Layout.preferredHeight: 38; nombre: "chispa"; color: Tema.texto }
                    ColumnLayout {
                        Layout.fillWidth: true; spacing: 3
                        Text { text: "Tu " + vp.inicio.wrapped.anio + " ya está"; color: Tema.texto; font.pixelSize: 26; font.weight: Font.ExtraBold; font.letterSpacing: -0.4 }
                        Text { text: "Mira qué fue lo que más escuchaste este año."; color: Tema.suave; font.pixelSize: 14 }
                    }
                    Boton { text: "Verlo"; icono: "play"; grande: true; onClicked: Nav.wrapped() }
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
            visible: raiz.hayMusica && cuadricula.model.length > 0
            Grid {
                id: cuadricula
                Layout.fillWidth: true
                columns: raiz.ancho < 760 ? 2 : 4
                spacing: 10
                readonly property real anchoTile: (width - spacing * (columns - 1)) / columns
                property alias model: repetidor.model
                Repeater {
                    id: repetidor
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
                            Mosaico { visible: !tile.modelData.url; Layout.preferredWidth: tile.modelData.url ? 0 : 60; Layout.preferredHeight: 60; radio: 0; rutas: tile.modelData.rutas || []; meGusta: !!tile.modelData.meGusta }
                            Portada { visible: !!tile.modelData.url; Layout.preferredWidth: tile.modelData.url ? 60 : 0; Layout.preferredHeight: 60; radio: 0; url: tile.modelData.url || "" }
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
                TarjetaMedia {
                    visible: vp.mezcla.cuantas > 0
                    rutas: vp.mezcla.portadas || []
                    titulo: "Tu mezcla del día"
                    detalle: vp.mezcla.cuantas + " canciones · lo que más escuchas" + (vp.mezcla.nuevas ? " y " + vp.mezcla.nuevas + " parecidas" : "")
                    onTocar: vp.tocarMezcla()
                    onAbrir: vp.tocarMezcla()
                }
                Repeater {
                    model: vp.paraTi
                    TarjetaMedia {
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

        // --- Tus artistas (los más escuchados; redondos, abren su página) ---
        Bloque {
            orden: 3
            visible: raiz.artistasInicio.length > 0 && (raiz.filtro === "todo" || raiz.filtro === "artistas")
            Estante {
                objectName: "estanteArtistas"
                titulo: "Tus artistas"
                Repeater {
                    model: raiz.artistasInicio
                    TarjetaMedia {
                        required property var modelData
                        redonda: true
                        ruta: modelData.portada || ""
                        titulo: modelData.nombre
                        detalle: "Artista"
                        onTocar: vp.tocarReciente("artista", modelData.nombre)
                        onAbrir: Nav.artista(modelData.nombre, "")
                    }
                }
            }
        }

        // --- Tus más escuchadas ---
        Bloque {
            orden: 3
            visible: raiz.masEscuchadas.length > 0 && (raiz.filtro === "todo" || raiz.filtro === "musica")
            Estante {
                objectName: "estanteEscuchadas"
                titulo: "Tus más escuchadas"
                Repeater {
                    model: raiz.masEscuchadas
                    TarjetaMedia {
                        required property var modelData
                        required property int index
                        ruta: modelData.ruta
                        titulo: modelData.titulo
                        detalle: modelData.artista || ""
                        onTocar: vp.tocarReciente("cancion", modelData.ruta)
                        onAbrir: vp.tocarReciente("cancion", modelData.ruta)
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
                    TarjetaMedia {
                        required property var modelData
                        rutas: modelData.portadas || []
                        meGusta: !!modelData.meGusta
                        titulo: modelData.nombre
                        detalle: (modelData.url ? "Importada" : "Playlist") + " · " + modelData.canciones + (modelData.canciones === 1 ? " canción" : " canciones")
                        onTocar: vp.tocarReciente(modelData.meGusta ? "megusta" : "playlist", String(modelData.id))
                        onAbrir: raiz.abrirPlaylist(modelData.id)
                    }
                }
            }
        }

        // --- Lo nuevo de tus artistas ---
        Bloque {
            orden: 4
            visible: vp.novedades.length > 0 && (raiz.filtro === "todo" || raiz.filtro === "artistas" || raiz.filtro === "musica")
            Estante {
                titulo: "Lo nuevo de tus artistas"
                Repeater {
                    model: vp.novedades
                    TarjetaMedia {
                        required property var modelData
                        url: modelData.portada || ""
                        titulo: modelData.titulo
                        detalle: [modelData.tipo, modelData.anio || "", modelData.artista].filter(x => x).join(" · ")
                        onTocar: vp.lanzamiento(modelData.id, "tocar")
                        onAbrir: Nav.album(modelData.id, modelData.titulo, modelData.artista || "")
                    }
                }
            }
        }

        // --- «Artistas» todavía solo muestra lo nuevo de ellos: si no hay, un aviso amable ---
        Bloque {
            orden: 2
            visible: raiz.filtro === "artistas" && vp.novedades.length === 0 && raiz.artistasInicio.length === 0
            Text { Layout.fillWidth: true; text: "Cuando escuches más música, aquí salen tus artistas y lo nuevo de ellos."; color: Tema.suave; font.pixelSize: 14; wrapMode: Text.WordWrap }
        }
    }
}

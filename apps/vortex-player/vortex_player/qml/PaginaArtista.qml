// La página de un artista (como la de Spotify): su foto grande sobre su fondo vivo, tocar / aleatorio / iniciar
// radio, «Tus canciones» (las de tu biblioteca), «Populares» (YouTube Music, con avance de 30 s y bajar), y sus
// álbumes y sencillos. Sin internet muestra solo lo tuyo. Todo lo de YouTube Music llega en un hilo aparte.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Flickable {
    id: raiz
    objectName: "paginaArtista"
    readonly property var a: vp.artista
    readonly property var tuyas: a.tuyas || []
    readonly property var populares: a.populares || []
    property bool todasTuyas: false
    contentHeight: columna.implicitHeight + 40
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    ScrollBar.vertical: ScrollBar {}
    onAChanged: if (a.nombre === undefined) contentY = 0

    function nombreArtista() { return a.nombre || "" }

    ColumnLayout {
        id: columna
        width: raiz.width
        spacing: 0

        Cabecera {
            Layout.fillWidth: true
            tipo: "Artista"
            titulo: raiz.a.nombre || ""
            detalle: raiz.a.oyentes ? raiz.a.oyentes : (raiz.tuyas.length > 0 ? raiz.tuyas.length + (raiz.tuyas.length === 1 ? " canción tuya" : " canciones tuyas") : "")
            url: raiz.a.foto || ""
            ruta: raiz.a.fotoRuta || ""
            redonda: true
            botones: [
                Boton { text: "Tocar"; icono: "play"; grande: true; enabled: raiz.tuyas.length > 0 || raiz.populares.length > 0; onClicked: vp.tocarArtista(false) },
                Boton { text: "Aleatorio"; icono: "aleatorio"; tipo: "secundario"; grande: true; enabled: raiz.tuyas.length > 0 || raiz.populares.length > 0; onClicked: vp.tocarArtista(true) },
                Boton { objectName: "radioArtista"; text: "Iniciar radio"; icono: "radio"; tipo: "secundario"; grande: true; enabled: !!raiz.a.radioDe || raiz.tuyas.length > 0; onClicked: vp.radioArtista() }
            ]
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 36
            Layout.rightMargin: 36
            Layout.topMargin: 22
            spacing: 6

            // cargando / sin conexión
            RowLayout {
                visible: !!raiz.a.cargando || !!raiz.a.error
                spacing: 10
                BusyIndicator { visible: !!raiz.a.cargando; running: visible; Layout.preferredWidth: 22; Layout.preferredHeight: 22 }
                Text {
                    text: raiz.a.cargando ? "Buscando a este artista en YouTube Music…" : (raiz.a.error || "")
                    color: raiz.a.cargando ? Tema.tenue : Tema.suave
                    font.pixelSize: 13
                }
            }

            // --- Tus canciones ---
            Text { visible: raiz.tuyas.length > 0; Layout.topMargin: 10; text: "Tus canciones"; color: Tema.texto; font.pixelSize: 23; font.weight: Font.Bold }
            Repeater {
                model: raiz.todasTuyas ? raiz.tuyas : raiz.tuyas.slice(0, 5)
                FilaCancion {
                    required property var modelData
                    required property int index
                    numero: index + 1
                    titulo: modelData.titulo
                    detalle: modelData.album || ""
                    duracion: modelData.duracion
                    ruta: modelData.ruta
                    estado: "biblioteca"
                    actual: rep.cancion.ruta === modelData.ruta
                    onTocar: vp.tocarDeArtista("tuyas", index)
                }
            }
            Text {
                visible: raiz.tuyas.length > 5
                text: raiz.todasTuyas ? "Ver menos" : "Ver las " + raiz.tuyas.length
                color: zonaVer.containsMouse ? Tema.texto : Tema.suave
                font.pixelSize: 13
                font.weight: Font.DemiBold
                leftPadding: 10
                MouseArea { id: zonaVer; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: raiz.todasTuyas = !raiz.todasTuyas }
            }

            // --- Populares ---
            Text { visible: raiz.populares.length > 0; Layout.topMargin: 22; text: "Populares"; color: Tema.texto; font.pixelSize: 23; font.weight: Font.Bold }
            Repeater {
                model: raiz.populares
                FilaCancion {
                    required property var modelData
                    required property int index
                    numero: index + 1
                    titulo: modelData.titulo
                    detalle: modelData.reproducciones || modelData.album || ""
                    estado: modelData.estado || ""
                    vid: modelData.id
                    url: modelData.portada || ""
                    onTocar: vp.tocarDeArtista("populares", index)
                    onEscuchar: vp.escucharPopular(index)
                    onBajar: vp.bajarPopular(index, -1)
                    onBajarEnPlaylist: { menuPlaylist.indice = index; menuPlaylist.popup() }
                }
            }

            // --- Álbumes y sencillos ---
            Text { visible: (raiz.a.albumes || []).length > 0; Layout.topMargin: 22; text: "Álbumes"; color: Tema.texto; font.pixelSize: 23; font.weight: Font.Bold }
            Estante { lista: raiz.a.albumes || [] }
            Text { visible: (raiz.a.sencillos || []).length > 0; Layout.topMargin: 10; text: "Sencillos y EP"; color: Tema.texto; font.pixelSize: 23; font.weight: Font.Bold }
            Estante { lista: raiz.a.sencillos || [] }

            // --- acerca de ---
            Text {
                visible: !!raiz.a.descripcion
                Layout.fillWidth: true
                Layout.topMargin: 22
                text: raiz.a.descripcion || ""
                color: Tema.suave
                font.pixelSize: 13
                wrapMode: Text.WordWrap
                maximumLineCount: 5
                elide: Text.ElideRight
            }
            Item { Layout.preferredHeight: 20 }
        }
    }

    // una fila horizontal de tarjetas de álbum
    component Estante: Flickable {
        id: est
        property var lista: []
        visible: lista.length > 0
        Layout.fillWidth: true
        Layout.preferredHeight: visible ? 246 : 0
        contentWidth: fila.width
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        Row {
            id: fila
            spacing: 4
            Repeater {
                model: est.lista
                TarjetaMedia {
                    required property var modelData
                    url: modelData.portada || ""
                    titulo: modelData.titulo
                    detalle: [modelData.tipo, modelData.anio || ""].filter(x => x).join(" · ")
                    onTocar: vp.lanzamiento(modelData.id, "tocar")
                    onAbrir: Nav.album(modelData.id, modelData.titulo, modelData.artista || raiz.a.nombre || "")
                }
            }
        }
    }

    Menu {
        id: menuPlaylist
        property int indice: -1
        title: "Bajar a la playlist"
        Instantiator {
            model: vp.playlists
            delegate: MenuItem {
                required property var modelData
                text: modelData.nombre
                onTriggered: vp.bajarPopular(menuPlaylist.indice, modelData.id)
            }
            onObjectAdded: (i, o) => menuPlaylist.insertItem(i, o)
            onObjectRemoved: (i, o) => menuPlaylist.removeItem(o)
        }
        MenuSeparator {}
        MenuItem { text: "Nueva playlist…"; onTriggered: vp.bajarPopular(menuPlaylist.indice, vp.crearPlaylist("Nueva playlist")) }
    }
}

// La página de un álbum, single o EP: su portada grande sobre su fondo vivo, tocar / aleatorio, las canciones
// (las que ya tienes dicen «En tu biblioteca»), «Bajar todo» y «Bajar como playlist». Un álbum solo de tu
// biblioteca se ve igual, sin lo de bajar.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Flickable {
    id: raiz
    objectName: "paginaAlbum"
    readonly property var al: vp.album
    readonly property var canciones: al.canciones || []
    readonly property bool enLinea: !al.local
    readonly property int faltan: canciones.filter(c => c.estado === "").length
    contentHeight: columna.implicitHeight + 40
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    ScrollBar.vertical: ScrollBar {}
    onAlChanged: if (al.titulo === undefined) contentY = 0

    function total() {
        var s = 0
        for (var i = 0; i < canciones.length; i++) s += canciones[i].duracion || 0
        return s
    }
    function duracionTexto() {
        var m = Math.round(total() / 60)
        return m <= 0 ? "" : (m >= 60 ? Math.floor(m / 60) + " h " + (m % 60) + " min" : m + " min")
    }

    ColumnLayout {
        id: columna
        width: raiz.width
        spacing: 0

        Cabecera {
            Layout.fillWidth: true
            tipo: raiz.al.tipo || "Álbum"
            titulo: raiz.al.titulo || ""
            url: raiz.al.portada || ""
            ruta: raiz.al.portadaRuta || ""
            detalle: [raiz.al.anio > 0 ? raiz.al.anio : "", raiz.canciones.length > 0 ? raiz.canciones.length + (raiz.canciones.length === 1 ? " canción" : " canciones") : "", raiz.duracionTexto()].filter(x => x).join(" · ")
            extra: [
                Text {
                    text: raiz.al.artista || ""
                    color: zonaArt.containsMouse ? "white" : Qt.rgba(1, 1, 1, 0.9)
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    font.underline: zonaArt.containsMouse
                    visible: text !== ""
                    MouseArea { id: zonaArt; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Nav.artista(raiz.al.artista, raiz.al.artistaId || "") }
                }
            ]
            botones: [
                Boton { text: "Tocar"; icono: "play"; grande: true; enabled: raiz.canciones.length > 0; onClicked: vp.tocarAlbum(false, 0) },
                Boton { text: "Aleatorio"; icono: "aleatorio"; tipo: "secundario"; grande: true; enabled: raiz.canciones.length > 0; onClicked: vp.tocarAlbum(true, 0) },
                Boton { objectName: "bajarTodo"; visible: raiz.enLinea; text: raiz.faltan > 0 ? "Bajar todo" : "Ya lo tienes"; icono: "descargar"; tipo: "secundario"; grande: true; enabled: raiz.faltan > 0 && !!vp.ajustes.hayYtDlp; onClicked: vp.bajarAlbum("todo") },
                Boton { objectName: "bajarPlaylist"; visible: raiz.enLinea && !!raiz.al.lista; text: "Bajar como playlist"; icono: "playlist"; tipo: "secundario"; grande: true; enabled: !!vp.ajustes.hayYtDlp; onClicked: vp.bajarAlbum("playlist") }
            ]
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 36
            Layout.rightMargin: 36
            Layout.topMargin: 22
            spacing: 6
            RowLayout {
                visible: !!raiz.al.cargando || !!raiz.al.error
                spacing: 10
                BusyIndicator { visible: !!raiz.al.cargando; running: visible; Layout.preferredWidth: 22; Layout.preferredHeight: 22 }
                Text { text: raiz.al.cargando ? "Cargando el álbum…" : (raiz.al.error || ""); color: raiz.al.cargando ? Tema.tenue : Tema.suave; font.pixelSize: 13 }
            }
            Repeater {
                model: raiz.canciones
                FilaCancion {
                    required property var modelData
                    required property int index
                    numero: modelData.pista > 0 ? modelData.pista : index + 1
                    titulo: modelData.titulo
                    artista: modelData.artistas && modelData.artistas !== raiz.al.artista ? modelData.artistas : ""
                    duracion: modelData.duracion
                    estado: modelData.estado || ""
                    vid: modelData.id || ""
                    conPortada: false
                    puedeBajar: raiz.enLinea
                    actual: !!modelData.ruta && rep.cancion.ruta === modelData.ruta
                    onTocar: vp.tocarAlbum(false, index)
                    onEscuchar: vp.escucharDeAlbum(index)
                    onBajar: vp.bajarDeAlbum(index, -1)
                    onBajarEnPlaylist: { menuPlaylist.indice = index; menuPlaylist.popup() }
                }
            }
            Item { Layout.preferredHeight: 20 }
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
                onTriggered: vp.bajarDeAlbum(menuPlaylist.indice, modelData.id)
            }
            onObjectAdded: (i, o) => menuPlaylist.insertItem(i, o)
            onObjectRemoved: (i, o) => menuPlaylist.removeItem(o)
        }
        MenuSeparator {}
        MenuItem { text: "Nueva playlist…"; onTriggered: vp.bajarDeAlbum(menuPlaylist.indice, vp.crearPlaylist("Nueva playlist")) }
    }
}

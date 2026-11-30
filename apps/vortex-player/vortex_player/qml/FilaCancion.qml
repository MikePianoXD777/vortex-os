// Una fila de canción de las páginas de artista y de álbum. Las de YouTube Music llevan el avance de 30 s y
// «Bajar»; las que ya tienes dicen «En tu biblioteca». El nombre del artista abre su página.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Rectangle {
    id: fila
    property int numero: 0
    property string titulo: ""
    property string artista: ""          // el nombre que abre su página (vacío = no es un enlace)
    property string detalle: ""          // lo de abajo del título (álbum, reproducciones…)
    property real duracion: 0
    property string estado: ""           // "" | "bajando" | "biblioteca"
    property string vid: ""              // id de YouTube Music (con él sale el avance de 30 s)
    property string url: ""              // portada de internet
    property string ruta: ""             // o la de tu archivo
    property bool conPortada: true
    property bool actual: false
    property bool puedeBajar: true
    signal tocar()
    signal escuchar()
    signal bajar()
    signal bajarEnPlaylist()
    Layout.fillWidth: true
    implicitHeight: 56
    radius: 10
    color: zona.containsMouse || avance.mio ? Tema.tarjetaHover : "transparent"
    Behavior on color { ColorAnimation { duration: 120 } }

    function tiempo(s) {
        s = Math.max(0, Math.floor(s || 0))
        var m = Math.floor(s / 60), r = s % 60
        return m + ":" + (r < 10 ? "0" : "") + r
    }

    MouseArea { id: zona; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: fila.tocar() }
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 12
        spacing: 12
        Item {
            Layout.preferredWidth: 34; Layout.preferredHeight: 34
            BotonAvance {
                id: avance
                anchors.centerIn: parent
                visible: fila.vid !== "" && fila.estado === ""
                vid: fila.vid
                onClicked: fila.escuchar()
            }
            Text {
                anchors.centerIn: parent
                visible: !avance.visible
                text: fila.actual ? "♪" : (fila.numero > 0 ? fila.numero : "")
                color: fila.actual ? Tema.azul : Tema.tenue
                font.pixelSize: 14
                font.features: { "tnum": 1 }
            }
        }
        Portada { visible: fila.conPortada && fila.url !== ""; Layout.preferredWidth: 42; Layout.preferredHeight: 42; url: fila.url }
        Portada { visible: fila.conPortada && fila.url === "" && fila.ruta !== ""; Layout.preferredWidth: 42; Layout.preferredHeight: 42; ruta: fila.ruta }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text { Layout.fillWidth: true; text: fila.titulo; color: avance.mio || fila.actual ? Tema.azul : Tema.texto; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
            Row {
                Layout.fillWidth: true
                spacing: 0
                Text {
                    id: enlace
                    visible: fila.artista !== ""
                    text: fila.artista
                    color: zonaArtista.containsMouse ? Tema.texto : Tema.suave
                    font.pixelSize: 12
                    font.underline: zonaArtista.containsMouse
                    elide: Text.ElideRight
                    width: Math.min(implicitWidth, parent.width)
                    MouseArea { id: zonaArtista; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Nav.artista(fila.artista, "") }
                }
                Text { visible: fila.detalle !== ""; text: (fila.artista !== "" ? "  ·  " : "") + fila.detalle; color: Tema.tenue; font.pixelSize: 12; elide: Text.ElideRight; width: Math.min(implicitWidth, Math.max(0, parent.width - enlace.width)) }
            }
        }
        RowLayout {
            visible: fila.estado !== ""
            spacing: 6
            Icono { Layout.preferredWidth: 16; Layout.preferredHeight: 16; nombre: fila.estado === "biblioteca" ? "visto" : "descargar"; color: fila.estado === "biblioteca" ? Tema.exito : Tema.azul }
            Text { text: fila.estado === "biblioteca" ? "En tu biblioteca" : "Bajando…"; color: Tema.suave; font.pixelSize: 12 }
        }
        Boton { visible: fila.estado === "" && fila.puedeBajar; text: "Bajar"; icono: "descargar"; tipo: "secundario"; enabled: !!vp.ajustes.hayYtDlp; onClicked: fila.bajar() }
        BotonIcono { visible: fila.estado === "" && fila.puedeBajar; icono: "playlist"; ayuda: "Bajar y agregar a una playlist"; enabled: !!vp.ajustes.hayYtDlp; onClicked: fila.bajarEnPlaylist() }
        Text { text: fila.duracion > 0 ? fila.tiempo(fila.duracion) : ""; color: Tema.tenue; font.pixelSize: 12; font.features: { "tnum": 1 }; Layout.preferredWidth: 38; horizontalAlignment: Text.AlignRight }
    }
}

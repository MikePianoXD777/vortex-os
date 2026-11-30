// Una tarjeta de estante (Inicio, páginas de artista y de álbum): portada cuadrada o redonda (artistas), título,
// detalle y el botón de tocar al pasar el ratón.
import QtQuick

Rectangle {
    id: tarj
    property var rutas: []            // mosaico de playlists
    property string ruta: ""          // la portada de una canción tuya
    property string url: ""           // una portada de internet
    property bool meGusta: false
    property bool redonda: false      // los artistas
    property bool botonTocar: true
    property string titulo: ""
    property string detalle: ""
    signal tocar()
    signal abrir()
    implicitWidth: 172
    implicitHeight: 238
    radius: 12
    color: zona.containsMouse ? Tema.tarjetaHover : "transparent"
    Behavior on color { ColorAnimation { duration: 160 } }
    MouseArea { id: zona; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: tarj.abrir() }
    Column {
        x: 12; y: 12
        width: parent.width - 24
        spacing: 8
        Item {
            width: parent.width; height: width
            scale: zona.containsMouse ? 1.0 : 0.985
            Behavior on scale { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
            Rectangle { anchors.fill: parent; anchors.topMargin: 6; radius: tarj.redonda ? width / 2 : 9; color: Qt.rgba(0, 0, 0, 0.28) }
            Mosaico { visible: tarj.url === "" && tarj.ruta === ""; anchors.fill: parent; radio: tarj.redonda ? width / 2 : 8; rutas: tarj.rutas; meGusta: tarj.meGusta }
            Portada { visible: tarj.url !== ""; anchors.fill: parent; radio: tarj.redonda ? width / 2 : 8; url: tarj.url }
            Portada { visible: tarj.url === "" && tarj.ruta !== ""; anchors.fill: parent; radio: tarj.redonda ? width / 2 : 8; ruta: tarj.ruta }
            BotonIcono {
                visible: tarj.botonTocar && opacity > 0
                anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 8
                opacity: zona.containsMouse ? 1 : 0
                transform: Translate { y: zona.containsMouse ? 0 : 8; Behavior on y { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } } }
                Behavior on opacity { NumberAnimation { duration: 180 } }
                icono: "play"; relleno: true; tam: 44; ayuda: "Tocar"
                onClicked: tarj.tocar()
            }
        }
        Text { width: parent.width; text: tarj.titulo; color: Tema.texto; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight; horizontalAlignment: tarj.redonda ? Text.AlignHCenter : Text.AlignLeft }
        Text { width: parent.width; text: tarj.detalle; color: Tema.suave; font.pixelSize: 12; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight; horizontalAlignment: tarj.redonda ? Text.AlignHCenter : Text.AlignLeft }
    }
}

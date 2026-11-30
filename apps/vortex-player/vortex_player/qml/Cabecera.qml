// La cabecera grande de las páginas de artista y de álbum: la foto o portada sobre su propio fondo vivo (la misma
// imagen muy desenfocada, una vez, en una capa chica que se escala), el nombre enorme y, debajo, sus botones.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Effects
import QtQuick.Layouts

Item {
    id: raiz
    property string tipo: ""                 // «Artista», «Álbum»…
    property string titulo: ""
    property string detalle: ""
    property string url: ""                  // foto o portada de internet
    property string ruta: ""                 // o la de una canción tuya
    property bool redonda: false
    property bool cargando: false
    property alias botones: filaBotones.data
    property alias extra: columnaExtra.data
    readonly property string fuente: url !== "" ? url : (ruta !== "" ? vp.portada(ruta) : "")
    implicitHeight: 330

    Connections {
        target: vp
        function onPortadaLista(r) { if (r === raiz.ruta) fondoImg.source = raiz.fuente }
    }

    // el fondo: la imagen chica desenfocada, que sube de opacidad al cargar
    Item {
        anchors.fill: parent
        clip: true
        Rectangle { anchors.fill: parent; color: Qt.rgba(1, 1, 1, 0.03) }
        Item {
            id: chica
            width: 128; height: 128
            anchors.centerIn: parent
            scale: Math.max(raiz.width, raiz.height) * 1.5 / 128
            opacity: fondoImg.status === Image.Ready ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: 700; easing.type: Easing.InOutQuad } }
            layer.enabled: raiz.fuente !== "" && GraphicsInfo.api !== GraphicsInfo.Software
            layer.smooth: true
            layer.effect: MultiEffect { blurEnabled: true; blurMax: 48; blur: 1.0; saturation: 0.5; brightness: 0.05 }
            Image { id: fondoImg; anchors.fill: parent; source: raiz.fuente; fillMode: Image.PreserveAspectCrop; sourceSize.width: 64; sourceSize.height: 64; asynchronous: true; cache: true }
        }
        Rectangle { anchors.fill: parent; color: Qt.rgba(0, 0, 0, 0.42) }
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.45; color: "transparent" }
                GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0.55) }
            }
        }
    }

    RowLayout {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.leftMargin: 36
        anchors.rightMargin: 36
        anchors.bottomMargin: 26
        spacing: 28
        // la foto / portada, con sombra
        Item {
            Layout.preferredWidth: 216; Layout.preferredHeight: 216
            Layout.alignment: Qt.AlignBottom
            Rectangle { anchors.fill: parent; anchors.topMargin: 10; anchors.leftMargin: -6; anchors.rightMargin: -6; anchors.bottomMargin: -10; radius: raiz.redonda ? width / 2 : 14; color: Qt.rgba(0, 0, 0, 0.35) }
            Portada { visible: raiz.url !== ""; anchors.fill: parent; radio: raiz.redonda ? width / 2 : 12; url: raiz.url }
            Portada { visible: raiz.url === "" && raiz.ruta !== ""; anchors.fill: parent; radio: raiz.redonda ? width / 2 : 12; ruta: raiz.ruta }
            Rectangle {
                visible: raiz.url === "" && raiz.ruta === ""
                anchors.fill: parent
                radius: raiz.redonda ? width / 2 : 12
                color: Tema.tarjeta
                Icono { anchors.centerIn: parent; width: 84; height: 84; nombre: raiz.redonda ? "usuario" : "musica"; color: Tema.tenue; trazo: 1.4 }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignBottom
            spacing: 6
            Text { text: raiz.tipo.toUpperCase(); color: Qt.rgba(1, 1, 1, 0.75); font.pixelSize: 12; font.weight: Font.Bold; font.letterSpacing: 2 }
            Text {
                Layout.fillWidth: true
                text: raiz.titulo
                color: "white"
                font.pixelSize: raiz.titulo.length > 22 ? 40 : 58
                font.weight: Font.ExtraBold
                font.letterSpacing: -1
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                elide: Text.ElideRight
            }
            Text { Layout.fillWidth: true; visible: raiz.detalle !== ""; text: raiz.detalle; color: Qt.rgba(1, 1, 1, 0.8); font.pixelSize: 14; elide: Text.ElideRight }
            ColumnLayout { id: columnaExtra; Layout.fillWidth: true; spacing: 4 }
            Flow { id: filaBotones; Layout.fillWidth: true; Layout.topMargin: 12; spacing: 12 }
        }
    }
}

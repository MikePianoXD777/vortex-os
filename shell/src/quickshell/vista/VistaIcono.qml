import QtQuick
import "../"

// El ícono de una app, o el de «una ventana» si el tema no lo tiene.
Item {
    id: raiz
    property string source: ""
    property color tinta: ThemeBackend.subtext0
    Image {
        id: imagen
        anchors.fill: parent
        source: raiz.source
        sourceSize: Qt.size(128, 128)
        fillMode: Image.PreserveAspectFit
        asynchronous: true
        smooth: true
        mipmap: true
    }
    Text {
        anchors.centerIn: parent
        visible: String(raiz.source) === "" || imagen.status === Image.Error
        text: "󰖯"
        font.family: ThemeBackend.iconFont
        font.pixelSize: raiz.height * 0.9
        color: raiz.tinta
    }
}

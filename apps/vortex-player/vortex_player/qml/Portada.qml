// Portada de una canción (la sacan vp.portada / el hilo de ffmpeg); sin portada, una nota musical.
import QtQuick
import QtQuick.Effects

Rectangle {
    id: raiz
    property string ruta: ""
    property string url: ruta ? vp.portada(ruta) : ""
    property int radio: 6
    radius: radio
    color: Tema.tarjeta
    clip: true
    // las fotos redondas (artistas): el clip de Qt Quick solo recorta en rectángulo, así que con un radio grande
    // se recorta con una máscara
    layer.enabled: radio > 20 && GraphicsInfo.api !== GraphicsInfo.Software
    layer.effect: MultiEffect { maskEnabled: true; maskSource: mascara; maskThresholdMin: 0.5; maskSpreadAtMin: 1.0 }
    Item {
        id: mascara
        visible: false
        width: raiz.width; height: raiz.height
        layer.enabled: true
        layer.smooth: true
        Rectangle { anchors.fill: parent; radius: raiz.radio; color: "black" }
    }
    onRutaChanged: url = ruta ? vp.portada(ruta) : ""
    Connections {
        target: vp
        function onPortadaLista(r) { if (r === raiz.ruta) raiz.url = vp.portada(raiz.ruta) }
    }
    Image {
        id: img
        anchors.fill: parent
        source: raiz.url
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: true
        sourceSize.width: Math.ceil(raiz.width * 2)
        sourceSize.height: Math.ceil(raiz.height * 2)
        visible: status === Image.Ready
    }
    Icono {
        visible: !img.visible
        anchors.centerIn: parent
        width: Math.round(raiz.width * 0.42)
        height: width
        nombre: "musica"
        color: Tema.tenue
    }
}

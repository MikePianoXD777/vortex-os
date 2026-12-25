import QtQuick
import "../"

// Dibuja la textura de una VistaMiniatura al tamaño de este elemento.
ShaderEffect {
    property var de: null
    property real radio: 0
    property var src: de ? de.textura : null
    property vector2d itemSize: Qt.vector2d(width, height)
    property vector2d fuente: de ? Qt.vector2d(de.textura.textureSize.width, de.textura.textureSize.height) : itemSize
    visible: de !== null && de.hay
    fragmentShader: "file://" + Caching.serpantinumDir + "/assets/shaders/ui/miniatura.frag.qsb"
}

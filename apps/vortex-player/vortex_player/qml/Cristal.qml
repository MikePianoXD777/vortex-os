// Un panel de cristal (boceto B «Portada viva»): relleno blanco translúcido con degradado, borde de 1 px,
// brillo interior arriba y sombra suave. Como el fondo ya viene desenfocado, no necesita blur propio (cuesta
// casi nada). Con el fondo con la portada apagado (o con un tema claro) es un panel sólido del color `solido`.
import QtQuick

Item {
    id: raiz
    property int radio: 14
    property color solido: Tema.barra          // color cuando no hay cristal
    readonly property bool vidrio: Tema.vidrio
    default property alias contenido: interior.data

    // sombra: unas capas apiladas con poca opacidad (barata, sin desenfoque en vivo)
    Repeater {
        model: raiz.vidrio ? 3 : 0
        Rectangle {
            required property int index
            anchors.fill: parent
            anchors.margins: -(index + 1) * 3
            anchors.topMargin: -(index + 1) * 3 + 6
            radius: raiz.radio + (index + 1) * 3
            color: Qt.rgba(0, 0, 0, 0.12 - index * 0.03)
        }
    }

    Rectangle {
        id: cuerpo
        anchors.fill: parent
        radius: raiz.vidrio ? raiz.radio : 0
        color: raiz.vidrio ? Qt.rgba(1, 1, 1, 0.045) : raiz.solido
        border.width: raiz.vidrio ? 1 : 0
        border.color: Qt.rgba(1, 1, 1, 0.14)
        // degradado diagonal sutil: uno de arriba a abajo y otro de izquierda a derecha, apilados
        Rectangle {
            visible: raiz.vidrio
            anchors.fill: parent
            anchors.margins: 1
            radius: cuerpo.radius
            gradient: Gradient {
                GradientStop { position: 0; color: Qt.rgba(1, 1, 1, 0.075) }
                GradientStop { position: 0.55; color: Qt.rgba(1, 1, 1, 0.0) }
                GradientStop { position: 1; color: Qt.rgba(1, 1, 1, 0.035) }
            }
        }
        Rectangle {
            visible: raiz.vidrio
            anchors.fill: parent
            anchors.margins: 1
            radius: cuerpo.radius
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Qt.rgba(1, 1, 1, 0.05) }
                GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.0) }
                GradientStop { position: 1; color: Qt.rgba(1, 1, 1, 0.03) }
            }
        }
        // el brillo de arriba (la línea blanca que se desvanece hacia los lados)
        Rectangle {
            visible: raiz.vidrio
            x: raiz.radio * 0.6
            y: 1
            width: parent.width - raiz.radio * 1.2
            height: 1
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Qt.rgba(1, 1, 1, 0) }
                GradientStop { position: 0.2; color: Qt.rgba(1, 1, 1, 0.3) }
                GradientStop { position: 0.8; color: Qt.rgba(1, 1, 1, 0.3) }
                GradientStop { position: 1; color: Qt.rgba(1, 1, 1, 0) }
            }
        }
    }
    Item { id: interior; anchors.fill: parent }
}

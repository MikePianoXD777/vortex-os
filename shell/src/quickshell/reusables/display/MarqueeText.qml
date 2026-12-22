import QtQuick
import QtQuick.Layouts
import "../../"

Item {
    id: root

    property string text: ""
    property color color: ThemeBackend.text
    property alias font: mainText.font
    property int horizontalAlignment: Text.AlignLeft
    property real marqueeSpacing: 40
    property int pauseDuration: 3000
    property real speed: 25
    property bool active: true

    readonly property real textWidth: mainText.implicitWidth
    readonly property real scrollDistance: textWidth + marqueeSpacing
    readonly property bool canMarquee: active && (textWidth > width) && (width > 0)
    readonly property bool isRunning: scrollTimer.running
    readonly property real alignedX: root.horizontalAlignment === Text.AlignRight
        ? Math.max(0, root.width - root.textWidth)
        : (root.horizontalAlignment === Text.AlignHCenter
            ? Math.max(0, Math.round((root.width - root.textWidth) / 2))
            : 0)
    readonly property real scrollX: root.canMarquee ? -Math.round(root.scrollProgress * root.scrollDistance) : root.alignedX

    implicitWidth: textWidth
    implicitHeight: mainText.implicitHeight
    Layout.minimumWidth: 0
    clip: true

    function resetMarquee() {
        scrollProgress = 0.0;
        scrollTimer.desde = Date.now();
    }

    onCanMarqueeChanged: resetMarquee()
    onWidthChanged: resetMarquee()
    onTextChanged: resetMarquee()
    onActiveChanged: resetMarquee()

    property real scrollProgress: 0.0

    Item {
        id: marqueeContainer
        height: parent.height
        x: root.canMarquee ? 0 : root.alignedX

        Row {
            id: textRow
            anchors.verticalCenter: parent.verticalCenter
            spacing: root.marqueeSpacing

            Text {
                id: mainText
                text: root.text
                color: root.color
                font.family: ThemeBackend.fontFamily
                font.pixelSize: 12
            }

            Text {
                id: cloneText
                text: root.text
                color: root.color
                font.family: mainText.font.family
                font.pixelSize: mainText.font.pixelSize
                font.weight: mainText.font.weight
                font.bold: mainText.font.bold
                font.italic: mainText.font.italic
                font.capitalization: mainText.font.capitalization
                font.letterSpacing: mainText.font.letterSpacing
                font.wordSpacing: mainText.font.wordSpacing
                font.strikeout: mainText.font.strikeout
                font.underline: mainText.font.underline
                visible: root.canMarquee
            }
        }
    }

    ShaderEffectSource {
        id: textSource
        sourceItem: textRow
        hideSource: root.canMarquee
        live: root.canMarquee
        visible: false
    }

    ShaderEffect {
        id: scrollView
        visible: root.canMarquee && textRow.width > 0
        width: root.width
        height: textRow.height
        y: Math.round((root.height - height) / 2)

        property variant source: textSource
        property vector2d itemSize: Qt.vector2d(width, height)
        property vector2d srcSize: Qt.vector2d(textRow.width, textRow.height)
        property real offset: -root.scrollX

        fragmentShader: "file://" + Caching.serpantinumDir + "/assets/shaders/ui/marquee_scroll.frag.qsb"
    }

    // Un Timer y no una animación: una animación de Qt hace redibujar todas las ventanas del shell a la
    // frecuencia del monitor (200 veces por segundo en uno de 200 Hz) mientras el título se desliza. El texto
    // avanza de pixel en pixel, así que con un paso por pixel (`speed` ms) se ve igual y solo se redibuja su ventana.
    Timer {
        id: scrollTimer
        interval: Math.max(16, Math.round(root.speed))
        repeat: true
        running: root.canMarquee && root.visible

        property double desde: 0

        onRunningChanged: if (running) root.resetMarquee()
        onTriggered: {
            let pausa = root.pauseDuration;
            let viaje = Math.max(1000, Math.round(root.scrollDistance * root.speed));
            let t = (Date.now() - desde) % (pausa + viaje);
            root.scrollProgress = t < pausa ? 0.0 : (t - pausa) / viaje;
        }
    }
}

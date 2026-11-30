// El fondo vivo (boceto B «Portada viva»): la portada de lo que suena, muy desenfocada, cubriendo toda la
// ventana, con una deriva lenta y un velo oscuro encima; al cambiar de canción, fundido cruzado.
// Es barato: se desenfoca UNA vez una imagen chica (96 px) en una capa de 128 px que luego se escala; el
// movimiento solo gira esa textura ya hecha. La animación se detiene con la ventana minimizada o sin foco.
import QtQuick
import QtQuick.Effects

Item {
    id: raiz
    property bool activo: true                       // el interruptor de Ajustes
    property string ruta: rep.cancion.ruta || ""
    property string url: ""
    property bool reducirMovimiento: false
    readonly property var ventana: Window.window
    readonly property bool visibleEnPantalla: ventana ? (ventana.visible && ventana.visibility !== Window.Minimized && ventana.visibility !== Window.Hidden) : false
    readonly property bool moviendo: activo && !reducirMovimiento && visibleEnPantalla && (ventana ? ventana.active : false)
    visible: activo
    clip: true

    function calcularUrl() {
        if (!rep.cancion.ruta) return ""
        return vp.portada(rep.cancion.ruta)
    }
    onRutaChanged: url = calcularUrl()
    Component.onCompleted: url = calcularUrl()
    Connections {
        target: vp
        function onPortadaLista(r) { if (r === raiz.ruta) raiz.url = raiz.calcularUrl() }
    }
    Connections {
        target: rep
        function onCambioCancion() { raiz.url = raiz.calcularUrl() }
    }

    // sin canción: un degradado tenue del tema
    Rectangle {
        anchors.fill: parent
        color: Tema.fondo
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.rgba(Tema.violeta.r, Tema.violeta.g, Tema.violeta.b, 0.32) }
            GradientStop { position: 0.6; color: Qt.rgba(Tema.azul.r, Tema.azul.g, Tema.azul.b, 0.10) }
            GradientStop { position: 1; color: Tema.fondo }
        }
    }

    // una capa: la portada chica desenfocada (128 px) escalada para cubrir y girando despacio
    component Capa: Item {
        id: capa
        property string fuente: ""
        property real fase: 0           // para que las dos capas no giren igual
        anchors.fill: parent
        opacity: 0
        Behavior on opacity { NumberAnimation { duration: 800; easing.type: Easing.InOutQuad } }
        Item {
            id: chica
            width: 128; height: 128
            anchors.centerIn: parent
            scale: Math.max(capa.width, capa.height) * 1.6 / 128
            layer.enabled: capa.fuente !== "" && GraphicsInfo.api !== GraphicsInfo.Software   // sin GPU, la imagen chica ya queda suave
            layer.smooth: true
            layer.effect: MultiEffect {
                blurEnabled: true
                blurMax: 48
                blur: 1.0
                saturation: 0.45
                brightness: 0.05
            }
            Image {
                anchors.fill: parent
                source: capa.fuente
                fillMode: Image.PreserveAspectCrop
                sourceSize.width: 64
                sourceSize.height: 64
                asynchronous: true
                cache: true
            }
            SequentialAnimation on rotation {
                running: raiz.moviendo && capa.opacity > 0
                loops: Animation.Infinite
                NumberAnimation { from: capa.fase; to: capa.fase + 360; duration: 55000 }
            }
        }
    }

    property bool usaB: false
    Capa { id: capaA; fase: 0 }
    Capa { id: capaB; fase: 140 }
    onUrlChanged: {
        if (url === "") { capaA.opacity = 0; capaB.opacity = 0; return }
        if (usaB) { capaA.fuente = url; capaA.opacity = 1; capaB.opacity = 0 }
        else { capaB.fuente = url; capaB.opacity = 1; capaA.opacity = 0 }
        usaB = !usaB
    }

    // el velo oscuro para que se lea el texto
    Rectangle { anchors.fill: parent; color: Qt.rgba(0, 0, 0, 0.5) }
    // y un poco más oscuro hacia abajo (la barra del reproductor)
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.6; color: "transparent" }
            GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0.35) }
        }
    }
}

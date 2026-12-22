// «Pasar al cel»: el QR, qué archivo es y cómo va. Se cierra sola al terminar de bajarse o a los 15 minutos.
import QtQuick
import QtQuick.Window
import Vortex.Qr

Window {
    id: ventana

    title: "Pasar al cel"
    color: "#1C1C1C"
    // Tamaño fijo: así Hyprland la deja flotando en vez de meterla al mosaico.
    readonly property int ancho: Math.max(qr.implicitWidth + 56, 440)
    readonly property int alto: qr.implicitHeight + 190
    width: ancho
    height: alto
    minimumWidth: ancho
    maximumWidth: ancho
    minimumHeight: alto
    maximumHeight: alto
    visible: true

    Pase { id: pase }

    component Texto: Text {
        width: parent.width
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
        textFormat: Text.PlainText
        color: "#DADADA"
        font.pointSize: 13
    }

    Column {
        anchors.centerIn: parent
        width: parent.width - 56
        spacing: 14

        Texto {
            text: "Escanéalo con la cámara de tu cel"
            font.pointSize: 15
        }
        Image {
            id: qr
            anchors.horizontalCenter: parent.horizontalCenter
            source: pase.qr
            smooth: false
        }
        Texto { text: pase.archivo }
        Texto {
            id: situacion
            text: "Tu cel tiene que estar en la misma wifi que este equipo."
            color: "#B3B3B3"
            font.pointSize: 11
        }
    }

    Timer {
        id: reloj
        interval: 300
        repeat: true
        running: true
        onTriggered: {
            const fase = pase.fase()
            if (fase === 2) {
                situacion.text = "Listo: ya está en tu cel."
                reloj.stop()
                cierre.start()
            } else if (fase === 1) {
                situacion.text = "Bajándose en tu cel…"
            }
        }
    }
    // Lo que queda abierta la ventana después de bajarse.
    Timer { id: cierre; interval: 4000; onTriggered: Qt.quit() }
    Timer { interval: 15 * 60 * 1000; running: true; onTriggered: Qt.quit() }
}

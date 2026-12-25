import QtQuick
import Quickshell.Wayland
import "../"

// La imagen en vivo de una ventana. La copia mide lo que la ventana y pasa por una textura, que VistaRecorte achica
// (aquí y en la tira de escritorios) con las esquinas redondeadas. Con «suelta» (muchas ventanas o perfil bajo) se
// guarda ya chica después del primer cuadro y se devuelve la copia grande, que son ~8 MB por ventana.
Item {
    id: mini

    property var fuente: null
    property size medida: Qt.size(1, 1)     // la ventana, en píxeles
    property size chica: Qt.size(1, 1)      // a cuánto se va a ver
    property bool vivo: false               // se puede refrescar (cuándo, lo dice Vista.qml)
    property bool lugar: true               // ya se sabe a cuánto se va a ver
    property bool suelta: false
    property bool congelada: false          // se está cerrando: se queda el último cuadro y ya no se pide nada
    property real radio: 0
    property bool hay: false                // ya hay algo que enseñar
    property bool _guardada: false

    readonly property alias textura: textura

    readonly property bool _pide: !congelada && (vivo || !_guardada)
    // «live» copia la ventana en cada cuadro del monitor aunque no haya cambiado nada (medido): con 8 ventanas a 200 Hz
    // serían 1600 copias por segundo.
    function refrescar() { if (vivo && copia.hasContent) copia.captureFrame(); }
    function guardar() { if (suelta && lugar && copia.hasContent) textura.scheduleUpdate(); }
    onLugarChanged: guardar()

    ScreencopyView {
        id: copia
        width: mini.medida.width
        height: mini.medida.height
        captureSource: mini._pide ? mini.fuente : null
        live: false
        onHasContentChanged: {
            if (!hasContent) return;
            mini.hay = true;
            mini.guardar();
        }
    }

    ShaderEffectSource {
        id: textura
        sourceItem: copia
        hideSource: true
        visible: false
        live: mini._pide && (mini.vivo || !mini.suelta)
        smooth: true
        textureSize: {
            let w = Math.max(1, copia.sourceSize.width || mini.medida.width), h = Math.max(1, copia.sourceSize.height || mini.medida.height);
            if (!mini.suelta) return Qt.size(w, h);
            let k = Math.min(1, mini.chica.width * 2 / w);
            return Qt.size(Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k)));
        }
        onScheduledUpdateCompleted: if (mini.suelta && mini.lugar && mini.hay) mini._guardada = true
    }

    VistaRecorte {
        anchors.fill: parent
        de: mini
        radio: mini.radio
    }
}

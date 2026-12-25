import QtQuick
import "../"
import "Vista.js" as Logica

// Una ventana en la vista: va de su lugar en la pantalla (origen, p = 0) al suyo en la vista (destino, p = 1).
Item {
    id: tarjeta

    required property var panel
    required property string modelData
    readonly property string ident: modelData
    property var v: panel.mapa[ident] || null
    onVChanged: if (v) ultima = v
    property var ultima: v || ({ w: 1, h: 1, titulo: "", app: "", icono: "", nombreEscritorio: "", enPantalla: true, completa: 0, uso: 0 })

    readonly property var destino: panel.acomodo[ident] || null
    readonly property var origen: panel.origenes[ident] || ({ x: sitio.x, y: sitio.y, w: sitio.w, h: sitio.h, opaca: 0 })
    readonly property bool pasa: destino !== null
    readonly property bool elegida: pasa && VistaController.elegida === ident
    readonly property bool encima: zona.containsMouse || equis.containsMouse
    readonly property bool lista: miniatura.hay || miniatura.fuente === null
    readonly property real p: panel.p
    readonly property alias imagen: miniatura

    // Al filtrar o al cerrarse una, las demás se deslizan a su lugar nuevo.
    property var sitio: ({ x: 0, y: 0, w: 1, h: 1 })
    onDestinoChanged: if (destino) sitio = destino
    Component.onCompleted: if (destino) sitio = destino
    property real dx: sitio.x
    property real dy: sitio.y
    property real dw: sitio.w
    property real dh: sitio.h
    Behavior on dx { enabled: tarjeta.panel.asentada; NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
    Behavior on dy { enabled: tarjeta.panel.asentada; NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
    Behavior on dw { enabled: tarjeta.panel.asentada; NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
    Behavior on dh { enabled: tarjeta.panel.asentada; NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }

    property real presencia: pasa ? 1 : 0
    Behavior on presencia { enabled: tarjeta.panel.asentada; NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

    x: Logica.mezclar(origen.x, dx, p)
    y: Logica.mezclar(origen.y, dy, p)
    width: Math.max(1, Logica.mezclar(origen.w, dw, p))
    height: Math.max(1, Logica.mezclar(origen.h, dh, p))
    opacity: presencia * (origen.opaca === 0 ? Logica.entre(p * 2.2, 0, 1) : 1)
    visible: opacity > 0.001
    scale: 0.94 + 0.06 * presencia
    // El mismo orden que en la pantalla: completa, flotante, mosaico; y la que se escogió, delante de las suyas.
    z: (panel.destinoFinal === ident ? 4 : 0) + (ultima.completa >= 1 ? 3 : (ultima.flotante ? 2 : 1)) + 1 / (2 + ultima.uso)

    readonly property real radioReal: ultima.completa >= 1 ? 0 : ThemeBackend.borderRadius + 2
    readonly property real radio: Math.min(width / 4, height / 4, Logica.mezclar(radioReal, panel.s(14), Logica.entre(p, 0, 1)))

    // Sin imagen (todavía, o porque no se pudo): la ventana en su lugar y proporción, con su ícono. No sale de
    // golpe encima de la de verdad: aparece mientras se mueve.
    Rectangle {
        anchors.fill: parent
        opacity: Logica.entre(tarjeta.p * 5, 0, 1)
        radius: tarjeta.radio
        color: ThemeBackend.surface0
        visible: !miniatura.hay
        VistaIcono {
            anchors.centerIn: parent
            readonly property real lado: Math.min(tarjeta.panel.s(72), parent.width * 0.4, parent.height * 0.5)
            width: lado
            height: lado
            source: tarjeta.ultima.icono
        }
    }

    VistaMiniatura {
        id: miniatura
        anchors.fill: parent
        fuente: tarjeta.panel.conImagen(tarjeta.ident)
        medida: Qt.size(tarjeta.ultima.w, tarjeta.ultima.h)
        chica: Qt.size(tarjeta.dw, tarjeta.dh)
        congelada: tarjeta.panel.soltadas[tarjeta.ident] === true
        suelta: tarjeta.panel.ahorrar
        lugar: tarjeta.panel.revelada
        vivo: tarjeta.panel.vivas && tarjeta.pasa && (!tarjeta.panel.ahorrar || tarjeta.elegida)
        radio: tarjeta.radio
        onHayChanged: tarjeta.panel.revisar()
    }

    Rectangle {
        anchors.fill: parent
        radius: tarjeta.radio
        color: "transparent"
        border.width: 1
        border.color: tarjeta.encima && !tarjeta.elegida ? ThemeBackend.overlay0 : ThemeBackend.surface2
    }

    MouseArea {
        id: zona
        anchors.fill: parent
        anchors.bottomMargin: -tarjeta.panel.pie
        enabled: tarjeta.pasa && tarjeta.panel.abierta
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        cursorShape: Qt.PointingHandCursor
        onPositionChanged: (m) => { if (tarjeta.panel.ratonMovido(zona, m)) VistaController.elegida = tarjeta.ident; }
        onClicked: (m) => {
            if (m.button === Qt.MiddleButton) tarjeta.panel.cerrarVentana(tarjeta.ident);
            else tarjeta.panel.ir(tarjeta.ident);
        }
    }

    // El título: ícono, nombre y, si está en otro escritorio, cuál.
    Rectangle {
        id: rotulo
        readonly property real alto: Math.min(tarjeta.panel.s(30), tarjeta.panel.pie - tarjeta.panel.s(4))
        readonly property real maximo: Math.max(tarjeta.width, tarjeta.destino ? tarjeta.destino.celda : 0)
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.bottom
        anchors.topMargin: tarjeta.panel.pie - alto
        width: Math.min(maximo, fila.implicitWidth + tarjeta.panel.s(20))
        height: alto
        radius: height / 2
        opacity: tarjeta.panel.pTexto
        visible: opacity > 0
        color: tarjeta.elegida ? ThemeBackend.mauve : "transparent"
        Behavior on color { enabled: tarjeta.panel.asentada; ColorAnimation { duration: 120 } }

        Row {
            id: fila
            anchors.centerIn: parent
            layoutDirection: I18n.layoutDirection
            spacing: tarjeta.panel.s(7)
            VistaIcono {
                id: iconito
                anchors.verticalCenter: parent.verticalCenter
                width: rotulo.alto * 0.62
                height: width
                source: tarjeta.ultima.icono
                tinta: tarjeta.elegida ? ThemeBackend.crust : ThemeBackend.subtext0
            }
            Text {
                id: nombre
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, Math.max(0, rotulo.maximo - tarjeta.panel.s(20) - iconito.width - fila.spacing
                    - (otro.visible ? otro.width + fila.spacing : 0)))
                text: tarjeta.ultima.titulo || tarjeta.ultima.app
                textFormat: Text.PlainText
                elide: Text.ElideRight
                maximumLineCount: 1
                font.family: ThemeBackend.fontFamily
                font.pixelSize: tarjeta.panel.s(13)
                font.weight: tarjeta.elegida ? Font.Bold : Font.Medium
                color: tarjeta.elegida ? ThemeBackend.crust : ThemeBackend.text
            }
            Rectangle {
                id: otro
                anchors.verticalCenter: parent.verticalCenter
                visible: !tarjeta.ultima.enPantalla && !tarjeta.ultima.especial && !tarjeta.ultima.pestana
                    && tarjeta.ultima.nombreEscritorio !== "" && rotulo.maximo > tarjeta.panel.s(110)
                width: Math.max(height, numero.implicitWidth + tarjeta.panel.s(10))
                height: rotulo.alto * 0.6
                radius: height / 2
                color: tarjeta.elegida ? ThemeBackend.crust : ThemeBackend.surface1
                Text {
                    id: numero
                    anchors.centerIn: parent
                    text: tarjeta.ultima.nombreEscritorio
                    textFormat: Text.PlainText
                    font.family: ThemeBackend.fontFamily
                    font.pixelSize: tarjeta.panel.s(10)
                    font.weight: Font.Bold
                    color: tarjeta.elegida ? ThemeBackend.mauve : ThemeBackend.subtext0
                }
            }
        }
    }

    // Cerrar la ventana.
    Rectangle {
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.margins: tarjeta.panel.s(8)
        width: tarjeta.panel.s(28)
        height: width
        radius: width / 2
        visible: tarjeta.encima && tarjeta.pasa && tarjeta.panel.asentada && tarjeta.width > width * 2.5
        color: equis.containsMouse ? ThemeBackend.red : ThemeBackend.surface1
        border.width: 1
        border.color: ThemeBackend.surface2
        Text {
            anchors.centerIn: parent
            text: "󰅖"
            font.family: ThemeBackend.iconFont
            font.pixelSize: tarjeta.panel.s(14)
            color: ThemeBackend.text
        }
        MouseArea {
            id: equis
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: tarjeta.panel.cerrarVentana(tarjeta.ident)
        }
    }
}

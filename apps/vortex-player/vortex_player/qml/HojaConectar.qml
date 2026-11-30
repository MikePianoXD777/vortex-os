// La hoja «Conectar»: este equipo (con el nombre con el que lo ve el cel), el interruptor para dejar que el
// cel controle la música, el código de 4 dígitos cuando un cel quiere enlazarse, y los aparatos enlazados.
// Se abre desde el botón de la barra de abajo y desde Ajustes.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: raiz
    objectName: "hojaConectar"
    property bool abierto: false
    signal cerrar()
    readonly property var r: vp.remoto
    readonly property var aparatos: r.aparatos || []
    readonly property var pide: r.pide || null

    visible: opacity > 0
    opacity: abierto ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: 180 } }

    // el velo: un clic fuera cierra
    Rectangle { anchors.fill: parent; color: Qt.rgba(0, 0, 0, 0.45) }
    MouseArea { anchors.fill: parent; onClicked: raiz.cerrar() }

    Rectangle {
        id: hoja
        width: Math.min(460, parent.width - 40)
        height: Math.min(contenido.implicitHeight + 48, parent.height - 140)
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.rightMargin: 20
        anchors.bottomMargin: 110 - 8 * (1 - raiz.opacity)
        radius: 20
        color: Qt.tint(Tema.fondo, Qt.rgba(1, 1, 1, 0.09))   // sólido: nada se transparenta detrás
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, 0.14)
        MouseArea { anchors.fill: parent }   // no deja pasar el clic al velo

        Flickable {
            anchors.fill: parent
            anchors.margins: 24
            contentHeight: contenido.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ColumnLayout {
                id: contenido
                width: parent.width
                spacing: 14

                RowLayout {
                    Layout.fillWidth: true
                    Icono { Layout.preferredWidth: 22; Layout.preferredHeight: 22; nombre: "aparatos"; color: Tema.texto }
                    Text { Layout.fillWidth: true; text: "Conectar"; color: Tema.texto; font.pixelSize: 22; font.weight: Font.Bold }
                    BotonIcono { icono: "cerrar"; tam: 30; ayuda: "Cerrar"; onClicked: raiz.cerrar() }
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: filaEquipo.implicitHeight + 24
                    radius: 14
                    color: Qt.rgba(1, 1, 1, 0.06)
                    RowLayout {
                        id: filaEquipo
                        anchors.fill: parent
                        anchors.margins: 12
                        spacing: 12
                        Rectangle {
                            Layout.preferredWidth: 44; Layout.preferredHeight: 44; radius: 22
                            color: raiz.r.prendido ? Tema.azul : Qt.rgba(1, 1, 1, 0.12)
                            Icono { anchors.centerIn: parent; width: 22; height: 22; nombre: "aparatos"; color: raiz.r.prendido ? Tema.sobreAcento : Tema.suave }
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text { objectName: "equipoNombre"; Layout.fillWidth: true; text: raiz.r.nombre || "Este equipo"; color: Tema.texto; font.pixelSize: 16; font.weight: Font.DemiBold; elide: Text.ElideRight }
                            Text {
                                Layout.fillWidth: true
                                text: (raiz.r.conectados || []).length > 0 ? "Controlado desde " + raiz.r.conectados[0].nombre
                                    : raiz.r.prendido ? "Esperando a tu cel en la red local" : "El control desde el cel está apagado"
                                color: Tema.tenue; font.pixelSize: 12; elide: Text.ElideRight
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Text { Layout.fillWidth: true; text: "Dejar que mi cel controle la música"; color: Tema.texto; font.pixelSize: 14; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
                        Text { Layout.fillWidth: true; text: "Solo por tu red local; cada cel se enlaza una vez con un código."; color: Tema.tenue; font.pixelSize: 12; wrapMode: Text.WordWrap }
                    }
                    Switch {
                        objectName: "interruptorConectar"
                        checked: !!raiz.r.prendido
                        onToggled: vp.remotoPrender(checked)
                    }
                }

                Text { visible: !!raiz.r.error; Layout.fillWidth: true; text: raiz.r.error || ""; color: Tema.peligro; font.pixelSize: 12; wrapMode: Text.WordWrap }

                // el código: grande, para leerlo del otro lado del cuarto
                Rectangle {
                    visible: !!raiz.pide
                    Layout.fillWidth: true
                    implicitHeight: cajaCodigo.implicitHeight + 28
                    radius: 14
                    color: Qt.rgba(Tema.azul.r, Tema.azul.g, Tema.azul.b, 0.18)
                    border.width: 1
                    border.color: Tema.azul
                    ColumnLayout {
                        id: cajaCodigo
                        anchors.fill: parent
                        anchors.margins: 14
                        spacing: 4
                        Text { Layout.fillWidth: true; text: raiz.pide ? raiz.pide.nombre + " quiere enlazarse" : ""; color: Tema.texto; font.pixelSize: 13; horizontalAlignment: Text.AlignHCenter }
                        Text { objectName: "codigoConectar"; Layout.fillWidth: true; text: raiz.pide ? raiz.pide.codigo : ""; color: Tema.texto; font.pixelSize: 44; font.weight: Font.Black; font.letterSpacing: 10; horizontalAlignment: Text.AlignHCenter }
                        Text { Layout.fillWidth: true; text: "Escríbelo en tu cel"; color: Tema.suave; font.pixelSize: 12; horizontalAlignment: Text.AlignHCenter }
                    }
                }

                Text { visible: raiz.aparatos.length > 0; text: "Tus aparatos enlazados"; color: Tema.suave; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1 }
                Repeater {
                    model: raiz.aparatos
                    Rectangle {
                        required property var modelData
                        Layout.fillWidth: true
                        implicitHeight: 52
                        radius: 12
                        color: Qt.rgba(1, 1, 1, 0.05)
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 8
                            spacing: 10
                            Rectangle { Layout.preferredWidth: 10; Layout.preferredHeight: 10; radius: 5; color: modelData.conectado ? "#4ade80" : Qt.rgba(1, 1, 1, 0.25) }
                            Text { Layout.fillWidth: true; text: modelData.nombre; color: Tema.texto; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
                            Text { text: modelData.conectado ? "Conectado" : "Sin conexión"; color: Tema.tenue; font.pixelSize: 12 }
                            Boton { text: "Quitar"; tipo: "fantasma"; onClicked: vp.remotoQuitar(modelData.id) }
                        }
                    }
                }
                Text {
                    visible: raiz.aparatos.length === 0 && !raiz.pide
                    Layout.fillWidth: true
                    text: "Abre Vortex Player en tu cel, busca esta PC en «Conectar» y escribe el código que verás aquí."
                    color: Tema.tenue; font.pixelSize: 12; wrapMode: Text.WordWrap
                }
            }
        }
    }
    Shortcut { sequence: "Escape"; enabled: raiz.abierto; onActivated: raiz.cerrar() }
}

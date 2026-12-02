// Ventanita de pregunta (guardar cambios, confirmar). Los botones van en `botones`.
import QtQuick
import QtQuick.Controls.Basic

Popup {
    id: raiz
    property string titulo: ""
    property string mensaje: ""
    default property alias botones: filaBotones.data
    property alias extra: zonaExtra.data
    anchors.centerIn: Overlay.overlay
    width: 440
    modal: true
    focus: true
    padding: 22
    closePolicy: Popup.CloseOnEscape
    Overlay.modal: Rectangle { color: "#a0000000" }
    background: Rectangle { color: Tema.tarjeta; border.color: Tema.bordeFuerte; radius: 16 }
    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 120 } }
    contentItem: Column {
        spacing: 14
        Text {
            width: parent.width
            text: raiz.titulo
            color: Tema.texto
            font.pixelSize: 17
            font.weight: Font.DemiBold
            wrapMode: Text.WordWrap
        }
        Text {
            width: parent.width
            visible: text !== ""
            text: raiz.mensaje
            color: Tema.suave
            font.pixelSize: 13
            wrapMode: Text.WordWrap
            lineHeight: 1.3
        }
        Column { id: zonaExtra; width: parent.width; spacing: 8 }
        Row {
            id: filaBotones
            anchors.right: parent.right
            spacing: 8
        }
    }
}

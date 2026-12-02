// Menú contextual oscuro. Las opciones son Opcion { menu: este; texto; icono; onClic }.
import QtQuick
import QtQuick.Controls.Basic

Popup {
    id: raiz
    default property alias opciones: columna.data
    padding: 5
    width: 210
    modal: false
    focus: true
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    background: Rectangle { color: Tema.tarjeta; border.color: Tema.bordeFuerte; radius: 10 }
    contentItem: Column { id: columna; spacing: 1 }
}

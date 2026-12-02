// Barra de desplazamiento delgada (aparece al pasar el mouse o al moverse).
import QtQuick
import QtQuick.Controls.Basic

ScrollBar {
    id: barra
    policy: ScrollBar.AsNeeded
    minimumSize: 0.05
    contentItem: Rectangle {
        implicitWidth: 8
        implicitHeight: 8
        radius: 4
        color: barra.pressed ? "#5a5a5a" : barra.hovered ? "#444444" : "#2c2c2c"
        opacity: barra.active || barra.hovered ? 1 : 0.0
        Behavior on opacity { NumberAnimation { duration: 250 } }
    }
    background: Item {}
}

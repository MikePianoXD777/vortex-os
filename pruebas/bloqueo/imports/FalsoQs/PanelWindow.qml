import QtQuick
// Una ventana de capa de mentira: un Item con las propiedades que usa Polkit.qml (sus anchors son bool, por
// eso la prueba quita ese bloque).
Item {
    property var screen
    property color color
    width: 1920
    height: 1080
}

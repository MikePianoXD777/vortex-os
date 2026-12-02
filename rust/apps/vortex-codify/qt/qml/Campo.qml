// Campo de texto de una línea con la estética de Codify.
import QtQuick
import QtQuick.Controls.Basic

TextField {
    id: raiz
    property bool mono: false
    implicitHeight: 32
    color: Tema.texto
    placeholderTextColor: Tema.tenue
    selectionColor: Tema.seleccion
    selectedTextColor: Tema.texto
    font.pixelSize: 13
    font.family: mono ? Tema.mono : Tema.letra
    leftPadding: 10
    rightPadding: 10
    background: Rectangle {
        radius: 8
        color: Tema.campo
        border.width: 1
        border.color: raiz.activeFocus ? Tema.bordeFuerte : Tema.borde
    }
}

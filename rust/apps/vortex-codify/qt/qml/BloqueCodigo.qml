// Un pedacito de código de ejemplo (en las guías), con colores y botones para probarlo o copiarlo al reto.
import QtQuick
import org.kde.syntaxhighlighting

Rectangle {
    id: bc
    property string codigo: ""
    property bool probar: true
    signal correr(string codigo)
    signal usar(string codigo)

    width: parent ? parent.width : 400
    height: texto.contentHeight + 26
    radius: 10
    color: "#080808"
    border.color: Tema.borde

    TextEdit {
        id: texto
        x: 14
        y: 13
        width: parent.width - 28 - botones.width
        text: bc.codigo
        readOnly: true
        selectByMouse: true
        color: Tema.texto
        selectionColor: Tema.seleccion
        font.family: Tema.mono
        font.pixelSize: 14
        wrapMode: TextEdit.Wrap
    }
    SyntaxHighlighter {
        textEdit: texto
        definition: "Vex"
        theme: Repository.theme("Vortex Codify")
    }
    Row {
        id: botones
        visible: bc.probar
        anchors.right: parent.right
        anchors.rightMargin: 8
        anchors.top: parent.top
        anchors.topMargin: 8
        spacing: 4
        BotonIcono { icono: "copiar"; tam: 26; ayuda: "Ponerlo en tu reto"; onClic: bc.usar(bc.codigo) }
        BotonIcono { icono: "play"; tam: 26; ayuda: "Pruébalo"; colorIcono: Tema.exito; onClic: bc.correr(bc.codigo) }
    }
}

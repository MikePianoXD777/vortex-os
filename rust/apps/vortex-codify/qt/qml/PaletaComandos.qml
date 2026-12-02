// Ctrl+P: buscar un archivo del proyecto o una acción de Codify y abrirla con Enter.
import QtQuick
import QtQuick.Controls.Basic

Popup {
    id: raiz
    property var archivos: []      // entradas del árbol (sin carpetas)
    property var comandos: []      // [{texto, atajo, icono, hacer: function}]
    property string carpeta: ""
    property int elegido: 0
    property string prefijo: ""
    signal abrirArchivo(string ruta)

    x: Math.round(((parent ? parent.width : 800) - width) / 2)
    y: 70
    width: 620
    height: Math.min(460, 70 + lista.contentHeight)
    modal: true
    focus: true
    padding: 0
    Overlay.modal: Rectangle { color: "#70000000" }
    background: Rectangle { color: Tema.tarjeta; border.color: Tema.bordeFuerte; radius: 14 }
    onOpened: {
        campo.text = prefijo
        elegido = 0
        campo.forceActiveFocus()
    }

    function puntaje(texto, b) {
        var t = texto.toLowerCase()
        var i = t.indexOf(b)
        if (i >= 0)
            return 1000 - i - t.length * 0.01
        // Letras en orden (como «pmv» para principal.vx).
        var j = 0
        for (var k = 0; k < t.length && j < b.length; k++)
            if (t[k] === b[j])
                j++
        return j === b.length ? 100 - t.length * 0.01 : -1
    }
    readonly property var resultados: {
        var b = campo.text.trim().toLowerCase()
        var soloComandos = b.indexOf(">") === 0
        if (soloComandos)
            b = b.substring(1).trim()
        var r = []
        for (var i = 0; i < comandos.length; i++) {
            var p = b === "" ? 500 - i : puntaje(comandos[i].texto, b)
            if (p >= 0)
                r.push({ tipo: "comando", texto: comandos[i].texto, detalle: comandos[i].atajo || "", icono: comandos[i].icono || "comando", p: p + (soloComandos ? 0 : -50), i: i })
        }
        if (!soloComandos) {
            for (var j = 0; j < archivos.length; j++) {
                var rel = archivos[j].ruta.substring(carpeta.length + 1)
                var q = b === "" ? 400 - j : puntaje(rel, b)
                if (q >= 0)
                    r.push({ tipo: "archivo", texto: archivos[j].nombre, detalle: rel, ruta: archivos[j].ruta, p: q + (b !== "" && archivos[j].nombre.toLowerCase().indexOf(b) >= 0 ? 200 : 0) })
            }
        }
        r.sort(function (x, y) { return y.p - x.p })
        return r.slice(0, 60)
    }
    function hacer(i) {
        var r = resultados[i]
        if (!r)
            return
        close()
        if (r.tipo === "archivo")
            abrirArchivo(r.ruta)
        else
            comandos[r.i].hacer()
    }

    contentItem: Item {
        Campo {
            id: campo
            x: 12
            y: 12
            width: parent.width - 24
            height: 40
            font.pixelSize: 15
            placeholderText: "Busca un archivo, o escribe > para ver las acciones"
            onTextChanged: raiz.elegido = 0
            Keys.onDownPressed: { raiz.elegido = Math.min(raiz.resultados.length - 1, raiz.elegido + 1); lista.positionViewAtIndex(raiz.elegido, ListView.Contain) }
            Keys.onUpPressed: { raiz.elegido = Math.max(0, raiz.elegido - 1); lista.positionViewAtIndex(raiz.elegido, ListView.Contain) }
            Keys.onReturnPressed: raiz.hacer(raiz.elegido)
            Keys.onEscapePressed: raiz.close()
        }
        ListView {
            id: lista
            anchors.top: campo.bottom
            anchors.topMargin: 8
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 8
            x: 8
            width: parent.width - 16
            clip: true
            model: raiz.resultados
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: BarraScroll {}
            delegate: Rectangle {
                id: fila
                required property var modelData
                required property int index
                width: ListView.view.width
                height: 38
                radius: 8
                color: index === raiz.elegido ? Tema.tarjetaHover : "transparent"
                Row {
                    x: 12
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 10
                    Item {
                        width: 16
                        height: 16
                        anchors.verticalCenter: parent.verticalCenter
                        Icono { visible: fila.modelData.tipo === "comando"; anchors.fill: parent; nombre: fila.modelData.icono || "comando"; color: Tema.suave }
                        PuntoLenguaje { visible: fila.modelData.tipo === "archivo"; anchors.centerIn: parent; nombre: fila.modelData.texto }
                    }
                    Text { text: fila.modelData.texto; color: Tema.texto; font.pixelSize: 13; anchors.verticalCenter: parent.verticalCenter }
                    Text {
                        visible: fila.modelData.tipo === "archivo"
                        text: fila.modelData.detalle
                        color: Tema.tenue
                        font.pixelSize: 12
                        elide: Text.ElideMiddle
                        width: Math.min(implicitWidth, 320)
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
                Text {
                    visible: fila.modelData.tipo === "comando" && fila.modelData.detalle !== ""
                    anchors.right: parent.right
                    anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    text: fila.modelData.detalle
                    color: Tema.tenue
                    font.pixelSize: 12
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    onEntered: raiz.elegido = fila.index
                    onClicked: raiz.hacer(fila.index)
                }
            }
        }
    }
}

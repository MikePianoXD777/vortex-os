// El editor de código: números de línea, los colores de cada lenguaje (KSyntaxHighlighting), sangría
// automática, pares de paréntesis y comillas, comentar con Ctrl+/, buscar y reemplazar, sugerencias para
// completar y, en Vex, los errores mientras escribes (con su explicación en español).
import QtQuick
import QtQuick.Controls.Basic
import org.kde.syntaxhighlighting

FocusScope {
    id: editor
    property string ruta: ""
    /// Para un archivo sin guardar: el nombre que se muestra (y del que sale el lenguaje).
    property string nombre: ruta !== "" ? ruta.substring(ruta.lastIndexOf("/") + 1) : "sin título.vx"
    property var leng: ({ id: "", nombre: "", resaltado: "", corre: false, falta: "", comentario: "" })
    property bool modificado: false
    property bool soloLectura: false
    property var problemas: []
    property var sugerencias: []
    property bool revisarEnVivo: true
    property bool autocompletar: true
    property bool numeros: true
    property alias texto: area.text
    property alias area: area
    property int linea: 1
    property int columna: 1
    property bool _cargando: false
    property string _prefijo: ""
    readonly property real altoLinea: area.lineCount > 0 ? (area.contentHeight / area.lineCount) : medida.lineSpacing
    signal cambio()
    // Al cambiar de pestaña, las sugerencias (que flotan encima de todo) se van.
    onVisibleChanged: if (!visible) { popupSug.close(); sugerencias = [] }

    function cargarTexto(t) {
        _cargando = true
        area.text = t
        area.cursorPosition = 0
        _cargando = false
        modificado = false
        revisar()
    }
    function enfocar() { area.forceActiveFocus() }
    function revisar() {
        if (leng.id === "vex" && revisarEnVivo)
            problemas = JSON.parse(codify.revisarVex(area.text))
        else if (problemas.length)
            problemas = []
    }
    function irA(lin, col) {
        var t = area.text
        var p = 0
        for (var i = 1; i < lin && p >= 0; i++)
            p = t.indexOf("\n", p) + 1
        area.cursorPosition = Math.min(t.length, Math.max(0, p) + Math.max(0, (col || 1) - 1))
        area.forceActiveFocus()
    }
    function irAPosicion(p) {
        area.cursorPosition = p
        area.forceActiveFocus()
    }

    // ── Ayudas para editar ────────────────────────────────────────────────────────────────────
    function inicioLinea(p) { return area.text.lastIndexOf("\n", p - 1) + 1 }
    function finLinea(p) { var f = area.text.indexOf("\n", p); return f < 0 ? area.text.length : f }

    function nuevaLinea() {
        if (area.selectionStart !== area.selectionEnd)
            area.remove(area.selectionStart, area.selectionEnd)
        var t = area.text, p = area.cursorPosition
        var antes = t.substring(inicioLinea(p), p)
        var sangria = antes.match(/^[ \t]*/)[0]
        var ultimo = antes.replace(/\s+$/, "").slice(-1)
        var siguiente = t.charAt(p)
        var abre = ultimo === "{" || ultimo === "[" || ultimo === "(" || (ultimo === ":" && leng.id === "python")
        if (!abre) {
            area.insert(p, "\n" + sangria)
            area.cursorPosition = p + 1 + sangria.length
            return
        }
        var adentro = sangria + "    "
        var pareja = { "{": "}", "[": "]", "(": ")" }[ultimo]
        if (pareja && siguiente === pareja) {
            area.insert(p, "\n" + adentro + "\n" + sangria)
        } else {
            area.insert(p, "\n" + adentro)
        }
        area.cursorPosition = p + 1 + adentro.length
    }

    /// Las líneas que toca la selección (o la del cursor): [inicio, fin].
    function lineasSeleccionadas() {
        var a = Math.min(area.selectionStart, area.selectionEnd)
        var b = Math.max(area.selectionStart, area.selectionEnd)
        if (b > a && area.text.charAt(b - 1) === "\n")
            b -= 1
        return [inicioLinea(a), finLinea(b)]
    }

    function reemplazarTramo(ini, fin, nuevo, seleccionar) {
        area.remove(ini, fin)
        area.insert(ini, nuevo)
        if (seleccionar)
            area.select(ini, ini + nuevo.length)
        else
            area.cursorPosition = ini + nuevo.length
    }

    function sangrar(dir) {
        var r = lineasSeleccionadas()
        var lineas = area.text.substring(r[0], r[1]).split("\n")
        var nuevas = lineas.map(function (l) {
            if (dir > 0)
                return l.length ? "    " + l : l
            return l.replace(/^ {1,4}|^\t/, "")
        })
        reemplazarTramo(r[0], r[1], nuevas.join("\n"), lineas.length > 1)
    }

    function comentar() {
        var marca = leng.comentario !== "" ? leng.comentario : "//"
        var r = lineasSeleccionadas()
        var lineas = area.text.substring(r[0], r[1]).split("\n")
        var llenas = lineas.filter(function (l) { return l.trim() !== "" })
        var todas = llenas.length > 0 && llenas.every(function (l) { return l.trim().indexOf(marca) === 0 })
        var minimo = Math.min.apply(null, llenas.map(function (l) { return l.match(/^ */)[0].length }).concat([1e9]))
        var nuevas = lineas.map(function (l) {
            if (l.trim() === "")
                return l
            if (todas) {
                var i = l.indexOf(marca)
                var resto = l.substring(i + marca.length)
                return l.substring(0, i) + (resto.charAt(0) === " " ? resto.substring(1) : resto)
            }
            return l.substring(0, minimo) + marca + " " + l.substring(minimo)
        })
        reemplazarTramo(r[0], r[1], nuevas.join("\n"), lineas.length > 1)
    }

    function duplicarLinea() {
        var p = area.cursorPosition
        var ini = inicioLinea(p), fin = finLinea(p)
        var l = area.text.substring(ini, fin)
        area.insert(fin, "\n" + l)
        area.cursorPosition = p + l.length + 1
    }

    // ── Sugerencias ───────────────────────────────────────────────────────────────────────────
    function prefijoActual() {
        var p = area.cursorPosition
        var antes = area.text.substring(inicioLinea(p), p)
        var m = antes.match(/[A-Za-z0-9_áéíóúñÁÉÍÓÚÑü!]+$/)
        return m ? m[0] : ""
    }
    function pedirSugerencias(forzar) {
        var pre = prefijoActual()
        if ((!autocompletar && !forzar) || pre.length < 2 || soloLectura) {
            popupSug.close()
            sugerencias = []
            return
        }
        _prefijo = pre
        sugerencias = JSON.parse(codify.completar(pre, area.text, leng.id))
        if (sugerencias.length > 0) {
            listaSug.currentIndex = 0
            popupSug.open()
        } else {
            popupSug.close()
        }
    }
    function aceptarSugerencia(i) {
        var s = sugerencias[i]
        popupSug.close()
        if (!s)
            return
        var p = area.cursorPosition
        var ini = p - _prefijo.length
        area.remove(ini, p)
        var texto = s.texto
        var parentesis = s.tipo === "función" && area.text.charAt(ini) !== "("
        area.insert(ini, parentesis ? texto + "()" : texto)
        area.cursorPosition = ini + texto.length + (parentesis ? 1 : 0)
    }

    // ── Buscar ────────────────────────────────────────────────────────────────────────────────
    function abrirBuscar(reemplazar) {
        barraBuscar.visible = true
        barraBuscar.reemplazo = reemplazar
        if (area.selectedText !== "" && area.selectedText.indexOf(" ") < 0)
            campoBuscar.text = area.selectedText
        campoBuscar.forceActiveFocus()
        campoBuscar.selectAll()
    }
    function buscar(adelante) {
        var q = campoBuscar.text.toLowerCase()
        if (q === "")
            return
        var t = area.text.toLowerCase()
        var i = adelante ? t.indexOf(q, area.selectionEnd) : t.lastIndexOf(q, Math.max(0, area.selectionStart - 1))
        if (i < 0)
            i = adelante ? t.indexOf(q) : t.lastIndexOf(q)
        if (i >= 0)
            area.select(i, i + q.length)
    }
    function reemplazarUno() {
        var q = campoBuscar.text
        if (q !== "" && area.selectedText.toLowerCase() === q.toLowerCase()) {
            var ini = area.selectionStart
            area.remove(ini, area.selectionEnd)
            area.insert(ini, campoReemplazo.text)
            area.cursorPosition = ini + campoReemplazo.text.length
        }
        buscar(true)
    }
    function reemplazarTodos() {
        var q = campoBuscar.text
        if (q === "")
            return
        var re = new RegExp(q.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "gi")
        var nuevo = area.text.replace(re, function () { return campoReemplazo.text })
        if (nuevo !== area.text)
            reemplazarTramo(0, area.text.length, nuevo, false)
    }
    readonly property int coincidencias: {
        var q = campoBuscar.text.toLowerCase()
        if (!barraBuscar.visible || q === "")
            return 0
        return area.text.toLowerCase().split(q).length - 1
    }

    FontMetrics { id: medida; font: area.font }

    Rectangle { anchors.fill: parent; color: Tema.fondo }

    // ── Números de línea ──────────────────────────────────────────────────────────────────────
    Item {
        id: margen
        visible: editor.numeros
        width: visible ? Math.max(3, String(area.lineCount).length) * medida.averageCharacterWidth + 34 : 0
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        clip: true
        ListView {
            id: listaNumeros
            anchors.fill: parent
            interactive: false
            model: area.lineCount
            contentY: flick.contentY - area.topPadding
            delegate: Item {
                required property int index
                width: margen.width
                height: editor.altoLinea
                readonly property bool conError: editor.problemas.some(function (p) { return p.linea === index + 1 })
                Rectangle {
                    visible: parent.conError
                    width: 6; height: 6; radius: 3
                    color: Tema.peligro
                    x: 8
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    anchors.right: parent.right
                    anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    text: index + 1
                    font.family: Tema.mono
                    font.pixelSize: Tema.tamanoCodigo - 2
                    color: index + 1 === editor.linea ? Tema.texto : "#4a4a4a"
                }
            }
        }
    }

    // ── El texto ──────────────────────────────────────────────────────────────────────────────
    Flickable {
        id: flick
        anchors.left: margen.right
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        contentWidth: area.width
        contentHeight: area.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: BarraScroll {}
        ScrollBar.horizontal: BarraScroll { orientation: Qt.Horizontal }

        function asegurarVisible(r) {
            if (contentX >= r.x - 20)
                contentX = Math.max(0, r.x - 20)
            else if (contentX + width <= r.x + r.width + 30)
                contentX = r.x + r.width + 30 - width
            if (contentY >= r.y)
                contentY = r.y
            else if (contentY + height <= r.y + r.height + 8)
                contentY = r.y + r.height + 8 - height
        }

        // La línea del cursor.
        Rectangle {
            y: area.cursorRectangle.y
            width: area.width
            height: area.cursorRectangle.height
            color: Tema.lineaActual
            visible: area.activeFocus && area.selectionStart === area.selectionEnd
        }

        TextEdit {
            id: area
            width: Math.max(flick.width, contentWidth + leftPadding + 60)
            height: Math.max(flick.height, contentHeight + topPadding + flick.height * 0.4)
            leftPadding: 10
            topPadding: 8
            focus: true
            readOnly: editor.soloLectura
            selectByMouse: true
            persistentSelection: true
            wrapMode: TextEdit.NoWrap
            textFormat: TextEdit.PlainText
            font.family: Tema.mono
            font.pixelSize: Tema.tamanoCodigo
            color: "#e8e8e8"
            selectionColor: Tema.seleccion
            selectedTextColor: "#ffffff"
            tabStopDistance: medida.averageCharacterWidth * 4
            cursorDelegate: Rectangle {
                width: 2
                color: Tema.texto
                visible: area.activeFocus
                SequentialAnimation on opacity {
                    running: area.activeFocus
                    loops: Animation.Infinite
                    NumberAnimation { to: 1; duration: 0 }
                    PauseAnimation { duration: 530 }
                    NumberAnimation { to: 0; duration: 80 }
                    PauseAnimation { duration: 400 }
                    NumberAnimation { to: 1; duration: 80 }
                }
            }
            onCursorRectangleChanged: flick.asegurarVisible(cursorRectangle)
            onCursorPositionChanged: {
                var t = text, p = cursorPosition
                var ini = t.lastIndexOf("\n", p - 1) + 1
                var n = 1, i = -1
                while ((i = t.indexOf("\n", i + 1)) >= 0 && i < p)
                    n++
                editor.linea = n
                editor.columna = p - ini + 1
            }
            onTextChanged: {
                if (editor._cargando)
                    return
                if (!editor.modificado)
                    editor.modificado = true
                editor.cambio()
                temporizadorRevisar.restart()
                if (activeFocus)
                    temporizadorSugerir.restart()
            }

            Keys.onPressed: function (e) {
                var ctrl = e.modifiers & Qt.ControlModifier
                if (popupSug.opened) {
                    if (e.key === Qt.Key_Down) { listaSug.incrementCurrentIndex(); e.accepted = true; return }
                    if (e.key === Qt.Key_Up) { listaSug.decrementCurrentIndex(); e.accepted = true; return }
                    if (e.key === Qt.Key_Tab || e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
                        editor.aceptarSugerencia(listaSug.currentIndex); e.accepted = true; return
                    }
                    if (e.key === Qt.Key_Escape) { popupSug.close(); e.accepted = true; return }
                }
                if (readOnly)
                    return
                if (ctrl && e.key === Qt.Key_Slash) { editor.comentar(); e.accepted = true; return }
                if (ctrl && e.key === Qt.Key_Space) { editor.pedirSugerencias(true); e.accepted = true; return }
                if (ctrl && (e.modifiers & Qt.ShiftModifier) && e.key === Qt.Key_D) { editor.duplicarLinea(); e.accepted = true; return }
                if (ctrl && e.key === Qt.Key_F) { editor.abrirBuscar(false); e.accepted = true; return }
                if (ctrl && e.key === Qt.Key_H) { editor.abrirBuscar(true); e.accepted = true; return }
                if (ctrl)
                    return
                if (e.key === Qt.Key_Tab) {
                    if (selectedText.indexOf(" ") >= 0)
                        editor.sangrar(1)
                    else
                        insert(cursorPosition, "    ")
                    e.accepted = true
                    return
                }
                if (e.key === Qt.Key_Backtab) { editor.sangrar(-1); e.accepted = true; return }
                if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { editor.nuevaLinea(); e.accepted = true; return }
                var p = cursorPosition
                var hay = selectionStart !== selectionEnd
                if (e.key === Qt.Key_Backspace && !hay && p > 0) {
                    var antes = text.substring(editor.inicioLinea(p), p)
                    var par = text.charAt(p - 1) + text.charAt(p)
                    if (["()", "[]", "{}", "\"\""].indexOf(par) >= 0) {
                        remove(p - 1, p + 1); e.accepted = true; return
                    }
                    if (antes.length >= 4 && /^ +$/.test(antes) && antes.length % 4 === 0) {
                        remove(p - 4, p); e.accepted = true; return
                    }
                    return
                }
                var c = e.text
                var cierres = { ")": 1, "]": 1, "}": 1 }
                if (c in cierres && !hay && text.charAt(p) === c) {
                    cursorPosition = p + 1; e.accepted = true; return
                }
                if (c === "}" && !hay) {
                    var linea = text.substring(editor.inicioLinea(p), p)
                    if (linea.length >= 4 && /^ +$/.test(linea)) {
                        remove(p - 4, p); insert(p - 4, "}"); cursorPosition = p - 3; e.accepted = true; return
                    }
                }
                var pares = { "(": ")", "[": "]", "{": "}", "\"": "\"" }
                if (c in pares) {
                    if (hay) {
                        var a = Math.min(selectionStart, selectionEnd), b = Math.max(selectionStart, selectionEnd)
                        var dentro = getText(a, b)
                        remove(a, b); insert(a, c + dentro + pares[c]); select(a + 1, a + 1 + dentro.length)
                        e.accepted = true; return
                    }
                    if (c === "\"") {
                        if (text.charAt(p) === "\"") { cursorPosition = p + 1; e.accepted = true; return }
                        if (/[\w"]/.test(text.charAt(p - 1)) || /\w/.test(text.charAt(p)))
                            return
                    } else if (/\w/.test(text.charAt(p))) {
                        return
                    }
                    insert(p, c + pares[c]); cursorPosition = p + 1; e.accepted = true; return
                }
            }

            // Los errores de Vex: una rayita roja ondulada y su explicación al pasar el mouse.
            Repeater {
                model: editor.problemas
                delegate: Item {
                    id: marca
                    required property var modelData
                    readonly property rect a: area.positionToRectangle(Math.min(modelData.inicio, area.length))
                    readonly property rect b: area.positionToRectangle(Math.min(modelData.fin, area.length))
                    x: a.x
                    y: a.y + a.height - 3
                    width: Math.max(10, b.y === a.y ? b.x - a.x : 40)
                    height: 4
                    Canvas {
                        anchors.fill: parent
                        onWidthChanged: requestPaint()
                        onPaint: {
                            var g = getContext("2d")
                            g.clearRect(0, 0, width, height)
                            g.strokeStyle = "#ff6b6b"
                            g.lineWidth = 1.3
                            g.beginPath()
                            for (var x = 0; x <= width; x += 3)
                                g.lineTo(x, (x / 3) % 2 === 0 ? height - 1 : 1)
                            g.stroke()
                        }
                    }
                    MouseArea {
                        id: sobre
                        x: 0
                        y: -marca.a.height
                        width: marca.width
                        height: marca.a.height + 4
                        hoverEnabled: true
                        acceptedButtons: Qt.NoButton
                    }
                    ToolTip {
                        visible: sobre.containsMouse
                        delay: 200
                        contentItem: Text {
                            text: "<b>" + marca.modelData.titulo + "</b><br>" + marca.modelData.mensaje
                                  + (marca.modelData.pista !== "" ? "<br><i>" + marca.modelData.pista + "</i>" : "")
                            color: Tema.texto
                            textFormat: Text.StyledText
                            font.pixelSize: 12
                        }
                        background: Rectangle { color: Tema.tarjeta; border.color: Tema.peligro; radius: 6 }
                    }
                }
            }
        }
    }

    SyntaxHighlighter {
        id: colores
        textEdit: area
        definition: editor.leng.resaltado !== "" ? editor.leng.resaltado : Repository.definitionForFileName(editor.nombre)
        theme: Repository.theme("Vortex Codify")
    }

    Timer {
        id: temporizadorRevisar
        interval: 350
        onTriggered: editor.revisar()
    }
    Timer {
        id: temporizadorSugerir
        interval: 90
        onTriggered: editor.pedirSugerencias(false)
    }

    // ── La tarjeta del error (abajo a la derecha), estilo Elm ──────────────────────────────────
    Rectangle {
        id: tarjetaError
        visible: editor.problemas.length > 0 && !editor.soloLectura
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 14
        width: Math.min(parent.width - 80, 460)
        height: columnaError.implicitHeight + 22
        radius: 12
        color: "#140a0a"
        border.color: "#5c2626"
        Column {
            id: columnaError
            x: 14
            y: 11
            width: parent.width - 28
            spacing: 4
            Row {
                spacing: 7
                Icono { nombre: "alerta"; width: 15; height: 15; color: Tema.peligro; anchors.verticalCenter: parent.verticalCenter }
                Text {
                    text: editor.problemas.length ? editor.problemas[0].titulo + "  ·  línea " + editor.problemas[0].linea : ""
                    color: Tema.peligro
                    font.pixelSize: 11
                    font.weight: Font.Bold
                    font.letterSpacing: 0.5
                }
            }
            Text {
                width: parent.width
                text: editor.problemas.length ? editor.problemas[0].mensaje : ""
                color: Tema.texto
                font.pixelSize: 13
                wrapMode: Text.WordWrap
            }
            Text {
                width: parent.width
                visible: editor.problemas.length > 0 && editor.problemas[0].pista !== ""
                text: editor.problemas.length ? "💡 " + editor.problemas[0].pista : ""
                color: Tema.suave
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: editor.irAPosicion(editor.problemas[0].inicio)
        }
    }

    // ── Sugerencias ───────────────────────────────────────────────────────────────────────────
    Popup {
        id: popupSug
        parent: area
        x: area.cursorRectangle.x - medida.advanceWidth(editor._prefijo)
        y: area.cursorRectangle.y + area.cursorRectangle.height + 3
        width: 380
        height: Math.min(editor.sugerencias.length, 8) * 30 + 10
        padding: 5
        focus: false
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        background: Rectangle { color: Tema.tarjeta; border.color: Tema.bordeFuerte; radius: 8 }
        contentItem: ListView {
            id: listaSug
            clip: true
            model: editor.sugerencias
            highlightMoveDuration: 0
            highlight: Rectangle { color: Tema.tarjetaHover; radius: 5 }
            delegate: Item {
                required property var modelData
                required property int index
                width: listaSug.width
                height: 30
                Text {
                    id: tipoSug
                    x: 8
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.tipo === "función" ? "ƒ" : modelData.tipo === "palabra" ? "◆" : modelData.tipo === "tipo" ? "T" : "·"
                    color: modelData.tipo === "función" ? "#7fd4c8" : modelData.tipo === "palabra" ? "#ffffff" : modelData.tipo === "tipo" ? "#f5c97a" : Tema.tenue
                    font.pixelSize: 12
                    width: 14
                }
                Text {
                    id: textoSug
                    x: 28
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.texto
                    color: Tema.texto
                    font.family: Tema.mono
                    font.pixelSize: 13
                }
                Text {
                    anchors.left: textoSug.right
                    anchors.leftMargin: 12
                    anchors.right: parent.right
                    anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.detalle
                    elide: Text.ElideRight
                    color: Tema.tenue
                    font.pixelSize: 11
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: editor.aceptarSugerencia(index)
                }
            }
        }
    }

    // ── Buscar y reemplazar (Ctrl+F, Ctrl+H) ───────────────────────────────────────────────────
    Rectangle {
        id: barraBuscar
        property bool reemplazo: false
        visible: false
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.margins: 10
        anchors.rightMargin: 22
        width: 420
        height: columnaBuscar.implicitHeight + 16
        radius: 10
        color: Tema.tarjeta
        border.color: Tema.bordeFuerte
        Column {
            id: columnaBuscar
            x: 8
            y: 8
            width: parent.width - 16
            spacing: 6
            Row {
                spacing: 6
                Campo {
                    id: campoBuscar
                    width: 220
                    implicitHeight: 28
                    placeholderText: "Buscar"
                    Keys.onReturnPressed: function (e) { editor.buscar(!(e.modifiers & Qt.ShiftModifier)) }
                    Keys.onEscapePressed: { barraBuscar.visible = false; editor.enfocar() }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 56
                    text: editor.coincidencias === 0 ? (campoBuscar.text === "" ? "" : "Nada") : editor.coincidencias + (editor.coincidencias === 1 ? " vez" : " veces")
                    color: editor.coincidencias === 0 && campoBuscar.text !== "" ? Tema.peligro : Tema.tenue
                    font.pixelSize: 11
                }
                BotonIcono { icono: "arriba"; tam: 26; ayuda: "Anterior (Shift+Enter)"; onClic: editor.buscar(false) }
                BotonIcono { icono: "abajo"; tam: 26; ayuda: "Siguiente (Enter)"; onClic: editor.buscar(true) }
                BotonIcono { icono: "cerrar"; tam: 26; ayuda: "Cerrar (Esc)"; onClic: { barraBuscar.visible = false; editor.enfocar() } }
            }
            Row {
                visible: barraBuscar.reemplazo
                spacing: 6
                Campo {
                    id: campoReemplazo
                    width: 220
                    implicitHeight: 28
                    placeholderText: "Reemplazar con"
                    Keys.onReturnPressed: editor.reemplazarUno()
                }
                Boton { chico: true; texto: "Reemplazar"; onClic: editor.reemplazarUno() }
                Boton { chico: true; texto: "Todos"; onClic: editor.reemplazarTodos() }
            }
        }
    }
}

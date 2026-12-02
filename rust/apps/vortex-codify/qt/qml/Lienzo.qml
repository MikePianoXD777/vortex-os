// Programar con bloques: el lienzo donde se arman los programas y, a la derecha, el código de Vex que
// escriben (con sus errores marcados en el bloque que los tiene).
//
// Los bloques se guardan como un árbol (ver src/bloques/mod.rs): {b: id, c: {hueco: texto}, d: [...], s: [...]}.
// Una ruta como "0/d/2" dice dónde está un bloque: el 0 de arriba, adentro, el 2.
import QtQuick
import QtQuick.Controls.Basic

Rectangle {
    id: lienzo
    property var catalogo: ({ categorias: [], bloques: [], recetas: [] })
    property var fantasma: null
    property var arbol: []
    property var historial: []
    property var porRehacer: []
    property string seleccion: ""
    property var huecoActivo: null
    property string codigo: ""
    property var lineasRuta: []
    property var problemas: []
    property string rutaError: ""
    readonly property int total: contar(arbol)
    signal correr(string codigo)
    signal aEditor(string codigo)
    signal desdeEditor()
    signal aviso(string texto)
    signal guardar(string json)

    color: Tema.fondo

    // ── El catálogo ───────────────────────────────────────────────────────────────────────────
    readonly property var defs: {
        var m = {}
        for (var i = 0; i < catalogo.bloques.length; i++)
            m[catalogo.bloques[i].id] = catalogo.bloques[i]
        return m
    }
    readonly property var colores: {
        var m = {}
        for (var i = 0; i < catalogo.categorias.length; i++)
            m[catalogo.categorias[i].id] = catalogo.categorias[i].color
        return m
    }
    function defDe(id) { return defs[id] || { id: id, cat: "control", forma: "Orden", partes: [{ t: "(" + id + ")" }], ayuda: "" } }
    function colorDe(cat) { return colores[cat] || "#888888" }
    function tieneAdentro(forma) { return forma === "Envoltura" || forma === "EnvolturaSino" || forma === "DefinicionEnvoltura" }
    function esValor(forma) { return forma === "Valor" || forma === "Logico" }
    function soloArriba(forma) { return forma === "Definicion" || forma === "DefinicionEnvoltura" }

    // ── Caminar el árbol ──────────────────────────────────────────────────────────────────────
    function listaDe(a, rutaLista) {
        if (rutaLista === "")
            return a
        var p = rutaLista.split("/")
        var lista = a
        for (var i = 0; i < p.length; i += 2) {
            var n = lista[parseInt(p[i])]
            if (!n)
                return null
            if (!n[p[i + 1]])
                n[p[i + 1]] = []
            lista = n[p[i + 1]]
        }
        return lista
    }
    function separar(ruta) {
        var i = ruta.lastIndexOf("/")
        return i < 0 ? ["", parseInt(ruta)] : [ruta.substring(0, i), parseInt(ruta.substring(i + 1))]
    }
    function nodoEn(a, ruta) {
        if (ruta === "")
            return null
        var s = separar(ruta)
        var l = listaDe(a, s[0])
        return l ? l[s[1]] : null
    }
    function nuevoNodo(id) {
        var f = defDe(id).forma
        var n = { b: id, c: {} }
        if (tieneAdentro(f))
            n.d = []
        if (f === "EnvolturaSino")
            n.s = []
        return n
    }
    function contar(lista) {
        var t = 0
        for (var i = 0; lista && i < lista.length; i++)
            t += 1 + contar(lista[i].d) + contar(lista[i].s)
        return t
    }
    /// Si se quita el bloque `indice` de `rutaLista`, las rutas que pasan por un hermano de más abajo bajan uno.
    function ajustarRuta(ruta, rutaLista, indice) {
        var pre = rutaLista === "" ? [] : rutaLista.split("/")
        var p = ruta === "" ? [] : ruta.split("/")
        for (var i = 0; i < pre.length; i++)
            if (p[i] !== pre[i])
                return ruta
        if (p.length > pre.length && parseInt(p[pre.length]) > indice)
            p[pre.length] = String(parseInt(p[pre.length]) - 1)
        return p.join("/")
    }

    // ── Cambiar el árbol (con deshacer) ───────────────────────────────────────────────────────
    function cambiar(fn) {
        historial.push(JSON.stringify(arbol))
        if (historial.length > 150)
            historial.shift()
        porRehacer = []
        var copia = JSON.parse(JSON.stringify(arbol))
        fn(copia)
        arbol = copia
        regenerar()
        temporizadorGuardar.restart()
    }
    function deshacer() {
        if (!historial.length)
            return
        porRehacer.push(JSON.stringify(arbol))
        arbol = JSON.parse(historial.pop())
        seleccion = ""
        regenerar()
        temporizadorGuardar.restart()
    }
    function rehacer() {
        if (!porRehacer.length)
            return
        historial.push(JSON.stringify(arbol))
        arbol = JSON.parse(porRehacer.pop())
        regenerar()
        temporizadorGuardar.restart()
    }
    function insertar(rutaLista, indice, nodo) {
        if (soloArriba(defDe(nodo.b).forma) && rutaLista !== "") {
            rutaLista = ""
            indice = arbol.length
        }
        cambiar(function (a) {
            var l = listaDe(a, rutaLista)
            l.splice(Math.min(indice, l.length), 0, nodo)
        })
        seleccion = (rutaLista === "" ? "" : rutaLista + "/") + Math.min(indice, listaDe(arbol, rutaLista).length - 1)
    }
    /// Un clic en un bloque de la paleta: va después del seleccionado (o adentro, si es un «si», «para»…).
    function agregar(id) {
        var f = defDe(id).forma
        if (esValor(f)) {
            if (huecoActivo && huecoActivo.lienzo === lienzo)
                huecoActivo.insertar(codigoDeValor(id))
            else
                aviso("Los bloques redondos son valores: suéltalos dentro de un hueco de otro bloque (o haz clic en un hueco y luego en el bloque).")
            return
        }
        var n = nuevoNodo(id)
        var sel = nodoEn(arbol, seleccion)
        if (soloArriba(f) || !sel) {
            insertar("", arbol.length, n)
        } else if (tieneAdentro(defDe(sel.b).forma)) {
            insertar(seleccion + "/d", sel.d ? sel.d.length : 0, n)
        } else {
            var s = separar(seleccion)
            insertar(s[0], s[1] + 1, n)
        }
    }
    function quitar(ruta) {
        var s = separar(ruta)
        cambiar(function (a) { listaDe(a, s[0]).splice(s[1], 1) })
        seleccion = ""
    }
    function duplicar(ruta) {
        var s = separar(ruta)
        cambiar(function (a) {
            var l = listaDe(a, s[0])
            l.splice(s[1] + 1, 0, JSON.parse(JSON.stringify(l[s[1]])))
        })
        seleccion = (s[0] === "" ? "" : s[0] + "/") + (s[1] + 1)
    }
    function moverUno(ruta, dir) {
        var s = separar(ruta)
        var l = listaDe(arbol, s[0])
        var j = s[1] + dir
        if (!l || j < 0 || j >= l.length)
            return
        cambiar(function (a) {
            var m = listaDe(a, s[0])
            var t = m[s[1]]
            m[s[1]] = m[j]
            m[j] = t
        })
        seleccion = (s[0] === "" ? "" : s[0] + "/") + j
    }
    function mover(origen, rutaLista, indice) {
        if (rutaLista === origen || rutaLista.indexOf(origen + "/") === 0)
            return // dentro de sí mismo
        var s = separar(origen)
        cambiar(function (a) {
            var nodo = listaDe(a, s[0]).splice(s[1], 1)[0]
            var destino = ajustarRuta(rutaLista, s[0], s[1])
            var i = indice
            if (destino === s[0] && i > s[1])
                i--
            if (soloArriba(defDe(nodo.b).forma) && destino !== "") {
                destino = ""
                i = a.length
            }
            var l = listaDe(a, destino)
            l.splice(Math.min(i, l.length), 0, nodo)
        })
        seleccion = ""
    }
    /// Algo se soltó en una ranura. Se hace después del evento (el bloque arrastrado puede desaparecer).
    function soltar(rutaLista, indice, carga) {
        Qt.callLater(function () {
            if (carga.tipo === "mover")
                mover(carga.ruta, rutaLista, indice)
            else if (carga.tipo === "receta")
                ponerReceta(carga.id, rutaLista, indice)
            else if (esValor(defDe(carga.b).forma))
                aviso("Los bloques redondos van dentro de un hueco de otro bloque.")
            else
                insertar(rutaLista, indice, nuevoNodo(carga.b))
        })
    }
    function ponerCampo(ruta, campo, valor) {
        var n = nodoEn(arbol, ruta)
        if (!n)
            return
        if (!n.c)
            n.c = {}
        n.c[campo] = valor
        regenerar()
        temporizadorGuardar.restart()
    }
    function codigoDeValor(id) {
        return JSON.parse(codify.generar(JSON.stringify([{ b: id }]))).codigo.trim()
    }
    function ponerReceta(id, rutaLista, indice) {
        var nodos = JSON.parse(codify.receta(id))
        cambiar(function (a) {
            var l = listaDe(a, rutaLista)
            Array.prototype.splice.apply(l, [Math.min(indice, l.length), 0].concat(nodos))
        })
    }
    function cargarReceta(id) {
        var nodos = JSON.parse(codify.receta(id))
        cambiar(function (a) {
            a.length = 0
            for (var i = 0; i < nodos.length; i++)
                a.push(nodos[i])
        })
        seleccion = ""
    }
    function desdeCodigo(texto) {
        var r = JSON.parse(codify.aBloques(texto))
        if (r.error) {
            aviso("No pude pasar ese código a bloques. " + r.error)
            return false
        }
        cambiar(function (a) {
            a.length = 0
            for (var i = 0; i < r.bloques.length; i++)
                a.push(r.bloques[i])
        })
        seleccion = ""
        return true
    }
    function limpiar() {
        cambiar(function (a) { a.length = 0 })
        seleccion = ""
    }
    function cargarGuardado(json) {
        try {
            var a = JSON.parse(json)
            if (Array.isArray(a))
                arbol = a
        } catch (e) {}
        regenerar()
    }
    function regenerar() {
        var g = JSON.parse(codify.generar(JSON.stringify(arbol)))
        codigo = g.codigo
        lineasRuta = g.lineas
        problemas = codigo.trim() === "" ? [] : JSON.parse(codify.revisarVex(codigo))
        rutaError = problemas.length ? (lineasRuta[problemas[0].linea - 1] || "") : ""
        vistaCodigo.cargarTexto(codigo)
    }

    // ── Arrastrar (lo usan el lienzo y la paleta) ─────────────────────────────────────────────
    function prepararArrastre(area, m, carga, def) {
        fantasma.carga = carga
        fantasma.def = def
        fantasma.colorTira = colorDe(def.cat)
        fantasma.Drag.keys = (carga.tipo !== "receta" && esValor(def.forma)) ? ["valor"] : ["bloque"]
        var p = area.mapToItem(fantasma.parent, m.x, m.y)
        fantasma.x = p.x - 20
        fantasma.y = p.y - 18
    }
    function moverArrastre(area) {
        if (area.drag.active && !fantasma.visible) {
            fantasma.visible = true
            fantasma.Drag.active = true
        }
    }
    function soltarArrastre() {
        if (!fantasma.visible)
            return false
        fantasma.Drag.drop()
        fantasma.Drag.active = false
        fantasma.visible = false
        return true
    }

    Timer {
        id: temporizadorGuardar
        interval: 800
        onTriggered: lienzo.guardar(JSON.stringify(lienzo.arbol))
    }

    // ── La barra de arriba ────────────────────────────────────────────────────────────────────
    Rectangle {
        id: barra
        width: parent.width
        height: 50
        color: Tema.fondo
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Tema.borde }
        Row {
            x: 18
            anchors.verticalCenter: parent.verticalCenter
            spacing: 10
            Icono { nombre: "bloques"; width: 20; height: 20; color: Tema.texto; anchors.verticalCenter: parent.verticalCenter }
            Text { text: "Bloques"; color: Tema.texto; font.pixelSize: 16; font.weight: Font.DemiBold; anchors.verticalCenter: parent.verticalCenter }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: lienzo.total === 0 ? "" : lienzo.total + (lienzo.total === 1 ? " bloque" : " bloques")
                color: Tema.tenue
                font.pixelSize: 12
            }
        }
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 14
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6
            BotonIcono { icono: "deshacer"; ayuda: "Deshacer (Ctrl+Z)"; onClic: lienzo.deshacer() }
            BotonIcono { icono: "rehacer"; ayuda: "Rehacer (Ctrl+Shift+Z)"; onClic: lienzo.rehacer() }
            Boton { chico: true; icono: "codigo"; texto: "Desde el editor"; onClic: lienzo.desdeEditor() }
            Boton { chico: true; icono: "nota"; texto: "Pasar al editor"; habilitado: lienzo.total > 0; onClic: lienzo.aEditor(lienzo.codigo) }
            Boton { chico: true; icono: "basura"; texto: "Limpiar"; habilitado: lienzo.total > 0; onClic: lienzo.limpiar() }
            Boton { chico: true; primario: true; icono: "play"; texto: "Correr"; habilitado: lienzo.total > 0; onClic: lienzo.correr(lienzo.codigo) }
        }
    }

    // ── El lienzo ─────────────────────────────────────────────────────────────────────────────
    Flickable {
        id: superficie
        anchors.top: barra.bottom
        anchors.left: parent.left
        anchors.right: panelCodigo.left
        anchors.bottom: parent.bottom
        clip: true
        contentWidth: Math.max(width, raizBloques.x + raizBloques.width + 260)
        contentHeight: Math.max(height, raizBloques.y + raizBloques.height + 200)
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: BarraScroll {}
        ScrollBar.horizontal: BarraScroll { orientation: Qt.Horizontal }

        // Puntitos de fondo, como una hoja de trabajo.
        Image {
            width: superficie.contentWidth
            height: superficie.contentHeight
            fillMode: Image.Tile
            source: "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><circle cx="2" cy="2" r="1" fill="#1e1e1e"/></svg>')
            MouseArea {
                anchors.fill: parent
                onClicked: { lienzo.seleccion = ""; lienzo.forceActiveFocus() }
            }
        }
        ListaBloques {
            id: raizBloques
            x: 36
            y: 28
            nodos: lienzo.arbol
            rutaLista: ""
            lienzo: lienzo
        }
        // Una ranura grande al final, para soltar con facilidad.
        DropArea {
            x: 0
            y: raizBloques.y + raizBloques.height
            width: superficie.contentWidth
            height: Math.max(120, superficie.contentHeight - y)
            keys: ["bloque"]
            onDropped: function (drop) {
                lienzo.soltar("", lienzo.arbol.length, drop.source.carga)
                drop.accept()
            }
        }
    }
    Column {
        visible: lienzo.total === 0
        anchors.centerIn: superficie
        spacing: 12
        Icono { nombre: "bloques"; width: 46; height: 46; color: "#3a3a3a"; anchors.horizontalCenter: parent.horizontalCenter; trazo: 1.4 }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "Arrastra bloques aquí o haz clic en uno de la izquierda"
            color: Tema.suave
            font.pixelSize: 15
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: "¿No sabes por dónde empezar? Abre una receta 📜 y cámbiala."
            color: Tema.tenue
            font.pixelSize: 13
        }
    }

    // ── El código que escriben ────────────────────────────────────────────────────────────────
    Rectangle {
        id: panelCodigo
        anchors.top: barra.bottom
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        width: Math.min(440, parent.width * 0.4)
        color: Tema.panel
        Rectangle { width: 1; height: parent.height; color: Tema.borde }
        Row {
            x: 16
            y: 12
            spacing: 8
            Text { text: "CÓDIGO DE VEX"; color: Tema.suave; font.pixelSize: 11; font.weight: Font.Bold; font.letterSpacing: 0.8 }
            Text {
                visible: lienzo.total > 0
                text: lienzo.problemas.length ? "⊗ tiene un error" : "✓ sin errores"
                color: lienzo.problemas.length ? Tema.peligro : Tema.exito
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
        }
        Editor {
            id: vistaCodigo
            anchors.fill: parent
            anchors.topMargin: 36
            anchors.leftMargin: 1
            soloLectura: true
            ruta: ""
            nombre: "bloques.vx"
            leng: ({ id: "vex", nombre: "Vex", resaltado: "Vex", corre: true, falta: "", comentario: "//" })
            revisarEnVivo: false
            problemas: lienzo.problemas
        }
        // El error, explicado (y señalado en su bloque con borde rojo).
        Rectangle {
            visible: lienzo.problemas.length > 0
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: 12
            height: colError.implicitHeight + 20
            radius: 12
            color: "#140a0a"
            border.color: "#5c2626"
            Column {
                id: colError
                x: 12
                y: 10
                width: parent.width - 24
                spacing: 4
                Text {
                    text: lienzo.problemas.length ? lienzo.problemas[0].titulo : ""
                    color: Tema.peligro
                    font.pixelSize: 11
                    font.weight: Font.Bold
                }
                Text {
                    width: parent.width
                    text: lienzo.problemas.length ? lienzo.problemas[0].mensaje : ""
                    color: Tema.texto
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                }
                Text {
                    width: parent.width
                    visible: lienzo.problemas.length > 0 && lienzo.problemas[0].pista !== ""
                    text: lienzo.problemas.length ? "💡 " + lienzo.problemas[0].pista : ""
                    color: Tema.suave
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }
            }
        }
    }

    Keys.onPressed: function (e) {
        if (!(e.modifiers & Qt.ControlModifier)) {
            if ((e.key === Qt.Key_Delete || e.key === Qt.Key_Backspace) && seleccion !== "") {
                quitar(seleccion)
                e.accepted = true
            }
            return
        }
        if (e.key === Qt.Key_Z && (e.modifiers & Qt.ShiftModifier)) { rehacer(); e.accepted = true }
        else if (e.key === Qt.Key_Z) { deshacer(); e.accepted = true }
        else if (e.key === Qt.Key_Y) { rehacer(); e.accepted = true }
        else if (e.key === Qt.Key_D && seleccion !== "") { duplicar(seleccion); e.accepted = true }
    }
}

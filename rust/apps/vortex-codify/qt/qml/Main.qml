// Vortex Codify: el editor de código de Vortexine's. Arriba la barra con Correr; a la izquierda la barra
// de actividad (archivos, bloques, guías, terminal); en medio las pestañas (archivos, bloques, una guía);
// abajo la salida, los problemas y la terminal; y hasta abajo la barra de estado.
import QtCore
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs

ApplicationWindow {
    id: ventana
    width: 1440
    height: 900
    minimumWidth: 940
    minimumHeight: 580
    visible: true
    color: Tema.fondo
    title: (tituloActual !== "" ? tituloActual + " — " : "") + "Vortex Codify"

    // ── El estado ─────────────────────────────────────────────────────────────────────────────
    property var arbol: []
    property var recuerdos: ({ recientes: [], tamano_letra: 15, guias_hechas: [], bloques: "" })
    readonly property var catalogo: JSON.parse(codify.catalogo())
    readonly property var guias: JSON.parse(codify.guias())
    property string lateral: "archivos"          // «archivos», «guias» o «» (escondido)
    property bool abajoVisible: false
    property int actual: 0
    property var editor: null                    // el Editor de la pestaña actual (si es un archivo)
    property string tipoActual: "bienvenida"
    property string tituloActual: ""
    property var ultimoVex: null                 // el último editor de Vex que se usó (para «Desde el editor»)
    property bool autocompletar: true
    property bool revisarEnVivo: true
    property string avisoTexto: ""
    property int pendienteCerrar: -1
    property bool saliendo: false

    // ── Lo que lee la prueba (tests/interfaz.rs) ─────────────────────────────────────────────
    readonly property int totalBloques: catalogo.bloques.length
    readonly property int totalArbol: arbol.length
    readonly property string lenguajeActual: editor ? editor.leng.id : ""
    readonly property int totalPestanas: pestanas.count
    readonly property string textoSalida: panel.textoSalida
    readonly property int totalProblemas: editor ? editor.problemas.length : 0
    readonly property string primerProblema: editor && editor.problemas.length ? editor.problemas[0].titulo + ": " + editor.problemas[0].mensaje : ""
    readonly property int totalSugerencias: editor ? editor.sugerencias.length : 0
    readonly property string codigoBloques: vistaBloques.lienzo.codigo
    readonly property int totalLienzo: vistaBloques.lienzo.total
    readonly property string tituloGuia: vistaGuia.guia ? vistaGuia.guia.titulo : ""

    ListModel { id: pestanas }   // {tipo: bienvenida|archivo|bloques|guia, ruta, titulo, modificado}

    // ── Pestañas ──────────────────────────────────────────────────────────────────────────────
    function refrescarActual() {
        if (pestanas.count === 0) {
            editor = null
            tipoActual = ""
            tituloActual = ""
            return
        }
        actual = Math.max(0, Math.min(actual, pestanas.count - 1))
        var p = pestanas.get(actual)
        tipoActual = p.tipo
        tituloActual = p.titulo
        var l = contenidos.itemAt(actual)
        editor = p.tipo === "archivo" && l && l.item ? l.item : null
        if (editor && editor.leng.id === "vex")
            ultimoVex = editor
    }
    onActualChanged: refrescarActual()
    function buscarPestana(tipo, ruta) {
        for (var i = 0; i < pestanas.count; i++) {
            var p = pestanas.get(i)
            if (p.tipo === tipo && (tipo !== "archivo" || (ruta !== "" && p.ruta === ruta)))
                return i
        }
        return -1
    }
    function irAPestana(i) {
        actual = i
        refrescarActual()
    }
    function abrirPestana(tipo, ruta, titulo) {
        var i = buscarPestana(tipo, ruta)
        if (i < 0) {
            pestanas.append({ tipo: tipo, ruta: ruta, titulo: titulo, modificado: false })
            i = pestanas.count - 1
        } else {
            pestanas.setProperty(i, "titulo", titulo)
        }
        irAPestana(i)
        return i
    }
    function nombreDe(ruta) { return ruta.substring(ruta.lastIndexOf("/") + 1) }
    function carpetaDe(ruta) { return ruta.substring(0, ruta.lastIndexOf("/")) }

    function abrirArchivo(ruta) {
        ruta = String(ruta)
        abrirPestana("archivo", ruta, nombreDe(ruta))
    }
    function nuevoArchivo(texto) {
        pestanas.append({ tipo: "archivo", ruta: "", titulo: "sin título.vx", modificado: texto !== undefined && texto !== "" })
        irAPestana(pestanas.count - 1)
        if (texto !== undefined && editor) {
            editor.cargarTexto(texto)
            editor.modificado = true
            pestanas.setProperty(actual, "modificado", true)
        }
        if (editor)
            editor.enfocar()
    }
    function cerrarPestana(i) {
        if (i < 0 || i >= pestanas.count)
            return
        var p = pestanas.get(i)
        if (p.tipo === "archivo" && p.modificado) {
            pendienteCerrar = i
            irAPestana(i)
            dialogoGuardar.open()
            return
        }
        quitarPestana(i)
    }
    function quitarPestana(i) {
        pestanas.remove(i)
        if (actual >= pestanas.count || actual > i)
            actual = Math.max(0, actual - 1)
        if (pestanas.count === 0)
            pestanas.append({ tipo: "bienvenida", ruta: "", titulo: "Bienvenida", modificado: false })
        refrescarActual()
    }
    function mostrarBloques() { abrirPestana("bloques", "", "Bloques") }
    function abrirGuia(id) {
        for (var i = 0; i < guias.length; i++) {
            if (guias[i].id === id) {
                vistaGuia.guia = guias[i]
                vistaGuia.numero = i + 1
                abrirPestana("guia", "", "Guía: " + guias[i].titulo)
                lateral = "guias"
                return
            }
        }
    }
    function abrirGuias() {
        var hechas = recuerdos.guias_hechas || []
        for (var i = 0; i < guias.length; i++)
            if (hechas.indexOf(guias[i].id) < 0)
                return abrirGuia(guias[i].id)
        abrirGuia(guias[0].id)
    }

    // ── Carpeta y archivos ────────────────────────────────────────────────────────────────────
    function refrescarArbol() {
        if (codify.carpeta !== "")
            arbol = JSON.parse(codify.arbol())
    }
    function abrirCarpeta(ruta) {
        ruta = String(ruta).replace(/^file:\/\//, "")
        var r = JSON.parse(codify.abrirCarpeta(decodeURIComponent(ruta)))
        if (!Array.isArray(r)) {
            mostrarAviso(r.error)
            return false
        }
        arbol = r
        recuerdos = JSON.parse(codify.recuerdos())
        lateral = "archivos"
        return true
    }
    function guardarRecuerdos() { codify.guardarRecuerdos(JSON.stringify(recuerdos)) }
    function cambiarRecuerdo(clave, valor) {
        var r = Object.assign({}, recuerdos)
        r[clave] = valor
        recuerdos = r
        guardarRecuerdos()
    }
    function guardar(ed, indice) {
        if (!ed)
            return false
        if (ed.ruta === "") {
            guardarComo.indice = indice
            guardarComo.currentFolder = codify.carpeta !== "" ? "file://" + codify.carpeta : StandardPaths.writableLocation(StandardPaths.HomeLocation)
            guardarComo.selectedFile = guardarComo.currentFolder + "/" + ed.nombre
            guardarComo.open()
            return false
        }
        var err = codify.guardar(ed.ruta, ed.texto)
        if (err !== "") {
            mostrarAviso(err)
            return false
        }
        ed.modificado = false
        pestanas.setProperty(indice, "modificado", false)
        refrescarArbol()
        return true
    }
    function guardarActual() { if (editor) guardar(editor, actual) }
    function crearProyecto(nombre) {
        nombre = nombre.trim().replace(/[\/\\]/g, "-")
        if (nombre === "")
            return mostrarAviso("Ponle un nombre a tu proyecto.")
        var casa = String(StandardPaths.writableLocation(StandardPaths.HomeLocation)).replace(/^file:\/\//, "")
        var carpeta = casa + "/Proyectos Vex/" + nombre
        var err = codify.crearCarpeta(carpeta)
        if (err !== "")
            return mostrarAviso(err)
        codify.crearArchivo(carpeta + "/principal.vx",
            "// " + nombre + "\n// Presiona Correr (F5) para ver qué hace.\n\nnombre = lee_linea(\"¿Cómo te llamas? \")\nmuestra(\"¡Hola, {nombre}! Este es tu primer programa en Vex.\")\n")
        if (abrirCarpeta(carpeta))
            abrirArchivo(carpeta + "/principal.vx")
    }

    // ── Correr ────────────────────────────────────────────────────────────────────────────────
    function empezarSalida() {
        panel.textoSalida = ""
        abajoVisible = true
        panel.mostrar("salida")
    }
    function correrVex(codigo) {
        if (codigo.trim() === "")
            return mostrarAviso("No hay nada que correr todavía.")
        empezarSalida()
        var err = codify.correrVex(codigo)
        if (err !== "")
            panel.agregar("correr", err + "\n")
        else
            panel.enfocarEntrada()
    }
    function correrActual() {
        if (tipoActual === "bloques")
            return correrVex(vistaBloques.lienzo.codigo)
        if (tipoActual === "guia")
            return correrVex(vistaGuia.codigoReto())
        if (!editor)
            return mostrarAviso("Abre un archivo para correrlo.")
        var l = editor.leng
        if (!l.corre) {
            if (l.falta !== "")
                return mostrarAviso("Para correr " + l.nombre + " falta su programa. Instálalo con: sudo pacman -S " + l.falta)
            return mostrarAviso(l.nombre !== "" ? "Los archivos de " + l.nombre + " no se corren: solo se editan." : "Codify todavía no sabe correr este tipo de archivo.")
        }
        if (editor.ruta === "") {
            if (l.id === "vex")
                return correrVex(editor.texto)
            return mostrarAviso("Guarda el archivo primero (Ctrl+S) para poder correrlo.")
        }
        if (editor.modificado && !guardar(editor, actual))
            return
        empezarSalida()
        var err = codify.correr(editor.ruta, editor.texto)
        if (err !== "")
            panel.agregar("correr", err + "\n")
        else
            panel.enfocarEntrada()
    }
    function ponerTextoActual(t) {
        if (!editor)
            return
        editor.texto = t
        editor.revisar()
    }
    function pedirSugerencias() {
        if (!editor)
            return
        editor.area.cursorPosition = editor.texto.length
        editor.pedirSugerencias(true)
    }
    function cargarReceta(id) { vistaBloques.lienzo.cargarReceta(id) }
    // Para la prueba: lo que haría alguien con el mouse (el arrastre termina en estas mismas funciones).
    function probarBloques() {
        var l = vistaBloques.lienzo
        l.limpiar()
        l.agregar("si")                         // [si]; queda seleccionado
        l.agregar("muestra")                    // va adentro del «si»
        l.ponerCampo("0/d/0", "valor", "\"adentro\"")
        l.seleccion = ""
        l.agregar("muestra")                    // sin selección: al final
        l.mover("0/d/0", "", 2)                 // el de adentro sale al final
        l.duplicar("2")
        l.deshacer()
        l.moverUno("2", -1)                     // → si {}, «adentro», «¡Hola!»
    }
    function ponerTamano(n) {
        Tema.tamanoCodigo = Math.max(10, Math.min(32, n))
        cambiarRecuerdo("tamano_letra", Tema.tamanoCodigo)
    }

    property var avisoTimer: Timer { interval: 5200; onTriggered: ventana.avisoTexto = "" }
    function mostrarAviso(t) {
        avisoTexto = t
        avisoTimer.restart()
    }

    Connections {
        target: codify
        function onSalida(canal, texto, tipo) { panel.agregar(canal, texto) }
        function onTermino(canal, codigo, ms) {
            if (canal === "terminal") {
                panel.terminalOcupada = false
                return
            }
            var t = ms >= 1000 ? (ms / 1000).toFixed(1) + " s" : ms + " ms"
            if (codigo === 0)
                panel.agregar("correr", "\n✓ Terminó bien · " + t + "\n")
            else if (codigo === -1)
                panel.agregar("correr", "\n■ Se detuvo · " + t + "\n")
            else
                panel.agregar("correr", "\n✗ Terminó con el código " + codigo + " · " + t + "\n")
        }
    }

    Component.onCompleted: {
        recuerdos = JSON.parse(codify.recuerdos())
        Tema.tamanoCodigo = recuerdos.tamano_letra || 15
        vistaBloques.lienzo.cargarGuardado(recuerdos.bloques || "[]")
        pestanas.append({ tipo: "bienvenida", ruta: "", titulo: "Bienvenida", modificado: false })
        refrescarActual()
        if (empezarEnBloques)
            mostrarBloques()
        if (codify.inicio !== "") {
            var r = JSON.parse(codify.abrirCarpeta(codify.inicio))
            if (Array.isArray(r)) {
                arbol = r
                recuerdos = JSON.parse(codify.recuerdos())
            } else if (abrirCarpeta(carpetaDe(codify.inicio))) {
                abrirArchivo(codify.inicio)
            }
        }
    }
    onActiveChanged: if (active) refrescarArbol()
    onClosing: function (cierre) {
        if (saliendo)
            return
        var n = 0
        for (var i = 0; i < pestanas.count; i++)
            if (pestanas.get(i).modificado)
                n++
        if (n > 0) {
            cierre.accepted = false
            dialogoSalir.cuantos = n
            dialogoSalir.open()
        } else {
            codify.detener()
            codify.detenerTerminal()
        }
    }

    // ── Atajos ────────────────────────────────────────────────────────────────────────────────
    Shortcut { sequences: [StandardKey.Save]; onActivated: ventana.guardarActual() }
    Shortcut { sequence: "Ctrl+Shift+S"; onActivated: if (ventana.editor) { var e = ventana.editor; var r = e.ruta; e.ruta = ""; if (!ventana.guardar(e, ventana.actual)) e.ruta = r } }
    Shortcut { sequences: [StandardKey.New]; onActivated: ventana.nuevoArchivo() }
    Shortcut { sequences: [StandardKey.Open]; onActivated: dialogoCarpeta.open() }
    Shortcut { sequences: ["Ctrl+W"]; onActivated: ventana.cerrarPestana(ventana.actual) }
    Shortcut { sequence: "Ctrl+P"; onActivated: { paleta.prefijo = ""; paleta.open() } }
    Shortcut { sequence: "Ctrl+Shift+P"; onActivated: { paleta.prefijo = "> "; paleta.open() } }
    Shortcut { sequence: "F5"; onActivated: ventana.correrActual() }
    Shortcut { sequence: "Ctrl+Return"; onActivated: ventana.correrActual() }
    Shortcut { sequence: "Shift+F5"; onActivated: codify.detener() }
    Shortcut { sequence: "Ctrl+`"; onActivated: { ventana.abajoVisible = true; panel.mostrar("terminal") } }
    Shortcut { sequence: "Ctrl+J"; onActivated: ventana.abajoVisible = !ventana.abajoVisible }
    Shortcut { sequence: "Ctrl+B"; onActivated: ventana.lateral = ventana.lateral === "" ? "archivos" : "" }
    Shortcut { sequence: "Ctrl+Tab"; onActivated: ventana.irAPestana((ventana.actual + 1) % pestanas.count) }
    Shortcut { sequence: "Ctrl+Shift+Tab"; onActivated: ventana.irAPestana((ventana.actual - 1 + pestanas.count) % pestanas.count) }
    Shortcut { sequences: ["Ctrl+=", "Ctrl++"]; onActivated: ventana.ponerTamano(Tema.tamanoCodigo + 1) }
    Shortcut { sequence: "Ctrl+-"; onActivated: ventana.ponerTamano(Tema.tamanoCodigo - 1) }
    Shortcut { sequence: "Ctrl+,"; onActivated: ajustes.open() }

    // ── La barra de arriba ────────────────────────────────────────────────────────────────────
    Rectangle {
        id: barraArriba
        width: parent.width
        height: 48
        color: Tema.barra
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Tema.borde }
        Row {
            x: 14
            anchors.verticalCenter: parent.verticalCenter
            spacing: 10
            Image {
                source: "logo.svg"
                width: 24
                height: 24
                sourceSize.width: 48
                sourceSize.height: 48
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                text: "Vortex Codify"
                color: Tema.texto
                font.pixelSize: 14
                font.weight: Font.Bold
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                visible: codify.carpeta !== ""
                text: "/  " + ventana.nombreDe(codify.carpeta)
                color: Tema.tenue
                font.pixelSize: 13
                anchors.verticalCenter: parent.verticalCenter
            }
        }
        // Buscar (como el de Visual Studio Code).
        Rectangle {
            anchors.centerIn: parent
            width: Math.min(460, parent.width - 640)
            height: 30
            radius: 8
            color: zonaBuscar.containsMouse ? Tema.tarjetaHover : Tema.tarjeta
            border.color: Tema.borde
            Behavior on color { ColorAnimation { duration: Tema.duracion } }
            Row {
                anchors.centerIn: parent
                spacing: 8
                Icono { nombre: "buscar"; width: 14; height: 14; color: Tema.suave; anchors.verticalCenter: parent.verticalCenter }
                Text { text: "Buscar archivos y acciones"; color: Tema.suave; font.pixelSize: 12; anchors.verticalCenter: parent.verticalCenter }
                Text { text: "Ctrl+P"; color: Tema.tenue; font.pixelSize: 11; anchors.verticalCenter: parent.verticalCenter }
            }
            MouseArea {
                id: zonaBuscar
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: { paleta.prefijo = ""; paleta.open() }
            }
        }
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            BotonIcono {
                icono: "terminal"
                ayuda: "Panel de abajo (Ctrl+J)"
                activo: ventana.abajoVisible
                anchors.verticalCenter: parent.verticalCenter
                onClic: ventana.abajoVisible = !ventana.abajoVisible
            }
            Boton {
                visible: codify.corriendo
                peligro: true
                icono: "detener"
                texto: "Detener"
                onClic: codify.detener()
            }
            Boton {
                visible: !codify.corriendo
                primario: true
                icono: "play"
                texto: "Correr"
                habilitado: ventana.tipoActual === "bloques" || ventana.tipoActual === "guia" || (ventana.editor !== null && ventana.editor.leng.corre)
                onClic: ventana.correrActual()
            }
        }
    }

    // ── La barra de actividad ─────────────────────────────────────────────────────────────────
    Rectangle {
        id: actividad
        anchors.top: barraArriba.bottom
        anchors.bottom: barraEstado.top
        width: 54
        color: Tema.barra
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Tema.borde }
        Column {
            y: 10
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 6
            Repeater {
                model: [
                    { id: "archivos", icono: "archivos", ayuda: "Archivos (Ctrl+B)" },
                    { id: "bloques", icono: "bloques", ayuda: "Programar con bloques" },
                    { id: "guias", icono: "guias", ayuda: "Aprende Vex" },
                    { id: "terminal", icono: "terminal", ayuda: "Terminal (Ctrl+`)" }
                ]
                delegate: Item {
                    required property var modelData
                    readonly property bool activo: modelData.id === "bloques" ? ventana.tipoActual === "bloques"
                                                 : modelData.id === "terminal" ? (ventana.abajoVisible && panel.pestana === "terminal")
                                                 : ventana.lateral === modelData.id
                    width: 54
                    height: 42
                    Rectangle {
                        visible: parent.activo
                        width: 2
                        height: 22
                        radius: 1
                        color: Tema.resalte
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    BotonIcono {
                        anchors.centerIn: parent
                        tam: 40
                        icono: parent.modelData.icono
                        ayuda: parent.modelData.ayuda
                        colorIcono: parent.activo ? Tema.texto : Tema.tenue
                        onClic: {
                            switch (parent.modelData.id) {
                            case "archivos": ventana.lateral = ventana.lateral === "archivos" ? "" : "archivos"; break
                            case "guias":
                                if (ventana.lateral === "guias") ventana.lateral = ""
                                else { ventana.lateral = "guias"; if (ventana.tipoActual !== "guia") ventana.abrirGuias() }
                                break
                            case "bloques": ventana.mostrarBloques(); break
                            case "terminal":
                                if (ventana.abajoVisible && panel.pestana === "terminal") ventana.abajoVisible = false
                                else { ventana.abajoVisible = true; panel.mostrar("terminal") }
                                break
                            }
                        }
                    }
                }
            }
        }
        BotonIcono {
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 10
            anchors.horizontalCenter: parent.horizontalCenter
            tam: 40
            icono: "ajustes"
            ayuda: "Ajustes (Ctrl+,)"
            colorIcono: Tema.tenue
            onClic: ajustes.open()
        }
    }

    // ── El panel de un lado ───────────────────────────────────────────────────────────────────
    Item {
        id: panelLado
        anchors.top: barraArriba.bottom
        anchors.bottom: barraEstado.top
        anchors.left: actividad.right
        width: ventana.lateral === "" ? 0 : anchoLado
        property int anchoLado: 270
        visible: width > 0
        clip: true
        Explorador {
            anchors.fill: parent
            visible: ventana.lateral === "archivos"
            arbol: ventana.arbol
            carpeta: codify.carpeta
            rutaActual: ventana.editor ? ventana.editor.ruta : ""
            onAbrirArchivo: function (ruta) { ventana.abrirArchivo(ruta) }
            onPedirCarpeta: dialogoCarpeta.open()
            onNuevoProyecto: dialogoProyecto.open()
            onRefrescar: ventana.refrescarArbol()
            onAviso: function (t) { ventana.mostrarAviso(t) }
        }
        ListaGuias {
            anchors.fill: parent
            visible: ventana.lateral === "guias"
            guias: ventana.guias
            hechas: ventana.recuerdos.guias_hechas || []
            actual: ventana.tipoActual === "guia" && vistaGuia.guia ? vistaGuia.guia.id : ""
            onAbrir: function (id) { ventana.abrirGuia(id) }
        }
        // Para cambiarle el ancho.
        MouseArea {
            anchors.right: parent.right
            width: 5
            height: parent.height
            cursorShape: Qt.SizeHorCursor
            property real inicioX: 0
            onPressed: function (m) { inicioX = m.x }
            onPositionChanged: function (m) {
                if (pressed)
                    panelLado.anchoLado = Math.max(200, Math.min(520, panelLado.anchoLado + m.x - inicioX))
            }
        }
    }

    // ── Las pestañas y lo que muestran ────────────────────────────────────────────────────────
    Item {
        id: centro
        anchors.top: barraArriba.bottom
        anchors.bottom: panel.visible ? separadorAbajo.top : barraEstado.top
        anchors.left: panelLado.right
        anchors.right: parent.right

        Rectangle {
            id: tiraPestanas
            width: parent.width
            height: 38
            color: Tema.barra
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Tema.borde }
            ListView {
                id: listaPestanas
                anchors.fill: parent
                orientation: ListView.Horizontal
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: pestanas
                delegate: Rectangle {
                    id: pes
                    required property int index
                    required property string tipo
                    required property string ruta
                    required property string titulo
                    required property bool modificado
                    readonly property bool esActual: index === ventana.actual
                    width: Math.min(240, filaPes.implicitWidth + 44)
                    height: 38
                    color: esActual ? Tema.fondo : (zonaPes.containsMouse ? Tema.panel : "transparent")
                    Rectangle { visible: pes.esActual; width: parent.width; height: 2; color: Tema.resalte }
                    Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Tema.borde }
                    Rectangle { visible: !pes.esActual; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Tema.borde }
                    MouseArea {
                        id: zonaPes
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                        onClicked: function (m) {
                            if (m.button === Qt.MiddleButton) ventana.cerrarPestana(pes.index)
                            else ventana.irAPestana(pes.index)
                        }
                    }
                    Row {
                        id: filaPes
                        x: 14
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 8
                        Item {
                            width: 14
                            height: 14
                            anchors.verticalCenter: parent.verticalCenter
                            PuntoLenguaje { visible: pes.tipo === "archivo"; anchors.centerIn: parent; nombre: pes.titulo }
                            Icono {
                                visible: pes.tipo !== "archivo"
                                anchors.fill: parent
                                nombre: pes.tipo === "bloques" ? "bloques" : pes.tipo === "guia" ? "guias" : "chispa"
                                color: pes.esActual ? Tema.texto : Tema.suave
                            }
                        }
                        Text {
                            text: pes.titulo
                            color: pes.esActual ? Tema.texto : Tema.suave
                            font.pixelSize: 13
                            font.italic: pes.ruta === "" && pes.tipo === "archivo"
                            elide: Text.ElideMiddle
                            width: Math.min(implicitWidth, 170)
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                    Item {
                        anchors.right: parent.right
                        anchors.rightMargin: 6
                        anchors.verticalCenter: parent.verticalCenter
                        width: 22
                        height: 22
                        Rectangle {
                            visible: pes.modificado && !zonaPes.containsMouse && !zonaCerrar.containsMouse
                            anchors.centerIn: parent
                            width: 8
                            height: 8
                            radius: 4
                            color: Tema.texto
                        }
                        Rectangle {
                            visible: zonaPes.containsMouse || zonaCerrar.containsMouse || (pes.esActual && !pes.modificado)
                            anchors.fill: parent
                            radius: 5
                            color: zonaCerrar.containsMouse ? Tema.tarjetaHover : "transparent"
                            Icono { anchors.centerIn: parent; width: 12; height: 12; nombre: "cerrar"; color: Tema.suave }
                        }
                        MouseArea {
                            id: zonaCerrar
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: ventana.cerrarPestana(pes.index)
                        }
                    }
                }
            }
        }

        Item {
            id: hojas
            anchors.top: tiraPestanas.bottom
            anchors.bottom: parent.bottom
            width: parent.width

            Bienvenida {
                anchors.fill: parent
                visible: ventana.tipoActual === "bienvenida"
                recientes: ventana.recuerdos.recientes || []
                onAbrirCarpeta: dialogoCarpeta.open()
                onAbrirReciente: function (ruta) { ventana.abrirCarpeta(ruta) }
                onNuevoProyecto: dialogoProyecto.open()
                onNuevoArchivo: ventana.nuevoArchivo()
                onBloques: ventana.mostrarBloques()
                onGuias: ventana.abrirGuias()
            }
            VistaBloques {
                id: vistaBloques
                anchors.fill: parent
                visible: ventana.tipoActual === "bloques"
                catalogo: ventana.catalogo
                Connections {
                    target: vistaBloques.lienzo
                    function onCorrer(codigo) { ventana.correrVex(codigo) }
                    function onAEditor(codigo) { ventana.nuevoArchivo(codigo) }
                    function onDesdeEditor() {
                        var e = ventana.ultimoVex
                        if (!e || e.texto.trim() === "")
                            return ventana.mostrarAviso("Abre un archivo de Vex (.vx) primero: sus bloques aparecerán aquí.")
                        vistaBloques.lienzo.desdeCodigo(e.texto)
                    }
                    function onAviso(texto) { ventana.mostrarAviso(texto) }
                    function onGuardar(json) { ventana.cambiarRecuerdo("bloques", json) }
                }
            }
            VistaGuia {
                id: vistaGuia
                anchors.fill: parent
                visible: ventana.tipoActual === "guia"
                total: ventana.guias.length
                hecha: guia !== null && (ventana.recuerdos.guias_hechas || []).indexOf(guia.id) >= 0
                onCorrer: function (codigo) { ventana.correrVex(codigo) }
                onSuperada: function (id) {
                    var h = (ventana.recuerdos.guias_hechas || []).slice()
                    if (h.indexOf(id) < 0) {
                        h.push(id)
                        ventana.cambiarRecuerdo("guias_hechas", h)
                    }
                }
                onSiguiente: if (numero < ventana.guias.length) ventana.abrirGuia(ventana.guias[numero].id)
            }
            Repeater {
                id: contenidos
                model: pestanas
                delegate: Loader {
                    id: hoja
                    required property int index
                    required property string tipo
                    required property string ruta
                    width: hojas.width
                    height: hojas.height
                    visible: index === ventana.actual && tipo === "archivo"
                    active: tipo === "archivo"
                    sourceComponent: Editor {
                        autocompletar: ventana.autocompletar
                        revisarEnVivo: ventana.revisarEnVivo
                        onModificadoChanged: if (hoja.index >= 0 && hoja.index < pestanas.count) pestanas.setProperty(hoja.index, "modificado", modificado)
                    }
                    onLoaded: {
                        if (ruta !== "") {
                            item.ruta = ruta
                            item.leng = JSON.parse(codify.lenguaje(ruta))
                            var r = JSON.parse(codify.leer(ruta))
                            if (r.error !== undefined) {
                                ventana.mostrarAviso(r.error)
                                item.soloLectura = true
                            } else {
                                item.cargarTexto(r.texto)
                            }
                        } else {
                            item.leng = JSON.parse(codify.lenguaje("sin título.vx"))
                            item.cargarTexto("")
                        }
                        if (index === ventana.actual)
                            ventana.refrescarActual()
                    }
                }
            }
        }
    }

    // ── El panel de abajo ─────────────────────────────────────────────────────────────────────
    Rectangle {
        id: separadorAbajo
        visible: panel.visible
        anchors.left: panelLado.right
        anchors.right: parent.right
        anchors.bottom: panel.top
        height: 4
        color: zonaSeparador.containsMouse || zonaSeparador.pressed ? Tema.bordeFuerte : "transparent"
        MouseArea {
            id: zonaSeparador
            anchors.fill: parent
            anchors.topMargin: -2
            anchors.bottomMargin: -2
            hoverEnabled: true
            cursorShape: Qt.SizeVerCursor
            property real inicioY: 0
            onPressed: function (m) { inicioY = m.y }
            onPositionChanged: function (m) {
                if (pressed)
                    panel.alto = Math.max(120, Math.min(ventana.height - 260, panel.alto - (m.y - inicioY)))
            }
        }
    }
    PanelInferior {
        id: panel
        property int alto: 260
        visible: ventana.abajoVisible
        anchors.left: panelLado.right
        anchors.right: parent.right
        anchors.bottom: barraEstado.top
        height: alto
        corriendo: codify.corriendo
        problemas: ventana.editor ? ventana.editor.problemas : (ventana.tipoActual === "bloques" ? vistaBloques.lienzo.problemas : [])
        onIrAProblema: function (p) { if (ventana.editor) ventana.editor.irA(p.linea, p.columna) }
        onCerrar: ventana.abajoVisible = false
    }

    // ── La barra de estado ────────────────────────────────────────────────────────────────────
    Rectangle {
        id: barraEstado
        anchors.bottom: parent.bottom
        width: parent.width
        height: 26
        color: codify.corriendo ? Tema.resalte : Tema.barra
        Behavior on color { ColorAnimation { duration: 200 } }
        readonly property color tinta: codify.corriendo ? Tema.sobreResalte : Tema.suave
        Rectangle { visible: !codify.corriendo; width: parent.width; height: 1; color: Tema.borde }
        Row {
            x: 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 16
            Text {
                text: codify.corriendo ? "▶ Corriendo…" : (codify.carpeta !== "" ? "▣ " + ventana.nombreDe(codify.carpeta) : "▣ Sin carpeta")
                color: barraEstado.tinta
                font.pixelSize: 12
                font.weight: codify.corriendo ? Font.DemiBold : Font.Normal
            }
            Text {
                readonly property int n: ventana.editor ? ventana.editor.problemas.length : (ventana.tipoActual === "bloques" ? vistaBloques.lienzo.problemas.length : 0)
                text: n === 0 ? "✓ Sin problemas" : "⊗ " + n + (n === 1 ? " problema" : " problemas")
                color: codify.corriendo ? Tema.sobreResalte : (n === 0 ? Tema.tenue : Tema.peligro)
                font.pixelSize: 12
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: { ventana.abajoVisible = true; panel.mostrar("problemas") }
                }
            }
        }
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 18
            Text {
                visible: ventana.editor !== null
                text: ventana.editor ? "Lín " + ventana.editor.linea + ", Col " + ventana.editor.columna : ""
                color: barraEstado.tinta
                font.pixelSize: 12
            }
            Text { visible: ventana.editor !== null; text: "Espacios: 4"; color: barraEstado.tinta; font.pixelSize: 12 }
            Text { visible: ventana.editor !== null; text: "UTF-8"; color: barraEstado.tinta; font.pixelSize: 12 }
            Text {
                visible: ventana.editor !== null
                text: ventana.editor ? (ventana.editor.leng.nombre !== "" ? ventana.editor.leng.nombre : "Texto") : ""
                color: codify.corriendo ? Tema.sobreResalte : Tema.texto
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }
            Text { text: "Vex " + codify.version; color: barraEstado.tinta; font.pixelSize: 12 }
        }
    }

    // ── El aviso que sale abajo ───────────────────────────────────────────────────────────────
    Rectangle {
        id: aviso
        anchors.horizontalCenter: centro.horizontalCenter
        anchors.bottom: barraEstado.top
        anchors.bottomMargin: (panel.visible ? panel.height : 0) + 18
        width: Math.min(textoAviso.implicitWidth + 48, ventana.width - 200)
        height: textoAviso.implicitHeight + 24
        radius: 12
        color: Tema.tarjeta
        border.color: Tema.bordeFuerte
        opacity: ventana.avisoTexto !== "" ? 1 : 0
        visible: opacity > 0
        z: 50
        Behavior on opacity { NumberAnimation { duration: 160 } }
        Text {
            id: textoAviso
            anchors.centerIn: parent
            width: parent.width - 48
            text: ventana.avisoTexto
            color: Tema.texto
            font.pixelSize: 13
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
        }
        MouseArea { anchors.fill: parent; onClicked: ventana.avisoTexto = "" }
    }

    // ── Ventanitas ────────────────────────────────────────────────────────────────────────────
    PaletaComandos {
        id: paleta
        carpeta: codify.carpeta
        archivos: ventana.arbol.filter(function (e) { return !e.carpeta })
        onAbrirArchivo: function (ruta) { ventana.abrirArchivo(ruta) }
        comandos: [
            { texto: "Correr", atajo: "F5", icono: "play", hacer: function () { ventana.correrActual() } },
            { texto: "Detener", atajo: "Shift+F5", icono: "detener", hacer: function () { codify.detener() } },
            { texto: "Guardar", atajo: "Ctrl+S", icono: "guardar", hacer: function () { ventana.guardarActual() } },
            { texto: "Archivo nuevo", atajo: "Ctrl+N", icono: "notaNueva", hacer: function () { ventana.nuevoArchivo() } },
            { texto: "Abrir carpeta", atajo: "Ctrl+O", icono: "carpeta", hacer: function () { dialogoCarpeta.open() } },
            { texto: "Proyecto nuevo de Vex", atajo: "", icono: "mas", hacer: function () { dialogoProyecto.open() } },
            { texto: "Programar con bloques", atajo: "", icono: "bloques", hacer: function () { ventana.mostrarBloques() } },
            { texto: "Pasar este archivo de Vex a bloques", atajo: "", icono: "bloques", hacer: function () {
                if (ventana.editor && ventana.editor.leng.id === "vex") { ventana.mostrarBloques(); vistaBloques.lienzo.desdeCodigo(ventana.editor.texto) }
                else ventana.mostrarAviso("Abre un archivo de Vex (.vx) para pasarlo a bloques.")
            } },
            { texto: "Aprende Vex (guías)", atajo: "", icono: "guias", hacer: function () { ventana.abrirGuias() } },
            { texto: "Mostrar la terminal", atajo: "Ctrl+`", icono: "terminal", hacer: function () { ventana.abajoVisible = true; panel.mostrar("terminal") } },
            { texto: "Mostrar u ocultar el panel de abajo", atajo: "Ctrl+J", icono: "columnas", hacer: function () { ventana.abajoVisible = !ventana.abajoVisible } },
            { texto: "Mostrar u ocultar los archivos", atajo: "Ctrl+B", icono: "archivos", hacer: function () { ventana.lateral = ventana.lateral === "" ? "archivos" : "" } },
            { texto: "Letra más grande", atajo: "Ctrl++", icono: "arriba", hacer: function () { ventana.ponerTamano(Tema.tamanoCodigo + 1) } },
            { texto: "Letra más chica", atajo: "Ctrl+-", icono: "abajo", hacer: function () { ventana.ponerTamano(Tema.tamanoCodigo - 1) } },
            { texto: "Cerrar pestaña", atajo: "Ctrl+W", icono: "cerrar", hacer: function () { ventana.cerrarPestana(ventana.actual) } },
            { texto: "Ajustes", atajo: "Ctrl+,", icono: "ajustes", hacer: function () { ajustes.open() } }
        ]
    }
    Ajustes {
        id: ajustes
        tamano: Tema.tamanoCodigo
        autocompletar: ventana.autocompletar
        revisarEnVivo: ventana.revisarEnVivo
        onTamanoCambiado: function (n) { ventana.ponerTamano(n) }
        onAutocompletarChanged: ventana.autocompletar = autocompletar
        onRevisarEnVivoChanged: ventana.revisarEnVivo = revisarEnVivo
    }
    FolderDialog {
        id: dialogoCarpeta
        title: "Abrir carpeta"
        currentFolder: codify.carpeta !== "" ? "file://" + codify.carpeta : StandardPaths.writableLocation(StandardPaths.HomeLocation)
        onAccepted: ventana.abrirCarpeta(selectedFolder)
    }
    FileDialog {
        id: guardarComo
        property int indice: -1
        title: "Guardar como"
        fileMode: FileDialog.SaveFile
        onAccepted: {
            var ruta = decodeURIComponent(String(selectedFile).replace(/^file:\/\//, ""))
            var l = contenidos.itemAt(indice)
            if (!l || !l.item)
                return
            var e = l.item
            e.ruta = ruta
            e.leng = JSON.parse(codify.lenguaje(ruta))
            pestanas.setProperty(indice, "ruta", ruta)
            pestanas.setProperty(indice, "titulo", ventana.nombreDe(ruta))
            if (ventana.guardar(e, indice) && ventana.pendienteCerrar === indice) {
                ventana.pendienteCerrar = -1
                ventana.quitarPestana(indice)
            }
            ventana.refrescarActual()
        }
    }
    Dialogo {
        id: dialogoGuardar
        titulo: "¿Guardar los cambios de «" + ventana.tituloActual + "»?"
        mensaje: "Si no los guardas, se pierden."
        onClosed: if (!guardarComo.visible) ventana.pendienteCerrar = -1
        Boton { texto: "Cancelar"; onClic: dialogoGuardar.close() }
        Boton {
            texto: "No guardar"
            peligro: true
            onClic: {
                var i = ventana.pendienteCerrar
                dialogoGuardar.close()
                if (i >= 0) ventana.quitarPestana(i)
            }
        }
        Boton {
            texto: "Guardar"
            primario: true
            onClic: {
                var i = ventana.pendienteCerrar
                var l = contenidos.itemAt(i)
                var ok = l && l.item ? ventana.guardar(l.item, i) : false
                if (!ok && guardarComo.visible) {
                    dialogoGuardar.close()
                    ventana.pendienteCerrar = i
                    return
                }
                dialogoGuardar.close()
                if (ok) ventana.quitarPestana(i)
            }
        }
    }
    Dialogo {
        id: dialogoSalir
        property int cuantos: 0
        titulo: cuantos === 1 ? "Tienes un archivo sin guardar" : "Tienes " + cuantos + " archivos sin guardar"
        mensaje: "¿Qué hago con los cambios antes de cerrar Codify?"
        Boton { texto: "Cancelar"; onClic: dialogoSalir.close() }
        Boton {
            texto: "Salir sin guardar"
            peligro: true
            onClic: { ventana.saliendo = true; codify.detener(); codify.detenerTerminal(); Qt.quit() }
        }
        Boton {
            texto: "Guardar todo"
            primario: true
            onClic: {
                var faltan = 0
                for (var i = 0; i < pestanas.count; i++) {
                    var l = contenidos.itemAt(i)
                    if (pestanas.get(i).modificado && l && l.item && (l.item.ruta === "" || !ventana.guardar(l.item, i)))
                        faltan++
                }
                dialogoSalir.close()
                if (faltan === 0) { ventana.saliendo = true; Qt.quit() }
                else ventana.mostrarAviso("Hay archivos sin nombre: guárdalos uno por uno (Ctrl+S).")
            }
        }
    }
    Dialogo {
        id: dialogoProyecto
        titulo: "Proyecto nuevo de Vex"
        mensaje: "Se crea en tu carpeta «Proyectos Vex» con un programa listo para correr."
        onOpened: { campoProyecto.text = "mi-programa"; campoProyecto.selectAll(); campoProyecto.forceActiveFocus() }
        extra: Campo {
            id: campoProyecto
            width: parent ? parent.width : 300
            placeholderText: "Nombre del proyecto"
            Keys.onReturnPressed: { dialogoProyecto.close(); ventana.crearProyecto(text) }
        }
        Boton { texto: "Cancelar"; onClic: dialogoProyecto.close() }
        Boton { texto: "Crear"; primario: true; onClic: { dialogoProyecto.close(); ventana.crearProyecto(campoProyecto.text) } }
    }
}

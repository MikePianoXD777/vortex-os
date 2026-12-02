// El explorador: el árbol de la carpeta abierta. Las carpetas se abren y cierran con un clic; el clic
// derecho da opciones (nuevo, renombrar, papelera).
import QtQuick
import QtQuick.Controls.Basic

Item {
    id: raiz
    property var arbol: []
    property string carpeta: ""
    property string rutaActual: ""
    /// Las carpetas cerradas (ruta → true).
    property var cerradas: ({})
    signal abrirArchivo(string ruta)
    signal pedirCarpeta()
    signal nuevoProyecto()
    signal refrescar()
    signal aviso(string texto)

    readonly property var visibles: {
        var v = []
        var escondidoBajo = ""
        for (var i = 0; i < arbol.length; i++) {
            var e = arbol[i]
            if (escondidoBajo !== "" && e.ruta.indexOf(escondidoBajo + "/") === 0)
                continue
            escondidoBajo = ""
            v.push(e)
            if (e.carpeta && cerradas[e.ruta])
                escondidoBajo = e.ruta
        }
        return v
    }

    function alternar(ruta) {
        var c = Object.assign({}, cerradas)
        if (c[ruta]) delete c[ruta]; else c[ruta] = true
        cerradas = c
    }
    function cerrarTodo() {
        var c = {}
        for (var i = 0; i < arbol.length; i++)
            if (arbol[i].carpeta) c[arbol[i].ruta] = true
        cerradas = c
    }
    property string _creandoEn: ""
    property bool _creandoCarpeta: false
    property string _renombrando: ""
    function empezarNuevo(enCarpeta, esCarpeta) {
        _creandoEn = enCarpeta !== "" ? enCarpeta : carpeta
        _creandoCarpeta = esCarpeta
        campoNuevo.text = esCarpeta ? "" : "nuevo.vx"
        filaNuevo.visible = true
        campoNuevo.forceActiveFocus()
        campoNuevo.select(0, esCarpeta ? 0 : 5)
    }
    function terminarNuevo() {
        var n = campoNuevo.text.trim()
        filaNuevo.visible = false
        if (n === "")
            return
        var ruta = _creandoEn + "/" + n
        var err = _creandoCarpeta ? codify.crearCarpeta(ruta) : codify.crearArchivo(ruta, "")
        if (err !== "") { raiz.aviso(err); return }
        raiz.refrescar()
        if (!_creandoCarpeta)
            raiz.abrirArchivo(ruta)
    }

    Rectangle { anchors.fill: parent; color: Tema.panel }

    Column {
        anchors.fill: parent
        Item {
            width: parent.width
            height: 40
            Text {
                x: 14
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 130
                text: raiz.carpeta === "" ? "EXPLORADOR" : raiz.carpeta.substring(raiz.carpeta.lastIndexOf("/") + 1).toUpperCase()
                elide: Text.ElideRight
                color: Tema.suave
                font.pixelSize: 11
                font.weight: Font.Bold
                font.letterSpacing: 0.8
            }
            Row {
                visible: raiz.carpeta !== ""
                anchors.right: parent.right
                anchors.rightMargin: 6
                anchors.verticalCenter: parent.verticalCenter
                BotonIcono { icono: "notaNueva"; tam: 26; ayuda: "Archivo nuevo"; onClic: raiz.empezarNuevo("", false) }
                BotonIcono { icono: "carpetaNueva"; tam: 26; ayuda: "Carpeta nueva"; onClic: raiz.empezarNuevo("", true) }
                BotonIcono { icono: "girar"; tam: 26; ayuda: "Refrescar"; onClic: raiz.refrescar() }
                BotonIcono { icono: "arriba"; tam: 26; ayuda: "Cerrar todas las carpetas"; onClic: raiz.cerrarTodo() }
            }
        }
        Row {
            id: filaNuevo
            visible: false
            x: 10
            spacing: 6
            height: visible ? 36 : 0
            Icono { nombre: raiz._creandoCarpeta ? "carpeta" : "nota"; width: 16; height: 16; color: Tema.suave; anchors.verticalCenter: parent.verticalCenter }
            Campo {
                id: campoNuevo
                width: raiz.width - 46
                implicitHeight: 28
                mono: true
                placeholderText: raiz._creandoCarpeta ? "nombre de la carpeta" : "nombre.vx"
                Keys.onReturnPressed: raiz.terminarNuevo()
                Keys.onEscapePressed: filaNuevo.visible = false
                onActiveFocusChanged: if (!activeFocus) filaNuevo.visible = false
            }
        }
    }

    // Sin carpeta: qué hacer.
    Column {
        visible: raiz.carpeta === ""
        x: 16
        y: 54
        width: parent.width - 32
        spacing: 12
        Text {
            width: parent.width
            text: "No hay ninguna carpeta abierta. Abre una para ver sus archivos, o empieza un proyecto nuevo de Vex."
            color: Tema.suave
            font.pixelSize: 13
            wrapMode: Text.WordWrap
            lineHeight: 1.3
        }
        Boton { width: parent.width; primario: true; icono: "carpeta"; texto: "Abrir carpeta"; onClic: raiz.pedirCarpeta() }
        Boton { width: parent.width; icono: "mas"; texto: "Proyecto nuevo de Vex"; onClic: raiz.nuevoProyecto() }
    }

    ListView {
        id: lista
        visible: raiz.carpeta !== ""
        anchors.fill: parent
        anchors.topMargin: 40 + filaNuevo.height
        clip: true
        model: raiz.visibles
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: BarraScroll {}
        delegate: Rectangle {
            id: fila
            required property var modelData
            required property int index
            readonly property bool actual: modelData.ruta === raiz.rutaActual
            width: lista.width
            height: 26
            color: actual ? Tema.tarjetaHover : (area.containsMouse ? Tema.tarjeta : "transparent")
            Rectangle {
                visible: fila.actual
                width: 2
                height: parent.height
                color: Tema.resalte
            }
            Row {
                x: 10 + fila.modelData.nivel * 14
                anchors.verticalCenter: parent.verticalCenter
                spacing: 5
                Icono {
                    width: 14; height: 14
                    anchors.verticalCenter: parent.verticalCenter
                    nombre: fila.modelData.carpeta ? (raiz.cerradas[fila.modelData.ruta] ? "derecha" : "abajo") : ""
                    color: Tema.tenue
                    trazo: 2.2
                }
                PuntoLenguaje {
                    visible: !fila.modelData.carpeta
                    nombre: fila.modelData.nombre
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: fila.modelData.nombre
                    color: fila.actual ? Tema.texto : (fila.modelData.carpeta ? "#d8d8d8" : Tema.suave)
                    font.pixelSize: 13
                    font.weight: fila.modelData.carpeta ? Font.Medium : Font.Normal
                }
            }
            MouseArea {
                id: area
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                cursorShape: Qt.PointingHandCursor
                onClicked: function (m) {
                    if (m.button === Qt.RightButton) {
                        menu.entrada = fila.modelData
                        menu.popup(area, m.x, m.y)
                        return
                    }
                    if (fila.modelData.carpeta)
                        raiz.alternar(fila.modelData.ruta)
                    else
                        raiz.abrirArchivo(fila.modelData.ruta)
                }
            }
        }
    }

    MenuCodify {
        id: menu
        property var entrada: null
        function popup(item, x, y) {
            parent = item
            menu.x = x
            menu.y = y
            open()
        }
        Opcion {
            menu: menu
            texto: "Archivo nuevo aquí"
            icono: "notaNueva"
            onClic: raiz.empezarNuevo(menu.entrada.carpeta ? menu.entrada.ruta : menu.entrada.ruta.substring(0, menu.entrada.ruta.lastIndexOf("/")), false)
        }
        Opcion {
            menu: menu
            texto: "Carpeta nueva aquí"
            icono: "carpetaNueva"
            onClic: raiz.empezarNuevo(menu.entrada.carpeta ? menu.entrada.ruta : menu.entrada.ruta.substring(0, menu.entrada.ruta.lastIndexOf("/")), true)
        }
        Opcion {
            menu: menu
            texto: "Renombrar"
            icono: "lapiz"
            onClic: { dialogoRenombrar.entrada = menu.entrada; campoRenombrar.text = menu.entrada.nombre; dialogoRenombrar.open(); campoRenombrar.forceActiveFocus() }
        }
        Opcion {
            menu: menu
            texto: "Mandar a la papelera"
            icono: "basura"
            peligro: true
            onClic: { dialogoPapelera.entrada = menu.entrada; dialogoPapelera.open() }
        }
    }

    Dialogo {
        id: dialogoRenombrar
        property var entrada: null
        titulo: "Renombrar"
        extra: Campo {
            id: campoRenombrar
            width: parent ? parent.width : 300
            mono: true
            Keys.onReturnPressed: aceptar.clic()
        }
        Boton { texto: "Cancelar"; onClic: dialogoRenombrar.close() }
        Boton {
            id: aceptar
            primario: true
            texto: "Renombrar"
            onClic: {
                var e = dialogoRenombrar.entrada
                var nueva = e.ruta.substring(0, e.ruta.lastIndexOf("/") + 1) + campoRenombrar.text.trim()
                var err = codify.renombrar(e.ruta, nueva)
                dialogoRenombrar.close()
                if (err !== "") raiz.aviso(err); else raiz.refrescar()
            }
        }
    }
    Dialogo {
        id: dialogoPapelera
        property var entrada: null
        titulo: entrada ? "¿Mandar «" + entrada.nombre + "» a la papelera?" : ""
        mensaje: "Lo puedes sacar de la papelera si te arrepientes."
        Boton { texto: "Cancelar"; onClic: dialogoPapelera.close() }
        Boton {
            peligro: true
            texto: "A la papelera"
            onClic: {
                var err = codify.papelera(dialogoPapelera.entrada.ruta)
                dialogoPapelera.close()
                if (err !== "") raiz.aviso(err); else raiz.refrescar()
            }
        }
    }
}

// La ventana de Vortex Player: a la izquierda la navegación y las playlists, al centro la página y abajo
// la barra del reproductor. Se le pueden arrastrar archivos o carpetas, o un enlace.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ApplicationWindow {
    id: ventana
    onActiveChanged: if (active) vp.revisarOtroAparato()   // 1.5: ¿sonaba algo en el cel?
    width: 1240
    height: 800
    minimumWidth: 940
    minimumHeight: 600
    visible: true
    title: rep.cancion.titulo ? rep.cancion.titulo + (rep.cancion.artista ? " · " + rep.cancion.artista : "") : "Vortex Player"
    color: Tema.fondo
    // el ajuste «Fondo con la portada» (prendido de fábrica)
    Binding { target: Tema; property: "fondoPortada"; value: vp.ajustes.fondo_portada !== false }

    property string pagina: "inicio"   // inicio | canciones | agregar (Buscar) | ecualizador | ajustes | letra | cola
    property string paginaAntes: "inicio"

    function ir(p, playlist) {
        pagina = p
        if (p === "canciones") vp.verPlaylist(playlist === undefined ? -1 : playlist)
    }

    // 2.4: la letra ocupa la página (como en Spotify); otra vez el botón, regresa a donde estabas
    function alternarLetra() { alternar("letra") }
    // 2.4: la cola «A continuación» igual: ocupa la página y otra vez el botón regresa
    function alternar(p) {
        if (pagina === p) pagina = paginaAntes
        else { if (pagina !== "letra" && pagina !== "cola") paginaAntes = pagina; pagina = p }
    }

    Connections {
        target: vp
        function onMostrarVentana() { ventana.show(); ventana.raise(); ventana.requestActivate() }
        function onAviso(texto) { aviso.mostrar(texto) }
    }
    Connections {
        target: rep
        function onError(texto) { aviso.mostrar(texto) }
    }

    Shortcut { sequence: "Space"; enabled: !(activeFocusItem instanceof TextInput) && !(activeFocusItem instanceof TextEdit); onActivated: rep.alternar() }
    Shortcut { sequence: "Ctrl+Right"; onActivated: rep.siguiente() }
    Shortcut { sequence: "Ctrl+Left"; onActivated: rep.anterior() }
    Shortcut { sequence: "Ctrl+L"; onActivated: ventana.ir("agregar") }
    Shortcut { sequences: [StandardKey.Paste]; enabled: !(activeFocusItem instanceof TextInput); onActivated: ventana.ir("agregar") }
    Shortcut { sequence: "Ctrl+Y"; onActivated: ventana.alternarLetra() }
    Shortcut { sequence: "Ctrl+Q"; onActivated: ventana.alternar("cola") }
    Shortcut { sequence: "Ctrl+M"; onActivated: mini.alternar() }

    // 2.4: el mini reproductor, una ventanita encima de todo (Ctrl+M)
    MiniReproductor { id: mini; objectName: "mini"; principal: ventana }

    component Navegar: Rectangle {
        id: nav
        property string texto: ""
        property string icono: ""
        property bool elegido: false
        property int contador: -1
        signal pulsado()
        Layout.fillWidth: true
        implicitHeight: 42
        radius: 10
        color: elegido ? Tema.barraSel : zonaNav.containsMouse ? Tema.barraHover : "transparent"
        Behavior on color { ColorAnimation { duration: 150 } }
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 14
            Icono { Layout.preferredWidth: 20; Layout.preferredHeight: 20; nombre: nav.icono; color: nav.elegido || zonaNav.containsMouse ? Tema.texto : Tema.suave }
            Text {
                Layout.fillWidth: true
                text: nav.texto
                color: nav.elegido || zonaNav.containsMouse ? Tema.texto : Tema.suave
                font.pixelSize: 15
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }
            Text { visible: nav.contador >= 0; text: nav.contador; color: Tema.tenue; font.pixelSize: 12 }
        }
        MouseArea { id: zonaNav; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: nav.pulsado() }
    }

    // Las «chips» de filtro de Tu biblioteca
    component ChipBib: Rectangle {
        id: chipBib
        property string texto: ""
        property bool elegido: false
        signal pulsado()
        implicitHeight: 28
        implicitWidth: tChip.implicitWidth + 24
        radius: 14
        color: elegido ? Tema.texto : zonaChip.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : Qt.rgba(1, 1, 1, 0.08)
        Behavior on color { ColorAnimation { duration: 140 } }
        Text { id: tChip; anchors.centerIn: parent; text: chipBib.texto; color: chipBib.elegido ? Tema.fondo : Tema.texto; font.pixelSize: 12; font.weight: Font.DemiBold }
        MouseArea { id: zonaChip; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: chipBib.pulsado() }
    }

    // El fondo vivo: la portada de lo que suena (el interruptor está en Ajustes)
    FondoVivo {
        id: fondoVivo
        objectName: "fondoVivo"
        anchors.fill: parent
        activo: Tema.vidrio
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.vidrio ? 8 : 0
        spacing: Tema.vidrio ? 8 : 0

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Tema.vidrio ? 8 : 0

            // --- lateral ---
            Cristal {
                id: lateral
                Layout.preferredWidth: Tema.anchoLateral + 36
                Layout.fillHeight: true
                solido: Tema.barra
                radio: 16
                // «Tu biblioteca»: filtro (chips), orden y búsqueda
                property string chip: "playlists"            // playlists | artistas | albumes | bajadas | ""
                property string orden: "recientes"            // recientes | az
                property bool buscando: false
                readonly property var listaBiblioteca: {
                    var l = (vp.playlists || []).slice()
                    var q = campoBib.text.trim().toLowerCase()
                    if (q) l = l.filter(p => p.nombre.toLowerCase().indexOf(q) >= 0)
                    if (chip === "bajadas") l = l.filter(p => !!p.url)
                    if (orden === "az") l.sort((x, y) => x.nombre.localeCompare(y.nombre))
                    return l
                }
                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 4
                    RowLayout {
                        Layout.leftMargin: 8
                        Layout.bottomMargin: 12
                        Layout.topMargin: 8
                        spacing: 10
                        Image { source: "logo.svg"; sourceSize.width: 64; sourceSize.height: 64; Layout.preferredWidth: 30; Layout.preferredHeight: 30 }
                        Text { text: "Vortex Player"; color: Tema.texto; font.pixelSize: 17; font.weight: Font.Bold }
                    }
                    Navegar { objectName: "navInicio"; texto: "Inicio"; icono: "inicio"; elegido: ventana.pagina === "inicio"; onPulsado: ventana.ir("inicio") }
                    Navegar { objectName: "navBuscar"; texto: "Buscar"; icono: "buscar"; elegido: ventana.pagina === "agregar"; onPulsado: ventana.ir("agregar")
                        contador: vp.descargasPendientes > 0 ? vp.descargasPendientes : -1 }

                    // --- Tu biblioteca ---
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.topMargin: 14
                        Layout.leftMargin: 12
                        spacing: 14
                        Icono { Layout.preferredWidth: 20; Layout.preferredHeight: 20; nombre: "biblioteca"; color: Tema.suave }
                        Text { Layout.fillWidth: true; text: "Tu biblioteca"; color: Tema.suave; font.pixelSize: 15; font.weight: Font.DemiBold }
                        BotonIcono {
                            objectName: "nuevaPlaylist"
                            icono: "mas"; tam: 30; ayuda: "Nueva playlist"
                            onClicked: ventana.ir("canciones", vp.crearPlaylist("Nueva playlist"))
                        }
                    }
                    Flow {
                        Layout.fillWidth: true
                        Layout.topMargin: 6
                        Layout.leftMargin: 4
                        spacing: 6
                        Repeater {
                            model: [{ id: "playlists", t: "Playlists" }, { id: "artistas", t: "Artistas" }, { id: "albumes", t: "Álbumes" }, { id: "bajadas", t: "Bajadas" }]
                            ChipBib {
                                required property var modelData
                                texto: modelData.t
                                elegido: lateral.chip === modelData.id
                                onPulsado: lateral.chip = (lateral.chip === modelData.id ? "" : modelData.id)
                            }
                        }
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.topMargin: 6
                        Layout.leftMargin: 4
                        spacing: 4
                        BotonIcono { icono: "buscar"; tam: 30; activo: lateral.buscando; ayuda: "Buscar en tu biblioteca"
                            onClicked: { lateral.buscando = !lateral.buscando; if (lateral.buscando) campoBib.forceActiveFocus(); else campoBib.text = "" } }
                        TextField {
                            id: campoBib
                            visible: lateral.buscando
                            Layout.fillWidth: true
                            implicitHeight: 30
                            placeholderText: "Buscar en tu biblioteca"
                            placeholderTextColor: Tema.tenue
                            color: Tema.texto
                            font.pixelSize: 13
                            leftPadding: 10
                            background: Rectangle { radius: 8; color: Tema.campo }
                        }
                        Item { visible: !lateral.buscando; Layout.fillWidth: true }
                        Text {
                            id: textoOrden
                            text: (lateral.orden === "az" ? "A-Z" : "Recientes") + "  ▾"
                            color: zonaOrden.containsMouse ? Tema.texto : Tema.suave
                            font.pixelSize: 13
                            rightPadding: 8
                            MouseArea { id: zonaOrden; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: menuOrden.popup(textoOrden, 0, textoOrden.height + 4) }
                            Menu {
                                id: menuOrden
                                MenuItem { text: "Recientes" + (lateral.orden === "recientes" ? "  ✓" : ""); onTriggered: lateral.orden = "recientes" }
                                MenuItem { text: "A-Z" + (lateral.orden === "az" ? "  ✓" : ""); onTriggered: lateral.orden = "az" }
                            }
                        }
                    }
                    ListView {
                        id: listaBib
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.topMargin: 4
                        clip: true
                        spacing: 2
                        model: lateral.chip === "playlists" || lateral.chip === "bajadas" || lateral.chip === "" ? lateral.listaBiblioteca : []
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded; width: 6 }
                        header: Item {
                            // «Tus canciones»: la lista de toda tu música (antes era «Tu biblioteca»)
                            visible: lateral.chip !== "bajadas" && campoBib.text === ""
                            width: listaBib.width
                            height: visible ? 62 : 0
                            Rectangle {
                                anchors.fill: parent
                                anchors.bottomMargin: 2
                                radius: 8
                                color: ventana.pagina === "canciones" && vp.vistaPlaylist < 0 ? Tema.barraSel : zonaTus.containsMouse ? Tema.barraHover : "transparent"
                                Behavior on color { ColorAnimation { duration: 150 } }
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 6
                                    anchors.rightMargin: 10
                                    spacing: 10
                                    Rectangle {
                                        Layout.preferredWidth: 48; Layout.preferredHeight: 48; radius: 6
                                        color: Qt.rgba(1, 1, 1, 0.1)
                                        Icono { anchors.centerIn: parent; width: 22; height: 22; nombre: "musica"; color: Tema.texto }
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 1
                                        Text { Layout.fillWidth: true; text: "Tus canciones"; color: Tema.texto; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
                                        Text { Layout.fillWidth: true; text: "Toda tu música · " + vp.totales.cuantas; color: Tema.tenue; font.pixelSize: 12; elide: Text.ElideRight }
                                    }
                                }
                                MouseArea { id: zonaTus; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ventana.ir("canciones") }
                            }
                        }
                        // 2.4: como «Tu biblioteca» de Spotify: el mosaico de sus primeras 4 canciones
                        delegate: Rectangle {
                            id: filaPl
                            required property var modelData
                            readonly property bool elegido: ventana.pagina === "canciones" && vp.vistaPlaylist === modelData.id
                            width: ListView.view.width
                            implicitHeight: 60
                            radius: 8
                            color: elegido ? Tema.barraSel : zonaPl.containsMouse ? Tema.barraHover : "transparent"
                            Behavior on color { ColorAnimation { duration: 150 } }
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 6
                                anchors.rightMargin: 10
                                spacing: 10
                                Mosaico { Layout.preferredWidth: 48; Layout.preferredHeight: 48; rutas: filaPl.modelData.portadas || []; radio: 6; meGusta: !!filaPl.modelData.meGusta }
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 1
                                    Text { Layout.fillWidth: true; text: filaPl.modelData.nombre; color: rep.origen === filaPl.modelData.nombre ? Tema.azul : Tema.texto; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
                                    Text {
                                        Layout.fillWidth: true
                                        text: (filaPl.modelData.url ? "Importada" : "Playlist") + " · " + filaPl.modelData.canciones + (filaPl.modelData.canciones === 1 ? " canción" : " canciones")
                                        color: Tema.tenue; font.pixelSize: 12; elide: Text.ElideRight
                                    }
                                }
                            }
                            MouseArea { id: zonaPl; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ventana.ir("canciones", filaPl.modelData.id) }
                        }
                        footer: Item {
                            width: listaBib.width
                            height: visible ? 70 : 0
                            visible: lateral.chip === "artistas" || lateral.chip === "albumes" || (lateral.chip === "bajadas" && listaBib.count === 0)
                            Text {
                                anchors.fill: parent
                                anchors.margins: 12
                                text: lateral.chip === "artistas" ? "Tus artistas aparecerán aquí muy pronto."
                                    : lateral.chip === "albumes" ? "Tus álbumes aparecerán aquí muy pronto."
                                    : "Las playlists que importes de YouTube salen aquí."
                                color: Tema.tenue; font.pixelSize: 12; wrapMode: Text.WordWrap
                            }
                        }
                    }
                    Rectangle { Layout.fillWidth: true; Layout.leftMargin: 8; Layout.rightMargin: 8; height: 1; color: Qt.rgba(1, 1, 1, 0.1) }
                    Navegar { visible: !!vp.ajustes.hayEq; texto: "Ecualizador"; icono: "ecualizador"; elegido: ventana.pagina === "ecualizador"; onPulsado: ventana.ir("ecualizador") }
                    Navegar { texto: "Ajustes"; icono: "ajustes"; elegido: ventana.pagina === "ajustes"; onPulsado: ventana.ir("ajustes") }
                }
            }

            // --- página (2.4: cada una entra con desenfoque de movimiento) ---
            Cristal {
                Layout.fillWidth: true
                Layout.fillHeight: true
                solido: Tema.fondo
                radio: 16
                Item {
                    anchors.fill: parent
                    clip: true
                    Entrar { anchors.fill: parent; mostrado: ventana.pagina === "inicio"
                        PaginaInicio {
                            id: paginaInicio
                            anchors.fill: parent
                            onAbrirPlaylist: (pid) => ventana.ir("canciones", pid)
                            onIrA: (p) => ventana.ir(p)
                        }
                    }
                    Entrar {
                        anchors.fill: parent; mostrado: ventana.pagina === "canciones"
                        PaginaCanciones {
                            id: paginaCanciones
                            anchors.fill: parent
                            onIrAAgregar: ventana.ir("agregar")
                            onVerResumen: ventana.ir("ajustes")
                            onBuscarEnInternet: (texto) => { ventana.ir("agregar"); paginaAgregar.buscar(texto) }
                        }
                    }
                    Entrar { anchors.fill: parent; mostrado: ventana.pagina === "agregar"; PaginaAgregar { id: paginaAgregar; anchors.fill: parent } }
                    Entrar { anchors.fill: parent; mostrado: ventana.pagina === "ecualizador"; PaginaEcualizador { anchors.fill: parent } }
                    Entrar { anchors.fill: parent; mostrado: ventana.pagina === "ajustes"; PaginaAjustes { anchors.fill: parent } }
                    Entrar {
                        anchors.fill: parent; mostrado: ventana.pagina === "letra"; desde: 1.04
                        PaginaLetra { anchors.fill: parent; onCerrar: ventana.alternarLetra() }
                    }
                    Entrar {
                        anchors.fill: parent; mostrado: ventana.pagina === "cola"; desde: 1.04
                        PaginaCola { anchors.fill: parent; onCerrar: ventana.alternar("cola") }
                    }
                }
            }
        }

        // 1.5: «¿Seguir aquí?»: lo que dejaste sonando en el cel
        Rectangle {
            id: seguir
            objectName: "seguir"
            visible: !!vp.seguir.id
            Layout.fillWidth: true
            implicitHeight: visible ? 56 : 0
            color: Qt.rgba(Tema.violeta.r, Tema.violeta.g, Tema.violeta.b, 0.22)
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 12
                spacing: 12
                Rectangle {
                    Layout.preferredWidth: 40; Layout.preferredHeight: 40
                    radius: 6
                    color: Tema.tarjeta
                    clip: true
                    Image { anchors.fill: parent; source: vp.seguir.portada || ""; fillMode: Image.PreserveAspectCrop; asynchronous: true }
                }
                Text {
                    Layout.fillWidth: true
                    text: "En " + (vp.seguir.nombre || "tu cel") + " sonaba «" + (vp.seguir.titulo || "") + "»"
                          + (vp.seguir.artista ? " de " + vp.seguir.artista : "") + " · " + (vp.seguir.hace || "")
                    color: Tema.texto
                    font.pixelSize: 13
                    elide: Text.ElideRight
                }
                Boton { text: "Seguir aquí"; icono: "play"; onClicked: vp.seguirAqui() }
                BotonIcono { icono: "cerrar"; tam: 30; ayuda: "Cerrar"; onClicked: vp.descartarSeguir() }
            }
        }

        Barra {
            Layout.fillWidth: true
            letraAbierta: ventana.pagina === "letra"
            colaAbierta: ventana.pagina === "cola"
            miniAbierto: mini.visible
            onAlternarLetra: ventana.alternarLetra()
            onAlternarCola: ventana.alternar("cola")
            onAlternarMini: mini.alternar()
        }
    }

    // Arrastrar archivos, carpetas o un enlace a la ventana
    DropArea {
        id: soltar
        anchors.fill: parent
        onDropped: (d) => {
            if (d.hasUrls && d.urls.length && String(d.urls[0]).startsWith("file:")) vp.agregarArchivos(d.urls)
            else if (d.hasText) { vp.bajar(d.text); ventana.ir("agregar") }
            else if (d.hasUrls && d.urls.length) { vp.bajar(String(d.urls[0])); ventana.ir("agregar") }
        }
        Rectangle {
            anchors.fill: parent
            anchors.margins: 12
            visible: soltar.containsDrag
            radius: Tema.radioGrande
            color: Qt.rgba(Tema.azul.r, Tema.azul.g, Tema.azul.b, 0.12)
            border.width: 2
            border.color: Tema.azul
            Text { anchors.centerIn: parent; text: "Suelta aquí para agregarlo a tu biblioteca"; color: Tema.texto; font.pixelSize: 20; font.weight: Font.DemiBold }
        }
    }

    // Avisos cortos abajo al centro
    Rectangle {
        id: aviso
        property alias texto: textoAviso.text
        function mostrar(t) { texto = t; opacity = 1; ocultar.restart() }
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 108
        implicitWidth: Math.min(textoAviso.implicitWidth + 36, ventana.width - 80)
        implicitHeight: 40
        radius: 20
        color: Tema.texto
        opacity: 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 200 } }
        Text { id: textoAviso; anchors.centerIn: parent; width: parent.width - 36; color: Tema.fondo; font.pixelSize: 13; font.weight: Font.DemiBold; elide: Text.ElideRight; horizontalAlignment: Text.AlignHCenter }
        Timer { id: ocultar; interval: 3200; onTriggered: aviso.opacity = 0 }
    }
}

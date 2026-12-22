// Ajustes: Ollama (el motor que corre los modelos), los modelos en la nube (con tu llave), la carpeta del vault
// y el modelo que usa la memoria.
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

Flickable {
    id: raiz
    property bool activa: false
    signal irA(string pagina)
    contentHeight: columna.implicitHeight + 56
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

    // «nube» solo existe en la app de Rust.
    readonly property bool hayNube: typeof nube !== "undefined"

    onActivaChanged: if (activa) ia.revisarOllama(false)

    component Tarjeta: Rectangle {
        id: tarjeta
        property string titulo: ""
        property string icono: ""
        default property alias contenido: interior.data
        Layout.fillWidth: true
        implicitHeight: interior.implicitHeight + 72
        radius: Tema.radioTarjeta
        color: Tema.tarjeta
        border.width: 1
        border.color: Tema.borde
        RowLayout {
            x: 22; y: 20
            spacing: 10
            Icono { Layout.preferredWidth: 19; Layout.preferredHeight: 19; nombre: tarjeta.icono; color: Tema.azul }
            Text { text: tarjeta.titulo; color: Tema.texto; font.pixelSize: 16; font.weight: Font.Bold }
        }
        ColumnLayout {
            id: interior
            x: 22; y: 54
            width: parent.width - 44
            spacing: 12
        }
    }

    Dialogo { id: dialogoNube }

    FolderDialog {
        id: dialogoCarpeta
        title: "Abrir otra carpeta como vault"
        onAccepted: ia.abrirCarpetaVault(selectedFolder)
    }

    ColumnLayout {
        id: columna
        x: 28
        y: 28
        width: Math.min(raiz.width - 56, 760)
        spacing: 16

        Text { text: "Ajustes"; color: Tema.texto; font.pixelSize: 28; font.weight: Font.Bold }

        Tarjeta {
            titulo: "Ollama"
            icono: "rayo"
            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                Punto { estado: ia.estadoOllama }
                Text {
                    Layout.fillWidth: true
                    text: ia.estadoOllama === "corriendo" ? "Corriendo"
                        : ia.estadoOllama === "arrancando" ? "Arrancando…"
                        : ia.estadoOllama === "falta" ? "No está instalado" : "Detenido"
                    color: Tema.texto
                    font.pixelSize: 14
                    font.weight: Font.DemiBold
                }
                Boton {
                    visible: ia.estadoOllama === "detenido"
                    icono: "play"
                    text: "Arrancar"
                    onClicked: ia.arrancarOllama()
                }
            }
            Text {
                Layout.fillWidth: true
                text: ia.estadoOllama === "falta"
                    ? "Ollama es el motor que corre los modelos en tu PC. Se instala con «vortex actualizar»."
                    : "Ollama es el motor que corre los modelos en tu PC. Lo arranco solo cuando abres la app."
                color: Tema.suave
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }
            Text {
                Layout.fillWidth: true
                visible: ia.mensajeOllama !== ""
                text: ia.mensajeOllama
                color: Tema.peligro
                font.pixelSize: 12
                wrapMode: Text.Wrap
            }
            Text {
                Layout.fillWidth: true
                text: ia.urlOllama + (ia.gpu !== "" ? "  ·  " + ia.gpu : "")
                color: Tema.tenue
                font.pixelSize: 12
                elide: Text.ElideRight
            }
        }

        Tarjeta {
            titulo: "Carpeta del vault"
            icono: "vault"
            Text {
                Layout.fillWidth: true
                text: ia.carpetaVault
                color: Tema.texto
                font.pixelSize: 13
                font.family: "monospace"
                wrapMode: Text.WrapAnywhere
            }
            Text {
                Layout.fillWidth: true
                text: "Puedes usar un vault que ya tengas (por ejemplo el de Obsidian): no se rompe nada, son los mismos archivos."
                color: Tema.suave
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }
            RowLayout {
                spacing: 10
                Boton { icono: "carpeta"; text: "Abrir otra carpeta"; onClicked: dialogoCarpeta.open() }
                Boton { tipo: "fantasma"; text: "Volver al de siempre"; onClicked: ia.vaultPorDefecto() }
            }
        }

        Tarjeta {
            titulo: "Modelo para el vault"
            icono: "memoria"
            Text {
                Layout.fillWidth: true
                text: "Es un modelo chiquito que convierte tus notas en «memoria» para que la IA encuentre lo que importa (embeddings)."
                color: Tema.suave
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }
            Selector {
                id: selectorMemoria
                visible: modelos.nombresEmbeddings.length > 0
                Layout.preferredWidth: 320
                readonly property var opciones: ["Automático"].concat(modelos.nombresEmbeddings)
                model: opciones
                currentIndex: Math.max(0, opciones.indexOf(ia.modeloMemoria))
                onActivated: (i) => ia.modeloMemoria = i === 0 ? "" : opciones[i]
            }
            ColumnLayout {
                visible: modelos.nombresEmbeddings.length === 0
                Layout.fillWidth: true
                spacing: 10
                Text {
                    Layout.fillWidth: true
                    text: "No tienes ninguno: mientras, la IA busca en tus notas por palabras. Para que entienda mejor, baja «"
                          + ia.embeddingsRecomendado + "» (es pequeño)."
                    color: Tema.tenue
                    font.pixelSize: 12
                    wrapMode: Text.Wrap
                }
                Boton {
                    tipo: "secundario"
                    icono: "bajar"
                    text: "Bajarlo en Modelos"
                    onClicked: { modelos.filtro = "vault"; raiz.irA("modelos") }
                }
            }
        }

        // Modelos en la nube con tu propia llave de API. Solo en la app de Rust (en la de Python no existe `nube`).
        Tarjeta {
            id: tarjetaNube
            visible: raiz.hayNube
            titulo: "Modelos en la nube"
            icono: "enlace"

            property bool formulario: false
            property string anterior: ""
            property string formato: "openai"
            property string pagina: ""
            property string resultado: ""
            property bool resultadoBien: true

            function abrir(proveedor) {
                anterior = proveedor ? proveedor.nombre : ""
                campoNombre.text = proveedor ? proveedor.nombre : ""
                campoUrl.text = proveedor ? proveedor.url : ""
                campoModelos.text = proveedor ? proveedor.modelos : ""
                campoLlave.text = ""
                formato = proveedor ? proveedor.formato : "openai"
                pagina = ""
                resultado = ""
                if (!proveedor) elegirPlantilla(0)
                formulario = true
            }
            function elegirPlantilla(i) {
                var p = nube.plantillas[i]
                selectorProveedor.currentIndex = i
                campoNombre.text = p.url === "" ? "" : p.nombre
                campoUrl.text = p.url
                formato = p.formato
                pagina = p.pagina
                resultado = ""
            }

            Connections {
                target: raiz.hayNube ? nube : null
                function onProbado(ok, mensaje, modelos) {
                    tarjetaNube.resultadoBien = ok
                    tarjetaNube.resultado = mensaje
                    if (ok && modelos !== "" && campoModelos.text.trim() === "") campoModelos.text = modelos
                }
            }

            Text {
                Layout.fillWidth: true
                text: "Usa tu propia llave (token) de OpenRouter, OpenAI, Claude, Gemini, Groq… y sus modelos salen en el chat junto a los de tu PC. La llave se queda guardada solo en tu PC, en un archivo que solo tú puedes leer."
                color: Tema.suave
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }

            Repeater {
                model: raiz.hayNube ? nube.lista : null
                delegate: Rectangle {
                    required property string nombre
                    required property string formato
                    required property string url
                    required property string modelos
                    required property int cuantos
                    required property string llave
                    Layout.fillWidth: true
                    implicitHeight: filaProveedor.implicitHeight + 20
                    radius: 14
                    color: Tema.campo
                    border.width: 1
                    border.color: Tema.bordeCampo
                    RowLayout {
                        id: filaProveedor
                        anchors.fill: parent
                        anchors.margins: 10
                        anchors.leftMargin: 14
                        spacing: 10
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: nombre; color: Tema.texto; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight; Layout.fillWidth: true }
                            Text {
                                text: (llave !== "" ? "Llave " + llave : "Sin llave") + "  ·  " + cuantos + (cuantos === 1 ? " modelo" : " modelos")
                                color: Tema.tenue
                                font.pixelSize: 12
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                        Boton { tipo: "secundario"; text: "Editar"; onClicked: tarjetaNube.abrir({nombre: nombre, formato: formato, url: url, modelos: modelos}) }
                        BotonIcono {
                            icono: "basura"
                            tam: 34
                            onClicked: dialogoNube.confirmar("¿Quitar «" + nombre + "»?", "Se borra su llave de esta PC. Tus chats se quedan como están.", "Quitar", true, function () { nube.borrar(nombre) })
                        }
                    }
                }
            }

            Boton {
                visible: !tarjetaNube.formulario
                icono: "mas"
                text: "Agregar un proveedor"
                onClicked: tarjetaNube.abrir(null)
            }

            ColumnLayout {
                visible: tarjetaNube.formulario
                Layout.fillWidth: true
                spacing: 8

                Selector {
                    id: selectorProveedor
                    visible: tarjetaNube.anterior === ""
                    Layout.preferredWidth: 320
                    model: raiz.hayNube ? nube.plantillas : []
                    textRole: "texto"
                    onActivated: (i) => tarjetaNube.elegirPlantilla(i)
                }
                Text { text: "Nombre"; color: Tema.suave; font.pixelSize: 12 }
                CampoTexto { id: campoNombre; Layout.fillWidth: true; placeholderText: "Como quieres verlo en el chat" }
                Text { text: "Dirección de la API"; color: Tema.suave; font.pixelSize: 12 }
                CampoTexto { id: campoUrl; Layout.fillWidth: true; placeholderText: "https://…/v1"; font.family: "monospace"; font.pixelSize: 13 }
                Text {
                    text: tarjetaNube.anterior === "" ? "Tu llave (token)" : "Tu llave (déjala vacía para conservar la que ya tienes)"
                    color: Tema.suave
                    font.pixelSize: 12
                }
                CampoTexto {
                    id: campoLlave
                    Layout.fillWidth: true
                    echoMode: TextInput.Password
                    placeholderText: "Pégala aquí"
                    inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                }
                Text {
                    visible: tarjetaNube.pagina !== ""
                    Layout.fillWidth: true
                    text: "<a href=\"" + tarjetaNube.pagina + "\">Sacar mi llave en " + tarjetaNube.pagina.replace("https://", "") + "</a>"
                    textFormat: Text.StyledText
                    color: Tema.azul
                    linkColor: Tema.azul
                    font.pixelSize: 12
                    elide: Text.ElideRight
                    onLinkActivated: (e) => Qt.openUrlExternally(e)
                }
                Text { text: "Modelos que quieres en el chat (separados por coma)"; color: Tema.suave; font.pixelSize: 12 }
                CampoTexto { id: campoModelos; Layout.fillWidth: true; placeholderText: "Dale «Probar» y los pongo yo"; font.family: "monospace"; font.pixelSize: 13 }
                Text {
                    Layout.fillWidth: true
                    visible: tarjetaNube.resultado !== ""
                    text: tarjetaNube.resultado
                    color: tarjetaNube.resultadoBien ? Tema.exito : Tema.peligro
                    font.pixelSize: 12
                    wrapMode: Text.Wrap
                }
                RowLayout {
                    spacing: 10
                    Boton {
                        tipo: "secundario"
                        text: nube.probando ? "Probando…" : "Probar"
                        enabled: !nube.probando
                        onClicked: nube.probar(tarjetaNube.anterior, tarjetaNube.formato, campoUrl.text, campoLlave.text)
                    }
                    Boton {
                        icono: "guardar"
                        text: "Guardar"
                        onClicked: {
                            if (nube.guardar(tarjetaNube.anterior, campoNombre.text, tarjetaNube.formato, campoUrl.text, campoLlave.text, campoModelos.text)) {
                                campoLlave.text = ""
                                tarjetaNube.formulario = false
                            }
                        }
                    }
                    Boton { tipo: "fantasma"; text: "Cancelar"; onClicked: { campoLlave.text = ""; tarjetaNube.formulario = false } }
                }
                Text {
                    Layout.fillWidth: true
                    text: "Ojo: lo que escribas con un modelo de la nube se manda a ese proveedor (tus notas del vault no)."
                    color: Tema.tenue
                    font.pixelSize: 12
                    wrapMode: Text.Wrap
                }
            }
        }

        Tarjeta {
            titulo: "Acerca de"
            icono: "info"
            Text {
                Layout.fillWidth: true
                text: "Vortexine's Local AI " + ia.version + " · todo corre en tu PC: tus chats y tus notas no salen a internet" + (raiz.hayNube && nube.lista.count > 0 ? ", salvo lo que escribas con un modelo de la nube." : ".")
                color: Tema.suave
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }
        }
    }
}

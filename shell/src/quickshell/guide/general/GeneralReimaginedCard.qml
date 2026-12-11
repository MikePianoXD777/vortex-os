import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import "../../"
import "../../reusables"
import "../../reusables/guide"

// Vortex Reimagined (la edición de paga, 6.0): la tarjeta de la portada de Ajustes.
//
// Esta tarjeta vive en el shell gratis, que es abierto: aquí NO va nada de Reimagined, solo se llaman
// comandos:
//   - «vortex-licencia estado»        → JSON {"activada": bool, "motivo": "…"} (solo con Reimagined instalado)
//   - «vortex-licencia activar CLAVE» → si Reimagined ya está instalado (por ejemplo, otra clave)
//   - «vortex-utiles reimagined activar» (la clave por la entrada) → la primera vez: revisa la clave con el
//     servidor, baja e instala Reimagined y lo activa, pidiendo la contraseña una sola vez (pkexec). Sale con
//     0 bien, 3 clave mala, 4 anulada, 5 en otra PC, 6 sin red, 7 no se instaló, 126 sin permiso.
//
// «Ahora no» la esconde 30 días: se guarda en el archivo de ajustes del shell (Config), llave «reimagined».
// Con la licencia ya activa nunca se esconde: cambia a «Tienes Vortex Reimagined». Tampoco si ya la tuvo y se
// desinstaló (queda ~/.config/vortex/licencia.json): sale chica, sin precio, para volver a ponerla con su clave.
SettingsBlob {
    id: card
    required property var tab
    readonly property var rootObj: tab.rootObj

    // La tienda de Ko-fi.
    readonly property string urlTienda: "https://ko-fi.com/blackneus/shop"

    readonly property real precio: 15
    readonly property int diasOculta: 30

    // --- Estado ---
    property bool activada: false
    property bool yaLaTuvo: false
    readonly property bool enVenta: !activada && !yaLaTuvo
    property bool estadoListo: false
    property bool editandoClave: false
    property string mensaje: ""
    property bool mensajeEsError: false
    property bool instalada: false

    // Ajustes del shell: {"ocultaHasta": milisegundos}. 0 = nunca se ha cerrado.
    property var ajustes: Config.getSetting("reimagined", { "ocultaHasta": 0 })
    readonly property bool cerradaPorAhora: enVenta && (ajustes.ocultaHasta || 0) > Date.now()

    visible: estadoListo && !cerradaPorAhora
    cornerRadius: rootObj.s(16)
    baseColor: ThemeBackend.crust
    border.width: 1
    border.color: Qt.alpha(ThemeBackend.text, 0.14)

    readonly property var ventajas: [
        { "icono": "󰀘", "texto": "Escritorios Mac y Windows 11 premium" },
        { "icono": "󰉋", "texto": "Explorador y Configuración propios" },
        { "icono": "󰊖", "texto": "Modo juego Pro: FPS, temperatura y los últimos 30 s" },
        { "icono": "󰁯", "texto": "Respaldo automático a una USB o a otro disco" },
        { "icono": "󰸉", "texto": "Fondos dinámicos que cambian con la hora" },
        { "icono": "󰍉", "texto": "Buscador universal" },
        { "icono": "󰹑", "texto": "Capturas Pro" },
        { "icono": "󱐋", "texto": "Arranque rápido y solo 500 MB de sistema" }
    ]

    function refrescar() {
        estadoProc.running = false;
        estadoProc.running = true;
    }

    // Cierra la tarjeta por 30 días.
    function ahoraNo() {
        const actual = Object.assign({}, Config.getSetting("reimagined", {}));
        actual.ocultaHasta = Date.now() + card.diasOculta * 24 * 3600 * 1000;
        Config.setSetting("reimagined", actual);
        card.ajustes = actual;
    }

    function abrirTienda() {
        Quickshell.execDetached(["xdg-open", card.urlTienda]);
    }

    function activar() {
        const clave = claveInput.text.trim();
        if (clave === "") {
            card.mensajeEsError = true;
            card.mensaje = "Pega tu clave primero.";
            return;
        }
        if (activarProc.running) return;
        card.mensaje = "";
        // La clave va como argumento de bash ($1), nunca pegada al texto del comando. La primera vez
        // (vortex-utiles) va por la entrada; con Reimagined ya instalado, vortex-licencia la recibe como argumento.
        activarProc.command = ["bash", "-c",
            'if command -v vortex-licencia >/dev/null; then vortex-licencia activar "$1" 2>&1 >/dev/null; ' +
            'else command -v vortex-utiles >/dev/null || exit 127; printf "%s" "$1" | vortex-utiles reimagined activar 2>&1 >/dev/null; fi',
            "vortex", clave];
        activarProc.running = true;
    }

    // Texto claro para cada fallo de la activación (nunca se enseña la salida cruda).
    function textoDeError(codigo, salida) {
        const s = (salida || "").toLowerCase();
        if (codigo === 127) return "Falta actualizar Vortexine para activar licencias: corre «vortex actualizar».";
        if (codigo === 4) return "Esa clave ya no sirve: fue anulada.";
        if (codigo === 5) return "Esa clave ya está activada en otra PC. Se puede mover una vez cada 30 días.";
        if (codigo === 6) return "No hay conexión con el servidor. Revisa tu internet e intenta de nuevo.";
        if (codigo === 7) return "La clave es buena, pero no se pudo instalar. Intenta de nuevo en un rato.";
        if (codigo === 126) return "Hace falta tu contraseña para instalar Vortex Reimagined.";
        if (s.indexOf("anulada") >= 0) return "Esa clave ya no sirve: fue anulada.";
        if (s.indexOf("llave p") >= 0) return "Esta versión de Vortexine todavía no puede activar licencias: actualiza.";
        if (s.indexOf("no se pudo guardar") >= 0) return "No se pudo guardar la activación. Intenta de nuevo.";
        return "Esa clave no es válida. Revisa que esté completa y sin espacios de más.";
    }

    Process {
        id: estadoProc
        command: ["bash", "-c",
            'if command -v vortex-licencia >/dev/null; then vortex-licencia estado 2>/dev/null; ' +
            'elif [ -e "${XDG_CONFIG_HOME:-$HOME/.config}/vortex/licencia.json" ]; then echo \'{"activada":false,"yaLaTuvo":true}\'; fi']
        stdout: StdioCollector {
            onStreamFinished: {
                let estado = {};
                try { estado = JSON.parse(this.text); } catch (e) { estado = {}; }
                card.activada = estado.activada === true;
                card.yaLaTuvo = estado.yaLaTuvo === true;
                card.estadoListo = true;
            }
        }
        // Sin el comando instalado no sale JSON: la tarjeta igual se muestra, sin activar.
        onExited: function(codigo) {
            if (!card.estadoListo) card.estadoListo = true;
        }
    }

    Process {
        id: activarProc
        stdout: StdioCollector { id: activarSalida }
        onExited: function(codigo) {
            if (codigo === 0) {
                card.editandoClave = false;
                claveInput.text = "";
                card.mensajeEsError = false;
                card.mensaje = "";
                card.instalada = true;
                card.refrescar();
            } else {
                card.mensajeEsError = true;
                card.mensaje = card.textoDeError(codigo, activarSalida.text);
            }
        }
    }

    Component.onCompleted: card.refrescar()

    Connections {
        target: card.tab
        function onVisibleChanged() {
            if (card.tab.visible) card.refrescar();
        }
    }
    Connections {
        target: Config
        function onSettingsLoaded() {
            card.ajustes = Config.getSetting("reimagined", { "ocultaHasta": 0 });
        }
    }

    ColumnLayout {
        Layout.fillWidth: true
        Layout.margins: rootObj.s(18)
        spacing: rootObj.s(12)

        // Encabezado: sello + nombre + precio (o «Tienes…» con la licencia).
        RowLayout {
            Layout.fillWidth: true
            spacing: rootObj.s(10)

            Rectangle {
                Layout.preferredWidth: rootObj.s(36)
                Layout.preferredHeight: rootObj.s(36)
                radius: rootObj.s(10)
                color: ThemeBackend.text
                Text {
                    anchors.centerIn: parent
                    text: card.activada ? "󰄬" : "󰓎"
                    font.family: ThemeBackend.iconFont
                    font.pixelSize: rootObj.s(18)
                    color: ThemeBackend.crust
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: rootObj.s(1)
                Text {
                    text: card.activada ? "Tienes Vortex Reimagined ✓" : "Vortex Reimagined"
                    font.family: ThemeBackend.titleFont
                    font.weight: Font.Bold
                    font.pixelSize: rootObj.s(17)
                    color: ThemeBackend.text
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                }
                Text {
                    text: card.activada
                        ? (card.instalada ? "Instalado. Reinicia sesión para estrenarlo." : "Gracias por apoyar a Vortexine's.")
                        : (card.yaLaTuvo ? "Ya la tenías en esta PC: pega tu clave para volver a instalarla."
                                         : "La edición premium de Vortexine's OS")
                    font.family: ThemeBackend.fontFamily
                    font.pixelSize: rootObj.s(12)
                    color: ThemeBackend.subtext0
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                }
            }

            ColumnLayout {
                visible: card.enVenta
                spacing: 0
                Text {
                    Layout.alignment: Qt.AlignRight
                    text: "$" + card.precio + " USD"
                    font.family: ThemeBackend.titleFont
                    font.weight: Font.Bold
                    font.pixelSize: rootObj.s(18)
                    color: ThemeBackend.text
                }
                Text {
                    Layout.alignment: Qt.AlignRight
                    text: "pago único"
                    font.family: ThemeBackend.fontFamily
                    font.pixelSize: rootObj.s(11)
                    color: ThemeBackend.subtext0
                }
            }
        }

        // Lo que trae (solo si aún no la tiene).
        Flow {
            visible: card.enVenta
            Layout.fillWidth: true
            spacing: rootObj.s(6)

            Repeater {
                model: card.ventajas
                delegate: Rectangle {
                    required property var modelData
                    height: rootObj.s(28)
                    width: chip.implicitWidth + rootObj.s(20)
                    radius: height / 2
                    color: Qt.alpha(ThemeBackend.text, 0.07)
                    border.width: 1
                    border.color: Qt.alpha(ThemeBackend.text, 0.1)
                    Row {
                        id: chip
                        anchors.centerIn: parent
                        spacing: rootObj.s(6)
                        Text {
                            text: modelData.icono
                            font.family: ThemeBackend.iconFont
                            font.pixelSize: rootObj.s(13)
                            color: ThemeBackend.text
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Text {
                            text: modelData.texto
                            font.family: ThemeBackend.fontFamily
                            font.pixelSize: rootObj.s(11)
                            color: ThemeBackend.text
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                }
            }
            Text {
                text: "y más…"
                height: rootObj.s(28)
                verticalAlignment: Text.AlignVCenter
                font.family: ThemeBackend.fontFamily
                font.pixelSize: rootObj.s(11)
                color: ThemeBackend.subtext0
            }
        }

        // Campo de la clave (aparece con «Activar licencia»).
        RowLayout {
            visible: !card.activada && card.editandoClave
            Layout.fillWidth: true
            spacing: rootObj.s(8)

            Input {
                id: claveInput
                Layout.fillWidth: true
                Layout.preferredHeight: rootObj.s(34)
                placeholderText: "Pega tu clave aquí"
                baseColor: ThemeBackend.surface0
                accentColor: ThemeBackend.text
                onAccepted: card.activar()
            }
            ClickButton {
                Layout.preferredHeight: rootObj.s(34)
                buttonText: activarProc.running ? "Instalando…" : "Activar"
                enabled: !activarProc.running
                accentColor: ThemeBackend.text
                textColor: ThemeBackend.crust
                onClicked: card.activar()
            }
        }

        // Mensaje (error o aviso), siempre en texto claro.
        Text {
            visible: card.mensaje !== ""
            Layout.fillWidth: true
            text: card.mensaje
            wrapMode: Text.WordWrap
            font.family: ThemeBackend.fontFamily
            font.pixelSize: rootObj.s(12)
            color: card.mensajeEsError ? ThemeBackend.red : ThemeBackend.subtext0
        }

        // Botones.
        RowLayout {
            Layout.fillWidth: true
            spacing: rootObj.s(8)

            // Sin licencia: Comprar y Activar licencia.
            ClickButton {
                visible: card.enVenta
                Layout.preferredHeight: rootObj.s(34)
                buttonText: "Comprar"
                buttonIcon: "󰏬"
                accentColor: ThemeBackend.text
                textColor: ThemeBackend.crust
                onClicked: card.abrirTienda()
            }
            ClickButton {
                visible: !card.activada
                Layout.preferredHeight: rootObj.s(34)
                buttonText: card.editandoClave ? "Cancelar" : "Activar licencia"
                buttonIcon: "󰌆"
                accentColor: ThemeBackend.surface1
                onClicked: {
                    card.editandoClave = !card.editandoClave;
                    card.mensaje = "";
                    if (card.editandoClave) claveInput.forceInputFocus();
                }
            }

            Item { Layout.fillWidth: true }

            // Cerrar por 30 días (solo a quien nunca la ha tenido).
            Text {
                visible: card.enVenta
                text: "Ahora no"
                font.family: ThemeBackend.fontFamily
                font.pixelSize: rootObj.s(12)
                color: noMa.containsMouse ? ThemeBackend.text : ThemeBackend.subtext0
                Behavior on color { ColorAnimation { duration: 120 } }
                MouseArea {
                    id: noMa
                    anchors.fill: parent
                    anchors.margins: -rootObj.s(6)
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: card.ahoraNo()
                }
            }
        }
    }
}

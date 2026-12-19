/* Vortexine's OS: la página «Vortex Reimagined» del instalador (módulo notesqml de Calamares, instancia
 * notesqml@vortex-reimagined, ver notesqml_vortex-reimagined.conf). Mike (19/12/2026): que el instalador
 * muestre qué es Reimagined, sus ventajas y su precio; que quien la tiene pegue la clave ahí (se activa al
 * terminar de instalar) o la active al entrar, y que quien no la tiene la pueda comprar.
 *
 * Aquí no hay nada del código de Reimagined: solo texto, el QR de la tienda y la clave que escriba la
 * persona. La clave se guarda en /tmp/vortex-reimagined/clave del USB (carpeta 700 que crea
 * vortex-instalador; Calamares corre como root) con un PUT de XMLHttpRequest, que Qt solo permite con
 * QML_XHR_ALLOW_FILE_WRITE=1 (lo pone vortex-instalador). /tmp/vortex-reimagined/despues dice si se
 * eligió «La activo cuando entre». El paso shellprocess@vortex-reimagined los lee al final de la
 * instalación (vortex-post-instalacion reimagined) y los borra.
 *
 * Solo QtQuick y QtQuick.Controls (nada de io.calamares): así también se puede ver fuera de Calamares
 * (pruebas/iso-reimagined.sh la dibuja a un PNG sin abrir ventanas). Los colores son los del tema del
 * instalador (stylesheet.qss) y las ventajas, las de la tarjeta de Ajustes (GeneralReimaginedCard.qml).
 */
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: pagina
    implicitWidth: 860
    implicitHeight: 580
    color: "#0b0d1a"

    // Dónde se guarda lo que elija la persona (las pruebas la cambian por una carpeta temporal).
    property string carpeta: "file:///tmp/vortex-reimagined"
    readonly property string tienda: "ko-fi.com/blackneus/shop"
    readonly property real precio: 15

    readonly property color texto: "#e8ebff"
    readonly property color textoSuave: "#a3aad6"
    readonly property color superficie: "#141833"
    readonly property color borde: "#2c3366"
    readonly property color azul: "#9ec5ff"
    readonly property color violeta: "#c6a8ff"
    readonly property color rojo: "#ff9eb0"
    readonly property string fuente: "Adwaita Sans"

    readonly property var ventajas: [
        "Escritorios Mac y Windows 11 premium",
        "Explorador y Configuración propios",
        "Modo juego Pro: FPS, temperatura y los últimos 30\u00a0s",
        "Respaldo automático a una USB o a otro disco",
        "Fondos dinámicos que cambian con la hora",
        "Buscador universal",
        "Capturas Pro",
        "Arranque rápido y solo 500 MB de sistema"
    ]

    // La misma revisión que vortex-utiles (clave_valida): 8 a 256 letras, números o - _ . + / =, sin
    // espacios (al copiarla a veces se cuelan; se quitan). El servidor es el que dice si sirve.
    function limpia(t) { return t.replace(/\s+/g, ""); }
    function claveBuena(t) { return /^[A-Za-z0-9_.+\/=-]{8,256}$/.test(t); }
    readonly property string clave: limpia(campoClave.text)
    readonly property bool hayClave: clave.length > 0
    readonly property bool claveMala: hayClave && !claveBuena(clave)

    property string avisoGuardar: ""
    // Para las pruebas (escribir la clave o marcar la casilla sin teclado ni mouse).
    property alias textoClave: campoClave.text
    property alias activarDespues: despues.checked

    // Casilla con los colores del instalador (la de Fusion sale blanca).
    component Casilla: Rectangle {
        required property bool marcada
        required property bool activa
        implicitWidth: 18
        implicitHeight: 18
        radius: 5
        color: marcada ? pagina.azul : "#0b0d1a"
        border.color: marcada ? pagina.azul : pagina.borde
        opacity: activa ? 1 : 0.45
        Text {
            anchors.centerIn: parent
            visible: parent.marcada
            text: "✓"
            color: "#0b0d1a"
            font.pixelSize: 12
            font.weight: Font.Bold
        }
    }

    function guardar(nombre, contenido) {
        const xhr = new XMLHttpRequest();
        xhr.onreadystatechange = function () {
            if (xhr.readyState === XMLHttpRequest.DONE && xhr.status !== 0 && xhr.status !== 200 && xhr.status !== 201)
                pagina.avisoGuardar = "No se pudo guardar. Puedes activarla después en Ajustes → General.";
        };
        try {
            xhr.open("PUT", pagina.carpeta + "/" + nombre);
            xhr.send(contenido);
        } catch (e) {
            pagina.avisoGuardar = "No se pudo guardar. Puedes activarla después en Ajustes → General.";
        }
    }

    // Se guarda un momento después de dejar de escribir (y al salir del campo), no en cada letra.
    Timer {
        id: guardarLuego
        interval: 400
        onTriggered: pagina.guardar("clave", pagina.claveBuena(pagina.clave) ? pagina.clave : "")
    }
    onClaveChanged: guardarLuego.restart()

    RowLayout {
        anchors.fill: parent
        anchors.margins: 28
        spacing: 28

        // --- Izquierda: qué es, ventajas y precio ---
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredWidth: 470
            spacing: 14

            Rectangle {
                Layout.preferredHeight: 28
                Layout.preferredWidth: sello.implicitWidth + 24
                radius: 14
                color: Qt.rgba(0.776, 0.659, 1, 0.14)
                border.color: Qt.rgba(0.776, 0.659, 1, 0.45)
                Text {
                    id: sello
                    anchors.centerIn: parent
                    text: "EDICIÓN PREMIUM"
                    color: pagina.violeta
                    font.family: pagina.fuente
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    font.letterSpacing: 1.5
                }
            }

            Text {
                text: "Vortex Reimagined"
                color: pagina.texto
                font.family: pagina.fuente
                font.pixelSize: 38
                font.weight: Font.Bold
            }

            Text {
                Layout.fillWidth: true
                text: "Lo mejor de Vortexine's OS, con funciones que la versión gratis no trae. Se instala encima de lo que ya tienes, sin borrar nada."
                wrapMode: Text.WordWrap
                color: pagina.textoSuave
                font.family: pagina.fuente
                font.pixelSize: 15
                lineHeight: 1.15
            }

            RowLayout {
                spacing: 10
                Layout.topMargin: 2
                Text {
                    text: "$" + pagina.precio + " USD"
                    color: pagina.azul
                    font.family: pagina.fuente
                    font.pixelSize: 30
                    font.weight: Font.Bold
                }
                Text {
                    Layout.alignment: Qt.AlignBottom
                    Layout.bottomMargin: 5
                    text: "pago único · tuya para siempre"
                    color: pagina.textoSuave
                    font.family: pagina.fuente
                    font.pixelSize: 14
                }
            }

            GridLayout {
                Layout.fillWidth: true
                Layout.topMargin: 6
                columns: 2
                columnSpacing: 18
                rowSpacing: 12
                Repeater {
                    model: pagina.ventajas
                    delegate: RowLayout {
                        required property string modelData
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        spacing: 10
                        Rectangle {
                            Layout.alignment: Qt.AlignTop
                            Layout.preferredWidth: 20
                            Layout.preferredHeight: 20
                            radius: 10
                            color: Qt.rgba(0.62, 0.773, 1, 0.16)
                            Text {
                                anchors.centerIn: parent
                                text: "✓"
                                color: pagina.azul
                                font.pixelSize: 12
                                font.weight: Font.Bold
                            }
                        }
                        Text {
                            Layout.fillWidth: true
                            text: modelData
                            wrapMode: Text.WordWrap
                            color: pagina.texto
                            font.family: pagina.fuente
                            font.pixelSize: 14
                        }
                    }
                }
            }

            Item { Layout.fillHeight: true }

            Text {
                Layout.fillWidth: true
                text: "¿No la quieres ahora? No pasa nada: Vortexine's OS es gratis y completo. Reimagined se activa cuando quieras en Ajustes → General."
                wrapMode: Text.WordWrap
                color: pagina.textoSuave
                font.family: pagina.fuente
                font.pixelSize: 13
            }
        }

        // --- Derecha: activarla (clave o al entrar) y comprarla (QR) ---
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 320
            radius: 20
            color: pagina.superficie
            border.color: pagina.borde

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 22
                spacing: 10

                Text {
                    text: "¿Ya la tienes?"
                    color: pagina.texto
                    font.family: pagina.fuente
                    font.pixelSize: 18
                    font.weight: Font.DemiBold
                }
                Text {
                    Layout.fillWidth: true
                    text: "Pega tu clave y se activa al terminar la instalación."
                    wrapMode: Text.WordWrap
                    color: pagina.textoSuave
                    font.family: pagina.fuente
                    font.pixelSize: 13
                }

                TextField {
                    id: campoClave
                    Layout.fillWidth: true
                    Layout.preferredHeight: 42
                    placeholderText: "Pega tu clave aquí"
                    placeholderTextColor: "#6b729c"
                    color: pagina.texto
                    font.family: pagina.fuente
                    font.pixelSize: 14
                    echoMode: verClave.checked ? TextInput.Normal : TextInput.Password
                    leftPadding: 14
                    rightPadding: 14
                    selectByMouse: true
                    onEditingFinished: { guardarLuego.stop(); guardarLuego.triggered(); }
                    background: Rectangle {
                        radius: 12
                        color: "#0b0d1a"
                        border.width: campoClave.activeFocus ? 2 : 1
                        border.color: pagina.claveMala ? pagina.rojo
                                     : campoClave.activeFocus ? pagina.azul : pagina.borde
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    CheckBox {
                        id: verClave
                        text: "Ver la clave"
                        font.family: pagina.fuente
                        font.pixelSize: 12
                        padding: 0
                        indicator: Casilla {
                            marcada: verClave.checked
                            activa: verClave.enabled
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        contentItem: Text {
                            leftPadding: verClave.indicator.width + 6
                            text: verClave.text
                            color: pagina.textoSuave
                            font: verClave.font
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                    Item { Layout.fillWidth: true }
                }

                Text {
                    Layout.fillWidth: true
                    visible: pagina.claveMala || pagina.avisoGuardar !== ""
                    text: pagina.avisoGuardar !== "" ? pagina.avisoGuardar
                          : "Esa clave no se ve completa: revisa que no le falte nada."
                    wrapMode: Text.WordWrap
                    color: pagina.rojo
                    font.family: pagina.fuente
                    font.pixelSize: 12
                }

                CheckBox {
                    id: despues
                    Layout.fillWidth: true
                    enabled: !pagina.hayClave
                    text: "No tengo la clave a la mano: la activo cuando entre por primera vez"
                    font.family: pagina.fuente
                    font.pixelSize: 13
                    padding: 0
                    onCheckedChanged: pagina.guardar("despues", checked ? "1" : "")
                    indicator: Casilla {
                        marcada: despues.checked
                        activa: despues.enabled
                        y: 2
                    }
                    contentItem: Text {
                        leftPadding: despues.indicator.width + 8
                        text: despues.text
                        wrapMode: Text.WordWrap
                        color: despues.enabled ? pagina.texto : "#6b729c"
                        font: despues.font
                        verticalAlignment: Text.AlignVCenter
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    Layout.bottomMargin: 4
                    Layout.preferredHeight: 1
                    color: pagina.borde
                }

                Text {
                    text: "¿Todavía no la tienes?"
                    color: pagina.texto
                    font.family: pagina.fuente
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 14
                    Rectangle {
                        Layout.preferredWidth: 108
                        Layout.preferredHeight: 108
                        radius: 12
                        color: "white"
                        Image {
                            anchors.fill: parent
                            anchors.margins: 6
                            source: "reimagined-comprar.svg"
                            sourceSize.width: 192
                            sourceSize.height: 192
                            smooth: false
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Escanea el código con tu cel para comprarla. Al pagar recibes tu clave para pegarla aquí o en Ajustes."
                        wrapMode: Text.WordWrap
                        color: pagina.textoSuave
                        font.family: pagina.fuente
                        font.pixelSize: 13
                        lineHeight: 1.1
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: "o entra a  " + pagina.tienda
                    color: pagina.azul
                    font.family: pagina.fuente
                    font.pixelSize: 14
                    font.weight: Font.DemiBold
                }

                Item { Layout.fillHeight: true }
            }
        }
    }
}

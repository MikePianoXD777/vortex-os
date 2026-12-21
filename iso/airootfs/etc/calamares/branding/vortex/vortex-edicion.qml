/* Vortexine's OS: la página «Edición» del instalador (módulo notesqml de Calamares, instancia
 * notesqml@vortex-edicion, ver notesqml_vortex-edicion.conf). Mike pidió elegir entre «Completa» y «Lite»
 * (21/12/2026): Lite es todo igual, pero sin Vortex Studio ni Android, para discos chicos.
 *
 * Lo elegido se guarda en /tmp/vortex-edicion/edicion del USB («completa» o «lite»; carpeta 700 que crea
 * vortex-instalador) con un PUT de XMLHttpRequest, que Qt solo permite con QML_XHR_ALLOW_FILE_WRITE=1.
 * Los pasos shellprocess@vortex-edicion y shellprocess@vortex-edicion-paquetes lo leen al instalar
 * (vortex-post-instalacion edicion / edicion-paquetes): con Lite queda /etc/vortex/lite en el disco nuevo
 * (el mismo archivo que escribe install.sh --lite) y con Completa se instala Vortex Studio.
 * Si no se pudo guardar, se instala la Completa: es lo de siempre.
 *
 * Solo QtQuick y QtQuick.Controls, como vortex-reimagined.qml: así también se dibuja sin Calamares
 * (pruebas/iso.sh la pasa a un PNG sin abrir ventanas).
 */
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: pagina
    implicitWidth: 860
    implicitHeight: 580
    color: "#0b0d1a"

    // Dónde se guarda lo elegido (las pruebas la cambian por una carpeta temporal).
    property string carpeta: "file:///tmp/vortex-edicion"
    // «completa» o «lite». Para las pruebas también.
    property string edicion: "completa"

    readonly property color texto: "#e8ebff"
    readonly property color textoSuave: "#a3aad6"
    readonly property color superficie: "#141833"
    readonly property color borde: "#2c3366"
    readonly property color azul: "#9ec5ff"
    readonly property color rojo: "#ff9eb0"
    readonly property string fuente: "Adwaita Sans"

    property string avisoGuardar: ""

    function guardar() {
        const xhr = new XMLHttpRequest();
        xhr.onreadystatechange = function () {
            if (xhr.readyState === XMLHttpRequest.DONE && xhr.status !== 0 && xhr.status !== 200 && xhr.status !== 201)
                pagina.avisoGuardar = "No se pudo guardar lo elegido: se instalará la Completa. La cambias después con «vortex lite».";
        };
        try {
            xhr.open("PUT", pagina.carpeta + "/edicion");
            xhr.send(pagina.edicion);
        } catch (e) {
            pagina.avisoGuardar = "No se pudo guardar lo elegido: se instalará la Completa. La cambias después con «vortex lite».";
        }
    }
    // Qt.callLater: una sola escritura aunque cambie varias veces, y después de que se acomode la página.
    onEdicionChanged: Qt.callLater(guardar)
    Component.onCompleted: Qt.callLater(guardar)

    // Una tarjeta que se elige con un clic (como un botón de radio grande).
    component Opcion: Rectangle {
        id: opcion
        required property string clave
        required property string titulo
        required property string resumen
        required property var puntos
        readonly property bool elegida: pagina.edicion === clave

        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.preferredWidth: 1
        radius: 20
        color: elegida ? Qt.rgba(0.62, 0.773, 1, 0.08) : pagina.superficie
        border.width: elegida ? 2 : 1
        border.color: elegida ? pagina.azul : (zona.containsMouse ? "#44509a" : pagina.borde)
        Behavior on border.color { ColorAnimation { duration: 140 } }
        Behavior on color { ColorAnimation { duration: 140 } }

        MouseArea {
            id: zona
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: pagina.edicion = opcion.clave
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 24
            spacing: 12

            RowLayout {
                spacing: 12
                // El círculo de «elegida».
                Rectangle {
                    Layout.preferredWidth: 22
                    Layout.preferredHeight: 22
                    radius: 11
                    color: "transparent"
                    border.width: 2
                    border.color: opcion.elegida ? pagina.azul : pagina.borde
                    Rectangle {
                        anchors.centerIn: parent
                        width: 10
                        height: 10
                        radius: 5
                        color: pagina.azul
                        visible: opcion.elegida
                    }
                }
                Text {
                    text: opcion.titulo
                    color: pagina.texto
                    font.family: pagina.fuente
                    font.pixelSize: 26
                    font.weight: Font.Bold
                }
            }

            Text {
                Layout.fillWidth: true
                text: opcion.resumen
                wrapMode: Text.WordWrap
                color: pagina.textoSuave
                font.family: pagina.fuente
                font.pixelSize: 14
                lineHeight: 1.15
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.topMargin: 2
                Layout.preferredHeight: 1
                color: pagina.borde
            }

            Repeater {
                model: opcion.puntos
                delegate: RowLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 10
                    Rectangle {
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 20
                        Layout.preferredHeight: 20
                        radius: 10
                        color: modelData.si ? Qt.rgba(0.62, 0.773, 1, 0.16) : Qt.rgba(1, 0.62, 0.69, 0.14)
                        Text {
                            anchors.centerIn: parent
                            text: modelData.si ? "✓" : "–"
                            color: modelData.si ? pagina.azul : pagina.rojo
                            font.pixelSize: 12
                            font.weight: Font.Bold
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: modelData.texto
                        wrapMode: Text.WordWrap
                        color: modelData.si ? pagina.texto : pagina.textoSuave
                        font.family: pagina.fuente
                        font.pixelSize: 14
                    }
                }
            }

            Item { Layout.fillHeight: true }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 28
        spacing: 16

        Text {
            text: "¿Cuál instalo?"
            color: pagina.texto
            font.family: pagina.fuente
            font.pixelSize: 34
            font.weight: Font.Bold
        }
        Text {
            Layout.fillWidth: true
            text: "Las dos son Vortexine's OS con todo su escritorio, sus apps y sus actualizaciones. La Lite deja fuera lo que más disco ocupa."
            wrapMode: Text.WordWrap
            color: pagina.textoSuave
            font.family: pagina.fuente
            font.pixelSize: 15
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.topMargin: 4
            spacing: 20

            Opcion {
                clave: "completa"
                titulo: "Completa"
                resumen: "Todo Vortexine's OS. La que recomendamos si tu disco tiene espacio."
                puntos: [
                    { si: true, texto: "Escritorio, apps y modo juego" },
                    { si: true, texto: "Vortex Studio, el editor de video" },
                    { si: true, texto: "Android: tus apps del cel en la PC" }
                ]
            }
            Opcion {
                clave: "lite"
                titulo: "Lite"
                resumen: "Para discos chicos, sin Vortex Studio ni Android."
                puntos: [
                    { si: true, texto: "Escritorio, apps y modo juego" },
                    { si: false, texto: "Sin Vortex Studio" },
                    { si: false, texto: "Sin Android" }
                ]
            }
        }

        Text {
            Layout.fillWidth: true
            text: pagina.avisoGuardar !== "" ? pagina.avisoGuardar
                  : "Se cambia después: «vortex completa» le agrega lo que falta y «vortex lite» lo quita."
            wrapMode: Text.WordWrap
            color: pagina.avisoGuardar !== "" ? pagina.rojo : pagina.textoSuave
            font.family: pagina.fuente
            font.pixelSize: 13
        }
    }
}

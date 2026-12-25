/* Vortexine's OS: la página «Tu disco» del instalador (módulo notesqml de Calamares, instancia
 * notesqml@vortex-disco). Va justo después de elegir el disco y dice en grande qué va a pasar con lo que ya
 * hay en él: casi todos los que escriben pidiendo ayuda no se atoran, les da miedo borrar Windows.
 *
 * Lo elegido lo da Calamares en su memoria global: partitionChoices.install («erase», «alongside», «replace» o
 * «manual»; Config.cpp del módulo partition). Se lee cada vez que se entra a la página (onActivate), porque se
 * puede regresar y cambiar. Si no se puede leer, no se adivina: se pide revisar el Resumen.
 *
 * El módulo de Calamares se importa al vuelo: así la página también se dibuja sin Calamares (pruebas/iso.sh).
 */
import QtQuick
import QtQuick.Layouts

Rectangle {
    id: pagina
    implicitWidth: 860
    implicitHeight: 580
    color: "#0b0d1a"

    // «erase», «alongside», «replace», «manual» o vacío si no se sabe. Las pruebas la cambian.
    property string eleccion: ""
    // Cuánto mide la partición EFI que ya hay (0: no hay o no se sabe). La escribe vortex-instalador al abrir.
    property int efiMb: 0
    // Calamares dibuja la página un instante antes de avisar que ya se entró: hasta leer no se dice nada, para no
    // asustar con un «No pude leer» que no es cierto. Si nunca avisa, el reloj de abajo la enseña de todos modos.
    property bool leido: false

    readonly property color texto: "#e8ebff"
    readonly property color textoSuave: "#a3aad6"
    readonly property color superficie: "#141833"
    readonly property color borde: "#2c3366"
    readonly property color azul: "#9ec5ff"
    readonly property color rojo: "#ff9eb0"
    readonly property color ambar: "#ffd28a"
    readonly property string fuente: "Adwaita Sans"

    readonly property var mensajes: ({
        "erase": {
            color: pagina.rojo, signo: "!",
            titulo: "Se va a borrar TODO ese disco",
            cuerpo: "Windows, juegos, fotos y archivos: todo lo que hay en el disco que elegiste. No se puede deshacer.",
            consejo: "¿Hay algo que quieras guardar? Cancela, cópialo a otro disco o a la nube y vuelve a empezar."
        },
        "alongside": {
            color: pagina.azul, signo: "✓",
            titulo: "Lo que ya tienes se queda",
            cuerpo: "Vortexine's OS se instala junto a lo que hay en el disco. Windows y tus archivos no se borran, y al prender la PC eliges con cuál entrar.",
            consejo: "Para hacer espacio se achica una partición, y eso siempre tiene algo de riesgo: respalda antes lo que no quieras perder."
        },
        "alongside-efi-chica": {
            color: pagina.ambar, signo: "!",
            titulo: "Así no va a caber: elige «Particionado manual»",
            cuerpo: "La partición de arranque que ya tiene tu disco mide " + pagina.efiMb + " MB y Vortexine's OS necesita 300 o más: la instalación se cortaría casi al final.",
            consejo: "Regresa con «Atrás» y elige «Particionado manual». La guía «Junto a Windows» dice paso por paso cómo crear una partición de arranque propia de 1 GB; Windows no se toca."
        },
        "replace": {
            color: pagina.ambar, signo: "!",
            titulo: "Se borra solo la partición que elegiste",
            cuerpo: "Lo que haya en esa partición se pierde y no se puede deshacer. Las demás particiones del disco se quedan.",
            consejo: "¿No sabes cuál es la de Windows? Suele ser la más grande. Si tienes duda, regresa y elige «Instalar junto a»."
        },
        "manual": {
            color: pagina.ambar, signo: "!",
            titulo: "Se hará justo lo que marcaste",
            cuerpo: "Elegiste las particiones a mano. Las que marcaste para borrar o formatear se pierden; las demás se quedan.",
            consejo: "Si no es lo tuyo, regresa y elige «Borrar disco» o «Instalar junto a»: el instalador lo hace todo por ti."
        },
        "": {
            color: pagina.ambar, signo: "?",
            titulo: "Revisa bien qué se va a borrar",
            cuerpo: "No pude leer lo que elegiste para tu disco. La página «Resumen», antes de instalar, lo dice paso por paso.",
            consejo: "Si algo no te cuadra, no instales: regresa y vuelve a elegir."
        }
    })
    readonly property var mensaje: mensajes[eleccion === "alongside" && efiMb > 0 && efiMb < 300 ? "alongside-efi-chica" : eleccion] ?? mensajes[""]

    function leer() {
        try {
            const calamares = Qt.createQmlObject(
                "import QtQuick\nimport io.calamares.core 1.0\nQtObject { function valor(k) { return Global.value(k) } }", pagina);
            const elegido = calamares.valor("partitionChoices");
            calamares.destroy();
            pagina.eleccion = elegido && elegido.install in pagina.mensajes ? elegido.install : "";
        } catch (e) {
            pagina.eleccion = "";
        }
        pagina.leido = true;
    }
    Timer { interval: 1500; running: !pagina.leido; onTriggered: pagina.leer() }
    // Las llama Calamares al entrar y al salir de la página.
    function onActivate() { leer(); }
    function onLeave() { }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 28
        opacity: pagina.leido || pagina.eleccion !== "" ? 1 : 0
        spacing: 18

        Text {
            text: "¿Qué va a pasar con tu disco?"
            color: pagina.texto
            font.family: pagina.fuente
            font.pixelSize: 34
            font.weight: Font.Bold
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 20
            color: Qt.rgba(pagina.mensaje.color.r, pagina.mensaje.color.g, pagina.mensaje.color.b, 0.09)
            border.width: 2
            border.color: pagina.mensaje.color

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 30
                spacing: 16

                Item { Layout.fillHeight: true }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 18
                    Rectangle {
                        Layout.preferredWidth: 52
                        Layout.preferredHeight: 52
                        radius: 26
                        color: pagina.mensaje.color
                        Text {
                            anchors.centerIn: parent
                            text: pagina.mensaje.signo
                            color: "#0b0d1a"
                            font.family: pagina.fuente
                            font.pixelSize: 30
                            font.weight: Font.Bold
                        }
                    }
                    Text {
                        objectName: "titulo"
                        Layout.fillWidth: true
                        text: pagina.mensaje.titulo
                        wrapMode: Text.WordWrap
                        color: pagina.mensaje.color
                        font.family: pagina.fuente
                        font.pixelSize: 32
                        font.weight: Font.Bold
                    }
                }
                Text {
                    Layout.fillWidth: true
                    text: pagina.mensaje.cuerpo
                    wrapMode: Text.WordWrap
                    color: pagina.texto
                    font.family: pagina.fuente
                    font.pixelSize: 19
                    lineHeight: 1.2
                }
                Text {
                    Layout.fillWidth: true
                    text: pagina.mensaje.consejo
                    wrapMode: Text.WordWrap
                    color: pagina.textoSuave
                    font.family: pagina.fuente
                    font.pixelSize: 16
                    lineHeight: 1.2
                }
                Item { Layout.fillHeight: true }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: calma.implicitHeight + 32
            radius: 16
            color: pagina.superficie
            border.width: 1
            border.color: pagina.borde
            Text {
                id: calma
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                anchors.margins: 20
                text: "Con calma: <b>todavía no se ha tocado nada</b>. Empieza hasta que presiones «Instalar» en la última página. Para cambiarlo, usa el botón «Atrás»."
                textFormat: Text.StyledText
                wrapMode: Text.WordWrap
                color: pagina.texto
                font.family: pagina.fuente
                font.pixelSize: 16
                lineHeight: 1.15
            }
        }
    }
}

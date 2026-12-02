pragma Singleton
// Los colores y medidas de Codify: el diseño de la 4.0 (negro de verdad, blanco y grises; el resalte es
// blanco). El color solo aparece en el código (para leerlo mejor) y en la tira de cada bloque.
import QtQuick

QtObject {
    readonly property color fondo: "#000000"
    readonly property color barra: "#0a0a0a"
    readonly property color panel: "#0c0c0c"
    readonly property color tarjeta: "#141414"
    readonly property color tarjetaHover: "#1c1c1c"
    readonly property color campo: "#101010"
    readonly property color borde: "#1f1f1f"
    readonly property color bordeFuerte: "#333333"
    readonly property color texto: "#ffffff"
    readonly property color suave: "#a3a3a3"
    readonly property color tenue: "#666666"
    readonly property color resalte: "#ffffff"
    readonly property color sobreResalte: "#000000"
    readonly property color seleccion: "#333333"
    readonly property color lineaActual: "#0d0d0d"
    readonly property color peligro: "#ff6b6b"
    readonly property color exito: "#4ade80"
    readonly property color aviso: "#f5c97a"

    readonly property string letra: "Inter"
    readonly property string mono: "Adwaita Mono"
    property int tamanoCodigo: 15

    readonly property int radio: 10
    readonly property int radioChico: 6
    readonly property int duracion: 140
}

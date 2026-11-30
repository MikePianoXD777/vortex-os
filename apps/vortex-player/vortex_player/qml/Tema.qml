pragma Singleton
// Colores y medidas de Vortexine's. Los colores vienen de `colores.paleta` (colores.py): la paleta del fondo
// de pantalla (matugen) o, si no hay, la fija de Vortexine's. Cada color cambia con una transición suave
// cuando cambia el fondo; el resto de la interfaz solo usa Tema.<nombre>.
import QtQuick

QtObject {
    id: raiz
    readonly property var paleta: colores.paleta
    readonly property int duracion: 250
    // Fondo con la portada (boceto B «Portada viva»): lo prende Main.qml según el ajuste. El cristal solo
    // se usa con paletas oscuras (el velo del fondo es oscuro): con una clara todo sigue sólido.
    property bool fondoPortada: false
    readonly property bool oscuro: _luz(paleta.fondo) < 0.5
    readonly property bool vidrio: fondoPortada && oscuro
    function _luz(c) { var q = Qt.color(c); return 0.2126 * q.r + 0.7152 * q.g + 0.0722 * q.b }
    property color fondo: paleta.fondo
    Behavior on fondo { ColorAnimation { duration: raiz.duracion } }
    property color barra: paleta.barra
    Behavior on barra { ColorAnimation { duration: raiz.duracion } }
    property color tarjeta: vidrio ? Qt.rgba(1, 1, 1, 0.075) : paleta.tarjeta
    Behavior on tarjeta { ColorAnimation { duration: raiz.duracion } }
    property color tarjetaHover: vidrio ? Qt.rgba(1, 1, 1, 0.13) : paleta.tarjetaHover
    Behavior on tarjetaHover { ColorAnimation { duration: raiz.duracion } }
    property color campo: vidrio ? Qt.rgba(1, 1, 1, 0.09) : paleta.campo
    Behavior on campo { ColorAnimation { duration: raiz.duracion } }
    property color borde: vidrio ? Qt.rgba(1, 1, 1, 0.16) : paleta.borde
    Behavior on borde { ColorAnimation { duration: raiz.duracion } }
    property color bordeCampo: paleta.bordeCampo
    Behavior on bordeCampo { ColorAnimation { duration: raiz.duracion } }
    property color bordeHover: paleta.bordeHover
    Behavior on bordeHover { ColorAnimation { duration: raiz.duracion } }
    property color texto: paleta.texto
    Behavior on texto { ColorAnimation { duration: raiz.duracion } }
    property color suave: paleta.suave
    Behavior on suave { ColorAnimation { duration: raiz.duracion } }
    property color tenue: paleta.tenue
    Behavior on tenue { ColorAnimation { duration: raiz.duracion } }
    property color azul: paleta.azul
    Behavior on azul { ColorAnimation { duration: raiz.duracion } }
    property color azulHover: paleta.azulHover
    Behavior on azulHover { ColorAnimation { duration: raiz.duracion } }
    property color azulPresion: paleta.azulPresion
    Behavior on azulPresion { ColorAnimation { duration: raiz.duracion } }
    property color violeta: paleta.violeta
    Behavior on violeta { ColorAnimation { duration: raiz.duracion } }
    property color sobreAcento: paleta.sobreAcento
    Behavior on sobreAcento { ColorAnimation { duration: raiz.duracion } }
    property color peligro: paleta.peligro
    Behavior on peligro { ColorAnimation { duration: raiz.duracion } }
    property color exito: paleta.exito
    Behavior on exito { ColorAnimation { duration: raiz.duracion } }
    property color realce: paleta.realce
    Behavior on realce { ColorAnimation { duration: raiz.duracion } }
    property color realceFuerte: paleta.realceFuerte
    Behavior on realceFuerte { ColorAnimation { duration: raiz.duracion } }
    property color relleno: paleta.relleno
    Behavior on relleno { ColorAnimation { duration: raiz.duracion } }
    property color barraSel: vidrio ? Qt.rgba(1, 1, 1, 0.14) : paleta.barraSel
    Behavior on barraSel { ColorAnimation { duration: raiz.duracion } }
    property color barraHover: vidrio ? Qt.rgba(1, 1, 1, 0.07) : paleta.barraHover
    Behavior on barraHover { ColorAnimation { duration: raiz.duracion } }
    property color peligroFondo: paleta.peligroFondo
    Behavior on peligroFondo { ColorAnimation { duration: raiz.duracion } }
    property color peligroBorde: paleta.peligroBorde
    Behavior on peligroBorde { ColorAnimation { duration: raiz.duracion } }
    property color velo: paleta.velo
    Behavior on velo { ColorAnimation { duration: raiz.duracion } }
    property color flotante: paleta.flotante
    Behavior on flotante { ColorAnimation { duration: raiz.duracion } }

    // Medidas
    readonly property int radioTarjeta: 22
    readonly property int radioGrande: 28
    readonly property int radioCampo: 18
    readonly property int anchoLateral: 244

    // 1.4: «3 h 20 min» (para «Tu resumen»)
    function minutos(m) {
        m = Math.max(0, Math.round(m || 0))
        return m < 60 ? m + " min" : Math.floor(m / 60) + " h" + (m % 60 ? " " + m % 60 + " min" : "")
    }
}

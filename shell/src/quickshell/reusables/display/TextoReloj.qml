import QtQuick

// Un texto con números que cambian cada segundo y que ocupa siempre lo mismo: su ancho se aparta para el dígito
// más ancho de la letra. Con una letra proporcional «11» mide menos que «48»; en la barra ese cambio de ancho
// movía el módulo y sus vecinos con animaciones de 250 ms encadenadas, y una animación de Qt redibuja TODAS las
// ventanas del shell (los fondos y los docks también) a la frecuencia del monitor: medio segundo de cada segundo.
Text {
    id: raiz

    FontMetrics {
        id: medidas
        font: raiz.font
    }

    readonly property string digitoAncho: {
        let letra = medidas.font; // la medida se rehace si cambia la letra
        let mejor = "0";
        let ancho = 0;
        for (let d = 0; d < 10; d++) {
            let w = medidas.advanceWidth(String(d));
            if (w > ancho) {
                ancho = w;
                mejor = String(d);
            }
        }
        return mejor;
    }
    readonly property real anchoReservado: {
        let letra = medidas.font;
        return Math.ceil(medidas.advanceWidth(raiz.text.replace(/[0-9]/g, raiz.digitoAncho))) + 1;
    }

    width: Math.max(implicitWidth, anchoReservado)
}

pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "../../"
import "../../launcher/Cuentas.js" as CuentasJs

// Las cuentas regresivas del lanzador («examen el 15», ver launcher/Cuentas.js): en la barra (InfoFace) la más
// próxima, «Examen en 5 días», y se borran solas al día siguiente. Sin temporizador propio: cambian de día
// cuando cambia el reloj del escritorio (DateTime), también al despertar la PC. Se crea cuando la barra o el
// lanzador la nombran.
QtObject {
    id: root

    property var lista: [] // [{id, nombre, fecha «aaaa-mm-dd»}], la más próxima primero
    property bool cargado: false
    property string confirmando: "" // el id al que le diste clic en la barra: otro clic la quita

    readonly property string hoy: {
        DateTime.shortDate;
        DateTime.year;
        return Qt.formatDate(new Date(), "yyyy-MM-dd");
    }
    onHoyChanged: limpiar()

    function t(clave, porDefecto) {
        return I18n.t("cuentas." + clave, porDefecto);
    }

    // «Examen en 5 días», «Examen mañana», «Examen hoy»
    function texto(nombre, fecha) {
        let n = CuentasJs.dias(fecha, hoy);
        let plantilla = n <= 0 ? t("today", "{nombre}: today")
            : n === 1 ? t("tomorrow", "{nombre}: tomorrow")
            : t("in_days", "{nombre} in {n} days");
        return plantilla.replace("{n}", n).replace("{nombre}", () => nombre);
    }

    function agregar(nombre, fecha) {
        let nueva = lista.filter(c => !(c.nombre === nombre && c.fecha === fecha));
        nueva.push({ "id": Date.now().toString(36) + Math.floor(Math.random() * 1e6).toString(36),
                     "nombre": nombre, "fecha": fecha });
        lista = CuentasJs.vigentes(nueva, hoy);
        guardar();
    }

    function quitar(id) {
        lista = lista.filter(c => c.id !== id);
        confirmando = "";
        guardar();
    }

    function guardar() {
        archivo.setText(JSON.stringify(lista, null, 2) + "\n");
    }

    function limpiar() {
        if (!cargado) return;
        let quedan = CuentasJs.vigentes(lista, hoy);
        let sobran = quedan.length !== lista.length;
        lista = quedan;
        if (sobran) guardar();
    }

    function clicBarra(id) {
        if (confirmando === id) {
            quitar(id);
            return;
        }
        confirmando = id;
        olvidar.restart();
    }

    property Timer olvidar: Timer {
        interval: 3000
        onTriggered: root.confirmando = ""
    }

    readonly property var barra: {
        if (lista.length === 0) return [];
        let c = lista[0];
        let n = CuentasJs.dias(c.fecha, hoy);
        let nombre = c.nombre.length > 22 ? c.nombre.slice(0, 21) + "…" : c.nombre;
        let mas = lista.length > 1 ? "  +" + (lista.length - 1) : "";
        let quitando = confirmando === c.id;
        return [{
            icon: "󰃭",
            time: quitando ? t("remove", "Remove?") : texto(nombre, c.fecha) + mas,
            corto: quitando ? "󰅖" : n <= 0 ? "0d" : n + "d",
            colorType: "mauve",
            cuenta: c.id
        }];
    }

    property FileView archivo: FileView {
        printErrors: false
        path: Caching.getStateDir("cuentas") + "/lista.json"
        onLoaded: {
            let d = [];
            try {
                d = JSON.parse(text());
            } catch (e) {}
            root.lista = Array.isArray(d) ? d : [];
            root.cargado = true;
            root.limpiar(); // las que ya pasaron con la PC apagada también se borran del archivo
        }
        onLoadFailed: root.cargado = true
    }
}

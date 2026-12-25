import QtQuick
import Quickshell
import "../"
import "Vista.js" as Logica

// Ventanas de mentira para probar la vista sin Hyprland: pruebas/vista.sh pone este archivo en lugar del bueno.
// Lee de $VISTA_FALSA lo mismo que contesta Hyprland: { clientes, monitores, espacios }.
Item {
    id: datos

    property var ventanas: []
    property var monitores: []
    property var espacios: []
    property bool listo: false
    property var falsa: JSON.parse(Quickshell.env("VISTA_FALSA"))
    signal leido()
    signal seCerro(string id)

    function leer() { Qt.callLater(poner); }
    function poner() {
        let v = Logica.leerVentanas(falsa.clientes, falsa.monitores);
        v.forEach(x => {
            let ficha = AppMatcher.entry(AppMatcher.resolve(x.clase));
            x.app = ficha && ficha.name ? String(ficha.name) : x.clase;
            x.icono = Quickshell.iconPath(ficha && ficha.icon ? String(ficha.icon) : x.clase.toLowerCase(), true) || "";
        });
        monitores = falsa.monitores;
        espacios = falsa.espacios;
        ventanas = v;
        listo = true;
        leido();
    }
    function fuente(id) { return null; }
    function enfocar(id) { console.warn("VISTA enfocar", id); }
    function cerrar(id) {
        console.warn("VISTA cerrar", id);
        falsa.clientes = falsa.clientes.filter(c => c.address !== id);
        poner();
    }
    function irEscritorio(id) { console.warn("VISTA escritorio", id); }
}

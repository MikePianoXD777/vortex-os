pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import "Posiciones.js" as Posiciones

QtObject {
    id: cache

    property var monitors: []
    property var widgetMonitors: []
    property var widgetsMap: ({})

    // ---- Vortex 5.1.8: escala y encendido en Hyprland sin desacomodar las pantallas (Posiciones.js) ----
    // Vive aquí, y no en la pestaña, porque la escala también se aplica al cerrar Ajustes. Cada cambio lee
    // antes dónde está cada pantalla: pudieron moverse con Ajustes abierto.
    property var apagadas: ({})     // cómo estaba cada pantalla antes de apagarla, para regresarla a su lugar
    property var pendientes: []     // cambios que esperan la lectura
    signal aplicado()

    function escalar(nombre, escala) { pedir({ nombre: nombre, escala: escala }); }
    function encender(nombre, si) { pedir({ nombre: nombre, encender: si }); }

    function pedir(cambio) {
        pendientes.push(cambio);
        if (!lector.running) lector.running = true;
    }

    function comando(pantallas, c) {
        let m = pantallas.find(p => p.name === c.nombre);
        if (c.encender === false) {
            if (m && m.disabled !== true) apagadas[c.nombre] = m;
            return 'hl.monitor({ output = "' + c.nombre + '", disabled = true })';
        }
        if (c.encender === true) {
            let antes = apagadas[c.nombre];
            let fila = antes || { name: c.nombre };
            return Posiciones.comando(fila, antes ? Posiciones.modo(antes) : "preferred",
                Posiciones.alPrender(pantallas, c.nombre, antes), fila.scale || 1);
        }
        if (!m) return "";
        let lugares = Posiciones.alCambiarEscala(pantallas, c.nombre, c.escala) || { [c.nombre]: "auto" };
        return Object.keys(lugares).map(n => {
            let p = pantallas.find(x => x.name === n);
            return Posiciones.comando(p, Posiciones.modo(p), lugares[n], n === c.nombre ? c.escala : p.scale);
        }).join("; ");
    }

    property Process lector: Process {
        command: ["hyprctl", "monitors", "all", "-j"]
        stdout: StdioCollector {
            onStreamFinished: {
                let pantallas = [];
                try { pantallas = JSON.parse(this.text); } catch (e) {}
                // Uno por lectura: el siguiente tiene que ver cómo quedaron con este.
                let lua = cache.comando(pantallas, cache.pendientes.shift());
                if (lua) cache.ejecutor.exec(["hyprctl", "eval", lua]);
                else cache.siguiente();
            }
        }
    }

    property Process ejecutor: Process {
        onExited: { cache.aplicado(); cache.siguiente(); }
    }

    function siguiente() {
        if (pendientes.length > 0) lector.running = true;
    }
}

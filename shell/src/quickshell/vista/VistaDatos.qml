import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Hyprland
import "../"
import "Vista.js" as Logica

// De dónde salen las ventanas de la vista y qué se les puede hacer. Se le pregunta a Hyprland por su socket (una
// sola consulta, 1-2 ms) y no a Hyprland.toplevels: ese guarda la posición de la última vez que alguien la pidió.
// pruebas/vista.sh cambia este archivo por uno con ventanas de mentira.
Item {
    id: datos

    property var ventanas: []
    property var monitores: []
    property var espacios: []
    property bool listo: false
    signal leido()
    signal seCerro(string id)

    readonly property bool enHyprland: Compositor.name === "hyprland"

    function leer() {
        if (enHyprland) {
            // Cortar una consulta a medias para empezar otra dejaba el socket sin contestar, y la vista sin abrir
            // (Super+Tab tres veces seguidas): si hay una en camino, se pregunta otra vez al terminar.
            if (preguntando) {
                otra = true;
                return;
            }
            preguntando = true;
            consulta.connected = true;
        } else {
            leerOtros();
        }
    }

    property bool preguntando: false
    property bool otra: false
    function terminar() {
        preguntando = false;
        if (!otra) return;
        otra = false;
        Qt.callLater(leer);
    }
    // Si Hyprland no contesta, se vuelve a intentar.
    Timer {
        interval: 500
        running: datos.preguntando
        onTriggered: {
            datos.otra = VistaController.isVisible;
            if (consulta.connected) consulta.connected = false;
            else datos.terminar();
        }
    }

    Socket {
        id: consulta
        path: datos.enHyprland ? Hyprland.requestSocketPath : ""
        property string llego: ""
        onConnectionStateChanged: {
            if (connected) {
                llego = "";
                write("[[BATCH]]j/clients;j/monitors;j/workspaces");
                flush();
            } else {
                if (llego !== "") datos.entender(llego);
                llego = "";
                datos.terminar();
            }
        }
        // Hyprland contesta en pedazos y cuelga: StdioCollector no avisa cuando termina un socket.
        parser: SplitParser {
            splitMarker: ""
            onRead: (pedazo) => { consulta.llego += pedazo; }
        }
    }

    function entender(texto) {
        let partes = texto.split("\n\n\n");
        try {
            let monitores = JSON.parse(partes[1]);
            poner(Logica.leerVentanas(JSON.parse(partes[0]), monitores), monitores, JSON.parse(partes[2]));
        } catch (e) {
            console.warn("Vista: Hyprland contestó algo raro:", e);
        }
    }

    function poner(ventanas, monitores, espacios) {
        for (let i = 0; i < ventanas.length; i++) {
            let v = ventanas[i];
            let ficha = AppMatcher.entry(AppMatcher.resolve(v.clase));
            v.app = ficha && ficha.name ? String(ficha.name) : v.clase;
            v.icono = icono(ficha && ficha.icon ? String(ficha.icon) : v.clase.toLowerCase());
        }
        datos.monitores = monitores;
        datos.espacios = espacios;
        datos.ventanas = ventanas;
        datos.listo = true;
        datos.leido();
    }

    function icono(nombre) {
        if (nombre === "") return "";
        if (nombre.startsWith("/")) return "file://" + nombre;
        if (nombre.indexOf("://") !== -1) return nombre;
        // Con «true» da "" si el tema no lo tiene: la tarjeta pone entonces su dibujo de siempre.
        return Quickshell.iconPath(nombre, true) || "";
    }

    // La fuente de la miniatura. Se busca cada vez: guardar el objeto de una ventana que se cierra lo deja colgado.
    function fuente(id) {
        if (!enHyprland) return null;
        let dir = String(id).replace(/^0x/, ""), todas = Hyprland.toplevels.values;
        for (let i = 0; i < todas.length; i++)
            if (todas[i] && String(todas[i].address).replace(/^0x/, "") === dir) return todas[i].wayland;
        return null;
    }

    function enfocar(id) {
        if (enHyprland) VistaController.llamar("ir(\"" + id + "\")");
        else WindowTracker.focusWindow(datos.deOtros[id]);
    }
    function cerrar(id) {
        if (enHyprland) Hyprland.dispatch("hl.dsp.window.close({ window = \"address:" + id + "\" })");
        else WindowTracker.close(datos.deOtros[id]);
    }
    function irEscritorio(id) {
        if (enHyprland) Hyprland.dispatch("hl.dsp.focus({ workspace = \"" + id + "\" })");
    }

    // Mientras la vista está abierta: ventanas que se cierran, abren o cambian de lugar.
    Connections {
        target: datos.enHyprland && VistaController.isVisible ? Hyprland : null
        function onRawEvent(event) {
            if (event.name === "closewindow") datos.seCerro("0x" + event.data.trim().replace(/^0x/, ""));
            if (/^(openwindow|closewindow|movewindowv2|workspacev2|createworkspacev2|destroyworkspacev2|monitor.*|changefloatingmode|fullscreen|windowtitlev2|togglegroup)$/.test(event.name))
                if (!otraVez.running) otraVez.start();
        }
    }
    Timer {
        id: otraVez
        interval: 60
        onTriggered: datos.leer()
    }

    // Fuera de Hyprland no hay miniaturas ni posiciones: salen el ícono y el título.
    property var deOtros: ({})
    function leerOtros() {
        let mapa = {}, lista = [];
        WindowTracker.windows.forEach(w => {
            mapa[w.id] = w;
            lista.push({ id: w.id, clase: w.appId, titulo: w.title, x: 0, y: 0, w: 1600, h: 900, escritorio: w.workspace + 1,
                nombreEscritorio: w.workspaceLabel, monitor: 0, flotante: false, completa: 0, pestana: false, especial: false,
                enPantalla: false, uso: w.focused ? 0 : 1e15 - w.lastFocus });
        });
        deOtros = mapa;
        poner(lista, [], []);
    }
    Connections {
        target: datos.enHyprland ? null : WindowTracker
        function onUpdated() { datos.leerOtros(); }
    }
    Component.onCompleted: if (!enHyprland) WindowTracker.subscribe()
    Component.onDestruction: if (!enHyprland) WindowTracker.unsubscribe()
}

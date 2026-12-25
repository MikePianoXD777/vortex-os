pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Hyprland
import "../../"

// Vista de ventanas (Alt+Tab y Super+Tab). Alt+Tab lo lleva config/hypr/atajos.lua: aquí solo llegan sus
// avisos («serpantinum:vista …») y el dibujo (vista/Vista.qml) los sigue. Super+Tab sí lo lleva el shell.
ScreenToggleController {
    id: control

    property bool conAlt: false          // Alt+Tab: sin teclado, sin tira ni búsqueda
    property bool animado: true          // las animaciones de Hyprland (perfil bajo, modo juego, batería)
    property var orden: []               // Alt+Tab: las ventanas por uso
    property string elegida: ""
    property double pedidaEn: 0
    // Cada apertura es un número: Vista.qml vuelve a leer las ventanas aunque siga cargada.
    property int vez: 0
    signal flecha(string hacia)          // «izquierda»… con cualquier modificador, y «enter» o «cerrar»
    signal irA(string id)                // Alt+Tab ya enfocó: el dibujo solo se despide

    readonly property bool enHyprland: Boolean(Quickshell.env("HYPRLAND_INSTANCE_SIGNATURE"))

    function llamar(expresion) {
        if (enHyprland) Hyprland.dispatch("package.loaded[\"atajos\"].vista." + expresion);
    }

    // Las ventanas escondidas que crecieron no se vuelven a dibujar hasta que se ven: se estiran en vez de salir a
    // medias. Solo con la vista abierta; lo demás de Hyprland queda como estaba.
    onIsVisibleChanged: llamar("estirar(" + isVisible + ")")

    function abrir(alt) {
        conAlt = alt;
        if (!alt) elegida = "";   // empieza en la ventana donde estás, no en la de la última vez
        pedidaEn = Date.now();
        vez++;
        LauncherController.hide();
        ClipboardController.hide();
        DashboardController.hide();
        show(null);
    }

    function cerrar() {
        if (!isVisible) return;
        if (conAlt) llamar("olvidar()");
        hide();
    }

    function alternar() {
        if (isVisible) cerrar();
        else abrir(false);
    }

    Connections {
        target: control.enHyprland ? Hyprland : null
        function onRawEvent(event) {
            if (event.name !== "custom" || event.data.indexOf("serpantinum:") !== 0) return;
            let p = event.data.split(" ");
            if (p[0] !== "serpantinum:vista") {
                // Super+número, u otro panel que se abre: la vista se quita.
                if (p[0] === "serpantinum:close" || (p[0] === "serpantinum:toggle" && p[1] !== "vista")) control.cerrar();
                return;
            }
            switch (p[1]) {
            case "abrir":
                control.llamar("contesto()");
                control.animado = p[2] !== "0";
                control.orden = (p[4] || "").split(",");
                control.elegida = control.orden[Number(p[3]) - 1] || "";
                control.abrir(true);
                break;
            case "paso":
                control.elegida = p[2] || "";
                break;
            case "tecla":
            case "flecha":
                control.flecha(p[2] || "");
                break;
            case "ir":
                control.irA(p[2] || "");
                control.hide();
                break;
            case "cerrar":
                control.hide();
                break;
            case "alternar":
                control.animado = p[2] !== "0";
                control.alternar();
                break;
            }
        }
    }
}

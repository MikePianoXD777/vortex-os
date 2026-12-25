import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower
import "widgets"
import "notifications/weather"
import "notifications/battery"

ShellRoot {
    readonly property bool performanceMode: !!(Config.getSetting("general", {}).performance)
    readonly property bool quickactionsEnabled: Config.getSetting("general", {}).quickactions !== false
    readonly property bool dockEnabled: Config.getSetting("dock", {}).enabled !== false
    // Vortex 3.3: el perfil de rendimiento bajo quita las acciones rápidas («vortex rendimiento»).
    readonly property bool perfilBajo: Config.getSetting("rendimiento", "ultra") === "bajo"

    Connections {
        target: Quickshell
        function onReloadCompleted() { Quickshell.inhibitReloadPopup() }
        function onReloadFailed(errorString) { Quickshell.inhibitReloadPopup() }
    }

    LazyLoader {
        id: screenshotLoader
        ScreenshotOverlay {}
    }

    function ensureScreenshotOverlay() {
        if (!screenshotLoader.item) screenshotLoader.active = true;
        return screenshotLoader.item;
    }

    IpcHandler {
        target: "screenshotOverlay"

        function toggle(img: string, editMode: string, audioPrefs: string, cGeom: string, cGeomVideo: string, cMode: string, cBackend: string, targetMon: string): void {
            let overlay = ensureScreenshotOverlay();
            if (overlay) overlay.toggleOverlay(img, editMode, audioPrefs, cGeom, cGeomVideo, cMode, cBackend, targetMon);
        }

        function activate(img: string, editMode: string, audioPrefs: string, cGeom: string, cGeomVideo: string, cMode: string, cBackend: string, targetMon: string): void {
            let overlay = ensureScreenshotOverlay();
            if (overlay) overlay.activate(img, editMode, audioPrefs, cGeom, cGeomVideo, cMode, cBackend, targetMon);
        }

        function deactivate(): void {
            if (screenshotLoader.item) screenshotLoader.item.deactivate();
        }
    }

    Main { id: mainShell }

    // Vortex 1.7.5: bin/vortex-gestor, cuando el sistema se queda sin memoria, llama a
    // «quickshell ipc call vortex soltarMemoria» (antes no había quién contestara).
    IpcHandler {
        target: "vortex"

        function soltarMemoria(): void {
            mainShell.soltarMemoria();
        }
    }

    // Vortex 1.7.5: el JavaScript del shell junta basura en reposo (eventos de ventanas, música,
    // bandeja) y solo se recogía al cerrar Ajustes; cada 5 min se recoge (es rápido, ~ms).
    Timer {
        interval: 300000
        running: true
        repeat: true
        onTriggered: gc()
    }
    // Vortexine's 2.0: los sentimientos de Miku. Cada 15 min revisa si te estás desvelando (de 1 a 5 de la
    // mañana, una vez por noche, nunca mientras juegas); si sus sentimientos o «habla sola» están apagados, nada.
    Timer {
        interval: 900000
        running: true
        repeat: true
        onTriggered: Quickshell.execDetached(["sh", "-c", "command -v vortex-miku >/dev/null && exec vortex-miku sentir revisar"])
    }
    Bar {}
    Lock {
        onDesbloqueoAlEntrar: bienvenida.mostrar()
    }

    // 4.0: la bienvenida al prender (bienvenida/Bienvenida.qml). Solo existe los 7 s que se ve: con
    // «source» ni se lee el archivo hasta entonces. «quickshell ipc call bienvenida mostrar» la enseña.
    Loader {
        id: bienvenida
        active: false
        source: active ? Qt.resolvedUrl("bienvenida/Bienvenida.qml") : ""
        function mostrar() {
            if (Config.getSetting("general", {}).bienvenida === false) return;
            active = true;
        }
        Connections {
            target: bienvenida.item
            function onTerminar() { bienvenida.active = false; }
        }
    }
    IpcHandler {
        target: "bienvenida"
        function mostrar(): void { bienvenida.mostrar(); }
    }
    WidgetRedactor {}
    LockRedactor {}

    Launcher {}
    // 4.0: el portapapeles se carga al abrirlo (Super+V) y se suelta 20 s después de cerrarlo. El historial
    // no depende de él: lo guardan los «wl-paste --watch» con cliphist.
    BajoDemanda {
        abierto: ClipboardController.isVisible
        fuente: Qt.resolvedUrl("clipboard/Clipboard.qml")
    }
    // Vista: todas las ventanas en vivo (Alt+Tab y Super+Tab). Cerrada no hay nada cargado.
    BajoDemanda {
        abierto: VistaController.isVisible
        fuente: Qt.resolvedUrl("vista/Vista.qml")
        soltarTras: 10000
    }
    Dashboard {}

    Polkit {}
    WellbeingLimitOverlay {}
    PopoutManager {}

    // 4.0: con «source» el archivo ni se lee mientras esté apagado (de fábrica el dock y las acciones
    // rápidas lo están); con «sourceComponent: Dock {}» se compilaba todo igual al arrancar.
    Loader {
        active: dockEnabled
        source: active ? Qt.resolvedUrl("dock/Dock.qml") : ""
    }

    Idle {}
    Variants {
        model: performanceMode ? [] : Quickshell.screens
        delegate: WidgetLoader {
            required property var modelData
            screen: modelData
            monitorName: modelData.name
        }
    }
    Loader {
        active: !performanceMode
        sourceComponent: WallpaperEngine {}
    }
    Loader {
        active: !performanceMode && quickactionsEnabled && !perfilBajo
        source: active ? Qt.resolvedUrl("quickactions/Floating.qml") : ""
    }

    // Vortex 1.8: modo laptop. Al desenchufar o enchufar la laptop, «vortex bateria on|off» (bin/vortex):
    // ahorro de energía, sin animaciones, brillo y Hz más bajos; al enchufar vuelve todo. También al
    // arrancar, por si se entró ya desenchufada. En una PC de escritorio onBattery nunca es true.
    Item {
        id: vortexBateria
        readonly property bool enBateria: UPower.onBattery
        function avisar() {
            Quickshell.execDetached(["vortex", "bateria", vortexBateria.enBateria ? "on" : "off"]);
        }
        onEnBateriaChanged: avisar()
        Component.onCompleted: if (enBateria) avisar()
    }

    Component.onCompleted: {
        Qt.application.organization = "serpantinum";
        Qt.application.domain = "serpantinum.org";
        Qt.application.name = "serpantinum";
        FirstLaunch.checkFirstLaunch();
        SysNotif.checkBattery();
        // Vortex: el ecualizador guardado vuelve a sonar después de reiniciar (media/equalizer.sh).
        Quickshell.execDetached(["bash", Caching.qsDir + "/media/equalizer.sh", "restaurar"]);
        // Vortex 1.10: los recordatorios del lanzador suenan aunque nunca se abra (singletons/system/Recordar.qml).
        Recordar.iniciar();
        // Vortex 2.5: las tareas en la barra (singletons/system/Tareas.qml).
        Tareas.iniciar();
        // Vortex 2.0.2: los clips (Alt+F10) ya no se arrancan aquí: graban solo durante el modo juego
        // (bin/vortex, cmd_modo_juego), porque grabar el escritorio todo el día ocupaba 250-400 MB.
        WeatherAlerts.isQuietNow();
        GovAlerts.refresh();
        // Vortex 4.5: el monitor de internet siempre cargado avisa cuando se fue o volvió la conexión (singletons/system/NetworkMonitor.qml).
        NetworkMonitor.iniciar();
    }
}

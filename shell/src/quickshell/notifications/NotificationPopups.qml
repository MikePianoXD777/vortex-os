import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import Quickshell.Hyprland
import Quickshell.Io
import "../"
import "../reusables"

PanelWindow {
    id: popupWindow

    readonly property real sf: Scaler.baseScale

    function s(val) {
        return Math.round(val * popupWindow.sf);
    }

    property bool hasCriticalPopup: {
        for (let i = 0; i < NotificationManager.activePopupsModel.count; i++) {
            let p = NotificationManager.activePopupsModel.get(i);
            if (p && p.urgency === 2) return true;
        }
        return false;
    }

    visible: (!popupWindow.callado || popupWindow.hasCriticalPopup) && !NotificationManager.sysPanelOpen && NotificationManager.activePopupsModel.count > 0

    function storeNotif(uid, notif) {
        NotificationManager.liveNotifs[uid] = notif;
    }

    function getNotif(uid) {
        return NotificationManager.liveNotifs[uid] || null;
    }

    function removeNotif(uid) {
        NotificationManager.removePopup(uid);
    }

    property var rawBarSettings: Config.getSetting("bar", {})
    property string barPosition: (rawBarSettings && rawBarSettings.position !== undefined) ? rawBarSettings.position : "top"
    property bool barAutohide: (rawBarSettings && rawBarSettings.autohide !== undefined) ? Boolean(rawBarSettings.autohide) : false

    readonly property bool isFullscreenActive: {
        try {
            if (typeof Hyprland !== "undefined" && Hyprland.focusedWorkspace) {
                return Boolean(Hyprland.focusedWorkspace.hasFullscreen || (Hyprland.activeToplevel && Hyprland.activeToplevel.fullscreen));
            }
        } catch (e) {}
        return false;
    }

    readonly property bool isBarEffectivelyHidden: barAutohide || isFullscreenActive

    property string barStyle: {
        if (!rawBarSettings || rawBarSettings.style === undefined) return "modular";
        let st = rawBarSettings.style;
        if (typeof st === "string") return st;
        if (typeof st === "object") {
            if (st.fill || st.mode === "fill") return "fill";
            if (st.solid || st.mode === "solid") return "solid";
        }
        return "modular";
    }
    property bool isBarFill: barStyle === "fill"
    property int barThickness: s(40) + (isBarFill || isBarEffectivelyHidden ? 0 : s(4))

    property var notifSettings: Config.getSetting("notifications", { "dnd": false, "position": "top right", "horizontalPosition": 95, "verticalPosition": 5 })
    property string position: notifSettings.position !== undefined ? notifSettings.position : "top right"
    property real horizontalPosition: notifSettings.horizontalPosition !== undefined ? notifSettings.horizontalPosition : 95
    property real verticalPosition: notifSettings.verticalPosition !== undefined ? notifSettings.verticalPosition : 5

    property bool isPreset: position !== "custom"

    property bool isTop: position.indexOf("top") !== -1
    property bool isBottom: position.indexOf("bottom") !== -1
    property bool isCenter: position.indexOf("center") !== -1
    property bool isLeft: position.indexOf("left") !== -1
    property bool isRight: position.indexOf("right") !== -1 || (!isLeft && !isCenter)

    WlrLayershell.namespace: "qs-popups"
    WlrLayershell.layer: WlrLayer.Overlay

    anchors {
        top: true
        bottom: true
        left: isPreset ? (popupWindow.isCenter || popupWindow.isLeft) : true
        right: isPreset ? (popupWindow.isCenter || popupWindow.isRight) : true
    }

    margins {
        top: isPreset ? ((popupWindow.barPosition === "top" && !popupWindow.isBarEffectivelyHidden ? popupWindow.barThickness : 0) + popupWindow.s(12)) : 0
        bottom: isPreset ? ((popupWindow.barPosition === "bottom" && !popupWindow.isBarEffectivelyHidden ? popupWindow.barThickness : 0) + popupWindow.s(12)) : 0
        left: isPreset ? ((popupWindow.barPosition === "left" && popupWindow.isLeft && !popupWindow.isBarEffectivelyHidden ? popupWindow.barThickness : 0) + (popupWindow.isLeft ? popupWindow.s(16) : 0)) : 0
        right: isPreset ? ((popupWindow.barPosition === "right" && popupWindow.isRight && !popupWindow.isBarEffectivelyHidden ? popupWindow.barThickness : 0) + (popupWindow.isRight ? popupWindow.s(16) : 0)) : 0
    }

    exclusionMode: ExclusionMode.Ignore
    // Solo toma el teclado mientras contestas un aviso (Notification.qml). Entra con «Exclusive» para que
    // el campo quede listo al primer clic, y luego pasa a «OnDemand»: picar fuera lo suelta.
    property int contestando: 0
    property bool tecladoTomado: false
    onContestandoChanged: {
        tecladoTomado = false;
        if (contestando > 0) soltarTeclado.restart();
    }
    Timer { id: soltarTeclado; interval: 250; onTriggered: popupWindow.tecladoTomado = true }
    WlrLayershell.keyboardFocus: contestando === 0 ? WlrKeyboardFocus.None
        : (tecladoTomado ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.Exclusive)
    color: "transparent"

    implicitWidth: s(350)

    mask: Region {
        item: popupContainer
    }

    // 4.0: mientras hay una partida los avisos normales no salen encima del juego (van al panel de avisos);
    // solo los urgentes. «vortex modo-juego on/off» lo cambia por IPC (notificaciones jugando true|false).
    readonly property bool jugando: NotificationManager.jugando
    readonly property bool callado: dndEnabled || jugando || concentrado

    // 4.0: modo concentración solo. Con un editor, Obsidian, un PDF, la oficina o un video en pantalla
    // completa los avisos normales esperan en el panel (los urgentes sí salen). Al salir, uno solo te
    // dice cuántos llegaron. Se apaga en Ajustes → Notificaciones («concentracion»: false).
    readonly property var appsConcentracion: ["code", "code-oss", "vscodium", "codium", "cursor", "zed", "dev.zed.zed",
        "jetbrains", "obsidian", "org.gnome.papers", "org.gnome.evince", "evince", "okular", "org.kde.okular",
        "zathura", "org.pwmt.zathura", "xreader", "libreoffice", "soffice", "onlyoffice", "wps", "kate", "org.kde.kate",
        "mpv", "vlc", "celluloid", "io.github.celluloid_player.celluloid", "org.gnome.totem", "vortex-video",
        "vortex-web", "org.vortexine.web", "firefox", "brave", "chromium", "google-chrome", "zen-browser", "app.zen_browser.zen", "librewolf", "vivaldi", "microsoft-edge"]
    property bool concentracionActiva: {
        let n = Config.getSetting("notifications", {});
        return !(n && n.concentracion === false);
    }
    // 4.4: al compartir la pantalla (Discord, OBS, el navegador) se callan solas, para que nadie vea tus
    // mensajes en el stream. Lo avisa el gestor por IPC (notificaciones compartiendo true|false) cuando
    // Hyprland dice que empezó o terminó. Se apaga en Ajustes («compartir»: false).
    property bool compartiendo: false
    property bool compartirActivo: {
        let n = Config.getSetting("notifications", {});
        return !(n && n.compartir === false);
    }
    readonly property bool calladoCompartiendo: compartiendo && compartirActivo && !jugando
    readonly property bool concentrado: {
        if (calladoCompartiendo) return true;
        if (!concentracionActiva || !isFullscreenActive || jugando) return false;
        let c = String(CurrentFocus.appClass || "").toLowerCase();
        for (let i = 0; i < appsConcentracion.length; i++) {
            let a = appsConcentracion[i];
            if (c.indexOf(a) === 0) return true;   // «jetbrains-idea», «libreoffice-writer»…
        }
        return false;
    }
    property int perdidasConcentrado: 0

    Connections {
        target: NotificationManager
        function onPopupAdded(uid, notif) {
            if (popupWindow.concentrado && !popupWindow.dndEnabled && notif && notif.urgency !== 2) popupWindow.perdidasConcentrado++;
        }
        function onResumenPartida(cuantos) {
            if (popupWindow.dndEnabled) return;
            // La marca x-vortex-abre hace que al picarle se abra el centro de avisos (Notification.qml),
            // sin dejar un «notify-send --wait» esperando.
            Quickshell.execDetached(["notify-send", "-a", "Vortexine's OS", "-i", "notifications",
                "-h", "string:x-vortex-abre:avisos",
                cuantos === 1 ? I18n.t("notifications.game.one", "1 notification arrived while you were playing")
                              : I18n.t("notifications.game.many", "%1 notifications arrived while you were playing").arg(cuantos),
                I18n.t("notifications.game.open", "Tap to see them.")]);
        }
    }

    property bool eraCompartiendo: false
    onConcentradoChanged: {
        if (concentrado) {
            perdidasConcentrado = 0;
            eraCompartiendo = calladoCompartiendo;
        } else if (perdidasConcentrado > 0) {
            let n = perdidasConcentrado;
            perdidasConcentrado = 0;
            let comp = eraCompartiendo;
            Quickshell.execDetached(["notify-send", "-a", "Vortexine's OS", "-i", "notifications",
                comp ? (n === 1 ? I18n.t("notifications.sharing.one", "1 notification arrived while you shared your screen")
                                : I18n.t("notifications.sharing.many", "%1 notifications arrived while you shared your screen").arg(n))
                     : (n === 1 ? I18n.t("notifications.focus.one", "1 notification arrived while you focused")
                                : I18n.t("notifications.focus.many", "%1 notifications arrived while you focused").arg(n)),
                I18n.t("notifications.focus.where", "They're waiting in the notification panel.")]);
        }
    }

    IpcHandler {
        target: "notificaciones"

        function jugando(estado: bool): void {
            NotificationManager.jugando = estado;
        }

        function compartiendo(estado: bool): void {
            popupWindow.compartiendo = estado;
        }
    }

    // Si el shell se reinició con una partida en marcha, se entera por la marca del modo juego.
    Process {
        id: marcaJuego
        command: ["sh", "-c", "m=\"${XDG_STATE_HOME:-$HOME/.local/state}/vortex/modo-juego\"; [ -e \"$m\" ] && [ \"$(stat -c %Y \"$m\")\" -ge $(( $(date +%s) - $(cut -d. -f1 /proc/uptime) )) ]"]
        running: true
        onExited: function(exitCode, exitStatus) {
            NotificationManager.jugando = exitCode === 0;
        }
    }

    property bool dndEnabled: {
        let n = Config.getSetting("notifications", { "dnd": false, "position": "top right" });
        return Boolean(n && n.dnd);
    }

    Connections {
        target: Config
        function onSettingsLoaded() {
            let n = Config.getSetting("notifications", { "dnd": false, "position": "top right" });
            popupWindow.dndEnabled = Boolean(n && n.dnd);
            popupWindow.concentracionActiva = !(n && n.concentracion === false);
            popupWindow.compartirActivo = !(n && n.compartir === false);
            popupWindow.position = (n && n.position !== undefined) ? n.position : "top right";
            popupWindow.horizontalPosition = (n && n.horizontalPosition !== undefined) ? n.horizontalPosition : 95;
            popupWindow.verticalPosition = (n && n.verticalPosition !== undefined) ? n.verticalPosition : 5;
            popupWindow.rawBarSettings = Config.getSetting("bar", {});
            popupWindow.barPosition = (popupWindow.rawBarSettings && popupWindow.rawBarSettings.position !== undefined) ? popupWindow.rawBarSettings.position : "top";
            popupWindow.barAutohide = (popupWindow.rawBarSettings && popupWindow.rawBarSettings.autohide !== undefined) ? Boolean(popupWindow.rawBarSettings.autohide) : false;
        }
    }

    Item {
        id: popupRoot
        anchors.fill: parent

        function s(val) {
            return popupWindow.s(val);
        }

        Item {
            id: popupContainer
            width: popupWindow.s(350)
            height: popupList.height

            x: popupWindow.isPreset ? (popupWindow.isCenter ? (popupWindow.width - width) / 2 : (popupWindow.isLeft ? 0 : (popupWindow.width - width))) : ((popupWindow.width - width) * (popupWindow.horizontalPosition / 100.0))
            y: popupWindow.isPreset ? (popupWindow.isTop ? 0 : (popupWindow.height - height)) : ((popupWindow.height - height) * (popupWindow.verticalPosition / 100.0))

            ListView {
                id: popupList
                width: parent.width
                height: Math.min(popupWindow.height, contentHeight)
                verticalLayoutDirection: (popupWindow.isPreset ? popupWindow.isBottom : (popupWindow.verticalPosition > 50)) ? ListView.BottomToTop : ListView.TopToBottom
                model: NotificationManager.activePopupsModel
                spacing: popupWindow.s(12)
                interactive: false
                clip: false
                boundsBehavior: Flickable.StopAtBounds

                add: Transition {
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: 250; easing.type: Easing.OutCubic }
                        NumberAnimation {
                            property: "x"
                            from: (popupWindow.isPreset ? (popupWindow.isCenter ? 0 : (popupWindow.isLeft ? -1 : 1)) : (popupWindow.horizontalPosition < 33 ? -1 : (popupWindow.horizontalPosition > 66 ? 1 : 0))) * popupWindow.s(350) * 0.35
                            to: 0
                            duration: 250
                            easing.type: Easing.OutCubic
                        }
                        NumberAnimation {
                            property: "y"
                            from: ViewTransition.destination.y + (popupWindow.isPreset ? (popupWindow.isCenter ? (popupWindow.isBottom ? popupWindow.s(24) : -popupWindow.s(24)) : 0) : ((popupWindow.verticalPosition > 50) ? popupWindow.s(24) : -popupWindow.s(24)))
                            duration: 250
                            easing.type: Easing.OutCubic
                        }
                    }
                }

                remove: Transition {
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; to: 0.0; duration: 150; easing.type: Easing.OutCubic }
                        NumberAnimation {
                            property: "x"
                            to: (popupWindow.isPreset ? (popupWindow.isCenter ? 0 : (popupWindow.isLeft ? -1 : 1)) : (popupWindow.horizontalPosition < 33 ? -1 : (popupWindow.horizontalPosition > 66 ? 1 : 0))) * popupWindow.s(350) * 0.35
                            duration: 250
                            easing.type: Easing.OutCubic
                        }
                        NumberAnimation {
                            property: "y"
                            to: (popupWindow.isPreset ? (popupWindow.isCenter ? (popupWindow.isBottom ? popupWindow.s(24) : -popupWindow.s(24)) : 0) : ((popupWindow.verticalPosition > 50) ? popupWindow.s(24) : -popupWindow.s(24)))
                            duration: 250
                            easing.type: Easing.OutCubic
                        }
                    }
                }

                // Si llega otro mientras este apenas aparece, este movimiento reemplaza al de aparecer: por eso también
                // termina de mostrarlo. Sin eso, los avisos que llegaban juntos se quedaban casi transparentes.
                displaced: Transition {
                    NumberAnimation { property: "y"; duration: 250; easing.type: Easing.OutCubic }
                    NumberAnimation { property: "x"; to: 0; duration: 250; easing.type: Easing.OutCubic }
                    NumberAnimation { property: "opacity"; to: 1.0; duration: 250; easing.type: Easing.OutCubic }
                }

                removeDisplaced: Transition {
                    NumberAnimation { property: "y"; duration: 250; easing.type: Easing.OutCubic }
                    NumberAnimation { property: "x"; to: 0; duration: 250; easing.type: Easing.OutCubic }
                    NumberAnimation { property: "opacity"; to: 1.0; duration: 250; easing.type: Easing.OutCubic }
                }

                delegate: Item {
                    id: delegateWrapper
                    width: ListView.view.width

                    property bool isSuppressedByDnd: popupWindow.callado && model.urgency !== 2

                    implicitHeight: isSuppressedByDnd ? 0 : (typeLoader.item ? typeLoader.item.implicitHeight : popupWindow.s(70))
                    height: implicitHeight
                    visible: !isSuppressedByDnd

                    property int popupUid: model.uid || model.latestUid
                    property var realNotif: popupWindow.getNotif(popupUid) || (model.notif ? model.notif : null)
                    property bool isPopupContext: true
                    property var msgModel: model
                    property bool isExpanded: typeLoader.item && typeLoader.item.expanded ? true : false
                    property bool isHovered: typeLoader.item && typeLoader.item.isHovered ? true : false
                    property bool isDragging: typeLoader.item && typeLoader.item.isDragging ? true : false
                    readonly property bool contestando: !!typeLoader.item && typeLoader.item.contestando === true
                    readonly property bool conBorrador: !!typeLoader.item && typeLoader.item.conBorrador === true
                    onContestandoChanged: popupWindow.contestando += contestando ? 1 : -1
                    Component.onDestruction: if (contestando) popupWindow.contestando--

                    property var actionArray: {
                        try {
                            return model.actionsJson ? JSON.parse(model.actionsJson) : []
                        } catch (e) {
                            return []
                        }
                    }

                    property int effectiveTimeout: {
                        if (model.urgency === 2) return 0;
                        var n = delegateWrapper.realNotif;
                        var fallback = /battery-kind-/.test(String(model.image)) ? 10000 : 5000;
                        if (!n) return fallback;
                        var t = typeof n.expireTimeout === "number" ? n.expireTimeout : (typeof n.timeout === "number" ? n.timeout : -1);
                        if (t === 0) return 0;
                        if (t > 0) return t;
                        return fallback;
                    }

                    Connections {
                        target: delegateWrapper.realNotif || null
                        function onClosed() {
                            popupWindow.removeNotif(delegateWrapper.popupUid);
                        }
                    }

                    Timer {
                        id: dismissTimer
                        interval: delegateWrapper.effectiveTimeout > 0 ? delegateWrapper.effectiveTimeout : 5000
                        running: delegateWrapper.effectiveTimeout > 0 && !delegateWrapper.isHovered && !delegateWrapper.isExpanded && !delegateWrapper.isDragging && !delegateWrapper.contestando && !delegateWrapper.conBorrador
                        repeat: false
                        onTriggered: popupWindow.removeNotif(delegateWrapper.popupUid)
                    }

                    function removeThisNotif() {
                        popupWindow.removeNotif(delegateWrapper.popupUid);
                    }

                    Loader {
                        id: typeLoader
                        width: parent.width
                        source: {
                            let app = (model.appName || "").toLowerCase();
                            if (app === "weather" || /weather-kind-/.test(String(model.image))) return "types/Weather.qml";
                            if (/battery-kind-/.test(String(model.image))) return "types/Battery.qml";
                            if (app === "screenshot" || app === "screen recorder") return "types/Screenshot.qml";
                            return "types/Default.qml";
                        }
                        onLoaded: {
                            if (item) {
                                item.model = delegateWrapper.msgModel;
                                item.root = popupRoot;
                                item.delegateWrapper = delegateWrapper;
                            }
                        }
                    }
                }
            }
        }
    }

    Connections {
        target: NotificationManager
        function onPopupAdded(uid, notif) {
            popupWindow.storeNotif(uid, notif);
        }
    }
}

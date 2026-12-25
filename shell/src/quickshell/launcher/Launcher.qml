import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import QtQuick.Controls
import QtQuick.Shapes
import Quickshell
import Quickshell.Wayland
import Quickshell.Hyprland
import Quickshell.Io
import "../"
import "../reusables"
import "../WindowRegistry.js" as WindowRegistry
import "Calculadora.js" as Calculadora
import "Buscar.js" as Buscar
import "Cerrar.js" as CerrarJs
import "Recordatorios.js" as RecordatoriosJs
import "./SearchProviders.js" as SearchProviders
import "Cuentas.js" as CuentasJs
import "Ajustes.js" as AjustesJs
import "../guide/Busqueda.js" as Busqueda

PanelWindow {
    id: launcherWindow

    screen: LauncherController.screen

    WlrLayershell.namespace: "qs-applauncher"
    WlrLayershell.layer: WlrLayer.Overlay
    focusable: launcherWindow.isVisible
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"

    mask: Region { item: topBarHole; intersection: Intersection.Xor }

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    function s(val) {
        return (typeof Scaler !== "undefined" && Scaler.s) ? Scaler.s(val) : val;
    }

    function closeLauncher() {
        LauncherController.hide();
    }

    property bool isVisible: LauncherController.isVisible
    property int configRevision: 0
    property bool appsLoaded: false
    property real introItems: 0.0
    property int currentTabIndex: 0

    property string tabAppsTitle: (typeof I18n !== "undefined") ? I18n.t("applauncher.tab_applications", "Applications") : "Applications"
    property string tabFilesTitle: (typeof I18n !== "undefined") ? I18n.t("applauncher.tab_files", "Files") : "Files"
    property string tabEmojisTitle: (typeof I18n !== "undefined") ? I18n.t("applauncher.tab_emojis", "Emojis") : "Emojis"

    function saveLastTab() {
        if (lastTabWatcher.path !== "") {
            lastTabWatcher.setText(currentTabIndex + "\n");
        }
    }

    onCurrentTabIndexChanged: {
        saveLastTab();
        if (tabSwitch.currentIndex !== currentTabIndex) {
            tabSwitch.currentIndex = currentTabIndex;
        }
        if (currentTabIndex === 0) {
            executeFilter(searchInput.text);
        } else if (currentTabIndex === 1) {
            executeFileSearch(searchInput.text);
        } else {
            executeEmojiFilter(searchInput.text);
        }
        launcherWindow.grabInputFocus();
    }

    FileView {
        id: lastTabWatcher
        printErrors: false // Vortex: archivo opcional, que falte no es un error
        path: (typeof Caching !== "undefined" && typeof Caching.getCacheDir === "function") ? (Caching.getCacheDir("launcher") + "/last_tab.txt") : ""
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            try {
                let val = text().trim();
                if (val !== "") {
                    let idx = parseInt(val);
                    if (!isNaN(idx) && (idx >= 0 && idx <= 2)) {
                        launcherWindow.currentTabIndex = idx;
                        tabSwitch.currentIndex = idx;
                    }
                }
            } catch(e) {}
        }
    }

    function getItemProgress(idx) {
        if (introItems >= 1.0) return 1.0;
        if (introItems <= 0.0) return 0.0;
        let start = Math.min(idx, 10) * 0.04;
        let p = Math.min(1.0, Math.max(0.0, (introItems - start) / 0.42));
        if (p <= 0.0) return 0.0;
        if (p >= 1.0) return 1.0;
        let c1 = 0.85;
        let c3 = c1 + 1;
        return 1 + c3 * Math.pow(p - 1, 3) + c1 * Math.pow(p - 1, 2);
    }

    function getItemOpacity(idx) {
        if (introItems >= 1.0) return 1.0;
        if (introItems <= 0.0) return 0.0;
        let start = Math.min(idx, 10) * 0.04;
        let p = Math.min(1.0, Math.max(0.0, (introItems - start) / 0.28));
        return p;
    }

    function restartItemsIntro() {
        introItems = 0.0;
        itemsIntroSequence.restart();
    }

    SequentialAnimation {
        id: itemsIntroSequence
        running: false
        PauseAnimation { duration: 60 }
        NumberAnimation {
            target: launcherWindow
            property: "introItems"
            from: 0.0
            to: 1.0
            duration: 520
            easing.type: Easing.Linear
        }
    }

    Component.onCompleted: {
        if (smartRanking) {
            rankFetcher.running = true;
        }
        loadApps();
        appsLoaded = true;
        if (currentTabIndex === 0) {
            executeFilter("");
        } else if (currentTabIndex === 1) {
            executeFileSearch("");
        } else {
            executeEmojiFilter("");
        }
    }

    Connections {
        target: (typeof Config !== "undefined") ? Config : null
        function onSettingsLoaded() {
            // Un ajuste prendido desde aquí no cierra el lanzador (si mueve la barra o a él mismo, sí: ver abajo)
            if (!launcherWindow.cambioAqui) LauncherController.hide();
            launcherWindow.configRevision++;
        }
    }

    Connections {
        target: (typeof I18n !== "undefined") ? I18n : null
        function onLanguageChanged() {
            launcherWindow.tabAppsTitle = (typeof I18n !== "undefined") ? I18n.t("applauncher.tab_applications", "Applications") : "Applications";
            launcherWindow.tabFilesTitle = (typeof I18n !== "undefined") ? I18n.t("applauncher.tab_files", "Files") : "Files";
            launcherWindow.tabEmojisTitle = (typeof I18n !== "undefined") ? I18n.t("applauncher.tab_emojis", "Emojis") : "Emojis";
            if (launcherWindow.isVisible) {
                launcherWindow.loadApps();
                if (launcherWindow.currentTabIndex === 0) {
                    launcherWindow.executeFilter(searchInput.text);
                } else if (launcherWindow.currentTabIndex === 1) {
                    launcherWindow.executeFileSearch(searchInput.text);
                } else {
                    launcherWindow.executeEmojiFilter(searchInput.text);
                }
            } else {
                launcherWindow.appsLoaded = false;
            }
        }
    }

    Connections {
        target: (typeof DesktopEntries !== "undefined") ? DesktopEntries : null
        function onApplicationsChanged() {
            if (launcherWindow.isVisible) {
                launcherWindow.loadApps();
                if (launcherWindow.currentTabIndex === 0) {
                    launcherWindow.executeFilter(searchInput.text);
                }
            } else {
                launcherWindow.appsLoaded = false;
            }
        }
    }

    Connections {
        target: (typeof DesktopEntries !== "undefined" && DesktopEntries.applications) ? DesktopEntries.applications : null
        function onValuesChanged() {
            if (launcherWindow.isVisible) {
                launcherWindow.loadApps();
                if (launcherWindow.currentTabIndex === 0) {
                    launcherWindow.executeFilter(searchInput.text);
                }
            } else {
                launcherWindow.appsLoaded = false;
            }
        }
    }

    property var defaultLauncherSettings: ({
        "position": "top",
        "width": 600,
        "itemCount": 6,
        "terminalCommand": "kitty -e",
        "smartRanking": true,
        "searchProvider": "google"
    })

    property var rawLauncherSettings: {
        let dummy = configRevision;
        if (typeof Config !== "undefined" && Config.rawSettings && Config.rawSettings.launcher) {
            return Config.rawSettings.launcher;
        }
        if (typeof Config !== "undefined" && typeof Config.getSetting === "function") {
            return Config.getSetting("launcher", defaultLauncherSettings);
        }
        return defaultLauncherSettings;
    }

    property string launcherPosition: (rawLauncherSettings && rawLauncherSettings.position !== undefined) ? rawLauncherSettings.position : "top"
    property real customWidth: (rawLauncherSettings && rawLauncherSettings.width !== undefined && !isNaN(rawLauncherSettings.width) && rawLauncherSettings.width > 0) ? rawLauncherSettings.width : 600
    property int customItemCount: (rawLauncherSettings && rawLauncherSettings.itemCount !== undefined && !isNaN(rawLauncherSettings.itemCount) && rawLauncherSettings.itemCount > 0) ? rawLauncherSettings.itemCount : 6
    property string terminalCommand: (rawLauncherSettings && rawLauncherSettings.terminalCommand !== undefined) ? rawLauncherSettings.terminalCommand : "kitty -e"
    property string searchProvider: (rawLauncherSettings && rawLauncherSettings.searchProvider !== undefined) ? rawLauncherSettings.searchProvider : SearchProviders.DEFAULT_ID
    property bool smartRanking: (rawLauncherSettings && rawLauncherSettings.smartRanking !== undefined) ? rawLauncherSettings.smartRanking : true

    onSmartRankingChanged: {
        if (launcherWindow.isVisible) {
            loadApps();
            if (launcherWindow.currentTabIndex === 0) {
                executeFilter(searchInput.text);
            }
        } else {
            launcherWindow.appsLoaded = false;
        }
    }

    property var rawBarSettings: {
        let dummy = configRevision;
        return (typeof Config !== "undefined" && Config.rawSettings && Config.rawSettings.bar) ? Config.rawSettings.bar : ({});
    }

    property string barStyle: {
        let dummy = configRevision;
        if (typeof Config === "undefined" || !Config.rawSettings || !Config.rawSettings.bar) return "modular";
        let s = Config.rawSettings.bar.style;
        if (typeof s === "string") return s;
        if (s && typeof s === "object") {
            if (s.fill || s.mode === "fill") return "fill";
            if (s.solid || s.mode === "solid") return "solid";
        }
        return "modular";
    }

    property string barPosition: {
        let dummy = configRevision;
        if (typeof Config === "undefined" || !Config.rawSettings || !Config.rawSettings.bar) return "top";
        return Config.rawSettings.bar.position || "top";
    }

    property bool barAutohide: (rawBarSettings && rawBarSettings.autohide !== undefined) ? Boolean(rawBarSettings.autohide) : false

    readonly property bool isOsdFullscreen: (typeof OsdController !== "undefined") ? Boolean(OsdController.isFullscreen) : false

    readonly property bool isToplevelFullscreen: {
        try {
            if (typeof ToplevelManager !== "undefined" && ToplevelManager.activeToplevel && ToplevelManager.activeToplevel.fullscreen) {
                let atl = ToplevelManager.activeToplevel;
                if (atl.screens && atl.screens.length > 0) {
                    return atl.screens.indexOf(launcherWindow.screen) !== -1;
                }
                return true;
            }
        } catch (e) {}
        return false;
    }

    readonly property bool isHyprlandFullscreen: {
        try {
            if (typeof Hyprland !== "undefined" && Hyprland.focusedWorkspace) {
                return Boolean(Hyprland.focusedWorkspace.hasFullscreen || (Hyprland.activeToplevel && Hyprland.activeToplevel.fullscreen));
            }
        } catch (e) {}
        return false;
    }

    // Vortex: sin isHyprlandFullscreen, que también es true con una ventana maximizada
    // (Super+D) mientras la barra sigue visible.
    readonly property bool isFullscreenActive: isOsdFullscreen || isToplevelFullscreen

    readonly property bool isBarEffectivelyHidden: barAutohide || isFullscreenActive

    property real barHeight: {
        let dummy = configRevision;
        let v = (typeof Config !== "undefined" && Config.rawSettings && Config.rawSettings.bar && Config.rawSettings.bar.height !== undefined) ? Number(Config.rawSettings.bar.height) : 40;
        if (isNaN(v)) v = 40;
        return Math.round(s(Math.max(28, Math.min(48, v))));
    }

    property real barInset: barHeight + (barStyle === "solid" && !barAutohide ? Math.round(s(4)) : 0)

    property bool isBarAttachable: barStyle === "solid" || barStyle === "fill"
    property bool barMatchesLauncher: isBarAttachable && (attachEdge === barPosition) && !isBarEffectivelyHidden

    property string attachEdge: launcherPosition
    property bool isSideAttached: attachEdge === "left" || attachEdge === "right"
    property bool isCentered: attachEdge === "center"

    onAttachEdgeChanged: {
        LauncherController.hide();
    }

    onBarStyleChanged: {
        LauncherController.hide();
    }

    onBarPositionChanged: {
        LauncherController.hide();
    }

    property real cornerRadius: ThemeBackend.borderRadius <= 16 ? ThemeBackend.borderRadius * 2 : Math.min(32, 32 - 16 * Math.exp(-(ThemeBackend.borderRadius - 16) / 12))
    property real outerCornerRadius: cornerRadius

    // Vortex 4.0: con el diseño nuevo (islas) y centrado, el lanzador es un buscador grande: búsqueda de
    // 52 px con letra de 16, renglones de 52 con íconos de 38 y un borde fino para que se vea sobre lo negro.
    readonly property bool grande: ThemeBackend.barIslas && isCentered
    readonly property real altoBusqueda: s(grande ? 52 : 36)
    readonly property real altoFila: s(grande ? 52 : 44)

    property real baseLauncherWidth: s(customWidth)
    property real collapsedCenterHeight: s(110)

    // Se escribió algo y no hay con qué coincida: se dice, en vez de dejar el panel cortado.
    // Los emojis ya tienen su propio aviso.
    readonly property bool nadaEncontrado: searchInput.text.trim() !== ""
        && currentTabIndex !== 2 && appModel.count === 0
        && !(currentTabIndex === 1 && (fileDebounceTimer.running || fileSearchProcess.running))

    property real targetLauncherHeight: {
        let headerH = altoBusqueda + s(28) + s(8) + s(28);
        if (nadaEncontrado) return headerH + s(8) + altoFila;
        if (currentTabIndex === 2) {
            let totalRows = Math.ceil(emojiModel.count / 5);
            if (totalRows <= 0) {
                return headerH;
            }
            return headerH + s(8) + (Math.min(totalRows, customItemCount) * s(60));
        }
        let count = Math.min(appModel.count, customItemCount);
        if (count <= 0) {
            return headerH;
        }
        return headerH + s(8) + (count * (altoFila + s(4)));
    }

    property real animatedLauncherHeight: targetLauncherHeight
    Behavior on animatedLauncherHeight {
        NumberAnimation {
            duration: 250
            easing.type: Easing.OutCubic
        }
    }

    visible: launcherReveal.active

    property var allApps: []
    property var usageRanks: ({ "focus": {}, "launch": {}, "context": {} })
    property bool isKeyboardNav: false
    property string pendingQuery: ""

    function grabInputFocus() {
        searchInput.forceActiveFocus();
        if (typeof searchInput.forceInputFocus === "function") {
            searchInput.forceInputFocus();
        }
    }

    Process {
        id: rankFetcher
        running: false
        command: ["serpantinum-core", "launcher", "rank"]

        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    if (this.text && this.text.trim().length > 0) {
                        launcherWindow.usageRanks = JSON.parse(this.text);
                        if (!launcherWindow.isVisible || appModel.count === 0) {
                            launcherWindow.loadApps();
                            launcherWindow.appsLoaded = true;
                            if (launcherWindow.currentTabIndex === 0) {
                                launcherWindow.executeFilter(searchInput.text);
                            }
                        }
                    }
                } catch(e) {}
            }
        }
    }

    // Vortex 1.9: tipos de cambio para «100 usd a mxn» (Calculadora.js). Se piden la primera vez que
    // hacen falta (divisas.sh los guarda 12 h) y, si no hay internet, no se reintenta antes de 10 min.
    property var tasas: ({})
    property double tasasPedidas: 0

    function pedirTasas() {
        let espera = Object.keys(tasas).length > 0 ? 43200000 : 600000;
        if (divisasProc.running || Date.now() - tasasPedidas < espera) return;
        tasasPedidas = Date.now();
        divisasProc.running = true;
    }

    Process {
        id: divisasProc
        running: false
        command: ["bash", Caching.qsDir + "/launcher/divisas.sh"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    let t = JSON.parse(this.text);
                    if (t && typeof t === "object") launcherWindow.tasas = t;
                } catch (e) {}
                if (launcherWindow.currentTabIndex === 0) launcherWindow.executeFilter(searchInput.text);
            }
        }
    }


    Process {
        id: fileSearchProcess
        running: false
        command: []
        property string pedida: ""
        property string enCurso: ""

        onExited: {
            if (enCurso !== pedida && launcherWindow.isVisible) Qt.callLater(launcherWindow.runFileSearch);
        }

        stdout: StdioCollector {
            onStreamFinished: {
                if (fileSearchProcess.enCurso !== fileSearchProcess.pedida) return;
                try {
                    if (this.text && this.text.trim().length > 0) {
                        let parsed = JSON.parse(this.text);
                        let items = [];
                        for (let i = 0; i < parsed.length; i++) {
                            let p = parsed[i];
                            items.push({
                                name: p.name,
                                description: p.path,
                                desktop_id: "",
                                icon: "",
                                fontIcon: launcherWindow.getFileFontIcon(p.name, p.isDir),
                                score: 0,
                                isCommand: false,
                                command: "",
                                isCalc: false,
                                isSearch: false,
                                searchUrl: "",
                                calcResult: "",
                                isWidget: false,
                                widgetTarget: "",
                                isFile: true,
                                filePath: p.path,
                                isDir: p.isDir
                            });
                        }
                        if (launcherWindow.currentTabIndex === 1) {
                            launcherWindow.applyModelItems(items);
                        }
                    } else if (launcherWindow.currentTabIndex === 1) {
                        launcherWindow.applyModelItems([]);
                    }
                } catch(e) {}
                if (launcherWindow.enterPendiente && launcherWindow.currentTabIndex === 1) {
                    launcherWindow.enterPendiente = false;
                    launcherWindow.activateIndex(appList.currentIndex);
                }
            }
        }
    }

    function getFileFontIcon(name, isDir) {
        if (isDir) return "󰉋";
        let ext = name.split(".").pop().toLowerCase();
        if (["png", "jpg", "jpeg", "webp", "gif", "svg"].indexOf(ext) !== -1) return "󰋩";
        if (["mp4", "mkv", "webm", "avi", "mov"].indexOf(ext) !== -1) return "󰕧";
        if (["mp3", "wav", "flac", "ogg", "m4a"].indexOf(ext) !== -1) return "󰎆";
        if (["zip", "tar", "gz", "xz", "7z", "rar", "bz2"].indexOf(ext) !== -1) return "󰛫";
        if (["pdf"].indexOf(ext) !== -1) return "󰈦";
        if (["js", "ts", "qml", "py", "sh", "rs", "c", "cpp", "h", "json", "html", "css", "nix"].indexOf(ext) !== -1) return "󰅩";
        if (["txt", "md", "doc", "docx", "odt"].indexOf(ext) !== -1) return "󰈙";
        return "󰈔";
    }

    Timer {
        id: focusTimer
        interval: 30
        repeat: false
        onTriggered: {
            launcherWindow.grabInputFocus();
        }
    }

    Timer {
        id: focusRetryTimer
        interval: 120
        repeat: false
        onTriggered: {
            launcherWindow.grabInputFocus();
        }
    }

    Timer {
        id: focusFinalTimer
        interval: 250
        repeat: false
        onTriggered: {
            launcherWindow.grabInputFocus();
        }
    }

    Timer {
        id: keyboardNavTimer
        interval: 500
        repeat: false
        onTriggered: {
            launcherWindow.isKeyboardNav = false;
        }
    }

    Timer {
        id: filterDebounceTimer
        interval: 80
        repeat: false
        onTriggered: {
            executeFilter(launcherWindow.pendingQuery);
        }
    }

    Timer {
        id: fileDebounceTimer
        interval: 80
        repeat: false
        onTriggered: {
            executeFileSearch(launcherWindow.pendingQuery);
        }
    }

    Timer {
        id: emojiDebounceTimer
        interval: 60
        repeat: false
        onTriggered: {
            executeEmojiFilter(launcherWindow.pendingQuery);
        }
    }

    onIsVisibleChanged: {
        if (isVisible) {
            tabSwitch.currentIndex = launcherWindow.currentTabIndex;
            restartItemsIntro();
            if (!launcherWindow.appsLoaded) {
                launcherWindow.loadApps();
                launcherWindow.appsLoaded = true;
            }
            if (searchInput.text !== "") {
                searchInput.clear();
                filterDebounceTimer.stop();
                fileDebounceTimer.stop();
                emojiDebounceTimer.stop();
            } else {
                filterDebounceTimer.stop();
                fileDebounceTimer.stop();
                emojiDebounceTimer.stop();
            }
            if (launcherWindow.currentTabIndex === 0) {
                executeFilter("");
            } else if (launcherWindow.currentTabIndex === 1) {
                executeFileSearch("");
            } else {
                executeEmojiFilter("");
            }
            if (launcherWindow.smartRanking && !rankFetcher.running) {
                rankFetcher.running = true;
            }
            launcherWindow.grabInputFocus();
            focusTimer.restart();
            focusRetryTimer.restart();
            focusFinalTimer.restart();
        } else {
            itemsIntroSequence.stop();
            introItems = 0.0;
            launcherWindow.appsLoaded = false;
            appList.resetScroll();
            emojiGrid.resetScroll();
            filterDebounceTimer.stop();
            fileDebounceTimer.stop();
            emojiDebounceTimer.stop();
            launcherWindow.enterPendiente = false;
            launcherWindow.modoCerrar = false;
            launcherWindow.ventanas = null;
            launcherWindow.ajustes = null;
            launcherWindow.cambioAqui = false;
            focusTimer.stop();
            focusRetryTimer.stop();
            focusFinalTimer.stop();
            keyboardNavTimer.stop();
            if (fileSearchProcess.running) {
                fileSearchProcess.running = false;
            }
            if (launcherWindow.smartRanking) {
                loadApps();
                executeFilter("");
            }
        }
    }

    function normalizeDecimalCommas(expr) {
        // «1,000+5» es mil cinco (así se escribe en México y así lo lee Calculadora.js), no 6
        if (!/pow/i.test(expr)) expr = expr.replace(/(^|[^\d.,])([1-9]\d{0,2}(?:,\d{3})+)(?![\d,])/g,
            function(todo, antes, numero) { return antes + numero.replace(/,/g, ""); });
        let out = "";
        let parens = [];
        for (let i = 0; i < expr.length; i++) {
            let ch = expr[i];
            if (ch === "(") {
                parens.push({ isPow: /pow\s*$/i.test(expr.substring(0, i)), commas: 0 });
            } else if (ch === ")") {
                parens.pop();
            } else if (ch === ",") {
                let top = parens.length > 0 ? parens[parens.length - 1] : null;
                if (top && top.isPow) {
                    if (++top.commas > 1) return null;
                    out += ch;
                    continue;
                }
                if (/\d/.test(expr[i - 1] || "") && /\d/.test(expr[i + 1] || "")) {
                    out += ".";
                    continue;
                }
                return null;
            }
            out += ch;
        }
        return out;
    }

    function evaluateMath(expr) {
        if (!expr) return null;
        let trimmed = expr.trim();
        if (trimmed.length === 0 || trimmed.startsWith(">")) return null;

        let normalized = normalizeDecimalCommas(trimmed);
        if (normalized === null) return null;

        let parsed = normalized
            .replace(/×/g, "*")
            .replace(/÷/g, "/")
            .replace(/\bpi\b/gi, "Math.PI")
            .replace(/\be\b/gi, "Math.E")
            .replace(/\bsqrt\b/gi, "Math.sqrt")
            .replace(/\bsin\b/gi, "Math.sin")
            .replace(/\bcos\b/gi, "Math.cos")
            .replace(/\btan\b/gi, "Math.tan")
            .replace(/\babs\b/gi, "Math.abs")
            .replace(/\blog\b/gi, "Math.log")
            .replace(/\bpow\b/gi, "Math.pow")
            .replace(/\^/g, "**");

        let testStr = parsed.replace(/Math\.(PI|E|sqrt|sin|cos|tan|abs|log|pow)/g, "");
        if (!/^[\d\s\+\-\*\/\%\(\)\.\,]+$/.test(testStr)) {
            return null;
        }

        if (!/[\+\-\*\/\%\^]/.test(trimmed) && !/\b(sqrt|sin|cos|tan|abs|log|pow|pi|e)\b/i.test(trimmed)) {
            return null;
        }

        try {
            let res = Function('"use strict"; return (' + parsed + ')')();
            if (typeof res === "number" && !isNaN(res) && isFinite(res)) {
                return Number(Math.round(res * 1e12) / 1e12).toString();
            }
        } catch (e) {
            return null;
        }
        return null;
    }

    // «cerrar firefox» (Cerrar.js): las ventanas abiertas se le piden a Hyprland al escribir el verbo,
    // no antes, y se olvidan al cerrar el lanzador. null = todavía no contesta.
    property bool modoCerrar: false
    property var ventanas: null

    Process {
        id: ventanasProc
        command: ["hyprctl", "clients", "-j"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    let v = JSON.parse(this.text);
                    if (Array.isArray(v)) launcherWindow.ventanas = v;
                } catch (e) {}
                if (launcherWindow.modoCerrar && launcherWindow.currentTabIndex === 0) launcherWindow.executeFilter(searchInput.text);
            }
        }
    }

    // Los Ajustes, desde aquí (Ajustes.js): la lista se lee con la primera búsqueda y se suelta al cerrar.
    property var ajustes: null
    property bool cambioAqui: false

    FileView {
        id: ajustesFile
        path: ""
        blockLoading: true
        printErrors: false
    }

    Connections {
        target: I18n
        function onLanguageChanged() { launcherWindow.ajustes = null; }
    }

    function filasAjustes(escrito) {
        if (Busqueda.normalizar(escrito).length < 3) return [];
        if (ajustes === null) {
            let lista = [];
            ajustesFile.path = Qt.resolvedUrl("ajustes.json").toString().replace(/^file:\/\//, "");
            try { lista = JSON.parse(ajustesFile.text()); } catch (e) { console.warn("lanzador: no se pudo leer ajustes.json:", e); }
            ajustesFile.path = "";
            ajustes = AjustesJs.preparar(lista, clave => I18n.t(clave), Busqueda.normalizar);
        }
        return AjustesJs.buscar(ajustes, escrito, Busqueda, 5).map((h, i) => filaDeAjuste(h.fila, AjustesJs.puntaje(h.lugar, i)));
    }

    function filaDeAjuste(f, puntos) {
        let on = f.ajuste.c === "@luz" ? Gamma.isAnyEnabled() : AjustesJs.encendido(f.ajuste, Config.rawSettings);
        return {
            name: f.nombre,
            description: f.lugar + (f.seccion !== "" ? " › " + f.seccion : "") + (f.desc !== "" ? " · " + f.desc : ""),
            desktop_id: "", icon: "", fontIcon: f.ajuste.i || "󰒓", score: puntos, isCommand: false, command: "",
            isCalc: true, isSearch: false, searchUrl: "",
            calcResult: "\u0001ajuste\t" + JSON.stringify({
                en: f.ajuste.tab + ":" + f.ajuste.sub + ":" + AjustesJs.identificador(f.ajuste, f.nombre), c: f.ajuste.c || "", inv: f.ajuste.inv === true, on: on }),
            isWidget: false, widgetTarget: "", isFile: false, filePath: "", isDir: false
        };
    }

    // Los de prender y apagar cambian aquí mismo, sin cerrar el lanzador; los demás (o con «abrir») llevan
    // a su lugar en Ajustes.
    function activarAjuste(indice, abrir) {
        let fila = appModel.get(indice);
        let a = JSON.parse(fila.calcResult.slice(8));
        if (a.on !== null && !abrir) {
            a.on = !a.on;
            cambioAqui = true;
            if (a.c === "@luz") Gamma.setAll(a.on);
            else Config.setSetting(a.c, AjustesJs.valorPara(a, a.on));
            appModel.setProperty(indice, "calcResult", "\u0001ajuste\t" + JSON.stringify(a));
            return;
        }
        Quickshell.execDetached(["bash", Caching.serpantinumDir + "/scripts/qs_manager.sh", "open", "settings", a.en]);
        closeLauncher();
    }

    // Ctrl+Enter: el ajuste elegido, en su página
    function abrirAjuste() {
        ponerAlDia();
        let fila = currentTabIndex === 0 && appList.currentIndex >= 0 ? appModel.get(appList.currentIndex) : null;
        if (fila && fila.isCalc && fila.calcResult.startsWith("\u0001ajuste\t")) activarAjuste(appList.currentIndex, true);
        else aceptar();
    }

    function datosDeApp(clase) {
        let id = AppMatcher.resolve(clase);
        let e = id !== "" ? AppMatcher.entry(id) : null;
        if (!e) return null;
        return { id: id, nombre: e.name, icono: e.icon || "", categorias: e.categories,
                 extra: [e.genericName || ""].concat(e.keywords || []).join(" ") };
    }

    function filasParaCerrar(nombre) {
        let grupos = CerrarJs.coinciden(nombre, CerrarJs.agrupar(ventanas, datosDeApp), Buscar.indice, Buscar.escalon);
        return grupos.map(function (g, i) {
            let titulos = CerrarJs.titulos(g);
            let desc = (g.ventanas === 1 ? I18n.t("applauncher.close_one", "Quits it completely · {titulos}")
                                         : I18n.t("applauncher.close_many", "Quits it completely, with its {n} windows: {titulos}"))
                .replace("{n}", g.ventanas).replace("{titulos}", () => titulos);
            if (titulos === "") desc = desc.replace(/\s*[·:：.]\s*$/, "");
            return {
                name: I18n.t("applauncher.close_app", "Close {app}").replace("{app}", () => g.nombre),
                description: desc,
                desktop_id: "", icon: g.icono, fontIcon: g.icono ? "" : "󰅙", score: 9500000 - i, isCommand: false,
                command: "", isCalc: true, isSearch: false, searchUrl: "",
                calcResult: "\u0001cerrar\t" + JSON.stringify(CerrarJs.orden(g)),
                isWidget: false, widgetTarget: "", isFile: false, filePath: "", isDir: false
            };
        });
    }

    function loadApps() {
        let arr = [];

        if (typeof DesktopEntries !== "undefined" && DesktopEntries.applications && DesktopEntries.applications.values) {
            let entries = DesktopEntries.applications.values;
            for (let i = 0; i < entries.length; i++) {
                let e = entries[i];
                if (e.noDisplay) continue;

                let score = 0;
                if (launcherWindow.smartRanking) {
                    let wmclassLower = (e.startupClass || "").toLowerCase();
                    let idLower = e.id.toLowerCase();
                    let baseName = idLower.endsWith(".desktop") ? idLower.slice(0, -8) : idLower;
                    let appNameLower = (e.name || "").toLowerCase();

                    let f_score = usageRanks.focus[wmclassLower] || 0;
                    if (f_score === 0) f_score = usageRanks.focus[baseName] || 0;
                    if (f_score === 0) f_score = usageRanks.focus[appNameLower] || 0;

                    let l_score = usageRanks.launch[e.name] || 0;

                    let c_score = (usageRanks.context && usageRanks.context[wmclassLower]) || 0;
                    if (c_score === 0) c_score = (usageRanks.context && usageRanks.context[baseName]) || 0;
                    if (c_score === 0) c_score = (usageRanks.context && usageRanks.context[appNameLower]) || 0;

                    score = f_score + l_score + (0.5 * c_score);
                }

                arr.push({
                    name: e.name,
                    description: e.comment || "",
                    busqueda: Buscar.indice({
                        nombre: e.name, descripcion: e.comment, id: e.id, categorias: e.categories,
                        extra: [e.genericName || ""].concat(e.keywords || []).join(" ")
                    }),
                    desktop_id: e.id,
                    icon: e.icon || "",
                    fontIcon: "",
                    score: score,
                    isCommand: false,
                    command: "",
                    isCalc: false,
                    isSearch: false,
                    searchUrl: "",
                    calcResult: "",
                    isWidget: false,
                    widgetTarget: "",
                    isFile: false,
                    filePath: "",
                    isDir: false
                });
            }
        }

        let widgetList = (typeof WindowRegistry !== "undefined" && WindowRegistry.getWidgetLauncherEntries)
            ? WindowRegistry.getWidgetLauncherEntries(typeof I18n !== "undefined" ? I18n : null)
            : [];

        for (let j = 0; j < widgetList.length; j++) {
            let w = widgetList[j];
            let wScore = 0;
            if (launcherWindow.smartRanking) {
                wScore = (usageRanks.launch && (usageRanks.launch[w.id] || usageRanks.launch[w.name] || usageRanks.launch["qs-widget-" + w.id])) || 0;
            }
            arr.push({
                name: w.name,
                description: w.description || "",
                busqueda: Buscar.indice({ nombre: w.name, descripcion: w.description, id: w.busca || w.id }),
                desktop_id: "qs-widget-" + w.id,
                icon: w.icon || "",
                fontIcon: w.fontIcon || "",
                score: wScore,
                isCommand: false,
                command: "",
                isCalc: false,
                isSearch: false,
                searchUrl: "",
                calcResult: "",
                isWidget: true,
                widgetTarget: w.id,
                isFile: false,
                filePath: "",
                isDir: false
            });
        }

        arr.sort(function(a, b) {
            if (launcherWindow.smartRanking && a.score !== b.score) {
                return b.score - a.score;
            }
            return a.name.localeCompare(b.name);
        });

        let unique = {};
        let finalArr = [];
        for (let i = 0; i < arr.length; i++) {
            if (!unique[arr[i].name]) {
                unique[arr[i].name] = true;
                finalArr.push(arr[i]);
            }
        }

        launcherWindow.allApps = finalArr;
    }

    ListModel {
        id: appModel
    }

    ListModel {
        id: emojiModel
    }

    function filterApps(query) {
        launcherWindow.enterPendiente = false;
        launcherWindow.pendingQuery = query;
        filterDebounceTimer.restart();
    }

    function filterFiles(query) {
        launcherWindow.enterPendiente = false;
        launcherWindow.pendingQuery = query;
        fileDebounceTimer.restart();
    }

    function filterEmojis(query) {
        launcherWindow.pendingQuery = query;
        emojiDebounceTimer.restart();
    }

    // La lista se rehace un momento después de la última letra (y la de archivos, cuando contesta el
    // proceso): Enter y las flechas no pueden actuar sobre la de antes.
    property bool enterPendiente: false

    function ponerAlDia() {
        if (filterDebounceTimer.running) {
            filterDebounceTimer.stop();
            executeFilter(pendingQuery);
        }
        if (emojiDebounceTimer.running) {
            emojiDebounceTimer.stop();
            executeEmojiFilter(pendingQuery);
        }
    }

    function aceptar() {
        ponerAlDia();
        if (currentTabIndex === 2) {
            activateEmoji(emojiGrid.currentIndex);
            return;
        }
        if (currentTabIndex === 1 && (fileDebounceTimer.running || fileSearchProcess.running)) {
            enterPendiente = true;
            if (fileDebounceTimer.running) {
                fileDebounceTimer.stop();
                executeFileSearch(pendingQuery);
            }
            return;
        }
        activateIndex(appList.currentIndex);
    }

    property var emojiSearch: null

    function ensureEmojiSearch() {
        if (!emojiSearch) {
            let component = Qt.createComponent(Qt.resolvedUrl("EmojiSearch.qml"));
            if (component.status === Component.Ready) {
                emojiSearch = component.createObject(launcherWindow);
            } else {
                console.warn("Failed to load emoji search:", component.errorString());
            }
        }
        return emojiSearch;
    }

    function executeEmojiFilter(query) {
        launcherWindow.isKeyboardNav = false;
        if (keyboardNavTimer.running) keyboardNavTimer.stop();

        let search = ensureEmojiSearch();
        let escrito = query ? query.trim() : "";
        let results = search ? search.search(escrito, 150) : [];
        let ingles = Buscar.emojiEnIngles(escrito);
        if (search && ingles !== "") {
            let ya = {};
            for (let i = 0; i < results.length; i++) ya[results[i].emoji] = true;
            let mas = search.search(ingles, 150).filter(e => !ya[e.emoji]);
            results = mas.concat(results).slice(0, 150);
        }
        applyEmojiModelItems(results);
    }

    function applyEmojiModelItems(filtered) {
        let minCount = Math.min(emojiModel.count, filtered.length);
        for (let i = 0; i < minCount; i++) {
            let cur = emojiModel.get(i);
            let target = filtered[i];
            if (cur.emoji !== target.emoji || cur.name !== target.name || cur.category !== target.category) {
                emojiModel.set(i, {
                    emoji: target.emoji,
                    name: target.name,
                    category: target.category,
                    keywordsText: target.keywords ? target.keywords.join(", ") : ""
                });
            }
        }

        if (emojiModel.count > filtered.length) {
            for (let i = emojiModel.count - 1; i >= filtered.length; i--) {
                emojiModel.remove(i);
            }
        } else if (emojiModel.count < filtered.length) {
            for (let i = emojiModel.count; i < filtered.length; i++) {
                let target = filtered[i];
                emojiModel.append({
                    emoji: target.emoji,
                    name: target.name,
                    category: target.category,
                    keywordsText: target.keywords ? target.keywords.join(", ") : ""
                });
            }
        }

        emojiGrid.resetScroll();
        if (emojiModel.count > 0) {
            emojiGrid.currentIndex = 0;
        } else {
            emojiGrid.currentIndex = -1;
        }
    }

    function executeFileSearch(query) {
        launcherWindow.isKeyboardNav = false;
        if (keyboardNavTimer.running) keyboardNavTimer.stop();
        fileSearchProcess.pedida = query ? query.trim() : "";
        runFileSearch();
    }

    // Una búsqueda a la vez: si al terminar ya se escribió otra cosa, se corre la nueva
    function runFileSearch() {
        if (fileSearchProcess.running) return;
        fileSearchProcess.enCurso = fileSearchProcess.pedida;
        fileSearchProcess.command = ["serpantinum-core", "launcher", "files", fileSearchProcess.enCurso];
        fileSearchProcess.running = true;
    }

    function applyModelItems(filtered) {
        let minCount = Math.min(appModel.count, filtered.length);
        for (let i = 0; i < minCount; i++) {
            let cur = appModel.get(i);
            let target = filtered[i];
            if (cur.name !== target.name
                || cur.desktop_id !== target.desktop_id
                || cur.description !== target.description
                || cur.icon !== target.icon
                || cur.fontIcon !== target.fontIcon
                || cur.score !== target.score
                || cur.command !== target.command
                || cur.calcResult !== target.calcResult
                || cur.isCommand !== target.isCommand
                || cur.isCalc !== target.isCalc
                || cur.isSearch !== target.isSearch
                || cur.searchUrl !== target.searchUrl
                || cur.isWidget !== target.isWidget
                || cur.widgetTarget !== target.widgetTarget
                || cur.isFile !== target.isFile
                || cur.filePath !== target.filePath
                || cur.isDir !== target.isDir) {
                appModel.set(i, target);
            }
        }

        if (appModel.count > filtered.length) {
            for (let i = appModel.count - 1; i >= filtered.length; i--) {
                appModel.remove(i);
            }
        } else if (appModel.count < filtered.length) {
            for (let i = appModel.count; i < filtered.length; i++) {
                appModel.append(filtered[i]);
            }
        }

        appList.resetScroll();

        if (appModel.count > 0) {
            appList.currentIndex = 0;
        } else {
            appList.currentIndex = -1;
        }
    }

    // Los meses y días como los escribe el idioma del escritorio (los pone Qt) y sus palabras («mañana», «el»…)
    function vocabularioFechas() {
        let loc = Qt.locale(I18n.qtLocaleName);
        let lista = clave => I18n.t("cuentas." + clave, "").split(",");
        let meses = [], dias = [];
        for (let i = 0; i < 12; i++)
            meses.push([loc.monthName(i, Locale.LongFormat), loc.standaloneMonthName(i, Locale.LongFormat),
                        loc.monthName(i, Locale.ShortFormat)]);
        for (let i = 0; i < 7; i++) dias.push([loc.dayName(i, Locale.LongFormat), loc.standaloneDayName(i, Locale.LongFormat)]);
        return { meses: meses, dias: dias, hoy: lista("words_today"), manana: lista("words_tomorrow"),
                 el: lista("words_on"), proximo: lista("words_next"), mesPrimero: Qt.locale().name === "en_US" };
    }

    // Lo que ofrece el lanzador de cuentas regresivas. Con puntaje -1 queda debajo de cualquier app que
    // coincida: no le quita el Enter a una búsqueda normal.
    function filasCuentas(frase) {
        let fila = (nombre, desc, accion, puntaje) => ({
            name: nombre, description: desc, desktop_id: "", icon: "", fontIcon: "󰃭", score: puntaje,
            isCommand: false, command: "", isCalc: true, isSearch: false, searchUrl: "", calcResult: accion,
            isWidget: false, widgetTarget: "", isFile: false, filePath: "", isDir: false
        });
        let palabras = I18n.t("cuentas.words_list", "").split(",");
        if (CuentasJs.esLista(frase, palabras)) {
            if (Cuentas.lista.length === 0)
                return [fila(Cuentas.t("none", "You have no countdowns"), Cuentas.t("none_hint", "Type «exam on the 15th» to make one"), "", -1)];
            return Cuentas.lista.map((c, i) => fila(Cuentas.texto(c.nombre, c.fecha),
                Cuentas.t("list_desc", "{fecha} · Enter to remove it").replace("{fecha}", fechaLarga(c.fecha)),
                "\u0001sincuenta\t" + c.id, 9500000 - i));
        }
        let c = CuentasJs.interpretar(frase, Date.now(), vocabularioFechas());
        if (c === null) return [];
        let ya = Cuentas.lista.find(x => x.nombre === c.nombre && x.fecha === c.fecha);
        let desc = ya ? Cuentas.t("list_desc", "{fecha} · Enter to remove it") : Cuentas.t("offer_desc", "{fecha} · Enter to count down in the bar");
        return [fila(Cuentas.texto(c.nombre, c.fecha), desc.replace("{fecha}", fechaLarga(c.fecha)),
                     ya ? "\u0001sincuenta\t" + ya.id : "\u0001cuenta\t" + JSON.stringify(c), -1)];
    }

    function fechaLarga(iso) {
        let p = iso.split("-");
        return new Date(+p[0], p[1] - 1, +p[2], 12).toLocaleDateString(Qt.locale(I18n.qtLocaleName),
            Cuentas.t("date_format", "dddd, MMMM d"));
    }

    function executeFilter(query) {
        launcherWindow.isKeyboardNav = false;
        if (keyboardNavTimer.running) keyboardNavTimer.stop();

        let rawTrimmed = query.trim();
        let q = query.toLowerCase().trim();
        let filtered = [];

        if (rawTrimmed.startsWith(">")) {
            let cmd = rawTrimmed.substring(1).trim();
            if (cmd.length > 0) {
                filtered.push({
                    name: "> " + cmd,
                    description: typeof I18n !== "undefined" ? I18n.t("applauncher.command_run", { cmd: cmd }) : ("Execute command: " + cmd),
                    desktop_id: "",
                    icon: "",
                    fontIcon: "󰆍",
                    score: 10000000,
                    isCommand: true,
                    command: cmd,
                    isCalc: false,
                    isSearch: false,
                    searchUrl: "",
                    calcResult: "",
                    isWidget: false,
                    widgetTarget: "",
                    isFile: false,
                    filePath: "",
                    isDir: false
                });
            } else {
                filtered.push({
                    name: "> ...",
                    description: typeof I18n !== "undefined" ? I18n.t("applauncher.command_hint") : "Type a command to execute",
                    desktop_id: "",
                    icon: "",
                    fontIcon: "󰆍",
                    score: 10000000,
                    isCommand: false,
                    command: "",
                    isCalc: false,
                    isSearch: false,
                    searchUrl: "",
                    calcResult: "",
                    isWidget: false,
                    widgetTarget: "",
                    isFile: false,
                    filePath: "",
                    isDir: false
                });
            }
        }

        if (rawTrimmed.startsWith("?")) {
            let term = rawTrimmed.substring(1).trim();
            let provider = SearchProviders.find(launcherWindow.searchProvider);
            filtered.push({
                name: term.length > 0 ? "? " + term : "? ...",
                description: term.length > 0
                    ? (typeof I18n !== "undefined" ? I18n.t("applauncher.search_run", { provider: provider.name }) : ("Search " + provider.name))
                    : (typeof I18n !== "undefined" ? I18n.t("applauncher.search_hint", { provider: provider.name }) : "Type to search the web"),
                desktop_id: "",
                icon: "",
                fontIcon: "󰖟",
                score: 10000000,
                isCommand: false,
                command: "",
                isCalc: false,
                isSearch: term.length > 0,
                searchUrl: term.length > 0 ? SearchProviders.urlFor(launcherWindow.searchProvider, term) : "",
                calcResult: "",
                isWidget: false,
                widgetTarget: "",
                isFile: false,
                filePath: "",
                isDir: false
            });
            applyModelItems(filtered);
            return;
        }

        // «cerrar firefox»: las apps abiertas que coinciden, y nada más; Enter las cierra por completo
        let aCerrar = rawTrimmed.startsWith(">") ? null
            : CerrarJs.interpretar(rawTrimmed, I18n.t("applauncher.close_verbs", ""), Buscar.normalizar);
        if (aCerrar !== null && !launcherWindow.modoCerrar) {
            launcherWindow.ventanas = null;
            ventanasProc.running = true;
        }
        launcherWindow.modoCerrar = aCerrar !== null;
        if (aCerrar !== null && launcherWindow.ventanas !== null) {
            let filas = filasParaCerrar(aCerrar);
            if (filas.length > 0) {
                applyModelItems(filas);
                return;
            }
        }

        // Vortex 1.10: recordatorios («recuérdame en 20 min sacar la pizza»; Recordatorios.js y el
        // singleton Recordar, que los hace sonar). «recordatorios» lista los pendientes. Van como un
        // resultado de calculadora cuyo calcResult empieza con «\u0001recordar» o «\u0001quitar».
        let recordatorio = RecordatoriosJs.interpretar(rawTrimmed, Date.now());
        if (recordatorio !== null) {
            let ahora = Date.now();
            filtered.push({
                name: (recordatorio.texto !== "" ? "«" + recordatorio.texto + "» · " : "")
                    + RecordatoriosJs.cuandoTexto(recordatorio.cuando, ahora, Recordar.frases()),
                description: I18n.t("recordatorios.launcher_desc", "Remind you {falta} · Enter to save it")
                    .replace("{falta}", RecordatoriosJs.faltaTexto(recordatorio.cuando, ahora, Recordar.frases())),
                desktop_id: "",
                icon: "",
                fontIcon: "󰀠",
                score: 9500000,
                isCommand: false,
                command: "",
                isCalc: true,
                calcResult: "\u0001recordar\t" + JSON.stringify(recordatorio),
                isWidget: false,
                widgetTarget: "",
                isFile: false,
                filePath: "",
                isDir: false
            });
        } else if (RecordatoriosJs.esLista(rawTrimmed)) {
            let ahora = Date.now();
            let pendientes = Recordar.lista;
            if (pendientes.length === 0) {
                filtered.push({
                    name: I18n.t("recordatorios.none", "You have no reminders"),
                    description: I18n.t("recordatorios.none_hint", "Type «remind me in 20 min to …» to make one"),
                    desktop_id: "", icon: "", fontIcon: "󰀠", score: 9500000, isCommand: false, command: "",
                    isCalc: true, calcResult: "", isWidget: false, widgetTarget: "", isFile: false, filePath: "", isDir: false
                });
            }
            for (let k = 0; k < pendientes.length; k++) {
                let r = pendientes[k];
                filtered.push({
                    name: (r.texto !== "" ? "«" + r.texto + "» · " : "") + RecordatoriosJs.cuandoTexto(r.cuando, ahora, Recordar.frases()),
                    description: I18n.t("recordatorios.list_desc", "{falta} · Enter to remove it")
                        .replace("{falta}", RecordatoriosJs.faltaTexto(r.cuando, ahora, Recordar.frases())),
                    desktop_id: "", icon: "", fontIcon: "󰀠", score: 9500000 - k, isCommand: false, command: "",
                    isCalc: true, calcResult: "\u0001quitar\t" + r.id,
                    isWidget: false, widgetTarget: "", isFile: false, filePath: "", isDir: false
                });
            }
        }


        let mathResult = evaluateMath(rawTrimmed);
        if (mathResult !== null) {
            filtered.push({
                name: rawTrimmed + " = " + mathResult,
                description: typeof I18n !== "undefined" ? I18n.t("applauncher.calc_result") : "Calculation result (Enter to copy)",
                desktop_id: "",
                icon: "",
                fontIcon: "󰃬",
                score: 9000000,
                isCommand: false,
                command: "",
                isCalc: true,
                isSearch: false,
                searchUrl: "",
                calcResult: mathResult,
                isWidget: false,
                widgetTarget: "",
                isFile: false,
                filePath: "",
                isDir: false
            });
        } else {
            // Vortex 1.9: porcentajes, unidades y divisas (Calculadora.js).
            let c = Calculadora.calcular(rawTrimmed, launcherWindow.tasas);
            if (c !== null) {
                if (c.divisa) launcherWindow.pedirTasas();
                let desc = "";
                if (typeof I18n !== "undefined") {
                    desc = !c.divisa ? I18n.t("applauncher.calc_result")
                        : !c.faltanTasas ? I18n.t("applauncher.calc_currency", "Today's exchange rate (Enter to copy)")
                        : divisasProc.running ? I18n.t("applauncher.calc_currency_loading", "Getting the exchange rate…")
                        : I18n.t("applauncher.calc_currency_offline", "No exchange rate: check your internet connection");
                }
                filtered.push({
                    name: c.mostrar,
                    description: desc,
                    desktop_id: "",
                    icon: "",
                    fontIcon: c.divisa ? "󰈀" : "󰃬",
                    score: 9000000,
                    isCommand: false,
                    command: "",
                    isCalc: true,
                    calcResult: c.valor,
                    isWidget: false,
                    widgetTarget: "",
                    isFile: false,
                    filePath: "",
                    isDir: false
                });
            }
        }

        // Cuenta regresiva («examen el 15»; Cuentas.js y el singleton Cuentas): no si es un recordatorio
        // o una cuenta de la calculadora.
        if (!filtered.some(f => f.isCalc) && !RecordatoriosJs.INICIO.test(RecordatoriosJs.sinAcentos(rawTrimmed)))
            filtered = filtered.concat(filasCuentas(rawTrimmed));

        let buscado = Buscar.normalizar(rawTrimmed);
        for (let i = 0; i < allApps.length; i++) {
            let app = allApps[i];
            let escalon = 0;
            let matches = buscado.length === 0;

            if (!matches && !rawTrimmed.startsWith(">")) {
                escalon = Buscar.escalon(buscado, app.busqueda);
                matches = escalon > 0;
            }

            if (matches) {
                filtered.push({
                    name: app.name,
                    description: app.description,
                    desktop_id: app.desktop_id,
                    icon: app.icon,
                    fontIcon: app.fontIcon || "",
                    score: escalon > 0 ? Buscar.puntaje(escalon, app.score) : app.score,
                    isCommand: false,
                    command: "",
                    isCalc: false,
                    isSearch: false,
                    searchUrl: "",
                    calcResult: "",
                    isWidget: app.isWidget || false,
                    widgetTarget: app.widgetTarget || "",
                    isFile: false,
                    filePath: "",
                    isDir: false
                });
            }
        }

        if (!rawTrimmed.startsWith(">") && aCerrar === null && !filtered.some(f => f.isCalc))
            filtered = filtered.concat(filasAjustes(rawTrimmed));

        if (aCerrar !== null && launcherWindow.ventanas !== null && filtered.length === 0) {
            filtered.push({
                name: I18n.t("applauncher.close_none", "Nothing open is called “{nombre}”").replace("{nombre}", () => aCerrar),
                description: "", desktop_id: "", icon: "", fontIcon: "󰅙", score: 9500000, isCommand: false, command: "",
                isCalc: true, isSearch: false, searchUrl: "", calcResult: "", isWidget: false, widgetTarget: "",
                isFile: false, filePath: "", isDir: false
            });
        }

        if (q.length > 0) {
            filtered.sort(function(a, b) {
                if (a.score !== b.score) {
                    return b.score - a.score;
                }
                return a.name.localeCompare(b.name);
            });
        }

        applyModelItems(filtered);
    }

    function activateIndex(index) {
        if (index < 0 || index >= appModel.count) return;
        let item = appModel.get(index);
        if (!item) return;

        if (item.isFile) {
            let script = "p=\"$1\"\n"
                + "if [ -d \"$p\" ]; then\n"
                + "  xdg-open \"$p\"\n"
                + "  exit 0\n"
                + "fi\n"
                + "mime=$(xdg-mime query filetype \"$p\" 2>/dev/null)\n"
                + "handler=\"\"\n"
                + "if [ -n \"$mime\" ]; then\n"
                + "  handler=$(xdg-mime query default \"$mime\" 2>/dev/null)\n"
                + "fi\n"
                + "if [ -n \"$handler\" ]; then\n"
                + "  xdg-open \"$p\" 2>/dev/null && exit 0\n"
                + "fi\n"
                + "if command -v ski >/dev/null 2>&1; then\n"
                + "  ski \"$p\" >/dev/null 2>&1 &\n"
                + "else\n"
                + "  xdg-open \"$(dirname \"$p\")\" >/dev/null 2>&1 &\n"
                + "fi";
            Quickshell.execDetached(["bash", "-c", script, "_", item.filePath]);
            closeLauncher();
            return;
        }

        if (item.isSearch) {
            if (item.searchUrl) Quickshell.execDetached(["xdg-open", item.searchUrl]);
            closeLauncher();
            return;
        }

        if (item.isCommand) {
            if (item.command && item.command.trim().length > 0) {
                let term = launcherWindow.terminalCommand ? launcherWindow.terminalCommand.trim() : "";
                // El comando entero va dentro de la terminal: con «a && b» o «a | b», lo de después
                // del operador se quedaba fuera
                if (term !== "") Quickshell.execDetached(["bash", "-c", term + " bash -c \"$1\"", "_", item.command]);
                else Quickshell.execDetached(["bash", "-c", item.command]);
            }
            closeLauncher();
            return;
        }

        if (item.isCalc) {
            if (item.calcResult === "") return; // divisas sin tipo de cambio todavía
            // Vortex 1.10: guardar o quitar un recordatorio (ver arriba)
            if (item.calcResult.startsWith("\u0001recordar\t")) {
                let r = JSON.parse(item.calcResult.slice(10));
                Recordar.agregar(r.cuando, r.texto);
                Quickshell.execDetached(["notify-send", "-a", I18n.t("recordatorios.app", "Reminder"), "-i", "alarm-symbolic",
                    I18n.t("recordatorios.saved", "Done, I'll remind you"),
                    (r.texto !== "" ? "«" + r.texto + "» · " : "") + RecordatoriosJs.cuandoTexto(r.cuando, Date.now(), Recordar.frases())]);
                closeLauncher();
                return;
            }
            if (item.calcResult.startsWith("\u0001ajuste\t")) {
                activarAjuste(index, false);
                return;
            }
            if (item.calcResult.startsWith("\u0001cerrar\t")) {
                Quickshell.execDetached(JSON.parse(item.calcResult.slice(8)));
                closeLauncher();
                return;
            }
            if (item.calcResult.startsWith("\u0001quitar\t")) {
                Recordar.quitar(item.calcResult.slice(8));
                closeLauncher();
                return;
            }
            // Cuenta regresiva: guardarla o quitarla (filasCuentas)
            if (item.calcResult.startsWith("\u0001cuenta\t")) {
                let c = JSON.parse(item.calcResult.slice(8));
                Cuentas.agregar(c.nombre, c.fecha);
                closeLauncher();
                return;
            }
            if (item.calcResult.startsWith("\u0001sincuenta\t")) {
                Cuentas.quitar(item.calcResult.slice(11));
                closeLauncher();
                return;
            }
            Quickshell.execDetached(["wl-copy", "--", item.calcResult]);
            closeLauncher();
            return;
        }

        if (item.isWidget) {
            launchWidget(item.name, item.widgetTarget);
            return;
        }

        launchApp(item.name, item.desktop_id);
    }

    function activateEmoji(index) {
        if (index < 0 || index >= emojiModel.count) return;
        let item = emojiModel.get(index);
        if (!item) return;
        Quickshell.execDetached(["wl-copy", "--", item.emoji]);
        closeLauncher();
    }

    function launchWidget(widgetName, widgetTarget) {
        if (Caching.qsDir) {
            Quickshell.execDetached(["bash", Caching.qsDir + "/../scripts/qs_manager.sh", "open", widgetTarget]);
        } else {
            Quickshell.execDetached(["qs_manager", "open", widgetTarget]);
        }
        // Sin apuntarlo, los paneles nunca subían en la lista por usarlos
        if (Caching.qsDir) Quickshell.execDetached(["serpantinum-core", "launcher", "log", widgetName]);
        closeLauncher();
    }

    function launchApp(appName, desktopId) {
        let entry = DesktopEntries.byId(desktopId);
        if (entry && entry.runInTerminal) {
            // entry.execute() de Quickshell ignora Terminal=true: htop, nvim o btop no abrían nada
            let term = launcherWindow.terminalCommand.trim() || "kitty -e";
            // entry.command es una lista de Qt: concat podría meterla como un solo argumento
            let orden = ["bash", "-c", term + " \"$@\"", "_"];
            for (let i = 0; i < entry.command.length; i++) orden.push(entry.command[i]);
            Quickshell.execDetached({
                command: orden,
                workingDirectory: entry.workingDirectory || Quickshell.env("HOME")
            });
        } else if (entry) {
            entry.execute();
        }
        if (Caching.qsDir) {
            Quickshell.execDetached(["serpantinum-core", "launcher", "log", appName]);
        }
        closeLauncher();
    }

    Item {
        id: topBarHole

        property int barThickness: launcherWindow.barInset
        property string bp: launcherWindow.barPosition
        property bool activeBar: !launcherWindow.isBarEffectivelyHidden

        x: {
            if (!activeBar) return 0;
            if (bp === "left") return 0;
            if (bp === "right") return launcherWindow.width - barThickness;
            return 0;
        }

        y: {
            if (!activeBar) return 0;
            if (bp === "top") return 0;
            if (bp === "bottom") return launcherWindow.height - barThickness;
            return 0;
        }

        width: {
            if (!activeBar) return 0;
            if (bp === "left" || bp === "right") return barThickness;
            return launcherWindow.width;
        }

        height: {
            if (!activeBar) return 0;
            if (bp === "top" || bp === "bottom") return barThickness;
            return launcherWindow.height;
        }
    }

    MouseArea {
        anchors.fill: parent
        enabled: launcherWindow.isVisible
        onClicked: closeLauncher()
    }

    AttachedSurface {
        kind: "launcher"
        visible: container.animProgress > 0.001 && container.width > 0 && container.height > 0
        opacity: container.opacity
        rects: [{ x: container.x, y: container.y, w: container.width, h: container.height, r: [bgCard.topLeftRadius, bgCard.topRightRadius, bgCard.bottomRightRadius, bgCard.bottomLeftRadius] }]
        filletRadius: launcherWindow.isCentered ? 0 : container.dynamicCornerRadius
        attachTo: launcherWindow.barMatchesLauncher ? ["bar"] : []
        publishShape: launcherWindow.barMatchesLauncher
        edges: (launcherWindow.isCentered || launcherWindow.barMatchesLauncher) ? [] : [launcherWindow.attachEdge]
    }

    Item {
        id: container

        MouseArea {
            anchors.fill: parent
        }

        SpringProgress {
            id: launcherReveal
            open: launcherWindow.isVisible
            openDuration: 520
            closeDuration: launcherWindow.isCentered ? 200 : 150
        }

        readonly property real animProgress: launcherReveal.value

        property real dynamicCornerRadius: Math.round(Math.max(0, Math.min(launcherWindow.outerCornerRadius, (launcherWindow.isSideAttached ? width : height) * 0.5)))

        x: {
            if (launcherWindow.attachEdge === "left") {
                return launcherWindow.barMatchesLauncher ? launcherWindow.barInset : 0;
            }
            if (launcherWindow.attachEdge === "right") {
                let offset = launcherWindow.barMatchesLauncher ? launcherWindow.barInset : 0;
                return (launcherWindow.width - offset) - width;
            }
            return Math.floor((launcherWindow.width - width) / 2);
        }

        y: {
            if (launcherWindow.attachEdge === "top") {
                return launcherWindow.barMatchesLauncher ? launcherWindow.barInset : 0;
            }
            if (launcherWindow.attachEdge === "bottom") {
                let offset = launcherWindow.barMatchesLauncher ? launcherWindow.barInset : 0;
                return (launcherWindow.height - offset) - height;
            }
            return Math.floor((launcherWindow.height - height) / 2);
        }

        width: launcherWindow.isSideAttached
               ? Math.round(launcherWindow.baseLauncherWidth * animProgress)
               : Math.round(launcherWindow.baseLauncherWidth)

        height: {
            if (launcherWindow.isCentered) {
                let baseH = launcherWindow.collapsedCenterHeight;
                let targetH = Math.max(baseH, launcherWindow.animatedLauncherHeight);
                return baseH + (targetH - baseH) * animProgress;
            }
            if (!launcherWindow.isSideAttached) {
                return launcherWindow.animatedLauncherHeight * animProgress;
            }
            return launcherWindow.animatedLauncherHeight;
        }

        opacity: launcherWindow.isCentered
                 ? Math.max(0.0, Math.min(1.0, animProgress * 1.5))
                 : ((launcherWindow.isVisible || animProgress > 0.001) ? 1.0 : 0.0)

        transformOrigin: Item.Center

        Rectangle {
            id: bgCard
            anchors.fill: parent
            radius: container.dynamicCornerRadius
            readonly property bool flatCorners: !launcherWindow.isCentered
            topLeftRadius: (flatCorners && (launcherWindow.attachEdge === "top" || launcherWindow.attachEdge === "left")) ? 0 : container.dynamicCornerRadius
            topRightRadius: (flatCorners && (launcherWindow.attachEdge === "top" || launcherWindow.attachEdge === "right")) ? 0 : container.dynamicCornerRadius
            bottomLeftRadius: (flatCorners && (launcherWindow.attachEdge === "bottom" || launcherWindow.attachEdge === "left")) ? 0 : container.dynamicCornerRadius
            bottomRightRadius: (flatCorners && (launcherWindow.attachEdge === "bottom" || launcherWindow.attachEdge === "right")) ? 0 : container.dynamicCornerRadius
            color: "transparent"
            clip: true

            // Vortex 4.0: borde fino del buscador grande.
            Rectangle {
                anchors.fill: parent
                z: 20
                visible: launcherWindow.grande
                radius: container.dynamicCornerRadius
                color: "transparent"
                border.width: 1
                border.color: ThemeBackend.surface2
            }

            Item {
                id: contentContainer
                anchors.fill: parent
                anchors.margins: launcherWindow.s(14)
                visible: width > 0 && height > 0
                clip: true

                readonly property bool isSearchAtBottom: launcherWindow.attachEdge === "bottom"

                Input {
                    id: searchInput
                    z: 10
                    focus: true
                    Keys.priority: Keys.BeforeItem
                    anchors.left: parent.left
                    anchors.right: parent.right
                    y: contentContainer.isSearchAtBottom ? Math.max(0, parent.height - height) : 0
                    height: launcherWindow.altoBusqueda

                    baseColor: ThemeBackend.surface0
                    bgOpacity: ThemeBackend.glassActive ? 0.0 : 1.0
                    accentColor: ThemeBackend.mauve
                    textColor: ThemeBackend.text
                    subTextColor: ThemeBackend.subtext0
                    borderColor: Qt.alpha(ThemeBackend.surface2, 0.6)
                    cornerRadius: ThemeBackend.borderRadius
                    fontPixelSize: launcherWindow.s(launcherWindow.grande ? 16 : 12)
                    charSpacing: 1

                    placeholderText: {
                        if (launcherWindow.currentTabIndex === 1) {
                            return typeof I18n !== "undefined" ? I18n.t("applauncher.placeholder_files", "Search files or enter path...") : "Search files or enter path...";
                        } else if (launcherWindow.currentTabIndex === 2) {
                            return typeof I18n !== "undefined" ? I18n.t("applauncher.placeholder_emojis", "Search emojis by name or keyword...") : "Search emojis by name or keyword...";
                        }
                        return typeof I18n !== "undefined" ? I18n.t("applauncher.placeholder", "Start with > for a command...") : "Start with > for a command...";
                    }
                    showClearButton: true

                    onHasFocusChanged: {
                        if (!searchInput.hasFocus && launcherWindow.isVisible) {
                            if (launcherWindow.currentTabIndex === 2) {
                                emojiGrid.forceActiveFocus();
                            } else {
                                appList.forceActiveFocus();
                            }
                        }
                    }

                    onTextEdited: function(newText) {
                        if (launcherWindow.currentTabIndex === 0) {
                            filterApps(newText);
                        } else if (launcherWindow.currentTabIndex === 1) {
                            filterFiles(newText);
                        } else {
                            filterEmojis(newText);
                        }
                    }
                    onCleared: {
                        if (launcherWindow.currentTabIndex === 0) {
                            filterApps("");
                        } else if (launcherWindow.currentTabIndex === 1) {
                            filterFiles("");
                        } else {
                            filterEmojis("");
                        }
                    }

                    Keys.onTabPressed: function(event) {
                        launcherWindow.currentTabIndex = (launcherWindow.currentTabIndex + 1) % 3;
                        tabSwitch.currentIndex = launcherWindow.currentTabIndex;
                        event.accepted = true;
                    }
                    Keys.onBacktabPressed: function(event) {
                        launcherWindow.currentTabIndex = (launcherWindow.currentTabIndex + 2) % 3;
                        tabSwitch.currentIndex = launcherWindow.currentTabIndex;
                        event.accepted = true;
                    }
                    Keys.onDownPressed: function(event) {
                        launcherWindow.ponerAlDia();
                        launcherWindow.isKeyboardNav = true;
                        keyboardNavTimer.restart();
                        if (launcherWindow.currentTabIndex === 2) {
                            if (emojiGrid.currentIndex + 5 < emojiModel.count) {
                                emojiGrid.currentIndex += 5;
                            } else if (emojiGrid.currentIndex < emojiModel.count - 1) {
                                emojiGrid.currentIndex = emojiModel.count - 1;
                            }
                        } else {
                            if (appList.currentIndex < appModel.count - 1) {
                                appList.currentIndex++;
                            }
                        }
                        event.accepted = true;
                    }
                    Keys.onUpPressed: function(event) {
                        launcherWindow.ponerAlDia();
                        launcherWindow.isKeyboardNav = true;
                        keyboardNavTimer.restart();
                        if (launcherWindow.currentTabIndex === 2) {
                            if (emojiGrid.currentIndex >= 5) {
                                emojiGrid.currentIndex -= 5;
                            }
                        } else {
                            if (appList.currentIndex > 0) {
                                appList.currentIndex--;
                            }
                        }
                        event.accepted = true;
                    }
                    Keys.onLeftPressed: function(event) {
                        launcherWindow.ponerAlDia();
                        if (launcherWindow.currentTabIndex === 2) {
                            launcherWindow.isKeyboardNav = true;
                            keyboardNavTimer.restart();
                            if (emojiGrid.currentIndex > 0) {
                                emojiGrid.currentIndex--;
                            }
                            event.accepted = true;
                        }
                    }
                    Keys.onRightPressed: function(event) {
                        launcherWindow.ponerAlDia();
                        if (launcherWindow.currentTabIndex === 2) {
                            launcherWindow.isKeyboardNav = true;
                            keyboardNavTimer.restart();
                            if (emojiGrid.currentIndex < emojiModel.count - 1) {
                                emojiGrid.currentIndex++;
                            }
                            event.accepted = true;
                        }
                    }
                    Keys.onReturnPressed: function(event) {
                        if (event.modifiers & Qt.ControlModifier) launcherWindow.abrirAjuste();
                        else launcherWindow.aceptar();
                        event.accepted = true;
                    }
                    Keys.onEnterPressed: function(event) {
                        if (event.modifiers & Qt.ControlModifier) launcherWindow.abrirAjuste();
                        else launcherWindow.aceptar();
                        event.accepted = true;
                    }
                    Keys.onEscapePressed: function(event) {
                        closeLauncher();
                        event.accepted = true;
                    }
                }

                Switch {
                    id: tabSwitch
                    z: 10
                    anchors.left: parent.left
                    anchors.right: parent.right
                    y: contentContainer.isSearchAtBottom
                       ? (searchInput.y - height - launcherWindow.s(8))
                       : (searchInput.y + searchInput.height + launcherWindow.s(8))
                    height: launcherWindow.s(28)
                    cornerRadius: ThemeBackend.borderRadius
                    fontPixelSize: launcherWindow.s(11)
                    baseColor: ThemeBackend.surface0
                    bgOpacity: ThemeBackend.glassActive ? 0.0 : 1.0
                    accentColor: ThemeBackend.mauve
                    textColor: ThemeBackend.text
                    activeTextColor: ThemeBackend.crust
                    options: [launcherWindow.tabAppsTitle, launcherWindow.tabFilesTitle, launcherWindow.tabEmojisTitle]
                    currentIndex: launcherWindow.currentTabIndex
                    onValueChanged: function(index, value) {
                        launcherWindow.currentTabIndex = index;
                    }
                    onToggled: function(index) {
                        launcherWindow.currentTabIndex = index;
                    }
                }

                Item {
                    id: listContainer
                    z: 1
                    anchors.left: parent.left
                    anchors.right: parent.right
                    y: contentContainer.isSearchAtBottom ? 0 : (tabSwitch.y + tabSwitch.height + launcherWindow.s(8))
                    height: contentContainer.isSearchAtBottom
                            ? Math.max(0, tabSwitch.y - launcherWindow.s(8))
                            : Math.max(0, parent.height - y)
                    clip: true

                    opacity: launcherWindow.isCentered
                             ? Math.max(0.0, Math.min(1.0, (container.animProgress - 0.2) / 0.8))
                             : 1.0

                    NumberAnimation {
                        id: scrollAnim
                        target: appList
                        property: "contentY"
                        duration: 250
                        easing.type: Easing.OutCubic
                    }

                    Item {
                        id: highlightGlassLayer
                        visible: ThemeBackend.liquidGlass && appList.visible && morphHighlight.visible
                        width: appList.width
                        height: morphHighlight.height
                        x: morphHighlight.x + launcherWindow.s(-20) * (1.0 - launcherWindow.getItemProgress(appList.currentIndex))
                        y: morphHighlight.y - appList.contentY
                        opacity: morphHighlight.opacity

                        readonly property bool isMoving: Math.abs(morphHighlight.y - morphHighlight.targetY) > 0.5
                        property real lift: (highlightLayerGlass.active && isMoving) ? 1.0 : 0.0
                        Behavior on lift { NumberAnimation { duration: 250; easing.type: Easing.OutCubic } }
                        transform: Scale {
                            origin.x: highlightGlassLayer.width / 2
                            origin.y: highlightGlassLayer.height / 2
                            xScale: 1.0 + 0.015 * highlightGlassLayer.lift
                            yScale: 1.0 + 0.1 * highlightGlassLayer.lift
                        }

                        GlassFill {
                            id: highlightLayerGlass
                            anchors.fill: parent
                            radius: morphHighlight.radius
                            forceOpaque: true
                            tintColor: ThemeBackend.text
                            tintAmount: 0
                            tintStrength: 1.0
                            press: 0.6 + 0.4 * highlightGlassLayer.lift
                        }
                    }

                    Text {
                        anchors.centerIn: parent
                        width: parent.width - launcherWindow.s(24)
                        visible: launcherWindow.nadaEncontrado
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                        text: typeof I18n !== "undefined"
                            ? I18n.t("applauncher.nothing_found", "Nothing found here. Press Tab to look in the other tabs")
                            : "Nothing found here. Press Tab to look in the other tabs"
                        color: ThemeBackend.subtext0
                        font.family: ThemeBackend.fontFamily
                        font.pixelSize: launcherWindow.s(12)
                    }

                    HoverHandler {
                        id: listHover
                        enabled: appList.visible
                    }

                    ListView {
                        id: appList
                        anchors.fill: parent
                        visible: launcherWindow.currentTabIndex !== 2
                        clip: true
                        model: appModel
                        spacing: launcherWindow.s(4)
                        currentIndex: 0
                        boundsBehavior: Flickable.StopAtBounds
                        cacheBuffer: launcherWindow.s(500)
                        highlightFollowsCurrentItem: false

                        Keys.forwardTo: [searchInput]

                        Keys.onPressed: function(event) {
                            if (event.text && event.text.length > 0 && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter && event.key !== Qt.Key_Escape && event.key !== Qt.Key_Tab && event.key !== Qt.Key_Backtab) {
                                launcherWindow.grabInputFocus();
                                searchInput.text += event.text;
                                if (launcherWindow.currentTabIndex === 1) launcherWindow.filterFiles(searchInput.text);
                                else launcherWindow.filterApps(searchInput.text);
                                event.accepted = true;
                            }
                        }

                        function getItemY(idx) {
                            return idx * (launcherWindow.altoFila + spacing);
                        }

                        function resetScroll() {
                            scrollAnim.stop();
                            contentY = 0;
                        }

                        property bool scrolling: false

                        Timer {
                            id: scrollSettleTimer
                            interval: 200
                            onTriggered: appList.scrolling = false
                        }

                        function refreshHover() {
                            if (!listHover.hovered || !visible) {
                                hoverItem = null;
                                return;
                            }
                            const px = contentX + listHover.point.position.x;
                            const py = contentY + listHover.point.position.y;
                            const item = itemAt(px, py) || itemAt(px, py - spacing);
                            hoverItem = (item && !item.isSelected) ? item : null;
                        }

                        onCountChanged: refreshHover()

                        readonly property point cursorPos: listHover.point.position
                        onCursorPosChanged: refreshHover()

                        Connections {
                            target: listHover
                            function onHoveredChanged() { appList.refreshHover(); }
                        }

                        onContentYChanged: {
                            scrolling = true;
                            scrollSettleTimer.restart();
                            refreshHover();
                            if (contentY < 0 && !moving && !flicking) {
                                contentY = 0;
                            }
                        }

                        function ensureVisible(idx, animated) {
                            if (idx < 0 || appModel.count === 0) return;
                            let itemH = launcherWindow.altoFila;
                            let step = itemH + spacing;
                            let itemTop = idx * step;
                            let itemBottom = itemTop + itemH;

                            let curContentY = scrollAnim.running ? scrollAnim.to : contentY;
                            let totalH = Math.max(0, appModel.count * step - spacing);
                            let maxScroll = Math.max(0, totalH - height);
                            let newContentY = curContentY;

                            if (itemTop < curContentY) {
                                newContentY = itemTop;
                            } else if (itemBottom > curContentY + height) {
                                newContentY = itemBottom - height;
                            }

                            newContentY = Math.max(0, Math.min(maxScroll, newContentY));

                            if (Math.abs(newContentY - contentY) > 0.5) {
                                if (animated) {
                                    scrollAnim.stop();
                                    scrollAnim.from = contentY;
                                    scrollAnim.to = newContentY;
                                    scrollAnim.start();
                                } else {
                                    scrollAnim.stop();
                                    contentY = newContentY;
                                }
                            }
                        }

                        onCurrentIndexChanged: {
                            if (currentIndex >= 0) {
                                ensureVisible(currentIndex, launcherWindow.isKeyboardNav);
                            }
                            refreshHover();
                        }

                        property Item hoverItem: null

                        GlassLens {
                            id: rowHoverLens
                            parent: appList.contentItem
                            z: -1
                            instant: appList.scrolling
                            targetX: appList.hoverItem ? appList.hoverItem.x : 0
                            targetY: appList.hoverItem ? appList.hoverItem.y : 0
                            targetWidth: appList.hoverItem ? appList.hoverItem.width : 0
                            targetHeight: appList.hoverItem ? appList.hoverItem.height : 0
                            radius: ThemeBackend.borderRadius
                            tintColor: ThemeBackend.surface0
                            tintAmount: 0.3
                            shadow: 0
                            restPress: 0.2
                            magnify: launcherWindow.s(4)
                            press: appList.hoverItem && appList.hoverItem.pressed ? 0.8 : 0
                        }

                        Rectangle {
                            id: morphHighlight
                            parent: appList.contentItem
                            z: 0
                            visible: opacity > 0.001
                            opacity: (appList.count > 0 && appList.currentIndex >= 0)
                                     ? launcherWindow.getItemOpacity(appList.currentIndex)
                                     : 0.0
                            Behavior on opacity {
                                enabled: !itemsIntroSequence.running
                                NumberAnimation {
                                    duration: 170
                                    easing.type: Easing.OutCubic
                                }
                            }
                            x: 0
                            width: appList.width
                            height: launcherWindow.altoFila
                            radius: ThemeBackend.borderRadius
                            color: ThemeBackend.liquidGlass ? "transparent" : ThemeBackend.mauve

                            property real targetY: (appList.currentIndex >= 0 && appModel.count > 0)
                                                   ? appList.getItemY(appList.currentIndex)
                                                   : 0
                            y: targetY

                            transform: Translate {
                                x: launcherWindow.s(-20) * (1.0 - launcherWindow.getItemProgress(appList.currentIndex))
                            }

                            Behavior on y {
                                enabled: launcherWindow.isKeyboardNav
                                NumberAnimation {
                                    duration: 250
                                    easing.type: Easing.OutCubic
                                }
                            }
                        }

                        delegate: Item {
                            id: delegateRoot
                            width: ListView.view ? ListView.view.width : 0
                            height: launcherWindow.altoFila
                            clip: false
                            z: 1

                            property bool isSelected: index === appList.currentIndex
                            readonly property bool pressed: ma.pressed
                            readonly property var ajuste: model.isCalc && String(model.calcResult).startsWith("\u0001ajuste\t")
                                ? JSON.parse(model.calcResult.slice(8)) : null
                            Component.onDestruction: {
                                if (appList.hoverItem === delegateRoot) appList.hoverItem = null;
                            }

                            opacity: launcherWindow.getItemOpacity(index)
                            transform: Translate {
                                x: launcherWindow.s(-20) * (1.0 - launcherWindow.getItemProgress(index))
                            }

                            Item {
                                id: delegateContent
                                anchors.fill: parent

                                scale: ma.pressed ? 0.98 : 1.0
                                Behavior on scale { NumberAnimation { duration: 150; easing.type: Easing.OutBack; easing.overshoot: 1.2 } }

                                Rectangle {
                                    anchors.fill: parent
                                    radius: ThemeBackend.borderRadius
                                    color: (ThemeBackend.liquidGlass || rowHoverGlass.active) ? "transparent" : ThemeBackend.surface0
                                    opacity: ma.containsMouse && !delegateRoot.isSelected ? (ThemeBackend.liquidGlass ? 1.0 : 0.45) : 0

                                    GlassFill {
                                        id: rowHoverGlass
                                        anchors.fill: parent
                                        radius: parent.radius
                                        allowed: ma.containsMouse && !delegateRoot.isSelected && !rowHoverLens.glassActive
                                        tintColor: ThemeBackend.surface0
                                        tintAmount: 0.3
                                        press: ma.pressed ? 0.8 : 0.2
                                    }
                                    Behavior on opacity { NumberAnimation { duration: 120; easing.type: Easing.OutSine } }
                                }

                                RowLayout {
                                    layoutDirection: I18n.layoutDirection
                                    anchors.fill: parent
                                    anchors.margins: launcherWindow.s(6)
                                    anchors.leftMargin: I18n.rtl ? launcherWindow.s(10) : (launcherWindow.s(10) + (delegateRoot.isSelected ? launcherWindow.s(2) : 0))
                                    anchors.rightMargin: I18n.rtl ? (launcherWindow.s(10) + (delegateRoot.isSelected ? launcherWindow.s(2) : 0)) : launcherWindow.s(10)
                                    spacing: launcherWindow.s(10)

                                    Behavior on anchors.leftMargin {
                                        NumberAnimation { duration: 250; easing.type: Easing.OutBack; easing.overshoot: 1.15 }
                                    }
                                    Behavior on anchors.rightMargin {
                                        NumberAnimation { duration: 250; easing.type: Easing.OutBack; easing.overshoot: 1.15 }
                                    }

                                    Item {
                                        id: delegateIconArea
                                        Layout.preferredWidth: launcherWindow.s(launcherWindow.grande ? 38 : 32)
                                        Layout.preferredHeight: launcherWindow.s(launcherWindow.grande ? 38 : 32)
                                        Layout.alignment: Qt.AlignVCenter

                                        readonly property real boxRadius: launcherWindow.s(8)
                                        readonly property real boxPadding: launcherWindow.s(4)

                                        Rectangle {
                                            anchors.fill: parent
                                            anchors.topMargin: launcherWindow.s(1.5)
                                            anchors.bottomMargin: -launcherWindow.s(1.5)
                                            radius: parent.boxRadius
                                            color: Qt.rgba(0, 0, 0, 0.12)
                                            visible: !iconBoxGlass.active
                                        }

                                        Rectangle {
                                            anchors.fill: parent
                                            radius: parent.boxRadius
                                            color: iconBoxGlass.active ? "transparent" : (delegateRoot.isSelected ? Qt.tint(ThemeBackend.surface2, Qt.rgba(ThemeBackend.mauve.r, ThemeBackend.mauve.g, ThemeBackend.mauve.b, 0.2)) : ThemeBackend.surface2)

                                            GlassFill {
                                                id: iconBoxGlass
                                                anchors.fill: parent
                                                radius: parent.radius
                                                forceClear: delegateRoot.isSelected
                                                tintColor: delegateRoot.isSelected ? ThemeBackend.text : ThemeBackend.surface2
                                                tintAmount: delegateRoot.isSelected ? 0.1 : 0.3
                                            }

                                            Behavior on color { ColorAnimation { duration: 150; easing.type: Easing.OutCubic } }
                                        }

                                        Rectangle {
                                            id: iconContainer
                                            anchors.fill: parent
                                            anchors.margins: parent.boxPadding
                                            radius: Math.max(0, parent.boxRadius - parent.boxPadding)
                                            color: "transparent"
                                            clip: true

                                            Image {
                                                id: delegateIcon
                                                anchors.fill: parent
                                                property bool failedLoad: false
                                                cache: false

                                                visible: (!model.fontIcon || model.fontIcon === "") && source !== "" && status === Image.Ready && !failedLoad

                                                source: {
                                                    if (model.fontIcon && model.fontIcon !== "") return "";
                                                    let ic = model.icon || "";
                                                    return AppMatcher.icono(ic);
                                                }

                                                sourceSize: Qt.size(64, 64)
                                                fillMode: Image.PreserveAspectFit
                                                asynchronous: true
                                                smooth: true
                                                mipmap: true

                                                onStatusChanged: {
                                                    if (status === Image.Error) {
                                                        failedLoad = true;
                                                    }
                                                }
                                            }

                                            Text {
                                                id: delegateFontIcon
                                                anchors.centerIn: parent
                                                visible: !delegateIcon.visible
                                                text: {
                                                    if (model.fontIcon && model.fontIcon !== "") return model.fontIcon;
                                                    if (model.isCalc) return "󰃬";
                                                    if (model.isCommand) return "󰆍";
                                                    return "󰵆";
                                                }
                                                font.family: ThemeBackend.fontFamily
                                                font.pixelSize: launcherWindow.s(16)
                                                color: delegateRoot.isSelected ? ThemeBackend.mauve : ThemeBackend.subtext0
                                                verticalAlignment: Text.AlignVCenter
                                                horizontalAlignment: Text.AlignHCenter

                                                Behavior on color { ColorAnimation { duration: 150; easing.type: Easing.OutCubic } }
                                            }
                                        }
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        Layout.alignment: Qt.AlignVCenter
                                        spacing: launcherWindow.s(1)

                                        Text {
                                            id: delegateText
                                            Layout.fillWidth: true
                                            text: model.name
                                            font.family: ThemeBackend.fontFamily
                                            font.pixelSize: launcherWindow.s(launcherWindow.grande ? 14 : 12)
                                            font.weight: delegateRoot.isSelected ? Font.Bold : Font.Medium
                                            color: delegateRoot.isSelected ? (ThemeBackend.liquidGlass ? ThemeBackend.text : ThemeBackend.crust) : ThemeBackend.text
                                            horizontalAlignment: I18n.textAlignment
                                            elide: Text.ElideRight
                                            verticalAlignment: Text.AlignVCenter

                                            Behavior on color { ColorAnimation { duration: 150; easing.type: Easing.OutCubic } }
                                        }

                                        Text {
                                            id: delegateDesc
                                            Layout.fillWidth: true
                                            visible: model.description !== undefined && model.description !== null && model.description !== ""
                                            text: model.description || ""
                                            font.family: ThemeBackend.fontFamily
                                            font.pixelSize: launcherWindow.s(launcherWindow.grande ? 11 : 10)
                                            font.weight: Font.Normal
                                            color: delegateRoot.isSelected ? (ThemeBackend.liquidGlass ? ThemeBackend.text : ThemeBackend.crust) : ThemeBackend.subtext0
                                            horizontalAlignment: I18n.textAlignment
                                            opacity: delegateRoot.isSelected ? 0.9 : 0.85
                                            elide: Text.ElideRight
                                            verticalAlignment: Text.AlignVCenter

                                            Behavior on color { ColorAnimation { duration: 150; easing.type: Easing.OutCubic } }
                                        }
                                    }

                                    Text {
                                        visible: delegateRoot.isSelected && delegateRoot.ajuste !== null && delegateRoot.ajuste.on !== null
                                        text: I18n.t("applauncher.setting_open", "Ctrl+Enter: open it")
                                        font.family: ThemeBackend.fontFamily
                                        font.pixelSize: launcherWindow.s(launcherWindow.grande ? 11 : 10)
                                        color: ThemeBackend.liquidGlass ? ThemeBackend.text : ThemeBackend.crust
                                        opacity: 0.7
                                        Layout.alignment: Qt.AlignVCenter
                                    }

                                    // El interruptor del ajuste: solo lo dibuja, el clic es el de la fila
                                    Rectangle {
                                        readonly property bool on: delegateRoot.ajuste !== null && delegateRoot.ajuste.on === true
                                        readonly property color tinta: delegateRoot.isSelected && !ThemeBackend.liquidGlass ? ThemeBackend.crust : ThemeBackend.text
                                        visible: delegateRoot.ajuste !== null && delegateRoot.ajuste.on !== null
                                        Layout.preferredWidth: launcherWindow.s(38)
                                        Layout.preferredHeight: launcherWindow.s(22)
                                        Layout.alignment: Qt.AlignVCenter
                                        radius: height / 2
                                        color: on ? tinta : "transparent"
                                        border.width: Math.max(1, launcherWindow.s(1.5))
                                        border.color: tinta
                                        Behavior on color { ColorAnimation { duration: 160 } }

                                        Rectangle {
                                            width: launcherWindow.s(14)
                                            height: width
                                            radius: width / 2
                                            anchors.verticalCenter: parent.verticalCenter
                                            x: (parent.on !== I18n.rtl) ? parent.width - width - launcherWindow.s(4) : launcherWindow.s(4)
                                            color: !parent.on ? parent.tinta
                                                : (delegateRoot.isSelected && !ThemeBackend.liquidGlass ? ThemeBackend.mauve : ThemeBackend.crust)
                                            Behavior on x { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                                        }
                                    }
                                }

                                MouseArea {
                                    id: ma
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                                    onClicked: mouse => {
                                        launcherWindow.isKeyboardNav = false;
                                        appList.currentIndex = index;
                                        if (mouse.button === Qt.LeftButton) activateIndex(index);
                                        else if (delegateRoot.ajuste !== null) activarAjuste(index, true);
                                    }
                                }
                            }
                        }
                    }

                    GridView {
                        id: emojiGrid
                        anchors.fill: parent
                        visible: launcherWindow.currentTabIndex === 2
                        clip: true
                        model: emojiModel
                        cellWidth: width / 5
                        cellHeight: launcherWindow.s(60)
                        currentIndex: 0
                        boundsBehavior: Flickable.StopAtBounds
                        cacheBuffer: launcherWindow.s(400)
                        highlightFollowsCurrentItem: false

                        Keys.forwardTo: [searchInput]

                        Keys.onPressed: function(event) {
                            if (event.text && event.text.length > 0 && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter && event.key !== Qt.Key_Escape && event.key !== Qt.Key_Tab && event.key !== Qt.Key_Backtab) {
                                launcherWindow.grabInputFocus();
                                searchInput.text += event.text;
                                launcherWindow.filterEmojis(searchInput.text);
                                event.accepted = true;
                            }
                        }

                        function resetScroll() {
                            emojiScrollAnim.stop();
                            contentY = 0;
                        }

                        onContentYChanged: {
                            if (contentY < 0 && !moving && !flicking) {
                                contentY = 0;
                            }
                        }

                        function ensureVisible(idx, animated) {
                            if (idx < 0 || emojiModel.count === 0) return;
                            let row = Math.floor(idx / 5);
                            let rowH = cellHeight;
                            let itemTop = row * rowH;
                            let itemBottom = itemTop + rowH;

                            let curContentY = emojiScrollAnim.running ? emojiScrollAnim.to : contentY;
                            let totalRows = Math.ceil(emojiModel.count / 5);
                            let totalH = Math.max(0, totalRows * rowH);
                            let maxScroll = Math.max(0, totalH - height);
                            let newContentY = curContentY;

                            if (itemTop < curContentY) {
                                newContentY = itemTop;
                            } else if (itemBottom > curContentY + height) {
                                newContentY = itemBottom - height;
                            }

                            newContentY = Math.max(0, Math.min(maxScroll, newContentY));

                            if (Math.abs(newContentY - contentY) > 0.5) {
                                if (animated) {
                                    emojiScrollAnim.stop();
                                    emojiScrollAnim.from = contentY;
                                    emojiScrollAnim.to = newContentY;
                                    emojiScrollAnim.start();
                                } else {
                                    emojiScrollAnim.stop();
                                    contentY = newContentY;
                                }
                            }
                        }

                        onCurrentIndexChanged: {
                            if (currentIndex >= 0) {
                                ensureVisible(currentIndex, launcherWindow.isKeyboardNav);
                            }
                        }

                        GlassLens {
                            id: emojiLens
                            z: -1
                            readonly property bool valid: emojiGrid.currentIndex >= 0 && emojiGrid.currentIndex < emojiGrid.count
                            targetX: valid ? (emojiGrid.currentIndex % 5) * emojiGrid.cellWidth + launcherWindow.s(3) : 0
                            targetY: valid ? Math.floor(emojiGrid.currentIndex / 5) * emojiGrid.cellHeight + launcherWindow.s(3) : 0
                            targetWidth: valid ? Math.max(0, emojiGrid.cellWidth - launcherWindow.s(6)) : 0
                            targetHeight: valid ? Math.max(0, emojiGrid.cellHeight - launcherWindow.s(6)) : 0
                            radius: ThemeBackend.borderRadius
                            forceOpaque: true
                            tintColor: ThemeBackend.text
                            tintAmount: 0
                            tintStrength: 1.0
                            shadow: 0
                            restPress: 0.6
                            followBackdropHover: false
                            fastDuration: 260
                            slowDuration: 260
                        }

                        NumberAnimation {
                            id: emojiScrollAnim
                            target: emojiGrid
                            property: "contentY"
                            duration: 250
                            easing.type: Easing.OutCubic
                        }

                        delegate: Item {
                            id: emojiDelegateRoot
                            width: emojiGrid.cellWidth
                            height: emojiGrid.cellHeight
                            clip: false

                            readonly property bool isSelected: index === emojiGrid.currentIndex
                            readonly property bool lensHandled: isSelected && emojiLens.glassActive

                            opacity: launcherWindow.getItemOpacity(Math.floor(index / 5))
                            transform: Translate {
                                y: launcherWindow.s(15) * (1.0 - launcherWindow.getItemProgress(Math.floor(index / 5)))
                            }

                            Item {
                                id: emojiDelegateContent
                                anchors.fill: parent
                                anchors.margins: launcherWindow.s(3)

                                scale: emojiMa.pressed ? 0.92 : (emojiDelegateRoot.isSelected ? 1.04 : (emojiMa.containsMouse ? 1.02 : 1.0))
                                Behavior on scale {
                                    NumberAnimation { duration: 160; easing.type: Easing.OutBack; easing.overshoot: 1.25 }
                                }

                                Rectangle {
                                    id: emojiBg
                                    anchors.fill: parent
                                    radius: ThemeBackend.borderRadius
                                    color: (emojiGlass.active || emojiDelegateRoot.lensHandled) ? "transparent" : (emojiDelegateRoot.isSelected
                                           ? ThemeBackend.mauve
                                           : (emojiMa.containsMouse ? Qt.alpha(ThemeBackend.surface1, 0.7) : Qt.alpha(ThemeBackend.surface0, 0.45)))

                                    GlassFill {
                                        id: emojiGlass
                                        anchors.fill: parent
                                        radius: parent.radius
                                        allowed: !emojiDelegateRoot.lensHandled
                                        forceOpaque: emojiDelegateRoot.isSelected
                                        tintColor: emojiDelegateRoot.isSelected ? ThemeBackend.text : ThemeBackend.surface0
                                        tintStrength: emojiDelegateRoot.isSelected ? 1.0 : 0.5
                                        tintAmount: emojiDelegateRoot.isSelected ? 0 : 0.25
                                        press: emojiMa.pressed ? 0.8 : (emojiDelegateRoot.isSelected ? 0.6 : (emojiMa.containsMouse ? 0.25 : 0))
                                    }

                                    Behavior on color {
                                        ColorAnimation { duration: 150; easing.type: Easing.OutCubic }
                                    }
                                }

                                ColumnLayout {
                                    anchors.fill: parent
                                    anchors.margins: launcherWindow.s(4)
                                    spacing: launcherWindow.s(1)

                                    Text {
                                        Layout.alignment: Qt.AlignHCenter | Qt.AlignVCenter
                                        text: model.emoji
                                        font.pixelSize: launcherWindow.s(22)
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        Layout.alignment: Qt.AlignHCenter | Qt.AlignBottom
                                        text: model.name
                                        font.family: ThemeBackend.fontFamily
                                        font.pixelSize: launcherWindow.s(9)
                                        font.weight: emojiDelegateRoot.isSelected ? Font.Bold : Font.Normal
                                        color: emojiDelegateRoot.isSelected ? ((emojiGlass.active || emojiDelegateRoot.lensHandled) ? ThemeBackend.text : ThemeBackend.crust) : ThemeBackend.subtext0
                                        elide: Text.ElideRight
                                        horizontalAlignment: Text.AlignHCenter
                                        maximumLineCount: 1

                                        Behavior on color {
                                            ColorAnimation { duration: 150; easing.type: Easing.OutCubic }
                                        }
                                    }
                                }

                                MouseArea {
                                    id: emojiMa
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        launcherWindow.isKeyboardNav = false;
                                        emojiGrid.currentIndex = index;
                                        activateEmoji(index);
                                    }
                                    onEntered: {
                                        if (!launcherWindow.isKeyboardNav) {
                                            emojiGrid.currentIndex = index;
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Item {
                        anchors.centerIn: parent
                        visible: launcherWindow.currentTabIndex === 2 && emojiModel.count === 0
                        width: parent.width
                        height: launcherWindow.s(60)

                        ColumnLayout {
                            anchors.centerIn: parent
                            spacing: launcherWindow.s(6)
                            Text {
                                Layout.alignment: Qt.AlignHCenter
                                text: "🔍"
                                font.pixelSize: launcherWindow.s(24)
                            }
                            Text {
                                Layout.alignment: Qt.AlignHCenter
                                text: typeof I18n !== "undefined" ? I18n.t("applauncher.no_emojis_found", "No emojis found") : "No emojis found"
                                font.family: ThemeBackend.fontFamily
                                font.pixelSize: launcherWindow.s(12)
                                color: ThemeBackend.subtext0
                            }
                        }
                    }
                }
            }
        }
    }
}

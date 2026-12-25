import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import Quickshell
import "../"
import "../reusables"
import "Texto.js" as Texto

Rectangle {

    // Vortex: textos de tiempo en el idioma del shell (antes fijos en inglés)
    function vortexTr(key, fallback, args) {
        if (typeof I18n === "undefined" || !I18n.isReady) return fallback;
        let t = I18n.t(key, args);
        return t === key ? fallback : t;
    }
    id: typeRoot
    width: parent ? parent.width : 0
    implicitHeight: visualItem.implicitHeight
    color: "transparent"

    property var model
    property var root
    property var delegateWrapper
    // Un aviso crítico que pide decidir enseña sus botones de una vez (no escondidos tras la flechita).
    property bool expanded: urgency === 2 && botones.length > 0
    // «default» es picarle a la tarjeta: no lleva botón propio.
    readonly property var botones: delegateWrapper && delegateWrapper.actionArray ? delegateWrapper.actionArray.filter(a => a.id !== "default" && a.id !== "inline-reply") : []
    // Contestar aquí mismo, si la app lo permite (Telegram; los mensajes del cel con KDE Connect)
    readonly property var avisoVivo: delegateWrapper && delegateWrapper.realNotif ? delegateWrapper.realNotif : null
    readonly property bool sePuedeContestar: !!avisoVivo && avisoVivo.hasInlineReply === true
    // La ventana de avisos no tiene el teclado hasta que esto se prende (NotificationPopups.qml)
    property bool contestando: false
    readonly property bool conBorrador: sePuedeContestar && respuesta.text !== ""
    onSePuedeContestarChanged: if (!sePuedeContestar) contestando = false
    function empezarAContestar() {
        contestando = true; // también prende el campo: va antes de darle el foco
        respuesta.forceActiveFocus();
    }
    function dejarDeContestar() {
        contestando = false;
        respuesta.focus = false;
    }
    function contestar() {
        let texto = respuesta.text.trim();
        if (texto === "" || !sePuedeContestar) return;
        let aviso = avisoVivo;
        respuesta.text = "";
        dejarDeContestar();
        aviso.sendInlineReply(texto);
        if (delegateWrapper && typeof delegateWrapper.removeThisNotif === "function") delegateWrapper.removeThisNotif();
    }

    property real expandProgress: expanded ? 1.0 : 0.0
    Behavior on expandProgress {
        enabled: !cardHover.draggingV
        NumberAnimation { duration: 250; easing.type: Easing.OutCubic }
    }

    property bool showIcon: true
    readonly property color mutedText: ThemeBackend.liquidGlass ? ThemeBackend.text : ThemeBackend.subtext1
    readonly property color bodyText: ThemeBackend.liquidGlass ? ThemeBackend.text : ThemeBackend.subtext0
    property int urgency: model && typeof model.urgency !== "undefined" ? model.urgency : 1

    readonly property bool isDragging: cardHover.draggingH || cardHover.draggingV
    readonly property bool isHovered: cardHover.containsMouse || cardHover.pressed || isDragging
    readonly property bool isPopup: delegateWrapper && delegateWrapper.isPopupContext ? true : false

    property color accentColor: urgency === 2 ? ThemeBackend.red : ThemeBackend.blue
    property string fullSummary: ""
    property string fullBody: ""
    property string combinedBodyText: fullBody
    property int msgCount: 1
    readonly property bool canExpand: fullBody.length > 50 || fullBody.indexOf("\n") !== -1 || (typeRoot.botones.length > 0)

    property alias bgContent: bgContainer.data
    property bool iconFullBleed: false
    property alias iconArea: iconContainer.data
    property alias headerArea: headerContentContainer.data
    default property alias faceContent: innerLayout.data

    property bool overrideClick: false
    signal cardClicked()

    property real timestamp: model && model.timestamp ? model.timestamp : Date.now()
    property string timeText: ""

    property bool readState: model && typeof model.read !== "undefined" ? Boolean(model.read) : true
    function forceRead(r) { readState = r; }
    onModelChanged: {
        if (model) {
            readState = typeof model.read !== "undefined" ? Boolean(model.read) : true;
        }
    }

    property bool _soundPlayed: false

    function playPopupSound() {
        if (_soundPlayed) return;
        if (!typeRoot.isPopup) return;
        // Callado (juego, concentración, pantalla compartida): tampoco suena; lo urgente sí.
        if (delegateWrapper && delegateWrapper.isSuppressedByDnd === true) return;
        if (Math.abs(Date.now() - typeRoot.timestamp) > 3000) return;
        let cfg = Config.getSetting("notifications", { "sound": true, "soundFile": "", "dnd": false });
        if (cfg.dnd === true) return;
        let soundEnabled = cfg.sound !== undefined ? cfg.sound : true;
        let soundFile = cfg.soundFile !== undefined ? cfg.soundFile : "";
        // Vortex: las pistas estándar de la notificación mandan sobre el sonido de Ajustes:
        // «suppress-sound» la deja en silencio y «sound-file» trae su propio sonido (el aviso de
        // actualizaciones de Vortex usa el que eligió la persona).
        let hints = (model && model.notif && model.notif.hints) ? model.notif.hints : ({});
        if (hints["suppress-sound"] === true) return;
        let propio = hints["sound-file"] ? String(hints["sound-file"]) : "";
        if (propio.indexOf("file://") === 0) propio = decodeURIComponent(propio.substring(7));
        if (propio !== "") soundFile = propio;
        if (!soundEnabled || soundFile === "") return;

        if (typeof Sounds !== "undefined") {
            _soundPlayed = true;
            Sounds.play(soundFile);
        }
    }

    onDelegateWrapperChanged: Qt.callLater(playPopupSound)
    onIsPopupChanged: {
        if (isPopup) Qt.callLater(playPopupSound);
    }

    // 4.4: lo urgente no se nota solo por el rojo (daltonismo): lleva «Urgente» junto a la hora.
    function updateTimeText() {
        horaSinMarca();
        if (urgency === 2 && timeText !== "") timeText = "󰀦 " + I18n.t("notifications.urgent", "Urgent") + " · " + timeText;
    }

    function horaSinMarca() {
        let now = new Date();
        let notifDate = new Date(timestamp);
        let diffSec = Math.floor((now.getTime() - notifDate.getTime()) / 1000);

        let fmt = (typeof Config !== "undefined" && Config.rawSettings && Config.rawSettings.bar && Config.rawSettings.bar.time && Config.rawSettings.bar.time.format !== undefined) ? Config.rawSettings.bar.time.format : "HH:mm";
        let timePart = "HH:mm";
        if (fmt.includes("hh:")) {
            timePart = Qt.formatDateTime(notifDate, "hh:mm AP");
        } else {
            timePart = Qt.formatDateTime(notifDate, "HH:mm");
        }

        if (diffSec < 60) {
            timeText = I18n.t("datetime.just_now");
            return;
        }

        let diffMin = Math.floor(diffSec / 60);
        if (diffMin < 60) {
            timeText = I18n.t("datetime.minutes_ago", { mins: diffMin });
            return;
        }

        let isSameDay = now.getFullYear() === notifDate.getFullYear() &&
                        now.getMonth() === notifDate.getMonth() &&
                        now.getDate() === notifDate.getDate();

        let yesterday = new Date(now);
        yesterday.setDate(yesterday.getDate() - 1);
        let isYesterday = yesterday.getFullYear() === notifDate.getFullYear() &&
                          yesterday.getMonth() === notifDate.getMonth() &&
                          yesterday.getDate() === notifDate.getDate();

        let diffDays = Math.floor(diffSec / 86400);

        if (isSameDay) {
            timeText = timePart;
        } else if (isYesterday) {
            timeText = I18n.t("datetime.yesterday", { time: timePart });
        } else if (diffDays < 7) {
            // Vortex: el día en el idioma del shell (Qt.formatDateTime siempre sale en inglés)
            let dayName = notifDate.toLocaleDateString(Qt.locale(typeof I18n !== "undefined" ? I18n.qtLocaleName : "en"), "dddd");
            timeText = dayName + " " + timePart;
        } else {
            timeText = Qt.formatDateTime(notifDate, "yyyy-MM-dd ") + timePart;
        }
    }

    Connections {
        target: typeof Config !== "undefined" ? Config : null
        function onSettingsLoaded() { updateTimeText(); }
    }

    Timer {
        interval: 10000
        running: typeRoot.visible && (!typeRoot.Window.window || typeRoot.Window.window.visible)
        repeat: true
        triggeredOnStart: true
        onTriggered: updateTimeText()
    }

    onTimestampChanged: updateTimeText()
    onUrgencyChanged: updateTimeText()
    property real arrive: 0.0

    NumberAnimation {
        id: arriveAnim
        target: typeRoot
        property: "arrive"
        from: 1.0
        to: 0.0
        duration: 900
        easing.type: Easing.OutCubic
    }

    Component.onCompleted: {
        updateTimeText();
        Qt.callLater(playPopupSound);
        if (ThemeBackend.liquidGlass) arriveAnim.start();
    }

    function s(val) { return root && typeof root.s === "function" ? root.s(val) : val; }

    function getActionIcon(idStr, textStr) {
        let i = (idStr || "").toLowerCase();
        let t = (textStr || "").toLowerCase();
        if (i.includes("reply") || t.includes("reply")) return "󰗊";
        if (i.includes("open") || t.includes("open")) return "󰏔";
        if (i.includes("close") || t.includes("close") || i.includes("dismiss") || t.includes("dismiss")) return "󰅖";
        if (i.includes("default")) return "󰍜";
        if (i.includes("accept") || t.includes("accept") || i.includes("join") || t.includes("join")) return "󰄬";
        if (i.includes("decline") || t.includes("decline")) return "󰅖";
        return "󰅂";
    }

    function doClose() {
        var n = delegateWrapper ? delegateWrapper.realNotif : null;
        if (n && typeof n.close === "function") {
            n.close();
        }
        if (delegateWrapper && typeof delegateWrapper.removeThisNotif === "function") {
            delegateWrapper.removeThisNotif();
        }
    }

    RetainableLock {
        object: delegateWrapper && delegateWrapper.realNotif ? delegateWrapper.realNotif : null
        locked: true
    }

    property real dragX: 0
    property real dragY: 0
    property bool isDismissing: false

    NumberAnimation {
        id: cardResetAnim
        target: typeRoot
        property: "dragX"
        from: typeRoot.dragX
        to: 0
        duration: 250
        easing.type: Easing.OutCubic
    }

    NumberAnimation {
        id: cardResetAnimY
        target: typeRoot
        property: "dragY"
        from: typeRoot.dragY
        to: 0
        duration: 250
        easing.type: Easing.OutCubic
    }

    NumberAnimation {
        id: cardDismissAnim
        target: typeRoot
        property: "dragX"
        from: typeRoot.dragX
        duration: 250
        easing.type: Easing.OutQuad
        onFinished: {
            doClose();
        }
    }

    MouseArea {
        id: cardHover
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        cursorShape: Qt.PointingHandCursor
        property real startRootX: 0
        property real startRootY: 0
        property bool draggingH: false
        property bool draggingV: false

        function getTrackingRoot() {
            if (root && typeof root.mapFromItem === "function") return root;
            if (typeRoot.Window && typeRoot.Window.contentItem) return typeRoot.Window.contentItem;
            return typeRoot;
        }

        onPressed: (mouse) => {
            if (mouse.button === Qt.RightButton) return;
            let r = getTrackingRoot();
            let pt = mapToItem(r, mouse.x, mouse.y);
            startRootX = pt.x;
            startRootY = pt.y;
            draggingH = false;
            draggingV = false;
            cardResetAnim.stop();
            cardResetAnimY.stop();
        }

        onPositionChanged: (mouse) => {
            if (!pressed || pressedButtons !== Qt.LeftButton) return;
            let r = getTrackingRoot();
            let pt = mapToItem(r, mouse.x, mouse.y);
            let dx = pt.x - startRootX;
            let dy = pt.y - startRootY;

            if (!draggingH && !draggingV) {
                if (Math.abs(dx) > s(6) && Math.abs(dx) > Math.abs(dy)) {
                    draggingH = true;
                    cardHover.preventStealing = true;
                } else if (Math.abs(dy) > s(6) && Math.abs(dy) >= Math.abs(dx)) {
                    if (typeRoot.canExpand) {
                        draggingV = true;
                        cardHover.preventStealing = true;
                    }
                }
            }

            if (draggingH) {
                typeRoot.dragX = dx;
            } else if (draggingV && typeRoot.canExpand) {
                typeRoot.dragY = dy > 0 ? Math.min(s(3.5), Math.sqrt(dy) * s(0.5)) : 0;
                let targetProg = typeRoot.expanded ? Math.max(0.0, Math.min(1.0, 1.0 + (dy / s(90)))) : Math.max(0.0, Math.min(1.0, dy / s(90)));
                typeRoot.expandProgress = targetProg;
            }
        }

        onReleased: (mouse) => {
            if (mouse.button === Qt.RightButton) {
                let cfg = Config.getSetting("notifications", {});
                if (!cfg || cfg.rightClickClose !== false) {
                    typeRoot.isDismissing = true;
                    typeRoot.doClose();
                }
                return;
            }
            cardHover.preventStealing = false;
            if (draggingH) {
                let threshold = typeRoot.width * 0.18;
                if (Math.abs(typeRoot.dragX) > threshold) {
                    typeRoot.isDismissing = true;
                    cardDismissAnim.from = typeRoot.dragX;
                    cardDismissAnim.to = typeRoot.dragX > 0 ? typeRoot.width * 1.2 : -typeRoot.width * 1.2;
                    cardDismissAnim.start();
                } else {
                    cardResetAnim.from = typeRoot.dragX;
                    cardResetAnim.start();
                }
                draggingH = false;
            } else if (draggingV) {
                cardResetAnimY.from = typeRoot.dragY;
                cardResetAnimY.start();
                if (typeRoot.canExpand) {
                    if (!typeRoot.expanded && typeRoot.expandProgress > 0.35) {
                        typeRoot.expanded = true;
                    } else if (typeRoot.expanded && typeRoot.expandProgress < 0.65) {
                        typeRoot.expanded = false;
                    }
                }
                typeRoot.expandProgress = Qt.binding(() => typeRoot.expanded ? 1.0 : 0.0);
                draggingV = false;
            } else {
                if (typeRoot.readState === false) {
                    typeRoot.forceRead(true);
                    if (model && typeof model.uid !== "undefined") {
                        NotificationManager.markAsRead(model.uid);
                    }
                }

                if (overrideClick) {
                    typeRoot.cardClicked();
                } else {
                    var n = delegateWrapper ? delegateWrapper.realNotif : null;
                    if (n && n.hints && n.hints["x-vortex-abre"] === "avisos") {
                        Quickshell.execDetached(["bash", "-c", "\"" + Caching.serpantinumDir + "/scripts/qs_manager.sh\" open system"]);
                    } else if (n && n.actions && n.actions.length > 0) {
                        var mainAction = null;
                        for (var i = 0; i < n.actions.length; i++) {
                            if (n.actions[i].identifier === "default") {
                                mainAction = n.actions[i];
                                break;
                            }
                        }
                        // Sin acción principal no se escoge una por la persona (podía ser «Apagar»): se enseñan los botones.
                        if (mainAction && typeof mainAction.invoke === "function") {
                            mainAction.invoke();
                        } else if (typeRoot.canExpand) {
                            typeRoot.expanded = true;
                        }
                    }
                }
            }
        }

        onCanceled: {
            cardHover.preventStealing = false;
            if (draggingH) {
                cardResetAnim.from = typeRoot.dragX;
                cardResetAnim.start();
                draggingH = false;
            }
            if (draggingV) {
                cardResetAnimY.from = typeRoot.dragY;
                cardResetAnimY.start();
                typeRoot.expandProgress = Qt.binding(() => typeRoot.expanded ? 1.0 : 0.0);
                draggingV = false;
            }
        }
    }

    Rectangle {
        id: cardShadow
        anchors.fill: parent
        anchors.topMargin: s(1.5) + Math.max(0, typeRoot.dragY * 0.4)
        anchors.bottomMargin: -(s(1.5) + Math.max(0, typeRoot.dragY * 0.4))
        radius: visualItem.radius
        color: Qt.rgba(0, 0, 0, 0.12 + Math.min(0.06, Math.max(0, typeRoot.dragY / s(3.5)) * 0.06))
        visible: !ThemeBackend.glassActive
        scale: visualItem.scale
        opacity: visualItem.opacity
        transform: Translate {
            x: typeRoot.dragX
            y: typeRoot.dragY
        }
    }

    TextMetrics {
        id: timeMetrics
        font.family: ThemeBackend.fontFamily
        font.pixelSize: s(11)
        text: typeRoot.timeText
    }

    TextMetrics {
        id: collapsedSummaryMetrics
        font.family: ThemeBackend.fontFamily
        font.weight: Font.Bold
        font.pixelSize: typeRoot.isPopup ? s(13) : s(12)
        text: typeRoot.fullSummary
    }

    readonly property real availableTopWidth: Math.max(0, cardContent.width - (typeRoot.showIcon ? s(50) : 0))
    readonly property real expandBtnSpace: (typeRoot.canExpand ? s(28) + s(6) : 0)
    readonly property real dotSpace: s(18)
    readonly property bool timeOnNextRowCollapsed: (collapsedSummaryMetrics.width + dotSpace + timeMetrics.width + expandBtnSpace) > availableTopWidth

    readonly property var summaryWords: {
        let s = (typeRoot.fullSummary || "").trim();
        return s.length > 0 ? s.split(/\s+/) : [];
    }
    readonly property string summaryPrefix: {
        if (summaryWords.length > 1) {
            return summaryWords.slice(0, summaryWords.length - 1).join(" ");
        }
        return typeRoot.fullSummary;
    }
    readonly property string summaryLastWord: {
        if (summaryWords.length > 1) {
            return summaryWords[summaryWords.length - 1];
        }
        return "";
    }

    Rectangle {
        id: visualItem
        anchors.fill: parent
        radius: ThemeBackend.borderRadius
        clip: true
        implicitHeight: cardContent.implicitHeight + s(20)

        property color baseColor: typeRoot.readState === false ? Qt.lighter(ThemeBackend.surface1, 1.05) : ThemeBackend.surface1
        color: ThemeBackend.faded((cardHover.pressed && !cardHover.draggingH && !cardHover.draggingV) ? Qt.darker(baseColor, 1.1) : (cardHover.containsMouse && !cardHover.draggingH && !cardHover.draggingV ? Qt.lighter(baseColor, 1.05) : baseColor))

        scale: (cardHover.pressed && !cardHover.draggingH && !cardHover.draggingV) ? 0.98 : 1.0

        WallpaperBlur {
            z: -1
            anchors.fill: parent
            radius: visualItem.radius
            standalone: true
            screenOverride: (typeRoot.root && typeRoot.root.glassScreen) ? typeRoot.root.glassScreen : null
            useSnapshot: !!(typeRoot.root && typeRoot.root.glassScreen)
        }

        Behavior on implicitHeight {
            enabled: !cardHover.draggingV
            NumberAnimation { duration: 250; easing.type: Easing.OutCubic }
        }
        Behavior on color { enabled: !cardHover.draggingH && !cardHover.draggingV; ColorAnimation { duration: 150 } }
        Behavior on scale { enabled: !cardHover.draggingH && !cardHover.draggingV; NumberAnimation { duration: 150; easing.type: Easing.OutQuint } }

        readonly property real dragFraction: Math.min(1.0, Math.abs(typeRoot.dragX) / Math.max(1, typeRoot.width * 0.75))
        transform: [
            Scale {
                origin.x: visualItem.width / 2
                origin.y: visualItem.height / 2
                xScale: ThemeBackend.liquidGlass ? 1.0 - 0.1 * visualItem.dragFraction : 1.0
                yScale: ThemeBackend.liquidGlass ? 1.0 + 0.03 * visualItem.dragFraction : 1.0
            },
            Translate {
                x: typeRoot.dragX
                y: typeRoot.dragY
            }
        ]
        opacity: Math.max(0.0, 1.0 - (Math.abs(typeRoot.dragX) / (typeRoot.width * 0.75)))

        Item {
            id: urgencyGlow
            anchors.fill: parent
            visible: opacity > 0
            opacity: typeRoot.urgency === 2 ? pulseFactor : 0.0

            Behavior on opacity {
                enabled: !pulseAnim.running
                NumberAnimation { duration: 250; easing.type: Easing.OutCubic }
            }

            property real pulseFactor: 1.0
            SequentialAnimation on pulseFactor {
                id: pulseAnim
                running: typeRoot.urgency === 2
                loops: Animation.Infinite
                NumberAnimation { to: 0.40; duration: 1800; easing.type: Easing.InOutSine }
                NumberAnimation { to: 1.0; duration: 1800; easing.type: Easing.InOutSine }
            }

            readonly property color deepRed: {
                let h = ThemeBackend.red.hsvHue;
                let sVal = Math.min(0.95, Math.max(0.80, ThemeBackend.red.hsvSaturation * 2.0));
                let vVal = Math.min(0.85, ThemeBackend.red.hsvValue * 0.88);
                return Qt.hsva(h, sVal, vVal, 1.0);
            }

            Rectangle {
                anchors.fill: parent
                radius: visualItem.radius
                color: Qt.rgba(urgencyGlow.deepRed.r, urgencyGlow.deepRed.g, urgencyGlow.deepRed.b, 0.025)
            }

            Rectangle {
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                height: parent.height * 0.55
                radius: visualItem.radius
                color: "transparent"
                gradient: Gradient {
                    GradientStop { position: 0.0; color: Qt.rgba(urgencyGlow.deepRed.r, urgencyGlow.deepRed.g, urgencyGlow.deepRed.b, 0.11) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
            }

            Rectangle {
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                anchors.right: parent.right
                height: parent.height * 0.55
                radius: visualItem.radius
                color: "transparent"
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "transparent" }
                    GradientStop { position: 1.0; color: Qt.rgba(urgencyGlow.deepRed.r, urgencyGlow.deepRed.g, urgencyGlow.deepRed.b, 0.11) }
                }
            }

            Rectangle {
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                width: parent.width * 0.35
                radius: visualItem.radius
                color: "transparent"
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: Qt.rgba(urgencyGlow.deepRed.r, urgencyGlow.deepRed.g, urgencyGlow.deepRed.b, 0.11) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
            }

            Rectangle {
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.right: parent.right
                width: parent.width * 0.35
                radius: visualItem.radius
                color: "transparent"
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: "transparent" }
                    GradientStop { position: 1.0; color: Qt.rgba(urgencyGlow.deepRed.r, urgencyGlow.deepRed.g, urgencyGlow.deepRed.b, 0.11) }
                }
            }
        }

        Item {
            id: bgContainer
            anchors.fill: parent
        }

        ColumnLayout {
            id: cardContent
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: s(10)
            spacing: s(4)

            RowLayout {
                Layout.fillWidth: true
                spacing: typeRoot.showIcon ? s(10) : 0
                Layout.alignment: Qt.AlignTop
                layoutDirection: I18n.layoutDirection

                Item {
                    Layout.alignment: Qt.AlignTop
                    Layout.preferredWidth: typeRoot.showIcon ? s(40) : 0
                    Layout.preferredHeight: typeRoot.showIcon ? s(40) : 0
                    visible: typeRoot.showIcon

                    readonly property real boxRadius: s(10)
                    readonly property real boxPadding: s(5)

                    Rectangle {
                        anchors.fill: parent
                        anchors.topMargin: s(1.5)
                        anchors.bottomMargin: -s(1.5)
                        radius: parent.boxRadius
                        color: Qt.rgba(0, 0, 0, 0.12)
                        visible: !ThemeBackend.glassActive
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: parent.boxRadius
                        color: iconBoxGlass.active ? "transparent" : ThemeBackend.faded(typeRoot.urgency === 2 ? Qt.tint(ThemeBackend.surface2, Qt.rgba(urgencyGlow.deepRed.r, urgencyGlow.deepRed.g, urgencyGlow.deepRed.b, 0.12)) : ThemeBackend.surface2)

                        Behavior on color { ColorAnimation { duration: 250 } }

                        GlassFill {
                            id: iconBoxGlass
                            anchors.fill: parent
                            radius: parent.radius
                            tintColor: typeRoot.urgency === 2 ? ThemeBackend.red : ThemeBackend.surface2
                            tintAmount: typeRoot.urgency === 2 ? 0.3 : 0.35
                            tintStrength: 1.0
                            pulse: typeRoot.arrive
                        }
                    }

                    Rectangle {
                        id: iconContainer
                        anchors.fill: parent
                        anchors.margins: typeRoot.iconFullBleed ? 0 : parent.boxPadding
                        radius: typeRoot.iconFullBleed ? parent.boxRadius : Math.max(0, parent.boxRadius - parent.boxPadding)
                        color: "transparent"
                        clip: true
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                    Layout.topMargin: -s(3)
                    spacing: 0

                    Item {
                        id: topHeaderRow
                        Layout.fillWidth: true
                        Layout.preferredHeight: {
                            let singleH = s(28);
                            if (typeRoot.timeOnNextRowCollapsed && typeRoot.expandProgress < 1.0) {
                                let twoLineH = collapsedTwoLineContainer.implicitHeight + s(4);
                                return Math.max(singleH, twoLineH) * (1.0 - typeRoot.expandProgress) + singleH * typeRoot.expandProgress;
                            }
                            return singleH;
                        }

                        RowLayout {
                            id: headerContentContainer
                            x: I18n.rtl ? (parent.width - width) : 0
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: s(6)
                            layoutDirection: I18n.layoutDirection
                            opacity: Math.max(0.0, (typeRoot.expandProgress - 0.25) / 0.75)
                            visible: opacity > 0.0
                        }

                        Text {
                            id: collapsedSummary
                            x: I18n.rtl ? (parent.width - width) : 0
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(0, Math.min(implicitWidth, parent.width - typeRoot.expandBtnSpace - timeMetrics.width - typeRoot.dotSpace))
                            horizontalAlignment: I18n.textAlignment
                            text: typeRoot.fullSummary
                            textFormat: Text.PlainText
                            font.family: ThemeBackend.fontFamily
                            font.weight: Font.Bold
                            font.pixelSize: typeRoot.isPopup ? s(13) : s(12)
                            color: ThemeBackend.text
                            elide: Text.ElideRight
                            maximumLineCount: 1
                            opacity: (!typeRoot.timeOnNextRowCollapsed) ? Math.max(0.0, 1.0 - typeRoot.expandProgress * 3.0) : 0.0
                            visible: opacity > 0.0
                        }

                        Text {
                            id: dotLabel
                            x: I18n.rtl ? (collapsedSummary.x - implicitWidth - s(6)) : (collapsedSummary.x + collapsedSummary.width + s(6))
                            anchors.verticalCenter: parent.verticalCenter
                            text: "•"
                            font.family: ThemeBackend.fontFamily
                            font.pixelSize: s(10)
                            color: typeRoot.mutedText
                            opacity: (!typeRoot.timeOnNextRowCollapsed) ? Math.max(0.0, 1.0 - typeRoot.expandProgress * 3.0) : 0.0
                            visible: opacity > 0.0
                        }

                        Text {
                            id: topTimeLabel
                            anchors.verticalCenter: parent.verticalCenter
                            text: typeRoot.timeText
                            font.family: ThemeBackend.fontFamily
                            font.pixelSize: s(11)
                            color: typeRoot.mutedText

                            readonly property real startX: I18n.rtl ? (topHeaderRow.width - collapsedSummary.width - s(12) - dotLabel.implicitWidth - implicitWidth) : (collapsedSummary.width + s(12) + dotLabel.implicitWidth)
                            readonly property real endX: I18n.rtl ? typeRoot.expandBtnSpace : Math.max(0, topHeaderRow.width - typeRoot.expandBtnSpace - implicitWidth)
                            x: typeRoot.timeOnNextRowCollapsed ? endX : (startX + (endX - startX) * typeRoot.expandProgress)

                            opacity: typeRoot.timeOnNextRowCollapsed ? Math.max(0.0, (typeRoot.expandProgress - 0.25) / 0.75) : 1.0
                            visible: opacity > 0.0 && text !== ""
                        }

                        Column {
                            id: collapsedTwoLineContainer
                            x: I18n.rtl ? (expandButton.visible ? expandButton.width + s(6) : 0) : 0
                            width: parent.width - (expandButton.visible ? expandButton.width + s(6) : 0)
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: s(1)
                            opacity: typeRoot.timeOnNextRowCollapsed ? Math.max(0.0, 1.0 - typeRoot.expandProgress * 3.0) : 0.0
                            visible: opacity > 0.0

                            Text {
                                width: parent.width
                                horizontalAlignment: I18n.textAlignment
                                text: typeRoot.summaryPrefix
                                textFormat: Text.PlainText
                                font.family: ThemeBackend.fontFamily
                                font.weight: Font.Bold
                                font.pixelSize: typeRoot.isPopup ? s(13) : s(12)
                                color: ThemeBackend.text
                                elide: Text.ElideRight
                                maximumLineCount: 1
                            }

                            Row {
                                spacing: s(5)
                                width: parent.width
                                layoutDirection: I18n.layoutDirection

                                Text {
                                    text: typeRoot.summaryLastWord
                                    textFormat: Text.PlainText
                                    font.family: ThemeBackend.fontFamily
                                    font.weight: Font.Bold
                                    font.pixelSize: typeRoot.isPopup ? s(13) : s(12)
                                    color: ThemeBackend.text
                                    visible: typeRoot.summaryLastWord !== ""
                                }

                                Text {
                                    text: "•"
                                    font.family: ThemeBackend.fontFamily
                                    font.pixelSize: s(10)
                                    color: typeRoot.mutedText
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: typeRoot.summaryLastWord !== ""
                                }

                                Text {
                                    text: typeRoot.timeText
                                    font.family: ThemeBackend.fontFamily
                                    font.pixelSize: s(11)
                                    color: typeRoot.mutedText
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: typeRoot.timeText !== ""
                                }
                            }
                        }

                        FlipIcon {
                            id: expandButton
                            x: I18n.rtl ? 0 : (parent.width - width)
                            anchors.verticalCenter: parent.verticalCenter
                            visible: typeRoot.canExpand
                            size: s(28)
                            cornerRadius: s(7)
                            accentColor: ThemeBackend.surface2
                            iconColor: isHoveredOrHighlighted ? ThemeBackend.text : typeRoot.mutedText
                            autoToggle: false
                            flipped: typeRoot.expandProgress > 0.5
                            onClicked: typeRoot.expanded = !typeRoot.expanded
                        }
                    }

                    Item {
                        id: expandedSummaryContainer
                        Layout.fillWidth: true
                        Layout.topMargin: -s(2) * typeRoot.expandProgress
                        Layout.preferredHeight: (typeRoot.fullSummary !== "") ? expandedSummary.implicitHeight * Math.min(1.0, typeRoot.expandProgress * 1.1) : 0
                        opacity: Math.max(0.0, (typeRoot.expandProgress - 0.15) / 0.85)
                        visible: opacity > 0.001
                        clip: true

                        Text {
                            id: expandedSummary
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.right: parent.right
                            horizontalAlignment: I18n.textAlignment
                            text: typeRoot.fullSummary
                            textFormat: Text.PlainText
                            font.family: ThemeBackend.fontFamily
                            font.weight: Font.Bold
                            font.pixelSize: typeRoot.isPopup ? s(13) : s(12)
                            color: ThemeBackend.text
                            wrapMode: Text.Wrap
                            maximumLineCount: 6
                            elide: Text.ElideRight
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        Layout.topMargin: -s(1)
                        Layout.preferredHeight: {
                            if (typeRoot.fullBody === "") return 0;
                            let cH = collapsedBody.implicitHeight;
                            let eH = expandedBody.implicitHeight;
                            return cH + (eH - cH) * typeRoot.expandProgress;
                        }
                        clip: true
                        visible: typeRoot.fullBody !== ""

                        Text {
                            id: collapsedBody
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.right: parent.right
                            horizontalAlignment: I18n.textAlignment
                            text: Texto.plano(typeRoot.fullBody)
                            textFormat: Text.PlainText
                            font.family: ThemeBackend.fontFamily
                            font.weight: Font.Normal
                            font.pixelSize: typeRoot.isPopup ? s(12) : s(11)
                            color: typeRoot.bodyText
                            elide: Text.ElideRight
                            maximumLineCount: 1
                            opacity: Math.max(0.0, 1.0 - typeRoot.expandProgress * 2.5)
                            visible: opacity > 0.001
                        }

                        Text {
                            id: expandedBody
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.right: parent.right
                            horizontalAlignment: I18n.textAlignment
                            text: Texto.formato(typeRoot.fullBody)
                            font.family: ThemeBackend.fontFamily
                            font.weight: Font.Normal
                            font.pixelSize: typeRoot.isPopup ? s(12) : s(11)
                            color: typeRoot.bodyText
                            wrapMode: Text.Wrap
                            textFormat: Text.StyledText
                            // Un cuerpo enorme hacía una tarjeta más alta que la pantalla.
                            maximumLineCount: 12
                            elide: Text.ElideRight
                            opacity: Math.max(0.0, (typeRoot.expandProgress - 0.2) / 0.8)
                            visible: opacity > 0.001
                        }
                    }

                    Rectangle {
                        id: campo
                        visible: typeRoot.sePuedeContestar
                        Layout.fillWidth: true
                        Layout.topMargin: s(8)
                        Layout.rightMargin: s(8)
                        Layout.preferredHeight: s(32)
                        radius: height / 2
                        color: ThemeBackend.liquidGlass ? "transparent" : ThemeBackend.surface1
                        border.width: 1
                        border.color: typeRoot.contestando ? ThemeBackend.mauve : ThemeBackend.surface2
                        Behavior on border.color { ColorAnimation { duration: 150 } }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.IBeamCursor
                            onPressed: typeRoot.empezarAContestar()
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: I18n.rtl ? s(3) : s(14)
                            anchors.rightMargin: I18n.rtl ? s(14) : s(3)
                            layoutDirection: I18n.layoutDirection
                            spacing: s(6)

                            TextInput {
                                id: respuesta
                                Layout.fillWidth: true
                                Layout.alignment: Qt.AlignVCenter
                                clip: true
                                maximumLength: 4000
                                font.family: ThemeBackend.fontFamily
                                font.pixelSize: s(12)
                                color: ThemeBackend.text
                                selectionColor: ThemeBackend.mauve
                                selectedTextColor: ThemeBackend.crust
                                selectByMouse: true
                                enabled: typeRoot.contestando
                                onActiveFocusChanged: if (!activeFocus && focus && !Window.active) typeRoot.dejarDeContestar()
                                horizontalAlignment: text === "" && I18n.rtl ? TextInput.AlignRight : TextInput.AlignLeft
                                activeFocusOnTab: true
                                Keys.onReturnPressed: typeRoot.contestar()
                                Keys.onEnterPressed: typeRoot.contestar()
                                Keys.onEscapePressed: event => { typeRoot.dejarDeContestar(); event.accepted = true; }

                                Text {
                                    anchors.fill: parent
                                    visible: respuesta.text === "" && respuesta.preeditText === ""
                                    text: I18n.t("notifications.reply", "Reply…")
                                    font: respuesta.font
                                    color: ThemeBackend.tenue
                                    elide: Text.ElideRight
                                    horizontalAlignment: I18n.textAlignment
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }

                            Rectangle {
                                readonly property bool listo: respuesta.text.trim() !== ""
                                Layout.preferredWidth: s(26)
                                Layout.preferredHeight: s(26)
                                Layout.alignment: Qt.AlignVCenter
                                radius: height / 2
                                color: listo ? ThemeBackend.mauve : ThemeBackend.surface2
                                Behavior on color { ColorAnimation { duration: 150 } }

                                Text {
                                    anchors.centerIn: parent
                                    text: "󰒊"
                                    rotation: I18n.rtl ? 180 : 0
                                    font.family: ThemeBackend.iconFont
                                    font.pixelSize: s(13)
                                    color: parent.listo ? ThemeBackend.crust : ThemeBackend.tenue
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: parent.listo ? typeRoot.contestar() : typeRoot.empezarAContestar()
                                }
                            }
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        Layout.preferredHeight: innerLayout.implicitHeight * typeRoot.expandProgress
                        opacity: Math.max(0.0, (typeRoot.expandProgress - 0.2) / 0.8)
                        visible: opacity > 0.001
                        clip: true

                        ColumnLayout {
                            id: innerLayout
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.right: parent.right
                            spacing: s(2)
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        Layout.preferredHeight: (typeRoot.botones.length > 0) ? (actionLayout.implicitHeight + s(12)) * typeRoot.expandProgress : 0
                        opacity: Math.max(0.0, (typeRoot.expandProgress - 0.2) / 0.8)
                        visible: opacity > 0.001
                        clip: true

                        RowLayout {
                            id: actionLayout
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.topMargin: s(10)
                            anchors.leftMargin: I18n.rtl ? s(8) : 0
                            anchors.rightMargin: I18n.rtl ? 0 : s(8)
                            spacing: s(8)
                            layoutDirection: I18n.layoutDirection

                            Item {
                                Layout.fillWidth: true
                            }

                            Repeater {
                                model: typeRoot.botones
                                delegate: ClickButton {
                                    readonly property bool isPrimary: index === 0
                                    Layout.minimumWidth: s(84)
                                    Layout.preferredHeight: s(28)
                                    cornerRadius: s(6)
                                    horizontalPadding: s(12)
                                    buttonText: modelData.text || I18n.t("notifications.types.default.action")
                                    textFontSize: typeRoot.isPopup ? s(12) : s(11)
                                    buttonIcon: typeRoot.getActionIcon(modelData.id, modelData.text)
                                    iconFontSize: s(11)
                                    accentColor: isPrimary ? typeRoot.accentColor : ThemeBackend.surface2
                                    textColor: isPrimary ? ThemeBackend.crust : typeRoot.mutedText
                                    onTriggered: {
                                        var n = delegateWrapper ? delegateWrapper.realNotif : null;
                                        if (n && n.actions) {
                                            for (var i = 0; i < n.actions.length; i++) {
                                                if (n.actions[i].identifier === modelData.id) {
                                                    n.actions[i].invoke();
                                                    break;
                                                }
                                            }
                                        }
                                        if (delegateWrapper && typeof delegateWrapper.removeThisNotif === "function") {
                                            delegateWrapper.removeThisNotif();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import QtQuick.Effects
import Quickshell
import Quickshell.Wayland
import "../reusables"
import "../"

PanelWindow {
    id: polkitWindow

    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: PolkitService.isActive ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    visible: PolkitService.isActive
    color: PolkitService.isActive ? Qt.rgba(0, 0, 0, 0.55) : "transparent"

    property var rootObj
    function s(val) {
        return (rootObj && typeof rootObj.s === "function") ? rootObj.s(val) : val;
    }

    property real crLarge: ThemeBackend.borderRadius
    property real crMedium: Math.max(0, ThemeBackend.borderRadius - 2)
    property real crSmall: Math.max(0, ThemeBackend.borderRadius - 4)

    property real toolbarHeight: s(32)
    property real actionHeight: s(42)
    property bool isAuthenticating: false

    function grabInputFocus() {
        passwordInput.forceInputFocus();
    }

    // Vacía el campo sin hacer ruido (clear() suena a tecla).
    function olvidarContrasena() {
        passwordInput.text = "";
    }

    // También al cerrarse: si no, la contraseña se quedaba escrita en la memoria del shell hasta el
    // siguiente permiso.
    onVisibleChanged: {
        polkitWindow.isAuthenticating = false;
        polkitWindow.olvidarContrasena();
        if (visible) focusRetryTimer.restart();
    }

    Timer {
        id: focusRetryTimer
        interval: 50
        repeat: false
        onTriggered: {
            polkitWindow.grabInputFocus();
        }
    }

    Shortcut {
        sequence: "Escape"
        enabled: polkitWindow.visible
        onActivated: PolkitService.cancel()
    }

    Shortcut {
        sequences: ["Return", "Enter"]
        enabled: polkitWindow.visible && passwordInput.text.length > 0
        onActivated: polkitWindow.submitPassword()
    }

    function submitPassword() {
        if (!PolkitService.flow || polkitWindow.isAuthenticating) return;
        // Si PAM aún no pregunta, no se manda nada: marcarlo como «revisando» dejaba el diálogo trabado.
        polkitWindow.isAuthenticating = PolkitService.submit(passwordInput.text);
    }

    Connections {
        target: PolkitService

        function onRequestStarted() {
            polkitWindow.isAuthenticating = false;
            passwordInput.clear();
            focusRetryTimer.restart();
        }

        // Nuevo intento o segundo dato: el campo vuelve vacío, activo y con el teclado (estaba escondido
        // mientras se revisaba y perdía el foco).
        function onResponseNeeded() {
            polkitWindow.isAuthenticating = false;
            polkitWindow.olvidarContrasena();
            focusRetryTimer.restart();
        }

        function onAuthenticationFailed() {
            polkitWindow.isAuthenticating = false;
            passwordInput.clear();
            passwordInput.markError();
            focusRetryTimer.restart();
        }
    }

    MouseArea {
        anchors.fill: parent
        onClicked: PolkitService.cancel()
    }

    Rectangle {
        id: dialogCard
        anchors.centerIn: parent
        width: s(520)
        implicitHeight: cardLayout.implicitHeight + (polkitWindow.s(18) * 2)
        color: ThemeBackend.base
        radius: polkitWindow.crLarge

        layer.enabled: true
        layer.effect: MultiEffect {
            shadowEnabled: true
            shadowColor: Qt.rgba(0, 0, 0, 0.4)
            shadowVerticalOffset: polkitWindow.s(4)
            shadowBlur: 0.5
        }

        MouseArea {
            anchors.fill: parent
            onClicked: {}
        }

        ColumnLayout {
            id: cardLayout
            anchors.fill: parent
            anchors.margins: polkitWindow.s(18)
            spacing: polkitWindow.s(14)

            RowLayout {
                Layout.fillWidth: true
                spacing: polkitWindow.s(12)
                layoutDirection: I18n.layoutDirection

                Rectangle {
                    Layout.preferredWidth: polkitWindow.s(44)
                    Layout.preferredHeight: polkitWindow.s(44)
                    Layout.alignment: Qt.AlignTop
                    radius: polkitWindow.crMedium
                    color: ThemeBackend.surface0

                    Text {
                        anchors.centerIn: parent
                        text: {
                            if (!PolkitService.flow || !PolkitService.flow.iconName) return "󰌾";
                            let name = PolkitService.flow.iconName.toLowerCase();
                            if (name.indexOf("lock") !== -1 || name.indexOf("auth") !== -1) return "󰌾";
                            if (name.indexOf("system") !== -1 || name.indexOf("package") !== -1) return "󰏗";
                            if (name.indexOf("drive") !== -1 || name.indexOf("disk") !== -1) return "󰋊";
                            if (name.indexOf("network") !== -1) return "󰖩";
                            return "󰌾";
                        }
                        font.family: ThemeBackend.iconFont
                        font.pixelSize: polkitWindow.s(22)
                        color: ThemeBackend.mauve
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignVCenter
                    spacing: polkitWindow.s(3)

                    Text {
                        text: PolkitService.titulo
                        textFormat: Text.PlainText
                        color: ThemeBackend.text
                        font.family: ThemeBackend.fontFamily
                        font.pixelSize: polkitWindow.s(14)
                        font.weight: Font.Bold
                        wrapMode: Text.Wrap
                        horizontalAlignment: I18n.textAlignment
                        Layout.fillWidth: true
                    }

                    Text {
                        text: PolkitService.detalle
                        textFormat: Text.PlainText
                        color: ThemeBackend.subtext0
                        font.family: ThemeBackend.fontFamily
                        font.pixelSize: polkitWindow.s(12)
                        wrapMode: Text.Wrap
                        horizontalAlignment: I18n.textAlignment
                        Layout.fillWidth: true
                    }

                    // El comando que va a correr, para que se vea (en letra de terminal y tenue).
                    Text {
                        visible: PolkitService.comandoCorto !== ""
                        text: PolkitService.comandoCorto
                        // Texto tal cual: con HTML, un comando podía esconder parte de sí mismo.
                        textFormat: Text.PlainText
                        color: ThemeBackend.overlay0 !== undefined ? ThemeBackend.overlay0 : ThemeBackend.subtext0
                        font.family: "monospace"
                        font.pixelSize: polkitWindow.s(10.5)
                        elide: Text.ElideRight
                        horizontalAlignment: I18n.textAlignment
                        Layout.fillWidth: true
                        Layout.topMargin: polkitWindow.s(2)
                    }
                }

                CloseButton {
                    Layout.preferredWidth: polkitWindow.toolbarHeight
                    Layout.preferredHeight: polkitWindow.toolbarHeight
                    Layout.alignment: Qt.AlignTop
                    cornerRadius: polkitWindow.crSmall
                    iconFontSize: polkitWindow.s(14)
                    accentColor: ThemeBackend.surface1
                    onClicked: PolkitService.cancel()
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: errorText.implicitHeight + polkitWindow.s(12)
                radius: polkitWindow.crSmall
                color: Qt.alpha(ThemeBackend.red, 0.12)
                visible: PolkitService.errorMessage !== ""

                RowLayout {
                    anchors.fill: parent
                    anchors.margins: polkitWindow.s(6)
                    spacing: polkitWindow.s(8)
                    layoutDirection: I18n.layoutDirection

                    Text {
                        text: "󰅚"
                        font.family: ThemeBackend.iconFont
                        font.pixelSize: polkitWindow.s(14)
                        color: ThemeBackend.red
                    }

                    Text {
                        id: errorText
                        text: PolkitService.errorMessage
                        color: ThemeBackend.red
                        font.family: ThemeBackend.fontFamily
                        font.pixelSize: polkitWindow.s(12)
                        font.weight: Font.Medium
                        wrapMode: Text.Wrap
                        horizontalAlignment: I18n.textAlignment
                        Layout.fillWidth: true
                    }
                }
            }

            PasswordInput {
                id: passwordInput
                Layout.fillWidth: true
                Layout.preferredHeight: polkitWindow.toolbarHeight + polkitWindow.s(6)
                visible: !PolkitService.flow || PolkitService.flow.isResponseRequired !== false

                baseColor: ThemeBackend.surface0
                accentColor: ThemeBackend.mauve
                textColor: ThemeBackend.text
                subTextColor: ThemeBackend.subtext0
                errorColor: ThemeBackend.red
                busyColor: ThemeBackend.peach

                cornerRadius: polkitWindow.crSmall
                horizontalPadding: polkitWindow.s(10)
                verticalPadding: polkitWindow.s(4)

                fontFamily: ThemeBackend.fontFamily
                fontPixelSize: polkitWindow.s(13)

                showLockIcon: true
                showSubmitButton: true
                lockButtonSize: polkitWindow.toolbarHeight + polkitWindow.s(2)

                hasError: PolkitService.errorMessage !== ""
                isBusy: polkitWindow.isAuthenticating

                placeholderText: {
                    if (PolkitService.flow && PolkitService.flow.inputPrompt) {
                        let p = PolkitService.flow.inputPrompt.trim();
                        if (p.endsWith(":")) p = p.slice(0, -1);
                        return p;
                    }
                    return typeof I18n !== "undefined" ? I18n.t("polkit.password_placeholder") : "Password";
                }

                onAccepted: polkitWindow.submitPassword()
            }
        }
    }
}

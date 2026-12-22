import QtQuick
import QtQuick.Layouts
import "../../"
import "../../reusables"
import "../../reusables/guide"

SettingsBlob {
    id: section
    required property var tab
    readonly property var rootObj: tab.rootObj
    property alias latInput: latInput
    property alias lonInput: lonInput
    property bool coordenadasMal: false

    // «19,43» (con coma) vale igual que «19.43». Devuelve "" si no es un número dentro del límite.
    function coordenada(texto, limite) {
        let t = String(texto).trim().replace(",", ".");
        let n = Number(t);
        return t !== "" && !isNaN(n) && Math.abs(n) <= limite ? String(n) : "";
    }

    function aplicar() {
        let lat = section.coordenada(latInput.text, 90);
        let lon = section.coordenada(lonInput.text, 180);
        section.coordenadasMal = lat === "" || lon === "";
        if (!section.coordenadasMal) Location.setManual(lat, lon);
    }

    SettingsRow {
        rootObj: section.tab.rootObj
        icon: "󰍎"
        title: I18n.t("guide.general.location.title")
        description: section.coordenadasMal
            ? I18n.t("guide.general.location.invalid", "Those coordinates don't work: latitude goes from -90 to 90 and longitude from -180 to 180 (e.g. 19.43 and -99.13)")
            : I18n.t("guide.general.location.desc")
        descriptionColor: section.coordenadasMal ? ThemeBackend.red : ThemeBackend.subtext0
        wrapText: true
        searchKeywords: "location coordinates city latitude longitude gps"
        showDivider: section.tab.isLocEditOpen
        dividerColor: Qt.alpha(ThemeBackend.surface1, 0.2)
        innerSpacing: section.tab.isLocEditOpen ? rootObj.s(12) : 0
        Behavior on innerSpacing { NumberAnimation { duration: 250; easing.type: Easing.OutCubic } }

        LoaderIcon {
            id: detectLoader
            Layout.preferredWidth: rootObj.s(32)
            Layout.preferredHeight: rootObj.s(32)
            Layout.alignment: Qt.AlignVCenter
            running: Location.isDetecting
            visible: Location.isDetecting
            accentColor: ThemeBackend.mauve
        }

        ClickButton {
            implicitHeight: rootObj.s(32)
            buttonText: I18n.t("guide.general.location.autodetect") || "Auto-detect" // Vortex: traducido
            buttonIcon: "󰢹"
            accentColor: ThemeBackend.surface0
            textColor: ThemeBackend.text
            cornerRadius: ThemeBackend.borderRadius
            horizontalPadding: rootObj.s(12)
            iconFontSize: rootObj.s(15)
            textFontSize: rootObj.s(12)
            onTriggered: {
                section.tab.isLocEditOpen = false;
                Location.detectAuto();
            }
        }

        IconButton {
            Layout.preferredWidth: rootObj.s(32)
            Layout.preferredHeight: rootObj.s(32)
            cornerRadius: ThemeBackend.borderRadius
            buttonIcon: "󰏫"
            iconFontSize: rootObj.s(16)
            accentColor: section.tab.isLocEditOpen ? ThemeBackend.surface1 : ThemeBackend.surface0
            textColor: section.tab.isLocEditOpen ? ThemeBackend.mauve : ThemeBackend.text
            onClicked: section.tab.isLocEditOpen = !section.tab.isLocEditOpen
        }

        ClickButton {
            implicitHeight: rootObj.s(32)
            buttonText: Location.city
            buttonIcon: "󰍎"
            accentColor: ThemeBackend.surface0
            textColor: ThemeBackend.text
            cornerRadius: ThemeBackend.borderRadius
            horizontalPadding: rootObj.s(12)
            iconFontSize: rootObj.s(15)
            textFontSize: rootObj.s(12)
            onTriggered: section.tab.openLocationPopup()
        }

        bottomContent: [
            RowLayout {
                Layout.fillWidth: true
                spacing: rootObj.s(12)
                clip: true
                visible: section.tab.isLocEditOpen || opacity > 0.01
                opacity: section.tab.isLocEditOpen ? 1.0 : 0.0
                property real openProgress: section.tab.isLocEditOpen ? 1 : 0
                Layout.preferredHeight: implicitHeight * openProgress
                Behavior on opacity { NumberAnimation { duration: 250; easing.type: Easing.OutCubic } }
                Behavior on openProgress { NumberAnimation { duration: 250; easing.type: Easing.OutCubic } }

                Input {
                    id: latInput
                    Layout.fillWidth: true
                    placeholderText: I18n.t("guide.general.location.latitude") || "Latitude" // Vortex: traducido
                    text: Location.latitude !== 0.0 ? Location.latitude.toString() : (Location.locationData.latitude !== undefined ? Location.locationData.latitude.toString() : "")
                    baseColor: ThemeBackend.surface0
                    accentColor: ThemeBackend.mauve
                    textColor: ThemeBackend.text
                    subTextColor: ThemeBackend.subtext0
                    borderColor: Qt.alpha(ThemeBackend.surface2, 0.6)
                    cornerRadius: ThemeBackend.borderRadius
                    horizontalPadding: rootObj.s(12)
                    verticalPadding: rootObj.s(6)
                    fontPixelSize: rootObj.s(12)
                    onAccepted: section.aplicar()
                }

                Input {
                    id: lonInput
                    Layout.fillWidth: true
                    placeholderText: I18n.t("guide.general.location.longitude") || "Longitude" // Vortex: traducido
                    text: Location.longitude !== 0.0 ? Location.longitude.toString() : (Location.locationData.longitude !== undefined ? Location.locationData.longitude.toString() : "")
                    baseColor: ThemeBackend.surface0
                    accentColor: ThemeBackend.mauve
                    textColor: ThemeBackend.text
                    subTextColor: ThemeBackend.subtext0
                    borderColor: Qt.alpha(ThemeBackend.surface2, 0.6)
                    cornerRadius: ThemeBackend.borderRadius
                    horizontalPadding: rootObj.s(12)
                    verticalPadding: rootObj.s(6)
                    fontPixelSize: rootObj.s(12)
                    onAccepted: section.aplicar()
                }

                ClickButton {
                    Layout.preferredHeight: rootObj.s(32)
                    buttonText: I18n.t("guide.general.location.apply") || "Apply" // Vortex: traducido
                    accentColor: ThemeBackend.mauve
                    textColor: ThemeBackend.crust
                    cornerRadius: ThemeBackend.borderRadius
                    horizontalPadding: rootObj.s(16)
                    textFontSize: rootObj.s(12)
                    onTriggered: section.aplicar()
                }
            }
        ]
    }
}

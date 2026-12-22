pragma Singleton
import QtQuick
QtObject {
    property string currentLang: "es"
    property bool rtl: false
    property int layoutDirection: Qt.LeftToRight
    property int textAlignment: Text.AlignLeft
    function t(k, d) { return typeof d === "string" ? d : k; }
}

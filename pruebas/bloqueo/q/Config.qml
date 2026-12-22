pragma Singleton
import QtQuick
QtObject {
    property var ajustes: ({})
    signal settingsLoaded()
    function getSetting(k, d) { return ajustes[k] !== undefined ? ajustes[k] : d; }
    function setSetting(k, v) {}
}

pragma Singleton
import QtQuick

QtObject {
    property var monitors: []
    // Las filas tal cual de «hyprctl monitors all -j», y cómo estaba cada pantalla antes de apagarla.
    property var hyprland: []
    property var apagados: ({})
    property var widgetMonitors: []
    property var widgetsMap: ({})
}

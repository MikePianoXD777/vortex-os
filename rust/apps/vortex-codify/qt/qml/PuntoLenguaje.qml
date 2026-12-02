// Una bolita de color según la extensión del archivo (como los íconos de archivo de un editor).
import QtQuick

Rectangle {
    id: raiz
    property string nombre: ""
    readonly property string ext: nombre.indexOf(".") >= 0 ? nombre.substring(nombre.lastIndexOf(".") + 1).toLowerCase() : ""
    readonly property var colores: ({
        "vx": "#ffffff", "py": "#5b8def", "rs": "#e8875a", "c": "#7a9cc6", "h": "#7a9cc6", "cpp": "#e06c9a",
        "hpp": "#e06c9a", "go": "#56c8e8", "js": "#f0d75a", "ts": "#4f8fd8", "java": "#e8875a", "lua": "#6a6ae8",
        "sh": "#4ade80", "bash": "#4ade80", "md": "#a3a3a3", "json": "#f5c97a", "toml": "#c98a5a", "yaml": "#d96f6f",
        "yml": "#d96f6f", "html": "#e8875a", "css": "#5b8def", "qml": "#4ade80", "rb": "#e05555", "php": "#8e9bff",
        "txt": "#666666"
    })
    width: 7
    height: 7
    radius: 3.5
    color: colores[ext] || "#555555"
}

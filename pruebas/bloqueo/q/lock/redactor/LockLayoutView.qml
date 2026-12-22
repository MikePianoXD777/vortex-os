import QtQuick
// Solo el campo de contraseña, cargado igual que en el de verdad: «ctx» llega después de crearlo.
Item {
    id: view
    property string scope: "screen"
    property var ctx: null
    property real reveal: 1
    property real coreLeft: 0
    property real coreRight: 0
    property var passwordItem: null
    readonly property var passwordInput: view.passwordItem ? view.passwordItem.input : null
    Loader {
        width: 380
        height: 44
        source: view.scope === "panel" ? "elements/LockPasswordElement.qml" : ""
        onLoaded: {
            item.ctx = Qt.binding(() => view.ctx);
            view.passwordItem = item;
        }
    }
}

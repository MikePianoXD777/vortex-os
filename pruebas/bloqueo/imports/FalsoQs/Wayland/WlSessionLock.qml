import QtQuick
import FalsoQs
// «A» vive en la ventana de la prueba (recibe las teclas); los demás monitores, en ventanas propias.
Item {
    id: s
    property bool locked: false
    property bool secure: false
    property Component surface
    property var vivas: ({})
    function acomodar() {
        let quiero = locked ? Registro.monitores : [];
        for (let n in vivas) if (quiero.indexOf(n) === -1) {
            let v = vivas[n]; delete vivas[n]; v.sup.destroy(); if (v.win) v.win.destroy();
        }
        for (let n of quiero) if (!vivas[n]) {
            let win = n === "A" ? null : otra.createObject(null);
            vivas[n] = { win: win, sup: surface.createObject(win ? win.contentItem : Registro.ventana, { screen: { name: n } }) };
        }
    }
    onLockedChanged: {
        if (locked) { Registro.vecesBloqueado++; tic.restart(); } else secure = false;
        if (!locked || !Registro.negarBloqueo) acomodar();
    }
    Timer { id: tic; interval: 20; onTriggered: if (Registro.negarBloqueo) s.locked = false; else if (s.locked) s.secure = true }
    Connections { target: Registro; function onMonitoresChanged() { s.acomodar(); } }
    Component { id: otra; Window { width: 1920; height: 1080; visible: true; flags: Qt.WindowDoesNotAcceptFocus } }
}

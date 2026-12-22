import QtQuick
import FalsoQs
Item {
    id: p
    property var command: []
    property bool running: false
    property var stdout: null
    signal exited(int exitCode, int exitStatus)
    signal started()
    function salir(codigo) { tic.stop(); running = false; exited(codigo, 0); }
    onRunningChanged: {
        if (!running) {
            if (tic.running) { tic.stop(); exited(15, 1); }
            return;
        }
        Registro.comandos = Registro.comandos.concat([command.join(" ")]);
        tic.restart();
    }
    Timer {
        id: tic
        interval: 5
        onTriggered: {
            let c = p.command[0];
            if (p.stdout) {
                p.stdout.text = c === "hyprctl" ? JSON.stringify({ keyboards: [{ capsLock: false }, { capsLock: Registro.mayus }] }) : "";
                p.stdout.streamFinished();
            }
            if (c === "test") p.salir(1);
            else if (c === "grep") p.salir(Registro.conHuella ? 0 : 1);
            else p.salir(0);
        }
    }
}

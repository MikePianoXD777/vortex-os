import QtQuick
import FalsoQs
// Como el de Quickshell 0.3: abort() no emite «completed», y «completed» sale antes de soltar la sesión.
Item {
    id: c
    property bool active: false
    property string config: "login"
    property string configDirectory: "/etc/pam.d"
    property string message: ""
    property bool messageIsError: false
    property bool responseRequired: false
    signal pamMessage()
    signal completed(int result)
    signal error(int error)
    property string _dada: ""
    property bool _cerrada: false
    function start() {
        if (active) return true;
        active = true;
        Registro.sesiones++;
        // pam_faillock (preauth) decide al empezar la sesión, no al recibir la contraseña.
        _cerrada = Registro.cuentaCerrada;
        empezar.restart();
        return true;
    }
    function abort() { empezar.stop(); fin.stop(); active = false; responseRequired = false; message = ""; }
    function respond(t) {
        if (!active || !responseRequired) { console.warn("PamContext response was ignored"); return; }
        _dada = t;
        Registro.respuestas = Registro.respuestas.concat([t]);
        if (!Registro.colgado) fin.restart();
    }
    function acabar(r) { completed(r); abort(); }
    function decir(m, pide) { message = m; responseRequired = pide; pamMessage(); }
    Timer {
        id: empezar
        interval: 5
        onTriggered: {
            if (Registro.erroresAlEmpezar > 0) { Registro.erroresAlEmpezar--; c.error(0); c.acabar(2); return; }
            for (let a of Registro.avisos) c.decir(a, false);
            if (c.active) c.decir("Password: ", true);
        }
    }
    Timer { id: fin; interval: Registro.demora; onTriggered: c.acabar(c._dada === Registro.clave && !c._cerrada ? 0 : 1) }
}

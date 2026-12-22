pragma Singleton
import QtQuick
// Lo que la prueba le dice al Quickshell de mentira y lo que este anota.
QtObject {
    property var comandos: []            // cada execDetached y cada Process
    property var ventana: null           // donde se dibuja el monitor «A»
    property var monitores: ["A"]
    property bool negarBloqueo: false
    property int vecesBloqueado: 0
    property bool mayus: false
    property bool conHuella: false       // hay pam_fprintd en /etc/pam.d
    // PAM: contraseña buena, avisos antes de preguntar, y fallas
    property string clave: "secreto"
    property var avisos: []
    property bool cuentaCerrada: false
    property int demora: 30
    property bool colgado: false
    property int erroresAlEmpezar: 0
    property var respuestas: []
    property var polkit: null
    property int sesiones: 0
    function hubo(texto) { return comandos.some(c => c.indexOf(texto) !== -1); }
}

import QtQuick
import FalsoQs
// La prueba maneja «flujo» como lo haría polkit: pide, falla, vuelve a pedir o termina.
Item {
    id: a
    property bool isActive: false
    property bool isRegistered: true
    property var flow: null
    signal authenticationRequestStarted()
    Component.onCompleted: Registro.polkit = a
    property QtObject flujo: QtObject {
        property string message: "Authentication is needed to run `/usr/bin/pacman -Syu' as the super user"
        property string iconName: ""
        property bool isResponseRequired: false
        property string inputPrompt: ""
        property string supplementaryMessage: ""
        property bool supplementaryIsError: false
        property var enviadas: []
        signal authenticationSucceeded()
        signal authenticationFailed()
        signal authenticationRequestCancelled()
        function submit(v) {
            if (!isResponseRequired) return;
            enviadas = enviadas.concat([v]);
            isResponseRequired = false;
            inputPrompt = "";
        }
        function cancelAuthenticationRequest() { a.cerrar(); authenticationRequestCancelled(); }
    }
    function pedir(texto) { flujo.inputPrompt = texto; flujo.isResponseRequired = true; }
    function abrir() { flow = flujo; isActive = true; authenticationRequestStarted(); }
    function cerrar() { isActive = false; flow = null; }
}

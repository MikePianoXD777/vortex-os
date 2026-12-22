import QtQuick
import QtTest
import FalsoQs
import "../"
import "../polkit"
import "../reusables"

Item {
    id: escena
    width: 1920
    height: 1080
    Polkit { id: dialogo }

    TestCase {
        name: "Permisos"
        when: windowShown
        property var agente: Registro.polkit
        function campo(de) {
            for (let h of de.children) {
                if (h instanceof PasswordInput) return h;
                let r = campo(h);
                if (r) return r;
            }
            return null;
        }
        function teclear(texto) { for (let c of texto) keyClick(c); }
        function init() { PolkitService.isActive; agente = Registro.polkit; agente.flujo.enviadas = []; agente.flujo.isResponseRequired = false; agente.flujo.inputPrompt = ""; }
        function cleanup() { agente.cerrar(); }

        function test_1_no_guarda_la_contrasena() {
            agente.abrir(); agente.pedir("Password: "); wait(120);
            teclear("clave"); keyClick(Qt.Key_Return);
            compare(agente.flujo.enviadas, ["clave"]);
            agente.flujo.authenticationSucceeded(); agente.cerrar();
            wait(20);
            compare(campo(dialogo).text, "");
        }
        function test_2_otro_intento_sin_dar_clic() {
            agente.abrir(); agente.pedir("Password: "); wait(120);
            teclear("mala"); keyClick(Qt.Key_Return);
            wait(50);
            agente.flujo.authenticationFailed();
            wait(300);   // polkit tarda en abrir la sesión nueva
            agente.pedir("Password: "); wait(120);
            teclear("clave"); keyClick(Qt.Key_Return);
            compare(agente.flujo.enviadas, ["mala", "clave"]);
        }
        function test_3_segundo_dato() {
            agente.abrir(); agente.pedir("Password: "); wait(120);
            teclear("clave"); keyClick(Qt.Key_Return);
            wait(50);
            agente.pedir("Codigo: "); wait(120);
            verify(!dialogo.isAuthenticating);
            teclear("123"); keyClick(Qt.Key_Return);
            compare(agente.flujo.enviadas, ["clave", "123"]);
        }
        function test_4_enter_antes_de_tiempo() {
            agente.abrir(); wait(120);
            campo(dialogo).text = "x";
            dialogo.submitPassword();
            verify(!dialogo.isAuthenticating, "no se queda revisando algo que nadie recibió");
        }
        function test_5_escape_cancela() {
            agente.abrir(); agente.pedir("Password: "); wait(120);
            teclear("clave"); keyClick(Qt.Key_Return); wait(20);
            keyClick(Qt.Key_Escape);
            tryVerify(() => !agente.isActive);
        }
    }
}

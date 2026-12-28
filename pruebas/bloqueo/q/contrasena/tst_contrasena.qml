import QtQuick
import QtTest
import FalsoQs
import "../"
import "../lock"
import "../polkit"
import "../reusables"

// La casilla de contraseña no enseña, no copia y, en el bloqueo, tampoco pega.
Item {
    id: escena
    width: 1920
    height: 1080

    Component { id: fabrica; Lock {} }
    Component { id: casilla; PasswordInput { width: 400; height: 40 } }
    Component { id: panel; Item {} }
    Polkit { id: dialogo }
    TextEdit { id: otro; y: 900; width: 300; height: 30 }
    TextInput { id: primaria; y: 940; width: 300; height: 30; selectByMouse: true }   // arrastrar llena la primaria

    TestCase {
        name: "Contrasena"
        when: windowShown
        property var lock: null
        property var sesion: null
        property var suelta: null
        readonly property bool conSeleccion: Qt.platform.pluginName === "xcb"

        function buscar(de, es) {
            for (let h of de.children) {
                if (es(h)) return h;
                let r = buscar(h, es);
                if (r) return r;
            }
            return null;
        }
        function entrada(campo) { return buscar(campo, h => h instanceof TextInput); }
        function teclear(texto) { for (let c of texto) keyClick(c); }
        function copiarDeFuera(texto) { otro.text = texto; otro.selectAll(); otro.copy(); otro.deselect(); }
        function portapapeles() { otro.text = ""; otro.paste(); return otro.text; }

        function init() {
            failOnWarning(/ReferenceError:/);
            Config.ajustes = ({}); Config.escritos = [];
            otro.text = "";
        }
        function cleanup() {
            if (lock) { Registro.monitores = []; wait(20); lock.destroy(); lock = null; wait(50); }
            if (suelta) { suelta.destroy(); suelta = null; }
            if (Registro.polkit) Registro.polkit.cerrar();
        }

        function bloquear() {
            Registro.comandos = []; Registro.monitores = ["A"]; Registro.ventana = escena;
            Registro.negarBloqueo = false; Registro.clave = "secreto"; Registro.cuentaCerrada = false; Registro.demora = 30;
            Registro.colgado = false; Registro.erroresAlEmpezar = 0; Registro.respuestas = [];
            lock = fabrica.createObject(escena);
            for (let h of lock.data) if (h && h.vivas !== undefined) sesion = h;
            wait(60);
            lock.lockStatic();
            tryVerify(() => sesion.secure);
            wait(450);
            let p = sesion.vivas["A"].sup.children[0];
            tryVerify(() => p.passwordInput !== null);
            return p.passwordInput;
        }
        function nueva() {
            suelta = casilla.createObject(escena);
            suelta.forceInputFocus();
            wait(50);
            return suelta;
        }
        function candado(campo) { mouseClick(campo, 4 + campo.lockButtonSize / 2, campo.height / 2); wait(50); }

        function test_1_bloqueo_el_candado_no_ensena() {
            Config.ajustes = ({ "inputs.passwordReveal": true });   // lo que quedó guardado antes
            let campo = bloquear();
            verify(!campo.isRevealed, "un ajuste viejo no la enseña");
            teclear("secreto");
            candado(campo);
            verify(!campo.isRevealed, "clic en el candado");
            campo.toggleReveal(); campo.revealAll(); campo.isRevealed = true;
            verify(!campo.isRevealed, "ni por código");
            Config.settingsLoaded();
            verify(!campo.isRevealed);
            teclear("x");
            compare(campo.text, "secretox", "el candado deja el foco en la casilla");
            verify(Config.escritos.indexOf("inputs.passwordReveal") < 0, "no guarda nada");
        }
        function sinPegar(campo, pegar) {
            teclear("ab");
            tryVerify(() => entrada(campo).visible);
            wait(600);   // el panel entra con animación
            copiarDeFuera("PEGADO");
            campo.forceInputFocus();
            pegar(campo);
            wait(50);
            // Lo que de verdad se manda es lo del TextInput: el clic central cambia ese sin avisar al resto.
            compare(entrada(campo).text, "ab");
            compare(campo.text, "ab");
        }
        function test_2a_bloqueo_sin_ctrl_v() { sinPegar(bloquear(), c => keyClick(Qt.Key_V, Qt.ControlModifier)); }
        function test_2b_bloqueo_sin_shift_insert() { sinPegar(bloquear(), c => keyClick(Qt.Key_Insert, Qt.ShiftModifier)); }
        function test_2c_bloqueo_sin_clic_central() {
            if (!conSeleccion) skip("sin selección primaria en esta plataforma");
            // La selección primaria se deja puesta antes de bloquear (después, el bloqueo tapa todo lo demás).
            primaria.text = "PEGADO";
            primaria.forceActiveFocus();
            mouseDrag(primaria, 1, primaria.height / 2, 200, 0);
            primaria.selectAll();
            wait(50);
            otro.text = "";
            mouseClick(otro, 5, 5, Qt.MiddleButton);
            compare(otro.text, "PEGADO", "la primaria está puesta");
            sinPegar(bloquear(), c => {
                let e = entrada(c);
                mouseClick(e, e.width / 2, e.height / 2, Qt.MiddleButton);
            });
        }
        function test_3_no_se_copia_ni_se_corta() {
            let campo = nueva();
            let teclas = [[Qt.Key_C, Qt.ControlModifier], [Qt.Key_Insert, Qt.ControlModifier],
                          [Qt.Key_X, Qt.ControlModifier], [Qt.Key_Delete, Qt.ShiftModifier]];
            for (let ver of [false, true]) {
                for (let t of teclas) {
                    campo.clear();
                    if (ver) campo.revealAll();
                    copiarDeFuera("centinela");
                    campo.forceInputFocus();
                    teclear("clave");
                    entrada(campo).selectAll();
                    keyClick(t[0], t[1]);
                    let visto = portapapeles();
                    verify(visto.indexOf("clave") < 0, "tecla " + t[0] + " dejó: " + visto);
                }
                campo.clear();
                campo.forceInputFocus();
                teclear("clave");
                entrada(campo).copy();
                entrada(campo).cut();
                verify(portapapeles().indexOf("clave") < 0, "ni por código");
            }
        }
        function test_4_seleccionar_no_la_manda_a_la_seleccion_primaria() {
            let campo = nueva();
            if (!conSeleccion) skip("sin selección primaria en esta plataforma");
            teclear("clave");
            let e = entrada(campo);
            mouseDrag(e, 0, e.height / 2, e.width, 0);
            entrada(campo).selectAll();
            wait(50);
            otro.text = "";
            otro.forceActiveFocus();
            mouseClick(otro, 5, 5, Qt.MiddleButton);
            wait(50);
            verify(otro.text.indexOf("clave") < 0, "la primaria trae: " + otro.text);
            compare(entrada(campo).echoMode, TextInput.Password);
        }
        function test_5_en_lo_demas_sigue_pegando_y_enviando() {
            let campo = nueva();
            copiarDeFuera("larga-del-gestor");
            campo.forceInputFocus();
            keyClick(Qt.Key_V, Qt.ControlModifier);
            compare(campo.text, "larga-del-gestor", "fuera del bloqueo se puede pegar");
            entrada(campo).cursorPosition = 0;
            teclear("x");
            compare(campo.text, "xlarga-del-gestor", "el cursor sigue funcionando");
        }
        function test_campo_respeta_contenedor_deshabilitado() {
            const contenedor = createTemporaryObject(panel, escena);
            const campo = createTemporaryObject(casilla, contenedor);
            verify(campo.enabled);
            contenedor.enabled = false;
            verify(!campo.enabled);
            contenedor.enabled = true;
            verify(campo.enabled);
        }
        function test_6_ver_no_se_guarda() {
            Config.ajustes = ({ "inputs.passwordReveal": true });
            let campo = nueva();
            verify(!campo.isRevealed, "nace oculta");
            teclear("abc");
            candado(campo);
            verify(campo.isRevealed, "fuera del bloqueo el candado sí enseña");
            compare(Config.escritos.indexOf("inputs.passwordReveal"), -1);
            campo.clear();
            verify(!campo.isRevealed, "clear() la vuelve a ocultar");
        }
        function test_7_permisos_vuelve_oculta() {
            let agente = Registro.polkit;
            PolkitService.isActive;
            agente.abrir(); agente.pedir("Password: "); wait(120);
            let campo = buscar(dialogo, h => h instanceof PasswordInput);
            campo.revealAll();
            agente.cerrar(); wait(50);
            agente.abrir(); agente.pedir("Password: "); wait(120);
            verify(!campo.isRevealed);
        }
    }
}

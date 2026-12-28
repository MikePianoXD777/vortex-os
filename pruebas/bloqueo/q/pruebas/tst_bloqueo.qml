import QtQuick
import QtTest
import FalsoQs
import "../"
import "../lock"

Item {
    id: escena
    width: 1920
    height: 1080

    Component { id: fabrica; Lock {} }

    TestCase {
        name: "Bloqueo"
        when: windowShown
        property var lock: null
        property var ui: null
        property var sesion: null

        // Los id de Lock.qml no salen del archivo: se llega por las superficies.
        function pantalla(n) { return sesion.vivas[n].sup.children[0]; }

        function init() {
            failOnWarning(/ReferenceError:/);
            Registro.comandos = []; Registro.monitores = ["A"]; Registro.ventana = escena;
            Registro.negarBloqueo = false; Registro.vecesBloqueado = 0; Registro.mayus = false; Registro.conHuella = false;
            Registro.clave = "secreto"; Registro.avisos = []; Registro.cuentaCerrada = false; Registro.demora = 30;
            Registro.colgado = false; Registro.erroresAlEmpezar = 0; Registro.respuestas = []; Registro.sesiones = 0;
            lock = fabrica.createObject(escena);
            sesion = null;
            for (let h of lock.data) if (h && h.vivas !== undefined) sesion = h;
            verify(sesion);
            wait(60);
        }
        function cleanup() { Registro.monitores = []; wait(20); lock.destroy(); wait(50); }

        function bloquear() {
            lock.lockStatic();
            tryVerify(() => sesion.secure);
            ui = pantalla("A").lockUI;
            wait(450);
        }
        function teclear(texto) { for (let c of texto) keyClick(c); }
        function abierta() { return !sesion.locked; }

        function test_bloquear_cierra_vista() {
            const antes = VistaController.cierres;
            bloquear();
            compare(VistaController.cierres, antes + 1);
        }

        function test_01_de_corrido_no_pierde_letras() {
            bloquear();
            teclear("secreto");
            compare(ui.passwordText, "secreto");
            keyClick(Qt.Key_Return);
            tryVerify(abierta);
            compare(Registro.respuestas, ["secreto"]);
        }
        function test_02_el_espacio_solo_despierta() {
            bloquear();
            keyClick(Qt.Key_Space);
            verify(ui.inputActive);
            compare(ui.passwordText, "");
            keyClick(Qt.Key_Space);
            keyClick(Qt.Key_Space);
            compare(ui.passwordText, "", "los espacios de más tampoco cuentan");
            teclear("sec reto");
            compare(ui.passwordText, "sec reto", "adentro sí es una letra");
        }
        function test_03_el_espacio_despierta_otra_vez() {
            bloquear();
            keyClick(Qt.Key_Space);
            wait(50);
            keyClick(Qt.Key_Escape);
            verify(!ui.inputActive);
            wait(300);
            keyClick(Qt.Key_Space);
            verify(ui.inputActive, "abre");
            compare(ui.passwordText, "");
            keyClick(Qt.Key_Escape);
            wait(300);
            keyClick(Qt.Key_Return);
            verify(ui.inputActive, "Enter también abre el panel");
        }
        function test_04_una_letra_suelta_se_olvida() {
            bloquear();
            keyClick("j");
            compare(ui.passwordText, "j");
            wait(2200);
            compare(ui.passwordText, "");
            teclear("secreto");
            keyClick(Qt.Key_Return);
            tryVerify(abierta);
        }
        function test_05_teclas_sin_letra() {
            bloquear();
            keyClick(Qt.Key_Delete);
            compare(ui.passwordText, "");
            keyClick(Qt.Key_K, Qt.ControlModifier);
            compare(ui.passwordText, "");
        }
        function test_06_durante_la_cortina() {
            lock.lock();
            tryVerify(() => sesion.locked);
            ui = pantalla("A").lockUI;
            verify(pantalla("A").isPlayingIntro);
            teclear("sec");
            tryVerify(() => !pantalla("A").isPlayingIntro, 2000);
            wait(50);
            teclear("reto");
            compare(ui.passwordText, "secreto");
            keyClick(Qt.Key_Return);
            tryVerify(abierta);
        }
        function test_07_monitor_nuevo_a_media_contrasena() {
            lock.lock();
            tryVerify(() => sesion.secure);
            ui = pantalla("A").lockUI;
            tryVerify(() => !pantalla("A").isPlayingIntro, 2000);
            teclear("sec");
            Registro.monitores = ["A", "B"];
            wait(30);
            verify(!pantalla("B").isPlayingIntro, "sin cortina (enseñaba el escritorio)");
            compare(pantalla("B").contentReveal, 1);
            tryVerify(() => pantalla("B").passwordInput !== null);
            compare(pantalla("B").passwordInput.text, "sec");
            pantalla("B").passwordInput.insertText("r");
            compare(ui.passwordText, "secr");
            Registro.monitores = ["A"];
            wait(30);
            // El teclado se lo pasa el compositor al monitor que queda
            escena.Window.window.requestActivate();
            tryVerify(() => escena.Window.active);
            teclear("eto");
            compare(ui.passwordText, "secreto");
            keyClick(Qt.Key_Return);
            tryVerify(abierta);
        }
        function test_08_sin_monitores_al_desbloquear() {
            bloquear();
            teclear("secreto");
            keyClick(Qt.Key_Return);
            tryVerify(() => lock.isUnlocking);
            Registro.monitores = [];
            tryVerify(abierta, 3000, "la animación ya no termina: lo hace el seguro");
        }
        function test_09_contrasena_mala_y_cuenta_bloqueada() {
            bloquear();
            teclear("mala");
            keyClick(Qt.Key_Return);
            tryVerify(() => ui.failed);
            compare(ui.passwordText, "");
            compare(ui.pwFailures, 1);
            compare(ui.aviso, "");
            // Al tercer error faillock cierra la cuenta
            Registro.avisos = ["The account is locked due to 3 failed logins.", "(10 minutes left to unlock)"];
            Registro.cuentaCerrada = true;
            teclear("mala");
            wait(500);
            keyClick(Qt.Key_Return);
            tryVerify(() => ui.aviso.indexOf("10 minutes") !== -1, 3000, "se dice por qué no entra y cuánto falta");
            tryVerify(() => !ui.authenticating);
            // Pasó el plazo: la sesión de PAM abierta empezó bloqueada, pero la buena entra a la primera
            Registro.avisos = []; Registro.cuentaCerrada = false;
            teclear("secreto");
            keyClick(Qt.Key_Return);
            tryVerify(abierta, 3000);
        }
        function test_10_volver_de_suspender_a_media_revision() {
            bloquear();
            Registro.demora = 600;
            teclear("secreto");
            keyClick(Qt.Key_Return);
            wait(100);
            verify(ui.authenticating);
            lock.restartAuth();
            lock.restartAuth();
            tryVerify(abierta, 3000, "no se tira la contraseña ni se traba en «Autenticando…»");
        }
        function test_11_pam_colgado() {
            bloquear();
            Registro.colgado = true;
            teclear("secreto");
            keyClick(Qt.Key_Return);
            wait(28000);
            verify(ui.authenticating);
            tryVerify(() => !ui.authenticating, 4000);
            verify(ui.aviso !== "");
            compare(ui.passwordText, "secreto", "no hay que escribirla otra vez");
            Registro.colgado = false;
            wait(100);
            keyClick(Qt.Key_Return);
            tryVerify(abierta, 3000);
        }
        function test_12_pam_con_error() {
            Registro.erroresAlEmpezar = 2;
            bloquear();
            compare(ui.pwFailures, 0, "un error de PAM no es una contraseña mala");
            teclear("secreto");
            keyClick(Qt.Key_Return);
            tryVerify(abierta, 9000);
            verify(Registro.sesiones <= 6);
        }
        function test_13_no_se_queda_la_contrasena() {
            bloquear();
            teclear("secreto");
            keyClick(Qt.Key_Return);
            tryVerify(abierta);
            compare(ui.passwordText, "");
            compare(lock.pendingPassword, "");
            for (let c of Registro.comandos) verify(c.indexOf("secreto") === -1);
        }
        function test_14_bloqueo_negado() {
            Registro.negarBloqueo = true;
            lock.lockStatic();
            tryVerify(() => Registro.vecesBloqueado >= 2, 2000, "lo vuelve a pedir");
            verify(!Registro.hubo("notify"));
            Registro.negarBloqueo = false;
            tryVerify(() => sesion.secure && sesion.vivas["A"] && sesion.vivas["A"].sup, 3000);
            // Y si nunca se puede, lo dice
            ui = pantalla("A").lockUI;
            wait(450);
            teclear("secreto"); keyClick(Qt.Key_Return);
            tryVerify(abierta);
            Registro.negarBloqueo = true;
            lock.lockStatic();
            tryVerify(() => Registro.hubo("No se pudo bloquear"), 6000);
            wait(1000);
            verify(!sesion.locked);
        }
        function test_15_se_suelta_solo() {
            bloquear();
            sesion.locked = false;
            tryVerify(() => sesion.locked, 2000, "se vuelve a bloquear");
        }
        function test_16_desbloquear_no_vuelve_a_bloquear() {
            bloquear();
            teclear("secreto"); keyClick(Qt.Key_Return);
            tryVerify(abierta);
            wait(1200);
            verify(!sesion.locked);
            compare(Registro.vecesBloqueado, 1);
        }
        function test_17_mayus() {
            bloquear();
            Registro.mayus = true;
            keyClick(Qt.Key_CapsLock);
            tryVerify(() => ui.capsLock);
            Registro.mayus = false;
            keyClick(Qt.Key_CapsLock);
            tryVerify(() => !ui.capsLock);
        }
        function test_18_una_captura_un_bloqueo() {
            lock.lock();
            lock.lockStatic();
            wait(100);
            compare(Registro.vecesBloqueado, 1);
            verify(lock.staticLock);
            tryVerify(() => Registro.hubo("touch"), 4000, "queda la marca para retomar el bloqueo");
        }
        function test_19_a_medias_se_olvida() {
            bloquear();
            teclear("sec");
            wait(16000);
            compare(ui.passwordText, "sec");
            verify(ui.inputActive);
            tryVerify(() => !ui.inputActive, 16000);
            compare(ui.passwordText, "");
        }
    }
}

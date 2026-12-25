import QtQuick
import QtQuick.Window
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Hyprland
import Quickshell.Services.Pam
import Quickshell.Services.UPower
import "../"

Scope {
    id: root

    property string freezeTimestamp: ""
    property bool staticLock: false
    property bool isUnlocking: false
    property int resumeRevision: 0
    property int shownSurfaces: 0
    // 4.0: al desbloquear el bloqueo del arranque sale la bienvenida (bienvenida/Bienvenida.qml).
    property bool bienvenidaPendiente: false
    signal desbloqueoAlEntrar()

    property int connectedScreenCount: 1
    property bool fingerprintAvailable: false
    property bool fpUnsupported: false
    property bool fpHolding: false
    property bool fpGotInfo: false
    property bool fpAborting: false
    property bool pwAborting: false
    property string pendingPassword: ""
    property bool fpBlocked: false
    property int fpResumeRetries: 0
    property bool noFpPamReady: false
    // PAM pide huella (o Howdy, llave USB…) en algún archivo. Sin eso no se abre la sesión de PAM del lector.
    property bool fpEnPam: true
    // Lo que dice PAM antes de pedir la contraseña («La cuenta está bloqueada… quedan 10 minutos»).
    property var pwMensajes: []
    property bool cuentaBloqueada: false
    property int pamErrores: 0
    // Una captura en curso: el bloqueo ya se pidió y falta que termine grim (o su límite de 500 ms).
    property bool esperandoCaptura: false
    // La sesión debe estar bloqueada: solo lo apaga completeUnlock. Si el compositor suelta el bloqueo por
    // su cuenta (o lo niega), se vuelve a pedir en vez de dejar la sesión abierta.
    property bool debeEstarBloqueado: false
    property int reintentosBloqueo: 0
    // La cortina de entrada ya pasó: un monitor que se conecta después entra directo.
    property bool introDone: false
    property string defaultPamDir: ""
    property string defaultPamConfig: ""
    readonly property string noFpPamDir: Caching.getRunDir("lock") + "/pam"
    readonly property int passwordLockoutMs: 30000
    readonly property var lockscreenSettings: Config.getSetting("lockscreen", { "fingerprintEnabled": true, "attemptLimitEnabled": false, "passwordMaxAttempts": 5, "fingerprintMaxAttempts": 5 })
    readonly property bool fingerprintEnabled: lockscreenSettings.fingerprintEnabled !== false
    readonly property bool attemptLimitEnabled: lockscreenSettings.attemptLimitEnabled === true
    readonly property int passwordMaxAttempts: Math.max(1, Math.round(Number(lockscreenSettings.passwordMaxAttempts) || 5))
    readonly property int fingerprintMaxAttempts: Math.max(1, Math.round(Number(lockscreenSettings.fingerprintMaxAttempts) || 5))

    readonly property bool isDesktop: UPower.displayDevice.ready ? !UPower.displayDevice.isLaptopBattery : SystemInfo.isDesktop
    readonly property int batCap: UPower.displayDevice.ready ? Math.round(UPower.displayDevice.percentage * 100) : 0
    readonly property string batPercent: batCap + "%"
    readonly property string batStatus: UPower.displayDevice.ready ? (UPower.displayDevice.state === UPowerDeviceState.FullyCharged ? "Full" : (UPower.displayDevice.state === UPowerDeviceState.Charging ? "Charging" : "Unknown")) : "Unknown"
    readonly property bool isCharging: UPower.displayDevice.ready && (UPower.displayDevice.state === UPowerDeviceState.Charging || UPower.displayDevice.state === UPowerDeviceState.FullyCharged)
    readonly property string batIcon: isCharging ? "󰂄" : (batCap > 20 ? "󰁹" : "󰂃")

    readonly property color batDynamicColor: {
        if (batCap <= 15 && !isCharging) return ThemeBackend.red;
        if (batCap <= 25 && !isCharging) return ThemeBackend.peach;
        if (isCharging) return ThemeBackend.green;
        return ThemeBackend.text;
    }

    function updateScreenCount() {
        root.connectedScreenCount = Quickshell.screens ? Quickshell.screens.length : 1;
    }

    function txt(clave, es, en) {
        let v = I18n.t(clave, "");
        return v !== "" ? v : (I18n.currentLang === "es" ? es : en);
    }

    Component.onCompleted: {
        SystemInfo.fetch();
        root.updateScreenCount();
        // 4.2: si la marca «locked» sigue ahí, el shell anterior murió (o se reinició) con la pantalla
        // bloqueada: se vuelve a bloquear luego luego. Antes se borraba la marca y Hyprland se quedaba en
        // «lockscreen app died». La marca vive en $XDG_RUNTIME_DIR, así que un reinicio de la PC la quita.
        relockProbe.running = true;
        root.defaultPamDir = pam.configDirectory;
        root.defaultPamConfig = pam.config;
        noFpPamBuilder.running = true;
        fpProbe.running = true;
        pamServiceProbe.running = true;
    }

    // Al cerrar el shell la marca se queda: si estaba bloqueado, el que arranque después vuelve a bloquear.
    // Solo se quita al desbloquear (completeUnlock y onLockedChanged).

    Process {
        id: relockProbe
        command: ["test", "-f", Caching.getRunDir("lock") + "/locked"]
        onExited: (exitCode, exitStatus) => {
            if (exitCode === 0) relockTimer.start();
        }
    }

    // Un respiro para que los monitores y PAM estén listos; estático porque una captura ahora sería la
    // pantalla roja de Hyprland.
    Timer {
        id: relockTimer
        interval: 150
        onTriggered: {
            console.info("lock: el shell anterior se cerró con la pantalla bloqueada; vuelvo a bloquear");
            root.lockStatic();
        }
    }

    Connections {
        target: Quickshell
        function onScreensChanged() {
            root.updateScreenCount();
            // Se fue un monitor que todavía no pintaba: los que quedan ya pueden contar como bloqueados.
            root.markLockedWhenShown();
        }
    }

    Process {
        id: grimLockSnapProcess
        property string timeStamp: ""
        property var screenNames: []

        command: {
            let ts = timeStamp;
            let dir = Caching.getRunDir("screenshot");
            let cmd = "dir=\"" + dir + "\"; mkdir -p \"$dir\"; ";
            let mons = screenNames;
            if (mons && mons.length > 0) {
                for (let i = 0; i < mons.length; i++) {
                    let m = mons[i];
                    cmd += "grim -o \"" + m + "\" -l 0 \"$dir/lock_freeze_" + m + "_" + ts + ".png\" & ";
                }
                cmd += "wait; ";
                let firstMon = mons[0];
                cmd += "ln -sf \"$dir/lock_freeze_" + firstMon + "_" + ts + ".png\" \"$dir/lock_freeze_default_" + ts + ".png\" 2>/dev/null || cp -f \"$dir/lock_freeze_" + firstMon + "_" + ts + ".png\" \"$dir/lock_freeze_default_" + ts + ".png\" 2>/dev/null || true;";
            } else {
                cmd += "grim -l 0 \"$dir/lock_freeze_default_" + ts + ".png\" || exit 1;";
            }
            return ["bash", "-c", cmd];
        }

        onExited: (exitCode) => {
            // Ya se bloqueó sin esperarla (tardó de más o llegó un bloqueo estático): no repetir doLock.
            if (!root.esperandoCaptura) return;
            grimTimeoutTimer.stop();
            if (exitCode === 0) {
                root.freezeTimestamp = timeStamp;
            } else {
                root.freezeTimestamp = "";
            }
            root.doLock();
        }
    }

    Timer {
        id: grimTimeoutTimer
        interval: 500
        repeat: false
        onTriggered: {
            root.doLock();
            grimLockSnapProcess.running = false;
        }
    }

    Process {
        id: pamServiceProbe
        command: [
            "bash",
            "-c",
            "test -e \"${1:-/etc/pam.d}/serpantinum\"",
            "pam-probe",
            pam.configDirectory
        ]
        onExited: (exitCode) => {
            if (exitCode === 0) {
                pam.config = "serpantinum";
                fpPam.config = "serpantinum";
                root.defaultPamConfig = "serpantinum";
            }
            // Ya con la config de PAM elegida: ¿se entró desde el arranque?
            alEntrar.running = true;
        }
    }

    // Vortex 4.0: el login es el bloqueo del shell. Al prender la PC, greetd entra directo a la sesión y
    // deja la marca «vortex-bloquear-al-entrar» (config/greeter/entrar): el shell arranca bloqueado y la
    // contraseña se pone aquí, sin una pantalla de login aparte. La marca se borra al leerla, así que
    // reiniciar el shell después no vuelve a bloquear.
    Process {
        id: alEntrar
        command: ["sh", "-c", "f=\"${XDG_RUNTIME_DIR:-/tmp}/vortex-bloquear-al-entrar\"; [ -e \"$f\" ] && rm -f \"$f\" && echo si"]
        stdout: StdioCollector {
            onStreamFinished: if (this.text.trim() === "si") {
                root.bienvenidaPendiente = true;
                root.lockStatic();
            }
        }
    }

    Process {
        id: noFpPamBuilder
        command: ["bash", Caching.serpantinumDir + "/scripts/system/pam_without_fingerprint.sh", root.defaultPamDir, root.noFpPamDir, "serpantinum"]
        onExited: (exitCode) => root.noFpPamReady = exitCode === 0
    }

    // Sin lector en PAM, la sesión de PAM «de la huella» era otra de contraseña: no servía de nada y, con la
    // cuenta bloqueada por intentos, tomaba el aviso por una huella y se reiniciaba cada segundo.
    Process {
        id: fpProbe
        command: ["grep", "-rqsiE", "fprint|howdy|pam_python|u2f|yubi|biometr|pam_face", root.defaultPamDir || "/etc/pam.d"]
        onExited: (exitCode) => { if (exitCode === 1) root.fpEnPam = false; }
    }

    Timer {
        id: fingerprintRestartTimer
        interval: 1000
        repeat: false
        onTriggered: root.startFingerprint()
    }

    Timer {
        id: fingerprintSettleTimer
        interval: 1700
        repeat: false
        onTriggered: {
            if (lockUI.fpState === "failed") lockUI.fpState = "ready";
        }
    }

    Timer {
        id: fingerprintUnlockTimer
        interval: 500
        repeat: false
        onTriggered: root.finishUnlock()
    }

    Timer {
        id: passwordStartTimer
        interval: 3000
        repeat: false
        onTriggered: root.startPassword(true)
    }

    Timer {
        id: passwordLockoutTimer
        interval: root.passwordLockoutMs
        repeat: false
        onTriggered: {
            lockUI.lockedOut = false;
            lockUI.pwFailures = 0;
            lockUI.failed = false;
            lockUI.statusText = I18n.t("lock.status.locked");
            root.startPassword(false);
        }
    }

    Timer {
        id: passwordRetryTimer
        interval: 350
        repeat: false
        onTriggered: root.startPassword(false)
    }

    // PAM no pudo ni preguntar: con más calma, para no lanzar procesos sin parar.
    Timer {
        id: passwordErrorTimer
        interval: 2500
        onTriggered: root.startPassword(true)
    }

    // PAM colgado (un módulo que no contesta): sin esto el campo se quedaba en «Autenticando…» para siempre.
    Timer {
        id: pamColgadoTimer
        interval: 30000
        running: lockUI.authenticating
        onTriggered: {
            console.warn("lock: PAM no contestó en 30 s; empiezo otra sesión");
            root.pendingPassword = "";
            root.abortPassword();
            lockUI.aviso = root.txt("lock.status.no_answer", "El sistema no respondió. Presiona Enter para intentar otra vez.", "The system did not answer. Press Enter to try again.");
            root.startPassword(true);
        }
    }

    // Con la cuenta bloqueada por intentos (faillock), PAM decide al empezar la sesión: hay que volver a
    // preguntarle para saber cuánto falta y para que se quite el aviso cuando ya se puede.
    Timer {
        interval: 20000
        repeat: true
        running: rootLock.locked && root.cuentaBloqueada && !lockUI.authenticating && !root.isUnlocking
        onTriggered: {
            root.abortPassword();
            root.startPassword(true);
        }
    }

    // La letra con que se despertó la pantalla: si en 2 s no le sigue otra, era para despertarla y se
    // olvida. Quien teclea su contraseña de corrido no pierde nada.
    Timer {
        id: teclaDespertarTimer
        property string letra: ""
        interval: 2000
        onTriggered: if (!lockUI.authenticating && lockUI.passwordText === letra) lockUI.passwordText = ""
    }

    // Si el monitor se desconecta a media animación de desbloqueo, nadie llamaba a completeUnlock.
    Timer {
        id: unlockSafetyTimer
        interval: 1500
        onTriggered: if (root.isUnlocking) root.completeUnlock()
    }

    // El bloqueo se pidió y no está (el compositor lo negó o lo soltó): se pide otra vez.
    Timer {
        id: reintentoBloqueoTimer
        interval: 700
        onTriggered: {
            if (!root.debeEstarBloqueado || rootLock.locked) return;
            if (root.reintentosBloqueo < 3) {
                root.reintentosBloqueo++;
                console.warn("lock: el bloqueo no quedó puesto; intento " + root.reintentosBloqueo);
                root.staticLock = true;
                root.freezeTimestamp = "";
                root.doLock();
                return;
            }
            root.debeEstarBloqueado = false;
            root.reintentosBloqueo = 0;
            root.borrarMarca();
            Quickshell.execDetached(["serpantinum-core", "notify", "--app", I18n.t("syspanel.actions.system_name"), "--urgency", "critical", "--icon", "dialog-warning", "--",
                root.txt("lock.error.title", "No se pudo bloquear la pantalla", "The screen could not be locked"),
                root.txt("lock.error.body", "Tu sesión sigue abierta. Intenta otra vez o cierra sesión.", "Your session is still open. Try again or log out.")]);
        }
    }

    // La marca «locked» sale cuando todos los monitores pintaron el bloqueo; si uno no pinta (apagado o
    // recién desconectado) sale de todos modos: sin ella, el shell no retoma el bloqueo si se cae.
    Timer {
        id: marcaTimer
        interval: 3000
        onTriggered: if (rootLock.secure) root.ponerMarca()
    }

    // Bloq Mayús: se le pregunta a Hyprland al abrir el panel y cada vez que se toca esa tecla.
    Process {
        id: mayusProbe
        command: ["hyprctl", "devices", "-j"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    lockUI.capsLock = (JSON.parse(this.text).keyboards || []).some(k => k.capsLock === true);
                } catch (e) {}
            }
        }
    }
    Timer {
        id: mayusTimer
        interval: 60
        onTriggered: {
            if (mayusProbe.running) mayusTimer.restart();
            else mayusProbe.running = true;
        }
    }
    function revisarMayus() {
        if (rootLock.locked && Compositor.name === "hyprland") mayusTimer.restart();
    }

    function esAvisoDeCuenta(mensaje) {
        return /account is locked|failed login|unlock|bloque|\(\d+ /i.test(String(mensaje || ""));
    }

    function markFingerprintUnsupported() {
        if (root.fpResumeRetries > 0 && !root.fpGotInfo && root.fingerprintEnabled && !root.fpBlocked && rootLock.locked && !root.isUnlocking) {
            root.fpResumeRetries--;
            root.fpHolding = false;
            root.fpUnsupported = false;
            fingerprintRestartTimer.restart();
            return;
        }
        root.fpUnsupported = true;
        root.fpHolding = false;
        root.fingerprintAvailable = false;
        fingerprintRestartTimer.stop();
        root.startPassword(true);
    }

    function startFingerprint() {
        if (!root.fingerprintEnabled || !root.fpEnPam) {
            root.fpUnsupported = true;
            root.startPassword(true);
            return;
        }
        if (root.fpUnsupported || root.fpBlocked || !rootLock.locked || root.isUnlocking || fpPam.active) return;
        if (lockUI.fpState === "success") return;
        root.fpGotInfo = false;
        root.fpAborting = false;
        fpPam.start();
    }

    function usesNoFpPassword() {
        return (!root.fingerprintEnabled || root.fpBlocked || root.fpResumeRetries > 0) && root.noFpPamReady;
    }

    function applyPasswordConfig() {
        // Dos errores seguidos de PAM con la nuestra: se prueba también con la de «login».
        if (root.pamErrores >= 2 && root.pamErrores % 2 === 0) {
            pam.configDirectory = root.defaultPamDir;
            pam.config = "login";
            return;
        }
        if (root.usesNoFpPassword()) {
            pam.configDirectory = root.noFpPamDir;
            pam.config = "serpantinum-nofp";
        } else {
            pam.configDirectory = root.defaultPamDir;
            pam.config = root.defaultPamConfig;
        }
    }

    function startPassword(force) {
        if (!rootLock.locked || root.isUnlocking || pam.active || lockUI.lockedOut) return;
        if (!force && !root.fpUnsupported && !root.fpHolding) {
            passwordRetryTimer.restart();
            return;
        }
        root.pwAborting = false;
        passwordErrorTimer.stop();
        root.pwMensajes = [];
        root.applyPasswordConfig();
        if (!pam.start()) passwordErrorTimer.restart();
    }

    // Corta la sesión de PAM de la contraseña. abort() no avisa con «completed», así que aquí se suelta
    // también «Autenticando…»: si no, el campo se quedaba bloqueado y no había cómo entrar.
    function abortPassword() {
        if (pam.active) {
            root.pwAborting = true;
            pam.abort();
        }
        if (lockUI.authenticating && root.pendingPassword === "") {
            lockUI.authenticating = false;
            lockUI.statusText = I18n.t("lock.status.locked");
        }
    }

    function responder() {
        let text = root.pendingPassword;
        root.pendingPassword = "";
        pam.respond(text);
    }

    function handlePasswordMessage() {
        if (!pam.responseRequired) {
            if (pam.message && (pam.messageIsError || !root.fpEnPam || root.esAvisoDeCuenta(pam.message)))
                root.pwMensajes = root.pwMensajes.concat([String(pam.message).trim()]);
            return;
        }
        root.pamErrores = 0;
        root.mostrarAvisoDeCuenta();
        if (root.pendingPassword !== "") {
            root.responder();
        } else if (lockUI.authenticating) {
            // PAM pide un segundo dato (código de verificación, por ejemplo).
            lockUI.authenticating = false;
            lockUI.passwordText = "";
            lockUI.statusText = String(pam.message || "").replace(/:\s*$/, "") || I18n.t("lock.status.enter_pin");
        }
    }

    function mostrarAvisoDeCuenta() {
        if (root.pwMensajes.length > 0) {
            lockUI.aviso = root.pwMensajes.join(" ");
            root.cuentaBloqueada = true;
        } else if (root.cuentaBloqueada) {
            lockUI.aviso = "";
            root.cuentaBloqueada = false;
        }
    }

    function handlePasswordCompleted(result) {
        // PAM truenó antes de preguntar: lo que se escribió espera al siguiente intento.
        if (result === PamResult.Error && root.pendingPassword !== "" && root.pamErrores < 4) {
            root.pamErrores++;
            passwordErrorTimer.restart();
            return;
        }
        let enviado = lockUI.authenticating;
        lockUI.authenticating = false;
        root.pendingPassword = "";
        if (root.pwAborting) return;
        if (result === PamResult.Success) {
            root.finishUnlock();
            return;
        }
        if (result === PamResult.Error) {
            // No es una contraseña mala: ni se cuenta ni se borra lo escrito.
            root.pamErrores++;
            lockUI.statusText = I18n.t("lock.status.locked");
            lockUI.aviso = root.txt("lock.status.pam_error", "No se pudo revisar la contraseña. Intenta otra vez.", "The password could not be checked. Try again.");
            passwordErrorTimer.restart();
            return;
        }
        if (!enviado) {
            // PAM cerró sin preguntar nada (cuenta bloqueada, sesiones deshabilitadas…): solo se dice por qué.
            root.mostrarAvisoDeCuenta();
            passwordErrorTimer.restart();
            return;
        }
        lockUI.failed = true;
        lockUI.statusText = I18n.t("lock.status.access_denied");
        lockUI.pwFailures++;
        if (root.attemptLimitEnabled && lockUI.pwFailures >= root.passwordMaxAttempts) root.startPasswordLockout();
        else passwordRetryTimer.start();
    }

    function beginAuth() {
        if (!rootLock.locked || root.isUnlocking) return;
        root.startFingerprint();
        if (root.usesNoFpPassword()) root.startPassword(true);
        else passwordStartTimer.restart();
    }

    function submitPassword(text) {
        if (text.length === 0 || lockUI.authenticating || lockUI.lockedOut || root.isUnlocking) return;
        lockUI.authenticating = true;
        lockUI.statusText = I18n.t("lock.status.authenticating");
        lockUI.failed = false;
        root.pendingPassword = text;
        if (root.cuentaBloqueada) {
            // Esta sesión de PAM empezó con la cuenta bloqueada y rechazaría hasta la contraseña buena,
            // aunque el plazo ya haya pasado: se pregunta con una nueva.
            root.abortPassword();
            root.startPassword(true);
            return;
        }
        lockUI.aviso = "";
        if (pam.active && pam.responseRequired) root.responder();
    }

    // Lo que se escribió mientras se despertaba la pantalla (lo llama LockScreen con la primera tecla).
    function teclaDespertar(letra) {
        if (letra === " ") {
            lockUI.espacioEn = Date.now();
            return;
        }
        teclaDespertarTimer.letra = letra;
        teclaDespertarTimer.restart();
    }

    function clearPendingPassword() {
        if (root.pendingPassword === "") return;
        root.pendingPassword = "";
        lockUI.authenticating = false;
        lockUI.statusText = I18n.t("lock.status.locked");
    }

    function stopAuth() {
        fingerprintRestartTimer.stop();
        fingerprintSettleTimer.stop();
        passwordStartTimer.stop();
        passwordRetryTimer.stop();
        passwordErrorTimer.stop();
        root.clearPendingPassword();
        root.stopFingerprint();
        root.abortPassword();
    }

    function stopFingerprint() {
        root.fpAborting = true;
        root.fpHolding = false;
        if (fpPam.active) fpPam.abort();
    }

    // Al volver de suspender. Si ya se dio Enter, la contraseña que se está revisando no se tira.
    function restartAuth() {
        if (root.isUnlocking) return;
        if (lockUI.authenticating) {
            fingerprintRestartTimer.stop();
            fingerprintSettleTimer.stop();
            root.stopFingerprint();
        } else {
            root.stopAuth();
        }
        root.fpUnsupported = root.fpBlocked;
        root.fpResumeRetries = 5;
        root.fingerprintAvailable = root.fpBlocked;
        if (lockUI.fpState !== "success" && !root.fpBlocked) lockUI.fpState = "ready";
        pamActionTimer.restart();
    }

    function blockFingerprint() {
        root.fpBlocked = true;
        root.fpUnsupported = true;
        root.fpHolding = false;
        root.fpAborting = true;
        fingerprintRestartTimer.stop();
        fingerprintSettleTimer.stop();
        if (fpPam.active) fpPam.abort();
        lockUI.fpState = "blocked";
        // Si se está revisando una contraseña, se deja terminar.
        if (lockUI.authenticating) return;
        if (pam.active) {
            root.abortPassword();
            passwordRetryTimer.restart();
        } else {
            root.startPassword(true);
        }
    }

    function startPasswordLockout() {
        root.clearPendingPassword();
        lockUI.lockedOut = true;
        lockUI.statusText = I18n.t("lock.status.too_many_attempts", "Too many attempts");
        passwordLockoutTimer.restart();
    }

    function handleFingerprintMessage() {
        if (!rootLock.locked || root.isUnlocking || root.fpBlocked || lockUI.fpState === "success") return;
        // «La cuenta está bloqueada…» no es una lectura del sensor.
        if (!fpPam.responseRequired && root.esAvisoDeCuenta(fpPam.message)) return;
        if (fpPam.responseRequired) {
            root.fpHolding = false;
            root.fpAborting = true;
            fpPam.abort();
            if (root.fpGotInfo) fingerprintRestartTimer.restart();
            else root.markFingerprintUnsupported();
            return;
        }
        if (fpPam.messageIsError) {
            lockUI.fpFailures = Math.min(lockUI.fpFailures + 1, root.fingerprintMaxAttempts);
            if (root.attemptLimitEnabled && lockUI.fpFailures >= root.fingerprintMaxAttempts) {
                root.blockFingerprint();
                return;
            }
            lockUI.fpState = "failed";
            fingerprintSettleTimer.restart();
            return;
        }
        root.fpGotInfo = true;
        root.fpResumeRetries = 0;
        root.fpHolding = true;
        root.fingerprintAvailable = true;
        root.startPassword(false);
    }

    function handleFingerprintCompleted(result) {
        root.fpHolding = false;
        if (root.fpAborting || !rootLock.locked || root.isUnlocking) return;
        if (result === PamResult.Success) {
            fingerprintSettleTimer.stop();
            lockUI.fpState = "success";
            fingerprintUnlockTimer.restart();
        } else if (root.fpGotInfo) {
            fingerprintRestartTimer.restart();
        } else {
            root.markFingerprintUnsupported();
        }
    }

    function lockStatic() {
        if (rootLock.locked) return;
        root.staticLock = true;
        root.freezeTimestamp = "";
        root.doLock();
        grimLockSnapProcess.running = false;
    }

    function lock() {
        if (rootLock.locked || root.esperandoCaptura) return;
        root.esperandoCaptura = true;
        root.staticLock = false;
        let ts = Date.now().toString();
        let mons = [];
        if (Quickshell.screens) {
            for (let i = 0; i < Quickshell.screens.length; i++) {
                if (Quickshell.screens[i] && Quickshell.screens[i].name) {
                    mons.push(Quickshell.screens[i].name);
                }
            }
        }
        grimLockSnapProcess.screenNames = mons;
        grimLockSnapProcess.timeStamp = ts;
        grimLockSnapProcess.running = false;
        grimLockSnapProcess.running = true;
        grimTimeoutTimer.restart();
    }

    function doLock() {
        grimTimeoutTimer.stop();
        root.esperandoCaptura = false;
        root.debeEstarBloqueado = true;
        root.introDone = root.staticLock;
        SystemInfo.fetch();
        root.updateScreenCount();
        root.isUnlocking = false;
        lockUI.failed = false;
        lockUI.authenticating = false;
        lockUI.statusText = I18n.t("lock.status.locked");
        lockUI.fpState = "ready";
        lockUI.fpFailures = 0;
        lockUI.pwFailures = 0;
        lockUI.lockedOut = false;
        lockUI.inputActive = false;
        lockUI.passwordText = "";
        lockUI.aviso = "";
        lockUI.espacioEn = 0;
        root.cuentaBloqueada = false;
        root.pamErrores = 0;
        teclaDespertarTimer.stop();
        unlockSafetyTimer.stop();
        passwordLockoutTimer.stop();
        root.fpBlocked = false;
        root.fpResumeRetries = 0;
        root.stopAuth();
        root.fpUnsupported = false;
        root.fingerprintAvailable = false;
        fingerprintUnlockTimer.stop();
        root.shownSurfaces = 0;
        rootLock.locked = true;
        reintentoBloqueoTimer.restart();
        pamActionTimer.start();
    }

    function surfaceShown() {
        root.shownSurfaces++;
        root.markLockedWhenShown();
    }

    function markLockedWhenShown() {
        if (rootLock.secure && root.shownSurfaces >= root.connectedScreenCount) {
            root.ponerMarca();
        }
    }

    function ponerMarca() {
        marcaTimer.stop();
        Quickshell.execDetached(["touch", Caching.getRunDir("lock") + "/locked"]);
    }

    function borrarMarca() {
        marcaTimer.stop();
        Quickshell.execDetached(["rm", "-f", Caching.getRunDir("lock") + "/locked"]);
    }

    function finishUnlock() {
        if (root.isUnlocking) return;
        root.isUnlocking = true;
        fingerprintUnlockTimer.stop();
        root.stopAuth();
        unlockSafetyTimer.restart();
    }

    function completeUnlock() {
        if (!rootLock.locked) return;
        unlockSafetyTimer.stop();
        teclaDespertarTimer.stop();
        root.debeEstarBloqueado = false;
        rootLock.locked = false;
        root.isUnlocking = false;
        passwordLockoutTimer.stop();
        root.stopAuth();
        // La contraseña no se queda en la memoria del shell mientras se usa la PC.
        lockUI.passwordText = "";
        lockUI.aviso = "";
        root.borrarMarca();
        // Todas las capturas del bloqueo, también las que llegaron tarde y no se usaron.
        Quickshell.execDetached(["bash", "-c", "rm -f -- \"$1\"/lock_freeze_*.png", "lock", Caching.getRunDir("screenshot")]);
        root.freezeTimestamp = "";
        if (root.bienvenidaPendiente) {
            root.bienvenidaPendiente = false;
            root.desbloqueoAlEntrar();
        }
    }

    IpcHandler {
        target: "lock"
        function activate(): void {
            root.lock();
        }
        function activateStatic(): void {
            root.lockStatic();
        }
        function restartAuth(): void {
            if (rootLock.locked) root.restartAuth();
        }
    }


    QtObject {
        id: lockUI
        property bool failed: false
        property bool authenticating: false
        property string statusText: I18n.t("lock.status.locked")
        property string fpState: "ready"
        property int fpFailures: 0
        property int pwFailures: 0
        property bool lockedOut: false
        property bool inputActive: false
        property string passwordText: ""
        property string aviso: ""
        property bool capsLock: false
        property double espacioEn: 0
        onPasswordTextChanged: if (passwordText !== teclaDespertarTimer.letra) teclaDespertarTimer.stop()
        onInputActiveChanged: if (inputActive) root.revisarMayus()
        // Quien despierta la pantalla con el espacio suele darle varias veces: los espacios sueltos justo
        // después tampoco cuentan. Con el panel ya abierto, el espacio es una letra más.
        function esEspacioDeDespertar(text) {
            return /^ +$/.test(text) && Date.now() - espacioEn < 3000;
        }
        function submitPassword(text) {
            root.submitPassword(text);
        }
        readonly property string fpLabel: {
            switch (fpState) {
            case "failed": return I18n.t("lock.fingerprint.not_recognized");
            case "success": return I18n.t("lock.fingerprint.recognized");
            case "blocked": return I18n.t("lock.fingerprint.blocked", "Fingerprint disabled");
            default: return I18n.t("lock.fingerprint.ready");
            }
        }
    }

    Timer {
        id: pamActionTimer
        interval: 350
        onTriggered: {
            root.beginAuth();
        }
    }

    PamContext {
        id: fpPam

        onPamMessage: root.handleFingerprintMessage()
        onCompleted: (result) => root.handleFingerprintCompleted(result)
        onError: root.markFingerprintUnsupported()
    }

    PamContext {
        id: pam

        onPamMessage: root.handlePasswordMessage()
        onCompleted: (result) => root.handlePasswordCompleted(result)
    }

    Process {
        id: suspendProcess
        command: ["bash", Caching.serpantinumDir + "/scripts/system/suspend.sh"]
        onExited: {
            SystemInfo.fetch();
            KeyboardLayout.refresh();
            root.resumeRevision++;
            if (rootLock.locked) root.restartAuth();
        }
    }

    Process {
        id: poweroffProcess
        command: ["bash", Caching.serpantinumDir + "/scripts/system/poweroff.sh"]
    }

    Process {
        id: reloadProcess
        command: ["bash", Caching.serpantinumDir + "/scripts/system/reboot.sh"]
    }

    WlSessionLock {
        id: rootLock
        locked: false
        onSecureChanged: {
            if (secure) {
                root.reintentosBloqueo = 0;
                marcaTimer.restart();
            }
            root.markLockedWhenShown();
        }
        onLockedChanged: {
            if (locked) {
                VistaController.cerrar();
                return;
            }
            // Solo completeUnlock desbloquea; si se soltó sin pedirlo, se vuelve a bloquear.
            if (root.debeEstarBloqueado) reintentoBloqueoTimer.restart();
            else root.borrarMarca();
        }

        surface: Component {
            LockSurface {
                sRoot: root
                sRootLock: rootLock
                sPam: pam
                sLockUI: lockUI
                sSuspendProcess: suspendProcess
                sReloadProcess: reloadProcess
                sPoweroffProcess: poweroffProcess
            }
        }
    }
}

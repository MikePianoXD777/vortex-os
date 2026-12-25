import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import "../../"
import "../../reusables"
import "../../reusables/guide"

// Vortex: sección «Asistente». Un interruptor «Miku en 3D» que llama a vortex-miku (el paquete
// vortex-miku, el asistente de voz de Vortex; Super + O lo abre y lo cierra): encendido, que es
// como viene de fábrica, sale Miku Nakano en 3D al lado de la pantalla; apagado queda solo como
// asistente de voz, en un panel chico, y gasta menos RAM. El comando hace todo el trabajo
// («vortex-miku avatar on|off» guarda la opción en ~/.config/vortex/miku.json y, si está abierta,
// la reabre en el modo nuevo); aquí solo se refleja su estado, que se lee con «vortex-miku estado»
// (dos líneas: avatar=on|off y abierta=si|no). Miku piensa con Claude: si está apagado (viene
// apagado de fábrica, ver GeneralClaudeSection.qml), la descripción lo dice.
SettingsBlob {
    id: section
    required property var tab
    readonly property var rootObj: tab.rootObj

    // true = Miku en 3D (el valor de fábrica); false = solo la voz.
    property bool avatarOn: true
    // true = Miku puede buscar en la web y leer páginas (cada vez con permiso); de fábrica, apagado.
    property bool internetOn: false
    // true = Miku platica mientras juegas y te pregunta cómo te fue al terminar (2.0.1); de fábrica, encendido.
    property bool platicadoraOn: true
    // true = Miku puede tomar UNA foto con la cámara cuando se lo pides (2.2); de fábrica, apagada.
    property bool camaraOn: false
    property bool companeraOn: false
    property bool sinCuentaOn: false
    property string tono: "carinosa"
    readonly property var tonoCodes: ["carinosa", "suave"]
    // false = no hay vortex-miku (el paquete no está instalado) o no contestó.
    property bool available: true
    // false = Claude está apagado («vortex claude activado» sale con 1). Sin respuesta de «vortex»
    // no se avisa de nada: no se inventa.
    property bool claudeOff: false
    // Con qué IA piensa Miku («vortex-miku ia»): claude, local, gemini, openai u otra. El aviso de Claude
    // apagado y la búsqueda en la web solo tienen sentido con Claude.
    property string ia: "claude"
    readonly property bool busy: toggleProc.running

    function refreshState() {
        stateProc.running = false;
        stateProc.running = true;
    }

    // Al cerrar Ajustes el shell descarga esta sección y mata a lo que su Process tenga corriendo:
    // sin más, cerrarla mientras Miku se reabre dejaría el cambio a medias. Por eso el comando va
    // en su propia sesión (setsid) y sin pegarse a las tuberías del Process (no lo mata un
    // SIGPIPE): sigue solo hasta el final, y al volver a abrir Ajustes se lee el estado. Si el
    // comando no está (un sistema donde no se instaló el paquete) avisa en vez de callar.
    readonly property string runScript: 'command -v vortex-miku >/dev/null || { notify-send -a "Vortex OS" "$1" "$2" 2>/dev/null; exit 127; }; shift 2; ' + 'setsid -w vortex-miku "$@" </dev/null >/dev/null 2>&1 & wait $!'

    // El estado se lee con una sola salida: las líneas de «vortex-miku estado», «rc=N» con su
    // código (127 si falta el comando, 124 si no contestó en 5 s) y «claude=si|no|?» (si Claude
    // está activado; «?» si no hay comando vortex). Así basta un evento (el fin del flujo) y no
    // hay que esperar a varias señales distintas.
    readonly property string stateScript: 'if command -v vortex-miku >/dev/null; then timeout 5 vortex-miku estado 2>/dev/null; echo rc=$?; timeout 5 vortex-miku internet estado 2>/dev/null; timeout 5 vortex-miku ia estado 2>/dev/null; timeout 5 vortex-miku camara estado 2>/dev/null; timeout 5 vortex-miku companera estado 2>/dev/null; else echo rc=127; fi; ' + 'if command -v vortex >/dev/null; then if timeout 5 vortex claude activado >/dev/null 2>&1; then echo claude=si; else echo claude=no; fi; else echo claude=?; fi'

    function setAvatar(on) {
        section.run("avatar", on);
    }

    function setInternet(on) {
        section.run("internet", on);
    }

    function setPlaticadora(on) {
        section.run("platicadora", on);
    }

    function setCamara(on) {
        section.run("camara", on);
    }

    // Al prenderlo, la primera vez se abre Miku con la bienvenida (qué hace y cómo se apaga): sigue apagado
    // hasta que la aceptas ahí. Apagarlo retira el permiso.
    function setCompanera(on) {
        if (toggleProc.running)
            return;
        toggleProc.command = ["bash", "-c", section.runScript, "vortex-miku", "Miku", I18n.t("errors.missing_miku"), "companera", on ? "on" : "off"].concat(on ? ["--ventana"] : []);
        toggleProc.running = true;
        recheckTimer.restart();
    }

    // Cualquier orden de «vortex-miku» (la casilla y el tono del modo compañera).
    function runArgs(args) {
        if (toggleProc.running)
            return;
        toggleProc.command = ["bash", "-c", section.runScript, "vortex-miku", "Miku", I18n.t("errors.missing_miku")].concat(args);
        toggleProc.running = true;
        recheckTimer.restart();
    }

    // La casilla: marcarla abre a Miku con el texto y «Soy mayor de 18 años»; solo se marca si lo confirmas
    // ahí. Desmarcarla es inmediato.
    function setSinCuenta(on) {
        section.runArgs(on ? ["companera", "sin-cuenta", "on", "--ventana"] : ["companera", "sin-cuenta", "off"]);
    }

    function setTono(code) {
        if (code !== section.tono)
            section.runArgs(["companera", "tono", code]);
    }

    function run(option, on) {
        if (toggleProc.running)
            return;
        toggleProc.command = ["bash", "-c", section.runScript, "vortex-miku", "Miku", I18n.t("errors.missing_miku"), option, on ? "on" : "off"];
        toggleProc.running = true;
        // Si el comando no pudo ni arrancar, no hay "terminó": se vuelve a leer el estado real.
        recheckTimer.restart();
    }

    function applyState(text) {
        let rc = -1;
        let avatar = "";
        let internet = "";
        let platicadora = "";
        let camara = "";
        let companera = "";
        let sinCuenta = "";
        let tono = "";
        let claude = "?";
        let ia = "claude";
        let lines = text.split("\n");
        for (let i = 0; i < lines.length; i++) {
            let l = lines[i].trim();
            if (l.indexOf("rc=") === 0)
                rc = parseInt(l.substring(3));
            else if (l.indexOf("avatar=") === 0)
                avatar = l.substring(7);
            else if (l.indexOf("claude=") === 0)
                claude = l.substring(7);
            else if (l.indexOf("internet=") === 0)
                internet = l.substring(9);
            else if (l.indexOf("ia=") === 0)
                ia = l.substring(3);
            else if (l.indexOf("platicadora=") === 0)
                platicadora = l.substring(12);
            else if (l.indexOf("camara=") === 0)
                camara = l.substring(7);
            else if (l.indexOf("companera=") === 0)
                companera = l.substring(10);
            else if (l.indexOf("sin_cuenta=") === 0)
                sinCuenta = l.substring(11);
            else if (l.indexOf("tono=") === 0)
                tono = l.substring(5);
        }
        section.ia = ia;
        section.available = (rc === 0);
        section.claudeOff = (claude === "no" && ia === "claude");
        // Sin respuesta se deja lo que había (de fábrica, encendido): no se inventa un cambio.
        if (rc === 0 && (avatar === "on" || avatar === "off"))
            section.avatarOn = (avatar === "on");
        avatarToggle.checked = section.avatarOn;
        if (rc === 0 && (internet === "on" || internet === "off"))
            section.internetOn = (internet === "on");
        internetToggle.checked = section.internetOn;
        if (rc === 0 && (platicadora === "on" || platicadora === "off"))
            section.platicadoraOn = (platicadora === "on");
        platicadoraToggle.checked = section.platicadoraOn;
        if (rc === 0 && (camara === "on" || camara === "off"))
            section.camaraOn = (camara === "on");
        camaraToggle.checked = section.camaraOn;
        if (rc === 0 && (companera === "on" || companera === "off"))
            section.companeraOn = (companera === "on");
        companeraToggle.checked = section.companeraOn;
        if (rc === 0 && (sinCuenta === "on" || sinCuenta === "off"))
            section.sinCuentaOn = (sinCuenta === "on");
        sinCuentaToggle.checked = section.sinCuentaOn;
        if (rc === 0 && section.tonoCodes.indexOf(tono) !== -1)
            section.tono = tono;
    }

    Process {
        id: stateProc
        command: ["bash", "-c", section.stateScript]
        stdout: StdioCollector {
            onStreamFinished: section.applyState(this.text)
        }
    }

    // El comando puede tardar (cierra y vuelve a abrir a Miku): el interruptor queda quieto
    // mientras corre.
    Process {
        id: toggleProc
        onRunningChanged: {
            if (!running)
                section.refreshState();
        }
    }

    Timer {
        id: recheckTimer
        interval: 800
        repeat: false
        onTriggered: {
            if (!toggleProc.running)
                section.refreshState();
        }
    }

    Component.onCompleted: section.refreshState()

    Connections {
        target: section.tab
        function onVisibleChanged() {
            if (section.tab.visible)
                section.refreshState();
        }
    }

    SettingsRow {
        rootObj: section.tab.rootObj
        settingId: "miku_avatar"
        icon: "󰍬"
        wrapText: true
        title: I18n.t("guide.general.assistant.title") || "Miku in 3D"
        description: section.busy ? (I18n.t("guide.general.assistant.working") || "Switching…") : (!section.available ? (I18n.t("guide.general.assistant.missing") || "The assistant is not installed (vortex-miku package)") : ((I18n.t("guide.general.assistant.desc") || "Super + O opens and closes Miku, the voice assistant") + (section.claudeOff ? " " + (I18n.t("guide.general.assistant.claude_off") || "Claude is off: turn it on in the section above") : "")))
        searchKeywords: "asistente voz miku nakano claude microfono micrófono avatar 3d modelo vrm assistant voice microphone super o"

        Toggle {
            id: avatarToggle
            Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
            enabled: !section.busy
            checked: section.avatarOn
            accentColor: ThemeBackend.mauve
            baseColor: ThemeBackend.surface1
            handleColor: ThemeBackend.crust
            handleOffColor: ThemeBackend.text
            onToggled: function (on) {
                section.setAvatar(on);
            }
        }
    }

    SettingsRow {
        rootObj: section.tab.rootObj
        settingId: "miku_internet"
        icon: "󰖟"
        wrapText: true
        title: I18n.t("guide.general.assistant.internet_title") || "Miku with internet"
        description: I18n.t("guide.general.assistant.internet_desc") || "She can search the web and read pages; each time she asks for your permission"
        searchKeywords: "asistente miku internet web buscar busqueda búsqueda paginas páginas navegar permiso search browse"
        visible: section.available && section.ia === "claude"

        Toggle {
            id: internetToggle
            Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
            enabled: !section.busy
            checked: section.internetOn
            accentColor: ThemeBackend.mauve
            baseColor: ThemeBackend.surface1
            handleColor: ThemeBackend.crust
            handleOffColor: ThemeBackend.text
            onToggled: function (on) {
                section.setInternet(on);
            }
        }
    }

    SettingsRow {
        rootObj: section.tab.rootObj
        settingId: "miku_platicadora"
        icon: "󰊴"
        wrapText: true
        title: I18n.t("guide.general.assistant.platicadora_title") || "Miku chats while you play"
        description: I18n.t("guide.general.assistant.platicadora_desc") || "She pops up to talk to you while you play and asks how it went when you finish"
        searchKeywords: "asistente miku jugar juego partida platicar hablar platicadora notificaciones game play chat"
        visible: section.available

        Toggle {
            id: platicadoraToggle
            Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
            enabled: !section.busy
            checked: section.platicadoraOn
            accentColor: ThemeBackend.mauve
            baseColor: ThemeBackend.surface1
            handleColor: ThemeBackend.crust
            handleOffColor: ThemeBackend.text
            onToggled: function (on) {
                section.setPlaticadora(on);
            }
        }
    }

    // 2.2: la cámara. El aviso va en la descripción, a la vista junto al interruptor; Miku lo repite y pide un
    // clic antes de la primera foto.
    SettingsRow {
        rootObj: section.tab.rootObj
        settingId: "miku_camara"
        icon: "󰄀"
        wrapText: true
        title: I18n.t("guide.general.assistant.camera_title") || "Miku can use the camera"
        description: I18n.t("guide.general.assistant.camera_desc") || "When you ask (“Miku, look at my room”), she takes ONE photo. The photo is sent to the AI you use (Claude over the internet, or your local AI), it is not saved and she never records video. You will see a notice every time"
        searchKeywords: "asistente miku camara cámara webcam foto cuarto ordenado privacidad camera photo room privacy"
        visible: section.available

        Toggle {
            id: camaraToggle
            Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
            enabled: !section.busy
            checked: section.camaraOn
            accentColor: ThemeBackend.mauve
            baseColor: ThemeBackend.surface1
            handleColor: ThemeBackend.crust
            handleOffColor: ThemeBackend.text
            onToggled: function (on) {
                section.setCamara(on);
            }
        }
    }

    // 2.2: modo compañera. Se asoma sola (como mucho cada 45 min y 6 al día, nunca de 23 a 9, ni si juegas,
    // en una llamada o con la pantalla bloqueada), avisa, cuenta 5 s y toma UNA foto. Límites en companera.py.
    SettingsRow {
        rootObj: section.tab.rootObj
        settingId: "miku_companera"
        icon: "󰋑"
        wrapText: true
        title: I18n.t("guide.general.assistant.companion_title") || "Companion mode"
        description: I18n.t("guide.general.assistant.companion_desc") || "Now and then (at most every 45 minutes and 6 times a day, never 11 pm–9 am or while you play) Miku checks in: she talks to you, counts down 5 seconds and, unless you say no, takes ONE photo. Say “no” or press Esc to stop her. Turning it on shows what she does first"
        searchKeywords: "asistente miku compañera companera modo compañera se asoma camara cámara foto iniciativa companion"
        visible: section.available

        Toggle {
            id: companeraToggle
            Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
            enabled: !section.busy
            checked: section.companeraOn
            accentColor: ThemeBackend.mauve
            baseColor: ThemeBackend.surface1
            handleColor: ThemeBackend.crust
            handleOffColor: ThemeBackend.text
            onToggled: function (on) {
                section.setCompanera(on);
            }
        }
    }

    // La casilla «asomarse sin avisar» (apagada de fábrica, +18). Solo quita la cuenta atrás: el indicador, la
    // notificación, el registro y los límites siguen. Apagar el modo compañera la desmarca.
    SettingsRow {
        rootObj: section.tab.rootObj
        settingId: "miku_companera_sin_cuenta"
        icon: "󰄄"
        wrapText: true
        title: I18n.t("guide.general.assistant.companion_nocount_title") || "Let Miku check in without warning me first"
        description: I18n.t("guide.general.assistant.companion_nocount_desc") || "Over 18 only. Miku will be able to take a photo of the room at any moment in companion mode, with no countdown. You will see the indicator and a notification for every photo, and it stays in the log"
        searchKeywords: "asistente miku compañera sin avisar sin cuenta regresiva cuenta atrás mayor de edad foto companion countdown"
        visible: section.available && section.companeraOn

        Toggle {
            id: sinCuentaToggle
            Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
            enabled: !section.busy
            checked: section.sinCuentaOn
            accentColor: ThemeBackend.mauve
            baseColor: ThemeBackend.surface1
            handleColor: ThemeBackend.crust
            handleOffColor: ThemeBackend.text
            onToggled: function (on) {
                section.setSinCuenta(on);
            }
        }
    }

    // El tono de Miku en el modo compañera: cariñosa (de fábrica) o suave. No hay tono celoso.
    SettingsRow {
        rootObj: section.tab.rootObj
        settingId: "miku_companera_tono"
        icon: "󰋕"
        wrapText: true
        title: I18n.t("guide.general.assistant.companion_tone_title") || "Miku's tone"
        description: I18n.t("guide.general.assistant.companion_tone_desc") || "Affectionate: happy to see you and playful. Gentle: calm and brief"
        searchKeywords: "asistente miku compañera tono cariñosa suave personalidad companion tone"
        visible: section.available && section.companeraOn

        Dropdown {
            id: tonoDropdown
            implicitWidth: rootObj.s(180)
            implicitHeight: rootObj.s(32)
            options: [I18n.t("guide.general.assistant.tone_affectionate") || "Affectionate", I18n.t("guide.general.assistant.tone_gentle") || "Gentle"]
            currentIndex: {
                let idx = section.tonoCodes.indexOf(section.tono);
                return idx !== -1 ? idx : 0;
            }
            accentColor: ThemeBackend.mauve
            baseColor: ThemeBackend.surface0
            hoverColor: ThemeBackend.surface1
            dropdownColor: ThemeBackend.surface0
            borderColor: Qt.alpha(ThemeBackend.surface2, 0.6)
            textColor: ThemeBackend.text
            activeTextColor: ThemeBackend.crust
            cornerRadius: ThemeBackend.borderRadius
            fontPixelSize: rootObj.s(11)
            onValueChanged: function (index, value) {
                section.setTono(section.tonoCodes[index]);
            }
        }
    }
}

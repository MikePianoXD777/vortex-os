import QtQuick
import Quickshell
import Quickshell.Wayland
import "../"
import "../reusables"
import "Vista.js" as Logica

// La vista de ventanas. Con Alt+Tab solo dibuja lo que va diciendo config/hypr/atajos.lua (sin pedir el teclado);
// con Super+Tab se queda abierta y lleva el teclado, el filtro y la tira de escritorios.
// Todo cuelga de un número, p: en 0 cada ventana está dibujada justo encima de la de verdad y en 1 en su lugar de
// la vista. Se carga al abrirla (BajoDemanda en Shell.qml) y al cerrarse suelta las miniaturas en el momento.
PanelWindow {
    id: vista

    screen: VistaController.screen
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    WlrLayershell.namespace: "qs-vista"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: abierta && !conAlt ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    mask: Region { item: vista.abierta && vista.revelada ? todo : nada }
    visible: abierta || resorte.active

    readonly property bool abierta: VistaController.isVisible
    readonly property bool conAlt: VistaController.conAlt
    readonly property bool perfilBajo: Config.getSetting("rendimiento", "ultra") === "bajo"
    readonly property bool animado: VistaController.animado

    function s(v) { return Scaler.s(v); }

    // ---- Abrir y cerrar ----

    property bool revelada: false
    property bool asentada: false            // ya llegó cada ventana a su lugar: desde aquí los cambios se deslizan
    readonly property real p: resorte.value
    readonly property real pTexto: Logica.entre((p - 0.4) / 0.5, 0, 1)
    property string destinoFinal: ""
    property double inicio: 0

    SpringProgress {
        id: resorte
        animated: vista.animado
        openDuration: 620
        closeDuration: 200
        onValueChanged: if (open && value === 1) vista.asentada = true
        onActiveChanged: if (!active && !vista.abierta) vista.vaciar()
    }

    Connections {
        target: VistaController
        function onVezChanged() { vista.empezar(); }
        function onIsVisibleChanged() { if (!VistaController.isVisible) vista.despedir(); }
        function onFlecha(hacia) { vista.mover(hacia); }
        function onIrA(id) { vista.destinoFinal = id; }
    }
    Component.onCompleted: if (abierta) empezar()

    function empezar() {
        inicio = VistaController.pedidaEn;
        destinoFinal = "";
        escritorioFinal = 0;
        texto = "";
        asentada = false;
        ratonInicial = null;
        soltadas = {};
        datos.listo = false;
        datos.leer();
        if (!conAlt) campo.forceActiveFocus();
        // Reabierta mientras se iba: da la vuelta desde donde va, sin esperar nada.
        if (revelada) resorte.open = true;
    }

    // Se enseña cuando ya hay algo que enseñar: Alt+Tab, a los 120 ms de mantener Alt (60 los esperó atajos.lua),
    // y todas con su miniatura, pero nunca más de 140 ms por esperarlas.
    function revisar() {
        if (revelada || !abierta || !datos.listo) return;
        let llevo = Date.now() - inicio, minimo = conAlt ? 60 : 0;
        let faltan = false;
        for (let i = 0; i < ventanas.count && !faltan; i++) faltan = ventanas.itemAt(i) && !ventanas.itemAt(i).lista;
        // Una ventana recién hecha mide 100x100 hasta que el compositor le da la pantalla.
        faltan = faltan || (screen && width < screen.width);
        if (llevo < minimo || (faltan && llevo < minimo + 140)) {
            reloj.restart();
            return;
        }
        revelada = true;
        resorte.open = true;
    }
    Timer {
        id: reloj
        interval: 12
        onTriggered: vista.revisar()
    }

    // Si Hyprland no contesta, no se queda una ventana invisible con el teclado.
    Timer {
        interval: 4000
        running: vista.abierta && !vista.revelada
        onTriggered: VistaController.cerrar()
    }

    function despedir() {
        reloj.stop();
        asentada = false;
        if (!revelada) {
            vaciar();
            return;
        }
        calcularOrigenes();
        resorte.open = false;
    }

    // Cerrada no se queda con nada: ni miniaturas ni tarjetas.
    function vaciar() {
        revelada = false;
        ids = [];
        lista = [];
        visibles = [];
        mapa = {};
        acomodo = {};
        origenes = {};
        soltadas = {};
    }

    // ---- Las ventanas ----

    VistaDatos {
        id: datos
        onLeido: if (vista.abierta) vista.poner()
        onSeCerro: (id) => vista.soltar(id)
    }

    property var mapa: ({})                  // id → ventana
    property var lista: []                   // en orden
    property var ids: []
    property var acomodo: ({})               // id → dónde va en la vista (las que no coinciden no están)
    property var visibles: []                // las que coinciden, en orden
    property var origenes: ({})              // id → dónde está en la pantalla
    property string texto: ""

    readonly property var monitor: {
        let m = datos.monitores.find(x => vista.screen && x.name === vista.screen.name);
        return m ? Logica.medidasMonitor(m) : { id: 0, nombre: "", x: 0, y: 0, w: vista.width, h: vista.height };
    }
    // De píxeles de Hyprland a los de esta ventana (solo cambia si alguien usa QT_SCALE_FACTOR).
    readonly property real k: monitor.w > 0 && width > 0 ? width / monitor.w : 1

    readonly property bool muchas: visibles.length > 12
    readonly property bool ahorrar: perfilBajo || lista.length > 12
    readonly property bool vivas: revelada && abierta
    readonly property real pie: s(muchas ? 34 : 40)
    readonly property rect area: {
        let arriba = conAlt ? s(56) : tira.y + tira.alto + s(34), abajo = conAlt ? s(56) : s(96);
        return Qt.rect(s(56), arriba, width - s(112), height - arriba - abajo);
    }
    // Después, no en el momento: «k» y «monitor» salen de lo mismo y todavía traían lo de antes.
    onAreaChanged: Qt.callLater(recolocar)
    onKChanged: Qt.callLater(recolocar)
    function recolocar() {
        if (lista.length === 0) return;
        acomodar();
        calcularOrigenes();
    }

    function conImagen(id) { return mapa[id] ? datos.fuente(id) : null; }

    function poner() {
        let nuevo = {}, orden = conAlt ? Logica.ordenDe(datos.ventanas, VistaController.orden)
            : Logica.ordenEspacial(datos.ventanas, monitor.id, monitor.h);
        orden.forEach(v => { nuevo[v.id] = v; });
        // La que se cerró estando escogida le deja su lugar a la que sigue.
        let antes = visibles.findIndex(v => v.id === VistaController.elegida);
        mapa = nuevo;
        lista = orden;
        filtrar();
        ids = orden.map(v => v.id);
        if (!visibles.some(v => v.id === VistaController.elegida)) {
            let i = antes >= 0 ? Math.min(antes, visibles.length - 1) : -1;
            if (i < 0) i = Math.max(0, visibles.reduce((m, v, j) => m < 0 || v.uso < visibles[m].uso ? j : m, -1));
            escoger(visibles[i] ? visibles[i].id : "");
        }
        calcularOrigenes();
        Qt.callLater(revisar);
    }

    function filtrar() {
        visibles = texto.trim() === "" ? lista : lista.filter(v => Logica.coincide(texto, v));
        acomodar();
    }

    function acomodar() {
        let rects = Logica.acomodar(visibles, { x: area.x, y: area.y, w: area.width, h: area.height },
            { w: monitor.w * k, h: monitor.h * k },
            { aire: s(muchas ? 22 : 36), pie: pie, minimo: s(muchas ? 110 : 150), tope: 0.68 * k, derecha: conAlt && I18n.rtl });
        let nuevo = {};
        visibles.forEach((v, i) => { if (rects[i]) nuevo[v.id] = rects[i]; });
        acomodo = nuevo;
    }

    // El lugar real de cada una. Las de un escritorio que no se ve salen de su dibujo en la tira (o, en Alt+Tab,
    // aparecen en su sitio). Al irse a otro escritorio, cuentan las que se van a ver ahí.
    property int escritorioFinal: 0
    function calcularOrigenes() {
        let nuevo = {}, final = escritorioFinal, elegida = mapa[destinoFinal];
        if (elegida && !elegida.enPantalla && !elegida.especial) final = elegida.escritorio;
        let deMonitor = datos.monitores.find(m => m.activeWorkspace && lista.some(v => v.escritorio === final && v.monitor === m.id));
        let tapado = final && deMonitor ? deMonitor.activeWorkspace.id : 0;
        lista.forEach(v => {
            let seVe = v.enPantalla;
            if (final && tapado !== final) seVe = v.escritorio === final ? !v.pestana : (v.enPantalla && v.escritorio !== tapado);
            if (v.id === destinoFinal) seVe = true;
            if (seVe) {
                nuevo[v.id] = { x: (v.x - monitor.x) * k, y: (v.y - monitor.y) * k, w: v.w * k, h: v.h * k, opaca: 1 };
                return;
            }
            let i = conAlt ? -1 : escritorios.findIndex(e => e.id === v.escritorio);
            if (i >= 0) {
                nuevo[v.id] = Object.assign({ opaca: 0 }, Logica.enTarjeta(v, medidasDe(v.monitor), tarjetaEscritorio(i)));
            } else if (acomodo[v.id]) {
                let a = acomodo[v.id];
                nuevo[v.id] = { x: a.x + a.w * 0.06, y: a.y + a.h * 0.06, w: a.w * 0.88, h: a.h * 0.88, opaca: 0 };
            }
        });
        origenes = nuevo;
    }
    function medidasDe(id) {
        let m = datos.monitores.find(x => x.id === id);
        return m ? Logica.medidasMonitor(m) : monitor;
    }

    // En vivo: la escogida a ~15 cuadros por segundo y las demás por turnos, una cada vez. Con muchas ventanas o en
    // el perfil bajo, solo la escogida. No más: si se pide un cuadro de una ventana que Hyprland acaba de cerrar, corta
    // la conexión y se cae el shell entero («invalid object», Hyprland 0.57). Cada pedido de sobra es ese riesgo.
    Timer {
        interval: vista.perfilBajo ? 250 : 66
        repeat: true
        running: vista.vivas && vista.asentada
        property int turno: 0
        onTriggered: {
            if (marco.de) marco.de.imagen.refrescar();
            if (vista.ahorrar || ventanas.count === 0) return;
            turno = (turno + 1) % ventanas.count;
            let t = ventanas.itemAt(turno);
            if (t && t !== marco.de) t.imagen.refrescar();
        }
    }

    // ---- Escoger ----

    readonly property int indice: visibles.findIndex(v => v.id === VistaController.elegida)

    function escoger(id) {
        VistaController.elegida = id;
        if (conAlt && id !== "") VistaController.llamar("elegir(\"" + id + "\")");
    }
    function mover(hacia) {
        if (visibles.length === 0) return;
        if (hacia === "enter") return ir(VistaController.elegida);
        if (hacia === "cerrar") return cerrarVentana(VistaController.elegida);
        let i = indice, n = visibles.length;
        if (hacia === "siguiente" || hacia === "anterior") i = (Math.max(0, i) + (hacia === "siguiente" ? 1 : n - 1)) % n;
        else i = Logica.vecina(visibles.map(v => acomodo[v.id]), i, hacia);
        if (visibles[i]) escoger(visibles[i].id);
    }
    function ir(id) {
        if (!abierta || !acomodo[id]) return;
        destinoFinal = id;
        irDespues.que = () => datos.enfocar(id);
        VistaController.hide();
        irDespues.restart();
    }
    function irEscritorio(id) {
        if (!abierta) return;
        escritorioFinal = id;
        irDespues.que = () => datos.irEscritorio(id);
        VistaController.hide();
        irDespues.restart();
    }
    // Primero se suelta el teclado: mientras la vista lo tenga, Hyprland no se lo da a la ventana.
    Timer {
        id: irDespues
        property var que: null
        interval: 1
        onTriggered: if (que) que()
    }
    // Primero se suelta su copia y luego se cierra (ver «En vivo»). Si la app pregunta algo y se queda, su miniatura
    // sigue quieta hasta que se vuelva a abrir la vista: volver a pedirla a los segundos caía justo cuando moría.
    property var soltadas: ({})
    function soltar(id) {
        if (!soltadas[id]) soltadas = Object.assign({ [id]: true }, soltadas);
    }
    function cerrarVentana(id) {
        if (!mapa[id]) return;
        soltar(id);
        cerrando.push(id);
        cerrarDespues.start();
    }
    property var cerrando: []
    Timer {
        id: cerrarDespues
        interval: 120
        onTriggered: {
            let ids = vista.cerrando;
            vista.cerrando = [];
            ids.forEach(id => datos.cerrar(id));
        }
    }

    // El ratón quieto donde cayó la vista no escoge nada: solo cuando de verdad se mueve.
    property var ratonInicial: null
    function ratonMovido(zona, m) {
        let aqui = zona.mapToItem(null, m.x, m.y);
        if (!ratonInicial) ratonInicial = aqui;
        return !conAlt && asentada && Math.abs(aqui.x - ratonInicial.x) + Math.abs(aqui.y - ratonInicial.y) > 4;
    }

    // ---- La tira de escritorios ----

    readonly property var escritorios: conAlt ? [] : Logica.escritorios(datos.espacios, datos.monitores, datos.ventanas, monitor.id)
    QtObject {
        id: tira
        readonly property real y: vista.s(26)
        readonly property real alto: vista.escritorios.length > 0 ? altoTarjeta + vista.s(24) : 0
        readonly property real aire: vista.s(14)
        readonly property real proporcion: vista.monitor.h > 0 ? vista.monitor.w / vista.monitor.h : 16 / 9
        // Con muchos escritorios, más chicos para que quepan.
        readonly property real altoTarjeta: {
            let n = Math.max(1, vista.escritorios.length), libre = vista.width - vista.s(96) - (n - 1) * aire;
            return Math.max(vista.s(24), Math.min(vista.height * 0.095, libre / n / proporcion));
        }
        readonly property real anchoTarjeta: altoTarjeta * proporcion
    }
    function tarjetaEscritorio(i) {
        let n = escritorios.length, total = n * tira.anchoTarjeta + (n - 1) * tira.aire;
        let j = I18n.rtl ? n - 1 - i : i;
        return { x: (width - total) / 2 + j * (tira.anchoTarjeta + tira.aire), y: tira.y, w: tira.anchoTarjeta, h: tira.altoTarjeta };
    }
    function ventanasDe(id) {
        return lista.filter(v => v.escritorio === id && !v.pestana).sort((a, b) => (a.flotante - b.flotante) || (b.uso - a.uso)).map(v =>
            Object.assign({ id: v.id, icono: v.icono }, Logica.enTarjeta(v, medidasDe(v.monitor), { x: 0, y: 0, w: tira.anchoTarjeta, h: tira.altoTarjeta })));
    }

    // La miniatura ya hecha de una ventana, para repetirla en la tira sin copiarla otra vez.
    function miniaturaDe(id) {
        let i = ids.indexOf(id), t = i >= 0 && ventanas.count > i ? ventanas.itemAt(i) : null;
        return t ? t.imagen : null;
    }

    // ---- El dibujo ----

    Item { id: nada }

    Item {
        id: todo
        anchors.fill: parent
        opacity: vista.revelada ? 1 : 0

        Rectangle {
            anchors.fill: parent
            color: ThemeBackend.crust
            opacity: Logica.entre(vista.p * 7, 0, 1)
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: VistaController.cerrar()
        }

        Item {
            anchors.fill: parent
            opacity: vista.pTexto
            visible: opacity > 0 && vista.escritorios.length > 0
            transform: Translate { y: (vista.pTexto - 1) * vista.s(24) }
            Repeater {
                model: vista.escritorios
                VistaEscritorio { panel: vista }
            }
        }

        Item {
            anchors.fill: parent
            Repeater {
                id: ventanas
                model: ScriptModel { values: vista.ids }
                VistaVentana { panel: vista }
            }
        }

        // El resalte: uno solo, que se desliza de una ventana a otra.
        Rectangle {
            id: marco
            readonly property Item de: {
                let i = vista.ids.indexOf(VistaController.elegida);
                return i >= 0 && ventanas.count > i ? ventanas.itemAt(i) : null;
            }
            property Item antes: null
            property Item ahora: null
            property real t: 1
            onDeChanged: {
                if (!de) return;
                antes = ahora && vista.asentada && vista.animado ? ahora : null;
                ahora = de;
                if (antes) paso.restart();
                else t = 1;
            }
            NumberAnimation { id: paso; target: marco; property: "t"; from: 0; to: 1; duration: 170; easing.type: Easing.OutCubic }
            readonly property real aire: vista.s(5)
            function lado(c) { return !ahora ? 0 : (antes && t < 1 ? Logica.mezclar(antes[c], ahora[c], t) : ahora[c]); }
            x: lado("x") - aire
            y: lado("y") - aire
            width: lado("width") + aire * 2
            height: lado("height") + aire * 2
            radius: (ahora ? ahora.radio : 0) + aire
            visible: de !== null && ahora !== null && ahora.pasa && opacity > 0
            opacity: vista.pTexto
            color: "transparent"
            border.width: Math.max(2, vista.s(3))
            border.color: ThemeBackend.mauve
        }

        // Nada que enseñar.
        Column {
            anchors.centerIn: parent
            spacing: vista.s(12)
            opacity: vista.pTexto
            visible: opacity > 0 && datos.listo && vista.visibles.length === 0
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: "󰖯"
                font.family: ThemeBackend.iconFont
                font.pixelSize: vista.s(44)
                color: ThemeBackend.overlay0
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: vista.lista.length === 0 ? I18n.t("vista.empty") : I18n.t("vista.no_match")
                font.family: ThemeBackend.fontFamily
                font.pixelSize: vista.s(15)
                color: ThemeBackend.subtext0
            }
        }

        // Escribir filtra. El teclado siempre está aquí; las flechas, Tab, Enter y Esc son de la vista.
        Rectangle {
            id: buscador
            visible: !vista.conAlt && opacity > 0
            opacity: vista.pTexto
            anchors.horizontalCenter: parent.horizontalCenter
            y: vista.height - height - vista.s(28) + (1 - vista.pTexto) * vista.s(24)
            width: vista.s(380)
            height: vista.s(42)
            radius: Math.min(height / 2, ThemeBackend.borderRadius)
            color: ThemeBackend.surface0
            border.width: 1
            border.color: ThemeBackend.surface2
            LayoutMirroring.enabled: I18n.rtl
            LayoutMirroring.childrenInherit: true

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.IBeamCursor
                onClicked: campo.forceActiveFocus()
            }
            Text {
                id: lupa
                anchors.left: parent.left
                anchors.leftMargin: vista.s(14)
                anchors.verticalCenter: parent.verticalCenter
                text: "󰍉"
                font.family: ThemeBackend.iconFont
                font.pixelSize: vista.s(16)
                color: vista.texto === "" ? ThemeBackend.subtext0 : ThemeBackend.text
            }
            Text {
                id: cuenta
                anchors.right: parent.right
                anchors.rightMargin: vista.s(16)
                anchors.verticalCenter: parent.verticalCenter
                visible: vista.texto !== ""
                text: vista.visibles.length + " / " + vista.lista.length
                font.family: ThemeBackend.fontFamily
                font.pixelSize: vista.s(11)
                color: ThemeBackend.subtext0
            }
            TextInput {
                id: campo
                anchors.left: lupa.right
                anchors.right: cuenta.visible ? cuenta.left : parent.right
                anchors.leftMargin: vista.s(10)
                anchors.rightMargin: vista.s(12)
                anchors.verticalCenter: parent.verticalCenter
                focus: true
                clip: true
                maximumLength: 100
                font.family: ThemeBackend.fontFamily
                font.pixelSize: vista.s(13)
                color: ThemeBackend.text
                selectionColor: ThemeBackend.mauve
                selectedTextColor: ThemeBackend.crust
                horizontalAlignment: TextInput.AlignLeft   // LayoutMirroring lo voltea
                onTextEdited: vista.buscar(text)
                Keys.priority: Keys.BeforeItem
                Keys.onPressed: (e) => {
                    let hacia = { [Qt.Key_Left]: "izquierda", [Qt.Key_Right]: "derecha", [Qt.Key_Up]: "arriba", [Qt.Key_Down]: "abajo",
                        [Qt.Key_Tab]: "siguiente", [Qt.Key_Backtab]: "anterior" }[e.key];
                    if (hacia) vista.mover(hacia);
                    else if (e.key === Qt.Key_Escape) VistaController.cerrar();
                    else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) vista.ir(VistaController.elegida);
                    else return;
                    e.accepted = true;
                }
                Text {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    visible: campo.text === ""
                    text: I18n.t("vista.search")
                    elide: Text.ElideRight
                    horizontalAlignment: Text.AlignLeft
                    font: campo.font
                    color: ThemeBackend.tenue
                }
            }
        }
    }

    // El campo guarda su propio texto: atarlo a «texto» se rompía a la primera letra.
    onTextoChanged: if (campo.text !== texto) campo.text = texto
    function buscar(t) {
        texto = t;
        filtrar();
        let i = t.trim() === "" ? visibles.findIndex(v => v.uso === 0) : Logica.mejor(t, visibles);
        if (visibles.length > 0) escoger(visibles[Math.max(0, i)].id);
        calcularOrigenes();
    }
}

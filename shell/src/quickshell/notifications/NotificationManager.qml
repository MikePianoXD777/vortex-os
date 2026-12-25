pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Services.Notifications
import "../"
import "Texto.js" as Texto

Item {
    id: root

    property var liveNotifs: ({})
    property int popupCounter: 0
    property bool isStartup: true
    property bool sysPanelOpen: false
    property real lastNotifTime: 0
    property string lastNotifKey: ""
    property bool _isBatchUpdating: false

    ListModel { id: historyModel }
    ListModel { id: popupsModel }
    ListModel { id: groupedHistoryModel }

    property alias globalNotificationHistory: historyModel
    readonly property int historyLimit: 100
    property alias activePopupsModel: popupsModel
    property alias groupedHistory: groupedHistoryModel

    property var _resolveCache: ({})
    property var manualAliasTable: ({
        "telegram": "org.telegram.desktop",
        "discord": "discord",
        "slack": "slack",
        "spotify": "spotify"
    })

    signal popupAdded(int uid, var notif)

    // Los avisos que llegan callados durante una partida se cuentan aquí, donde llegan: al salir se
    // resumen en uno (lo manda NotificationPopups) los que sigan sin ver.
    property bool jugando: false
    property var calladosJugando: ({})
    signal resumenPartida(int cuantos)

    onJugandoChanged: {
        let n = 0;
        if (!jugando) {
            for (let i = 0; i < historyModel.count; i++) {
                let d = historyModel.get(i);
                if (calladosJugando[d.uid] && !d.read) n++;
            }
            // Sus ventanas seguían esperando escondidas: sin esto salían todas juntas al acabar.
            for (let uid in calladosJugando) removePopup(Number(uid));
        }
        calladosJugando = ({});
        if (n > 0) resumenPartida(n);
    }

    function anotarCallado(uid, urgencia) {
        // Los urgentes sí salen encima del juego, y con el panel abierto ya los estás viendo.
        if (jugando && urgencia !== 2 && !sysPanelOpen) calladosJugando[uid] = true;
    }

    onSysPanelOpenChanged: {
        if (sysPanelOpen) {
            calladosJugando = ({});
            popupsModel.clear();
            _resolveCache = {};
        }
    }

    Timer {
        id: startupGraceTimer
        interval: 500
        running: true
        onTriggered: root.isStartup = false
    }

    function resolveApp(n) {
        if (!n) return { groupKey: "system", displayName: "System", icon: "", desktopEntry: null };

        let rawAppName = n.appName || "";
        let appName = rawAppName.toLowerCase().trim();
        appName = appName.replace(/\s*(canary|beta|nightly|-git|git|dev|development)\s*$/g, "");

        let desktopEntry = (n.desktopEntry || "").trim();
        let key = (desktopEntry + "|" + appName);
        if (_resolveCache[key] !== undefined) return _resolveCache[key];

        let entry = null;
        if (desktopEntry) {
            entry = DesktopEntries.byId(desktopEntry);
        }
        if (!entry && appName) {
            let alias = manualAliasTable[appName];
            if (alias) {
                entry = DesktopEntries.byId(alias);
            } else {
                entry = DesktopEntries.heuristicLookup(rawAppName);
            }
        }

        let resolved = {
            groupKey: entry ? entry.id : (appName || "system"),
            // Los avisos del clima los manda el propio shell con «Weather», que también dice de qué tipo son
            displayName: appName === "weather" ? I18n.t("notifications.types.weather.title", "Weather")
                : (entry ? entry.name : (rawAppName || "System")),
            icon: n.appIcon || (entry ? entry.icon : ""),
            desktopEntry: entry
        };
        _resolveCache[key] = resolved;
        return resolved;
    }

    function markGroupRead(groupKey) {
        let changed = false;
        for (let i = 0; i < historyModel.count; i++) {
            let nData = historyModel.get(i);
            if (!nData) continue;
            let resolved = resolveApp(nData);
            let gKey = resolved.groupKey;
            if (nData.urgency === 2) {
                gKey += "_crit_" + nData.uid;
            }
            if (gKey === groupKey && !nData.read) {
                historyModel.setProperty(i, "read", true);
                changed = true;
            }
        }
        if (changed) rebuildGroups();
    }

    function markAsRead(uid) {
        let changed = false;
        for (let i = 0; i < historyModel.count; i++) {
            let nData = historyModel.get(i);
            if (nData && nData.uid === uid && !nData.read) {
                historyModel.setProperty(i, "read", true);
                changed = true;
                break;
            }
        }
        if (changed) rebuildGroups();
    }

    function rebuildGroups() {
        let groupedMap = {};
        let newOrder = [];

        for (let i = 0; i < historyModel.count; i++) {
            let nData = historyModel.get(i);
            if (!nData) continue;
            let n = root.liveNotifs[nData.uid] || nData.notif;
            let resolved = resolveApp(n || nData);
            let gKey = resolved.groupKey;

            if (nData.urgency === 2) {
                gKey += "_crit_" + nData.uid;
            }

            if (!groupedMap[gKey]) {
                groupedMap[gKey] = {
                    groupKey: gKey,
                    displayName: resolved.displayName,
                    icon: resolved.icon,
                    members: [],
                    count: 0,
                    unreadCount: 0,
                    latestSummary: nData.summary,
                    latestBody: nData.body,
                    latestTimestamp: (n && n.timestamp) ? n.timestamp : (nData.timestamp || Date.now())
                };
                newOrder.push(gKey);
            }

            let ts = (n && n.timestamp) ? n.timestamp : (nData.timestamp || Date.now());
            if (ts >= groupedMap[gKey].latestTimestamp) {
                groupedMap[gKey].latestTimestamp = ts;
                groupedMap[gKey].latestSummary = nData.summary;
                groupedMap[gKey].latestBody = nData.body;
            }

            groupedMap[gKey].members.push({
                "appName": nData.appName,
                "summary": nData.summary,
                "body": nData.body,
                "iconPath": nData.iconPath,
                "image": nData.image,
                "imagePath": nData.imagePath,
                "actionsJson": nData.actionsJson,
                "hasActions": nData.hasActions,
                "uid": nData.uid,
                "notif": nData.notif,
                "timestamp": ts,
                "urgency": nData.urgency,
                "read": nData.read
            });
            groupedMap[gKey].count = groupedMap[gKey].members.length;
            if (!nData.read) {
                groupedMap[gKey].unreadCount++;
            }
        }

        for (let i = groupedHistoryModel.count - 1; i >= 0; i--) {
            let item = groupedHistoryModel.get(i);
            if (!item || !groupedMap[item.groupKey]) {
                groupedHistoryModel.remove(i, 1);
            }
        }

        for (let i = 0; i < newOrder.length; i++) {
            let gKey = newOrder[i];
            let gData = groupedMap[gKey];
            let itemsJsonStr = JSON.stringify(gData.members);

            let existingIndex = -1;
            for (let j = 0; j < groupedHistoryModel.count; j++) {
                let item = groupedHistoryModel.get(j);
                if (item && item.groupKey === gKey) {
                    existingIndex = j;
                    break;
                }
            }

            let modelEntry = {
                "groupKey": gKey,
                "displayName": gData.displayName,
                "icon": gData.icon,
                "count": gData.count,
                "unreadCount": gData.unreadCount,
                "latestSummary": gData.latestSummary,
                "latestBody": gData.latestBody,
                "latestTimestamp": gData.latestTimestamp,
                "itemsJson": itemsJsonStr
            };

            if (existingIndex === -1) {
                groupedHistoryModel.insert(i, modelEntry);
            } else {
                if (existingIndex !== i && existingIndex < groupedHistoryModel.count && i < groupedHistoryModel.count) {
                    groupedHistoryModel.move(existingIndex, i, 1);
                }
                let item = groupedHistoryModel.get(i);
                if (item) {
                    if (item.displayName !== modelEntry.displayName) item.displayName = modelEntry.displayName;
                    if (item.icon !== modelEntry.icon) item.icon = modelEntry.icon;
                    if (item.count !== modelEntry.count) item.count = modelEntry.count;
                    if (item.unreadCount !== modelEntry.unreadCount) item.unreadCount = modelEntry.unreadCount;
                    if (item.latestSummary !== modelEntry.latestSummary) item.latestSummary = modelEntry.latestSummary;
                    if (item.latestBody !== modelEntry.latestBody) item.latestBody = modelEntry.latestBody;
                    if (item.latestTimestamp !== modelEntry.latestTimestamp) item.latestTimestamp = modelEntry.latestTimestamp;
                    if (item.itemsJson !== modelEntry.itemsJson) item.itemsJson = modelEntry.itemsJson;
                }
            }
        }
    }

    Connections {
        target: historyModel
        function onCountChanged() {
            if (!root._isBatchUpdating) {
                root.rebuildGroups();
            }
        }
    }

    function clearNotifications(): void {
        root._isBatchUpdating = true;
        for (let key in root.liveNotifs) {
            let n = root.liveNotifs[key];
            if (n) {
                if (typeof n.dismiss === "function") {
                    n.dismiss();
                } else if (typeof n.close === "function") {
                    n.close();
                }
            }
        }
        root.liveNotifs = {};
        historyModel.clear();
        popupsModel.clear();
        groupedHistoryModel.clear();
        root._isBatchUpdating = false;
    }

    function dismissNotification(uid) {
        if (!historyModel || historyModel.count === 0) return;
        let n = root.liveNotifs[uid];
        delete root.liveNotifs[uid];

        if (n) {
            if (typeof n.dismiss === "function") n.dismiss();
            else if (typeof n.close === "function") n.close();
        }

        for (let i = 0; i < historyModel.count; i++) {
            let nData = historyModel.get(i);
            if (nData && nData.uid === uid) {
                historyModel.remove(i, 1);
                break;
            }
        }
    }

    function dismissGroup(groupKey) {
        if (!historyModel || historyModel.count === 0) return;
        root._isBatchUpdating = true;
        for (let i = historyModel.count - 1; i >= 0; i--) {
            let nData = historyModel.get(i);
            if (!nData) continue;
            let n = root.liveNotifs[nData.uid] || nData.notif;
            let resolved = resolveApp(n || nData);
            let gKey = resolved.groupKey;
            
            if (nData.urgency === 2) {
                gKey += "_crit_" + nData.uid;
            }

            if (gKey === groupKey) {
                delete root.liveNotifs[nData.uid];
                if (n) {
                    if (typeof n.dismiss === "function") n.dismiss();
                    else if (typeof n.close === "function") n.close();
                }
                if (i < historyModel.count) {
                    historyModel.remove(i, 1);
                }
            }
        }
        root._isBatchUpdating = false;
        rebuildGroups();
    }

    function removePopup(uid) {
        if (!popupsModel || popupsModel.count === 0) return;
        for (let i = popupsModel.count - 1; i >= 0; i--) {
            let p = popupsModel.get(i);
            if (!p) continue;
            let matches = (p.uid === uid || p.latestUid === uid);
            if (!matches && p.uidsJson) {
                try {
                    let uList = JSON.parse(p.uidsJson);
                    if (Array.isArray(uList) && uList.indexOf(uid) !== -1) {
                        matches = true;
                    }
                } catch (e) {}
            }
            if (matches) {
                if (i < popupsModel.count) {
                    popupsModel.remove(i, 1);
                }
                break;
            }
        }
    }

    function indiceEn(modelo, uid) {
        for (let i = 0; i < modelo.count; i++) {
            let item = modelo.get(i);
            if (item && item.uid === uid) return i;
        }
        return -1;
    }

    function accionesDe(n) {
        let lista = [];
        if (n.actions) {
            for (let i = 0; i < n.actions.length; i++) {
                lista.push({
                    "id": n.actions[i].identifier || "",
                    "text": n.actions[i].text || n.actions[i].name || "Action"
                });
            }
        }
        return lista;
    }

    // Los textos de un aviso, ya recortados, tal como van a los modelos.
    function datosDe(n) {
        let acciones = accionesDe(n);
        let imagen = (n.image ? n.image.toString() : "") || (n.imagePath ? n.imagePath.toString() : "") || (n.appIcon ? n.appIcon.toString() : "");
        return {
            "summary":     n.summary !== "" ? Texto.recortar(n.summary, Texto.TOPE_TITULO) : "No Title",
            "body":        Texto.recortar(n.body, Texto.TOPE_CUERPO),
            "image":       imagen,
            "imagePath":   imagen,
            "iconPath":    n.appIcon !== "" ? n.appIcon : "",
            "actionsJson": JSON.stringify(acciones),
            "hasActions":  acciones.length > 0,
            "urgency":     n.urgency
        };
    }

    function ventanaDe(uid, n, datos, ahora) {
        let resolved = resolveApp(n);
        return Object.assign({
            "uid":           uid,
            "latestUid":     uid,
            "uidsJson":      JSON.stringify([uid]),
            "groupKey":      resolved.groupKey,
            "appName":       resolved.displayName,
            "displayName":   resolved.displayName,
            "icon":          resolved.icon || datos.iconPath,
            "combinedBody":  datos.body,
            "messagesJson":  JSON.stringify(datos.body !== "" ? [datos.body] : []),
            "messagesCount": 1,
            "notif":         n,
            "timestamp":     ahora
        }, datos);
    }

    // Una app puede reemplazar un aviso que ya mandó (otro mensaje del mismo chat, el avance de una
    // descarga): el servidor cambia el mismo objeto y no vuelve a avisar, así que se actualiza aquí.
    function actualizarAviso(uid) {
        let n = root.liveNotifs[uid];
        let i = indiceEn(historyModel, uid);
        if (!n || i === -1) return;
        let datos = datosDe(n);
        let antes = historyModel.get(i);
        let textoNuevo = antes.summary !== datos.summary || antes.body !== datos.body;
        let cambio = textoNuevo || antes.image !== datos.image || antes.actionsJson !== datos.actionsJson || antes.urgency !== datos.urgency;
        if (!cambio) return;

        let ahora = Date.now();
        for (let k in datos) historyModel.setProperty(i, k, datos[k]);
        // Las barras de avance (hint «value») no cuentan como mensaje nuevo.
        let avance = n.hints && n.hints["value"] !== undefined;
        if (textoNuevo && !avance) {
            historyModel.setProperty(i, "timestamp", ahora);
            historyModel.setProperty(i, "read", false);
            root.anotarCallado(uid, n.urgency);
        }
        rebuildGroups();

        let p = indiceEn(popupsModel, uid);
        if (p !== -1) {
            for (let k in datos) popupsModel.setProperty(p, k, datos[k]);
            popupsModel.setProperty(p, "combinedBody", datos.body);
        } else if (textoNuevo && !avance && !root.sysPanelOpen) {
            popupsModel.insert(0, ventanaDe(uid, n, datos, ahora));
            root.popupAdded(uid, n);
        }
    }

    function vigilarCambios(n, uid) {
        let pendiente = false;
        // Un reemplazo cambia varias propiedades seguidas: se actualiza una sola vez.
        let alCambiar = () => {
            if (pendiente) return;
            pendiente = true;
            Qt.callLater(() => {
                pendiente = false;
                root.actualizarAviso(uid);
            });
        };
        let senales = [n.summaryChanged, n.bodyChanged, n.imageChanged, n.actionsChanged, n.urgencyChanged];
        for (let i = 0; i < senales.length; i++) {
            if (senales[i]) senales[i].connect(alCambiar);
        }
    }

    // El historial tiene tope; los urgentes se quedan mientras haya otros que sacar.
    function recortarHistorial() {
        while (historyModel.count > root.historyLimit) {
            let sale = historyModel.count - 1;
            for (let i = historyModel.count - 1; i > 0; i--) {
                if (historyModel.get(i).urgency !== 2) { sale = i; break; }
            }
            let vieja = historyModel.get(sale);
            if (!vieja) break;
            let antes = historyModel.count;
            root.removePopup(vieja.uid);
            root.dismissNotification(vieja.uid);
            if (historyModel.count === antes) historyModel.remove(sale, 1);
        }
    }

    NotificationServer {
        id: globalNotificationServer
        bodySupported: true
        actionsSupported: true
        // Contestar desde el aviso (Telegram, y los mensajes del cel con KDE Connect): ver Notification.qml
        inlineReplySupported: true
        imageSupported: true

        onNotification: (n) => {
            let now = Date.now();
            // Solo se descarta el mismo aviso repetido al instante. Antes se tiraba cualquier aviso
            // que llegara menos de 100 ms después de otro (dos mensajes juntos: se perdía uno).
            let clave = n.appName + "\n" + n.summary + "\n" + n.body;
            if (n.urgency !== 2 && clave === root.lastNotifKey && now - root.lastNotifTime < 100) {
                return;
            }
            root.lastNotifTime = now;
            root.lastNotifKey = clave;

            n.tracked = true;

            root.popupCounter++;
            let currentUid = root.popupCounter;
            root.liveNotifs[currentUid] = n;

            if (n.closed) {
                n.closed.connect(() => {
                    if (root.liveNotifs[currentUid]) {
                        delete root.liveNotifs[currentUid];
                        root.removePopup(currentUid);
                        let i = root.indiceEn(historyModel, currentUid);
                        if (i !== -1) historyModel.remove(i, 1);
                    }
                });
            }

            let datos = root.datosDe(n);
            historyModel.insert(0, Object.assign({
                "appName":   n.appName !== "" ? n.appName : "System",
                "uid":       currentUid,
                "notif":     n,
                "timestamp": now,
                "read":      false
            }, datos));
            // Vortex 1.7.5: el historial no tenía tope y cada entrada guarda la notificación viva (con
            // su imagen): con los avisos de WhatsApp, Discord… crecía toda la sesión.
            root.recortarHistorial();
            root.vigilarCambios(n, currentUid);
            root.anotarCallado(currentUid, n.urgency);

            if (!root.isStartup && !root.sysPanelOpen) {
                popupsModel.insert(0, root.ventanaDe(currentUid, n, datos, now));
                root.popupAdded(currentUid, n);
            }
        }
    }
}

.pragma library
// «Restablecer esta página»: qué ajuste es de qué página lo dice el campo «ajustes» de cada página en
// GuidePopup.qml (rutas dentro de settings.json; con «!» delante, lo tuyo que no se toca).

function copia(v) { return v === undefined ? undefined : JSON.parse(JSON.stringify(v)); }

function leer(obj, ruta) {
    let cur = obj;
    for (const p of ruta.split(".")) {
        if (cur === null || typeof cur !== "object" || !Object.prototype.hasOwnProperty.call(cur, p))
            return { hay: false };
        cur = cur[p];
    }
    return { hay: true, valor: cur };
}

function poner(obj, ruta, valor) {
    const partes = ruta.split(".");
    let cur = obj;
    for (let i = 0; i < partes.length - 1; i++) {
        if (cur[partes[i]] === null || typeof cur[partes[i]] !== "object") cur[partes[i]] = {};
        cur = cur[partes[i]];
    }
    cur[partes[partes.length - 1]] = valor;
}

// Sin el ajuste, cada parte del shell usa su valor de fábrica
function quitar(obj, ruta) {
    const partes = ruta.split(".");
    const ultima = partes.pop();
    const padre = partes.length ? leer(obj, partes.join(".")) : { hay: true, valor: obj };
    if (padre.hay && padre.valor !== null && typeof padre.valor === "object") delete padre.valor[ultima];
}

// «actual» con las rutas de la página tomadas de «origen» (los de fábrica; o, para deshacer, lo de antes).
// Nada fuera de esas rutas cambia.
function calcular(actual, origen, rutas) {
    const nuevo = copia(actual || {});
    for (const ruta of rutas.filter(r => r[0] !== "!")) {
        const o = leer(origen, ruta);
        if (o.hay) poner(nuevo, ruta, copia(o.valor));
        else quitar(nuevo, ruta);
    }
    for (const ruta of rutas.filter(r => r[0] === "!").map(r => r.slice(1))) {
        const a = leer(actual, ruta);
        if (a.hay) poner(nuevo, ruta, copia(a.valor));
        else quitar(nuevo, ruta);
    }
    // Las acciones de inactividad que creaste tú no son un ajuste de fábrica: se quedan
    if (rutas.indexOf("idle") !== -1) {
        const propias = leer(actual, "idle.actions");
        if (propias.hay) {
            for (const id in propias.valor) {
                if (propias.valor[id] && propias.valor[id].isCustom) poner(nuevo, "idle.actions." + id, copia(propias.valor[id]));
            }
        }
    }
    return nuevo;
}

// Sin mirar el orden de las claves
function igual(a, b) {
    if (a === b) return true;
    if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false;
    const ka = Object.keys(a), kb = Object.keys(b);
    return ka.length === kb.length && ka.every(k => Object.prototype.hasOwnProperty.call(b, k) && igual(a[k], b[k]));
}

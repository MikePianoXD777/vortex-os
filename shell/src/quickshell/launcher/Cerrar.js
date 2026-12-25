// «cerrar firefox» en el lanzador: qué se escribió, qué ventanas abiertas coinciden y qué se le pide
// a vortex-cerrar-app (Launcher.qml). Sin .pragma library para que pruebas/lanzador-cerrar.sh lo cargue
// con node. Recibe lo de Buscar.js por parámetro porque node no sabe de «.import».

// Siempre valen en español e inglés; los del idioma vienen de «applauncher.close_verbs»
var VERBOS = ["cerrar", "cierra", "close", "quit"];
// Chino, japonés y coreano (ya descompuesto) se escriben sin espacio: «关闭firefox», «firefoxを閉じる»
var SIN_ESPACIO = /[\u1100-\u11ff\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]/;
// Lo que queda pegado al nombre: «firefox를 닫아», «firefox را ببند», «firefox को बंद करो», «把firefox关掉»
var PEGADAS = ["を", "를", "을"];
var SUELTAS = ["را", "को"];

// El nombre de la app que se quiere cerrar (ya normalizado), o null si la frase no es «cerrar algo»
function interpretar(frase, verbosDelIdioma, normalizar) {
    var t = normalizar(frase).replace(/\s+/g, " ");
    var verbos = VERBOS.concat(String(verbosDelIdioma || "").split(",")).map(normalizar)
        .filter(function (v) { return v !== ""; })
        .sort(function (a, b) { return b.length - a.length; }); // «बंद करो» antes que «बंद»
    var nombre = "";
    for (var i = 0; i < verbos.length && nombre === ""; i++) {
        var v = verbos[i], pegado = SIN_ESPACIO.test(v);
        if (t.lastIndexOf(v + " ", 0) === 0) nombre = t.slice(v.length + 1);
        else if (pegado && t.lastIndexOf(v, 0) === 0) nombre = t.slice(v.length);
        else if (t.length > v.length + 1 && t.slice(-v.length - 1) === " " + v) nombre = t.slice(0, -v.length - 1);
        else if (pegado && t.length > v.length && t.slice(-v.length) === v) nombre = t.slice(0, -v.length);
    }
    nombre = nombre.trim();
    var colas = PEGADAS.map(normalizar).concat(SUELTAS.map(function (p) { return " " + normalizar(p); }));
    for (var j = 0; j < colas.length; j++)
        if (nombre.length > colas[j].length && nombre.slice(-colas[j].length) === colas[j])
            nombre = nombre.slice(0, -colas[j].length).trim();
    if (nombre.length > 1 && nombre.charAt(0) === "把") nombre = nombre.slice(1).trim();
    return nombre === "" ? null : nombre;
}

// Lo de «hyprctl clients -j», juntado por app. «resolver(clase)» da {id, nombre, icono, categorias,
// extra} o null. El shell y Hyprland nunca salen (y vortex-cerrar-app tampoco los cerraría).
function agrupar(clientes, resolver) {
    var grupos = [], porClave = {};
    for (var i = 0; i < clientes.length; i++) {
        var c = clientes[i];
        if (!c || c.mapped === false) continue;
        var clase = String(c.class || c.initialClass || "");
        var titulo = String(c.title || "");
        if (/^(?:\.?quickshell.*|org\.quickshell.*|qs|hyprland)$/i.test(clase) || (clase === "" && titulo === "")) continue;
        var info = resolver(clase) || {};
        var clave = "app:" + String(info.id || clase || titulo).toLowerCase();
        var g = porClave[clave];
        if (!g) {
            g = { id: info.id || "", clase: clase, nombre: info.nombre || clase || titulo, icono: info.icono || "",
                  categorias: info.categorias || [], extra: info.extra || "", ventanas: 0, pids: [], direcciones: [],
                  titulos: [], reciente: 1e9 };
            porClave[clave] = g;
            grupos.push(g);
        }
        g.ventanas++;
        if (c.pid > 1) { if (g.pids.indexOf(c.pid) < 0) g.pids.push(c.pid); }
        else if (c.address) g.direcciones.push(String(c.address));
        if (titulo !== "" && g.titulos.indexOf(titulo) < 0) g.titulos.push(titulo);
        if (c.focusHistoryID >= 0) g.reciente = Math.min(g.reciente, c.focusHistoryID);
    }
    return grupos;
}

// Las apps abiertas cuyo nombre coincide: la que mejor, y luego la usada hace menos. Ni letras
// salteadas ni la descripción (escalón 2 o menos): para cerrar hay que atinarle al nombre.
function coinciden(buscado, grupos, indice, escalon) {
    return grupos.map(function (g) {
        var x = indice({ nombre: g.nombre, id: g.id || g.clase, categorias: g.categorias, extra: g.extra + " " + g.clase });
        return { g: g, e: escalon(buscado, x) };
    }).filter(function (r) { return r.e >= 2.5; })
        .sort(function (a, b) { return b.e - a.e || a.g.reciente - b.g.reciente; })
        .map(function (r) { return r.g; });
}

// Lo que se ve debajo de «Cerrar X»: los títulos de sus ventanas (hasta cuatro)
function titulos(g) {
    var t = g.titulos.slice(0, 4).join(" · ");
    return g.titulos.length > 4 ? t + " …" : t;
}

// «vortex cerrar-app --nombre X --pid N…»; sin número de proceso, la dirección de la ventana
function orden(g) {
    var a = ["vortex", "cerrar-app", "--nombre", g.nombre];
    for (var i = 0; i < g.pids.length; i++) a.push("--pid", String(g.pids[i]));
    for (var j = 0; j < g.direcciones.length; j++) {
        var d = g.direcciones[j];
        a.push(d.lastIndexOf("0x", 0) === 0 ? d : "0x" + d);
    }
    return a;
}

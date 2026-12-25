// Los Ajustes dentro del lanzador (Launcher.qml): «luz nocturna» enseña el ajuste y Enter lleva a él; si
// es de prender y apagar, Enter lo cambia ahí mismo. La lista (ajustes.json) la saca del propio panel de
// Ajustes pruebas/ajustes-lanzador/generar.sh, con las claves de los textos, así que sirve en todos los
// idiomas. Aquí no se carga nada del panel: se lee la lista y se busca con guide/Busqueda.js.
// Sin .pragma library para que pruebas/ajustes-lanzador/prueba.js lo cargue con node.

// El identificador con el que el panel reconoce la fila (SettingsRow.effectiveSettingId)
function identificador(a, titulo) {
    if (a.id) return a.id;
    return String(titulo).toLowerCase().replace(/[\x00-\x2f\x3a-\x5e\x60\x7b-\x7f\s]/g, "_");
}

// Los textos en el idioma del escritorio. t(clave) traduce; normalizar es el de Busqueda.js.
function preparar(lista, t, normalizar) {
    return lista.map(function (a) {
        var titulo = t(a.t), desc = a.d ? t(a.d) : "";
        var lugar = [a.tab, a.sub].filter(function (p, i, l) { return p && l.indexOf(p) === i; })
            .map(function (p) { return t("guide.tabs." + p); });
        if (lugar.length === 2 && lugar[0] === lugar[1]) lugar.pop();
        var seccion = a.s ? t(a.s) : "";
        return {
            ajuste: a, nombre: titulo, desc: desc, lugar: lugar.join(" › "), seccion: seccion,
            titulo: normalizar(titulo),
            texto: normalizar([titulo, desc, seccion, lugar.join(" "), a.k || ""].join(" "))
        };
    });
}

// Los mejores para lo escrito. Con menos de 3 letras no, para no estorbarle a las apps.
function buscar(lista, escrito, Busqueda, tope) {
    if (Busqueda.normalizar(escrito).length < 3) return [];
    return Busqueda.buscar(lista, escrito)
        .filter(function (h) { return h.lugar <= 5; })
        .sort(function (a, b) { return a.lugar - b.lugar || lista[a.i].titulo.length - lista[b.i].titulo.length || a.i - b.i; })
        .slice(0, tope)
        .map(function (h) { return { fila: lista[h.i], lugar: h.lugar }; });
}

// Contra las apps (Buscar.puntaje: 6 millones el nombre exacto, 5 el principio, 4 en medio…): el ajuste
// que se llama como lo escrito va después de la app que se llama igual, y antes de las que solo se parecen.
function puntaje(lugar, orden) {
    return [5999999.5, 4900000, 3900000, 3800000, 3700000, 1500000][lugar] - orden;
}

function leer(ajustes, ruta) {
    var o = ajustes, p = ruta.split(".");
    for (var i = 0; i < p.length; i++) {
        if (o === null || typeof o !== "object" || !Object.prototype.hasOwnProperty.call(o, p[i])) return undefined;
        o = o[p[i]];
    }
    return o;
}

// ¿Está prendido? null = no es de prender y apagar
function encendido(a, ajustes) {
    if (!a.c) return null;
    var v = leer(ajustes, a.c);
    if (v === undefined || v === null) return a.f === true;
    return a.inv ? !v : !!v;
}

// Lo que hay que guardar para dejarlo como se pide
function valorPara(a, prendido) {
    return a.inv ? !prendido : prendido;
}

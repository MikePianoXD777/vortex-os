// La lógica de la vista de ventanas (Vista.qml): qué ventanas salen, en qué orden, dónde va cada una, qué
// coincide con lo escrito y a cuál se llega con las flechas. Aquí no se dibuja nada.
// Sin .pragma library para que pruebas/vista.sh lo cargue con node.

function normalizar(t) {
    return String(t || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").trim();
}

function mezclar(a, b, t) { return a + (b - a) * t; }
function entre(v, minimo, maximo) { return Math.max(minimo, Math.min(maximo, v)); }

// Lo que flota encima de todo y no es «otra ventana». La misma lista está en config/hypr/atajos.lua (Alt+Tab).
function fuera(v) {
    return v.clase === "vortex-miku" || v.titulo === "Vortex Player · Mini" || v.titulo === "Vortex Web · Imagen en imagen";
}

// Lo que contesta Hyprland a «j/clients» y «j/monitors», en lo que usa la vista. Las escondidas solo cuentan si
// son pestañas de un grupo: comparten el lugar de la que se ve.
function leerVentanas(clientes, monitores) {
    var visibles = {};
    (monitores || []).forEach(function (m) {
        if (m.activeWorkspace) visibles[m.activeWorkspace.name] = true;
        if (m.specialWorkspace && m.specialWorkspace.name) visibles[m.specialWorkspace.name] = true;
    });
    var salida = [];
    (clientes || []).forEach(function (c) {
        var enGrupo = (c.grouped || []).length > 0;
        if (c.mapped === false || (c.hidden && !enGrupo)) return;
        var v = {
            id: String(c.address),
            clase: String(c["class"] || c.initialClass || ""),
            titulo: String(c.title || c.initialTitle || ""),
            x: c.at[0], y: c.at[1], w: Math.max(1, c.size[0]), h: Math.max(1, c.size[1]),
            escritorio: c.workspace ? c.workspace.id : 0,
            nombreEscritorio: c.workspace ? String(c.workspace.name) : "",
            monitor: c.monitor,
            flotante: c.floating === true,
            completa: Number(c.fullscreen) || 0,
            pestana: c.hidden === true,
            uso: c.focusHistoryID >= 0 ? c.focusHistoryID : 1e6
        };
        v.especial = v.nombreEscritorio.indexOf("special") === 0;
        v.enPantalla = visibles[v.nombreEscritorio] === true && !v.pestana;
        if (!fuera(v)) salida.push(v);
    });
    return salida;
}

// Super+Tab: como se leen en la pantalla (por renglones y de izquierda a derecha), primero las del escritorio
// donde estás, luego las de los otros monitores y al final los demás escritorios. Así las ventanas casi no se
// cruzan al salir de su lugar.
function ordenEspacial(ventanas, monitor, alto) {
    var grupos = {};
    ventanas.forEach(function (v) {
        var clave = v.nombreEscritorio;
        if (!grupos[clave]) grupos[clave] = { peso: 0, id: v.escritorio, lista: [] };
        var g = grupos[clave];
        g.peso = v.especial ? 3 : (v.enPantalla || g.peso === 1 || g.peso === 0.5 ? (v.monitor === monitor ? 0.5 : 1) : 2);
        g.lista.push(v);
    });
    var orden = Object.keys(grupos).map(function (k) { return grupos[k]; });
    orden.sort(function (a, b) { return a.peso - b.peso || a.id - b.id; });
    var salida = [];
    orden.forEach(function (g) {
        var porAlto = g.lista.slice().sort(function (a, b) { return (a.y + a.h / 2) - (b.y + b.h / 2) || a.x - b.x; });
        var renglon = [], centro = null;
        function soltar() {
            renglon.sort(function (a, b) { return (a.x + a.w / 2) - (b.x + b.w / 2) || a.uso - b.uso; });
            salida = salida.concat(renglon);
            renglon = [];
        }
        porAlto.forEach(function (v) {
            var c = v.y + v.h / 2;
            if (centro === null || c - centro > alto / 3) {
                soltar();
                centro = c;
            }
            renglon.push(v);
        });
        soltar();
    });
    return salida;
}

// Alt+Tab: el orden lo manda atajos.lua; lo que aquí no se conozca se ignora y lo que falte va al final.
function ordenDe(ventanas, ids) {
    var porId = {}, salida = [];
    ventanas.forEach(function (v) { porId[v.id] = v; });
    (ids || []).forEach(function (id) {
        if (porId[id]) salida.push(porId[id]);
        delete porId[id];
    });
    return salida.concat(ventanas.filter(function (v) { return porId[v.id]; }));
}

// ¿Está en la ventana todo lo que se escribió? Cada palabra puede estar en la app o en el título.
function coincide(texto, v) {
    var pajar = normalizar(v.app + " " + v.clase + " " + v.titulo);
    return normalizar(texto).split(/\s+/).every(function (p) { return p === "" || pajar.indexOf(p) >= 0; });
}

// La mejor de las que coinciden: primero la app que empieza así, luego la palabra que empieza así, luego la que sea.
function mejor(texto, ventanas) {
    var q = normalizar(texto), elegida = -1, puntos = -1;
    ventanas.forEach(function (v, i) {
        if (!coincide(texto, v)) return;
        var p = normalizar(v.app).indexOf(q) === 0 ? 3
            : ((" " + normalizar(v.app + " " + v.titulo)).indexOf(" " + q) >= 0 ? 2 : 1);
        if (p > puntos) {
            puntos = p;
            elegida = i;
        }
    });
    return elegida;
}

// Cuánto se agranda una ventana chica respecto a las demás: a la misma escala exacta, una calculadora junto a un
// navegador quedaba del tamaño de un ícono.
function realce(v, pantalla) {
    var parte = entre(Math.max(v.w / pantalla.w, v.h / pantalla.h), 0.05, 1);
    return Math.min(2.2, Math.pow(parte, -0.38));
}

// Dónde va cada ventana dentro de «area»: renglones centrados, todas a la misma escala (menos el realce de las
// chicas) y lo más grandes que quepan. o: { aire, pie (alto del título), minimo (ancho), tope (escala), derecha }.
// Devuelve, en el mismo orden, el rectángulo de la imagen de cada una; su título va abajo, en los «pie» que siguen.
function acomodar(ventanas, area, pantalla, o) {
    var n = ventanas.length;
    if (n === 0 || area.w <= 0 || area.h <= 0) return [];
    var base = ventanas.map(function (v) {
        var r = realce(v, pantalla);
        return { w: v.w * r, h: v.h * r, tope: Math.min(o.tope, 1 / r) };
    });
    function medida(i, s) {
        var e = Math.min(s, base[i].tope);
        return { w: base[i].w * e, h: base[i].h * e };
    }
    function celda(i, s) { return Math.max(o.minimo, medida(i, s).w); }
    function alto(desde, hasta, s) {
        var h = 0;
        for (var i = desde; i < hasta; i++) h = Math.max(h, medida(i, s).h);
        return h + o.pie;
    }
    // Llena renglones de corrido; null si no caben.
    function llenar(s) {
        var cortes = [0], ancho = 0, i;
        for (i = 0; i < n; i++) {
            var c = celda(i, s);
            if (c > area.w) return null;
            if (ancho > 0 && ancho + o.aire + c > area.w) {
                cortes.push(i);
                ancho = c;
            } else {
                ancho += (ancho > 0 ? o.aire : 0) + c;
            }
        }
        cortes.push(n);
        var total = (cortes.length - 2) * o.aire;
        for (i = 0; i < cortes.length - 1; i++) total += alto(cortes[i], cortes[i + 1], s);
        return total <= area.h ? cortes : null;
    }
    var bajo = 0.01, tope = 1.0, cortes = null;
    if ((cortes = llenar(tope))) bajo = tope;
    else for (var v = 0; v < 24; v++) {
        var medio = (bajo + tope) / 2, r = llenar(medio);
        if (r) {
            bajo = medio;
            cortes = r;
        } else {
            tope = medio;
        }
    }
    // Ni a la escala mínima (cientos de ventanas): el ancho mínimo cede.
    if (!cortes) return o.minimo > 24 ? acomodar(ventanas, area, pantalla, Object.assign({}, o, { minimo: o.minimo / 2, pie: o.pie / 2, aire: o.aire / 2 })) : [];
    var s = bajo;
    cortes = emparejar(cortes, s) || cortes;

    // El último renglón no se queda con una sola: con los mismos renglones, el más ancho se hace lo más angosto posible.
    function emparejar(antes, s) {
        var filas = antes.length - 1;
        if (filas < 2) return antes;
        var suma = [0];
        for (var i = 0; i < n; i++) suma.push(suma[i] + celda(i, s) + o.aire);
        var mejorF = [], de = [];
        for (var f = 0; f <= filas; f++) {
            mejorF.push([]);
            de.push([]);
            for (i = 0; i <= n; i++) {
                mejorF[f].push(f === 0 && i === 0 ? 0 : Infinity);
                de[f].push(0);
                if (f === 0) continue;
                for (var j = f - 1; j < i; j++) {
                    var peor = Math.max(mejorF[f - 1][j], suma[i] - suma[j]);
                    if (peor < mejorF[f][i]) {
                        mejorF[f][i] = peor;
                        de[f][i] = j;
                    }
                }
            }
        }
        var c = [n];
        for (f = filas, i = n; f > 0; f--) {
            i = de[f][i];
            c.unshift(i);
        }
        var total = (filas - 1) * o.aire;
        for (i = 0; i < filas; i++) total += alto(c[i], c[i + 1], s);
        return total <= area.h && mejorF[filas][n] - o.aire <= area.w ? c : null;
    }

    var altos = [], todo = (cortes.length - 2) * o.aire, k;
    for (k = 0; k < cortes.length - 1; k++) {
        altos.push(alto(cortes[k], cortes[k + 1], s));
        todo += altos[k];
    }
    var y = area.y + (area.h - todo) / 2, salida = [];
    for (k = 0; k < cortes.length - 1; k++) {
        var ancho = -o.aire, i;
        for (i = cortes[k]; i < cortes[k + 1]; i++) ancho += celda(i, s) + o.aire;
        var x = area.x + (area.w - ancho) / 2;
        for (i = cortes[k]; i < cortes[k + 1]; i++) {
            var m = medida(i, s), c = celda(i, s);
            var izquierda = o.derecha ? 2 * area.x + area.w - x - c : x;
            salida.push({
                x: Math.round(izquierda + (c - m.w) / 2), y: Math.round(y + altos[k] - o.pie - m.h),
                w: Math.round(m.w), h: Math.round(m.h), celda: Math.round(c), fila: k
            });
            x += c + o.aire;
        }
        y += altos[k] + o.aire;
    }
    return salida;
}

// La ventana a la que se llega desde «i» con una flecha. A los lados, la que sigue en el renglón (y del final
// salta al siguiente); arriba y abajo, la más cercana del renglón de al lado.
function vecina(rects, i, hacia) {
    var n = rects.length;
    if (n === 0) return -1;
    if (i < 0 || i >= n) return 0;
    var a = rects[i], ax = a.x + a.w / 2, mejorI = i, mejorD = Infinity;
    if (hacia === "izquierda" || hacia === "derecha") {
        var signo = hacia === "derecha" ? 1 : -1;
        rects.forEach(function (b, j) {
            var d = (b.x + b.w / 2 - ax) * signo;
            if (j !== i && b.fila === a.fila && d > 0 && d < mejorD) {
                mejorD = d;
                mejorI = j;
            }
        });
        if (mejorI !== i) return mejorI;
        var filas = rects[n - 1].fila + 1, fila = (a.fila + signo + filas) % filas;
        rects.forEach(function (b, j) {
            var d = (b.x + b.w / 2) * signo;
            if (b.fila === fila && d < mejorD) {
                mejorD = d;
                mejorI = j;
            }
        });
        return mejorI;
    }
    var destino = a.fila + (hacia === "abajo" ? 1 : -1);
    rects.forEach(function (b, j) {
        var d = Math.abs(b.x + b.w / 2 - ax);
        if (b.fila === destino && d < mejorD) {
            mejorD = d;
            mejorI = j;
        }
    });
    return mejorI;
}

// La tira de escritorios: los que existen (sin los especiales) y uno vacío para estrenar. «actual» es el del
// monitor donde salió la vista.
function escritorios(espacios, monitores, ventanas, monitor) {
    var actual = 0, visibles = {};
    (monitores || []).forEach(function (m) {
        if (!m.activeWorkspace) return;
        visibles[m.activeWorkspace.id] = true;
        if (m.id === monitor) actual = m.activeWorkspace.id;
    });
    var lista = (espacios || []).filter(function (e) { return e.id > 0; }).map(function (e) {
        return { id: e.id, nombre: String(e.name), monitor: e.monitorID, actual: e.id === actual, visible: visibles[e.id] === true,
            vacio: !ventanas.some(function (v) { return v.escritorio === e.id; }) };
    });
    lista.sort(function (a, b) { return a.id - b.id; });
    var libre = lista.reduce(function (m, e) { return Math.max(m, e.id); }, 0) + 1;
    // Si ya estás en uno vacío, otro vacío no hace falta.
    if (lista.length > 0 && !lista.some(function (e) { return e.vacio; }))
        lista.push({ id: libre, nombre: String(libre), monitor: monitor, actual: false, visible: false, vacio: true, nuevo: true });
    return lista;
}

// Un rectángulo del monitor dentro de una tarjeta de la tira.
function enTarjeta(v, m, tarjeta) {
    var k = Math.min(tarjeta.w / m.w, tarjeta.h / m.h);
    return { x: tarjeta.x + (v.x - m.x) * k, y: tarjeta.y + (v.y - m.y) * k, w: v.w * k, h: v.h * k };
}

// El monitor en píxeles lógicos (Hyprland da los del modo, sin girar ni escalar).
function medidasMonitor(m) {
    var girado = (Number(m.transform) || 0) % 2 === 1, escala = m.scale > 0 ? m.scale : 1;
    return { id: m.id, nombre: m.name, x: m.x, y: m.y,
        w: (girado ? m.height : m.width) / escala, h: (girado ? m.width : m.height) / escala };
}

// Vortex 5.1.8: dónde queda cada pantalla al cambiar la escala o prenderla desde Ajustes → Pantalla.
//
// Antes se mandaba position = "auto" y Hyprland ponía la pantalla al final de la fila: se perdía el
// acomodo que la persona había elegido. Ahora la pantalla se queda en su lugar y, si cambió de
// tamaño, las que están a su derecha o abajo se recorren lo mismo, para no encimarse ni dejar un
// hueco donde se atore el mouse.
//
// Cada pantalla es una fila de «hyprctl monitors all -j». Sin .pragma library para que
// pruebas/monitores.sh lo cargue con node.

// Tamaño que ocupa en el escritorio: con la escala y, si está girada 90°, ancho y alto cambiados.
function tamano(m, escala) {
    var e = escala || m.scale || 1;
    var girada = (m.transform || 0) % 2 === 1;
    return {
        w: Math.round((girada ? m.height : m.width) / e),
        h: Math.round((girada ? m.width : m.height) / e)
    };
}

function enUso(m) {
    return m.disabled !== true && (!m.mirrorOf || m.mirrorOf === "none");
}

function seEnciman(a, b) {
    return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

// alCambiarEscala(pantallas, nombre, escala) → { NOMBRE: "XxY" } con la pantalla y las vecinas que se
// mueven; null si no hay un acomodo sin encimarse (entonces decide Hyprland, con "auto").
function alCambiarEscala(pantallas, nombre, escala) {
    var yo = pantallas.find(function (m) { return m.name === nombre; });
    if (!yo || !enUso(yo)) return null;
    var antes = tamano(yo), despues = tamano(yo, escala);
    var salida = {}, cajas = [];
    pantallas.filter(enUso).forEach(function (m) {
        var t = m === yo ? despues : tamano(m);
        var caja = { x: m.x, y: m.y, w: t.w, h: t.h };
        if (m !== yo) {
            if (m.x >= yo.x + antes.w) caja.x += despues.w - antes.w;
            if (m.y >= yo.y + antes.h) caja.y += despues.h - antes.h;
        }
        if (m === yo || caja.x !== m.x || caja.y !== m.y) salida[m.name] = caja.x + "x" + caja.y;
        cajas.push(caja);
    });
    for (var i = 0; i < cajas.length; i++)
        for (var j = i + 1; j < cajas.length; j++)
            if (seEnciman(cajas[i], cajas[j])) return null;
    return salida;
}

// alPrender(pantallas, nombre, guardada) → "XxY" donde estaba antes de apagarla, o "auto" si no se
// sabe o si otra pantalla ya ocupa ese lugar. «guardada» es su fila de antes de apagarla.
function alPrender(pantallas, nombre, guardada) {
    if (!guardada) return "auto";
    var t = tamano(guardada);
    var caja = { x: guardada.x, y: guardada.y, w: t.w, h: t.h };
    var ocupado = pantallas.some(function (m) {
        if (m.name === nombre || !enUso(m)) return false;
        var o = tamano(m);
        return seEnciman(caja, { x: m.x, y: m.y, w: o.w, h: o.h });
    });
    return ocupado ? "auto" : guardada.x + "x" + guardada.y;
}

// La línea de Lua para una pantalla, con su giro y sus 10 bits: hl.monitor quita lo que no se repite.
function comando(m, modo, posicion, escala) {
    return 'hl.monitor({ output = "' + m.name + '", mode = "' + modo + '", position = "' + posicion +
        '", scale = ' + escala + (m.transform ? ", transform = " + m.transform : "") +
        (/2101010/.test(m.currentFormat || "") ? ", bitdepth = 10" : "") + ", disabled = false })";
}

function modo(m) {
    return m.width + "x" + m.height + "@" + Number(m.refreshRate).toFixed(3);
}

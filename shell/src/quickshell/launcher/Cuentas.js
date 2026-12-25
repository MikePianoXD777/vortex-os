.pragma library
// Cuenta regresiva desde el lanzador: «examen el 15», «examen el 15 de enero», «viaje el viernes», «cumple
// mañana», «entrega 15/01», «exam on jan 15». Sin nada de QML, para probarlo con node (pruebas/cuentas.sh).
// Los nombres de meses y días del idioma del escritorio los pone quien llama (salen de Qt), y las palabras
// («mañana», «el»…), de las traducciones; español e inglés se entienden siempre.

var BASE = {
    meses: [["enero", "january", "jan", "ene"], ["febrero", "february", "feb"], ["marzo", "march", "mar"],
            ["abril", "april", "abr", "apr"], ["mayo", "may"], ["junio", "june", "jun"], ["julio", "july", "jul"],
            ["agosto", "august", "ago", "aug"], ["septiembre", "setiembre", "september", "sep", "sept"],
            ["octubre", "october", "oct"], ["noviembre", "november", "nov"], ["diciembre", "december", "dic", "dec"]],
    // 0 = domingo, como Date.getDay()
    dias: [["domingo", "sunday"], ["lunes", "monday"], ["martes", "tuesday"], ["miercoles", "wednesday"],
           ["jueves", "thursday"], ["viernes", "friday"], ["sabado", "saturday"]],
    hoy: ["hoy", "today"],
    manana: ["manana", "tomorrow"],
    pasado: ["pasado manana", "day after tomorrow", "the day after tomorrow"],
    // Delante de un número o de un día de la semana
    el: ["el", "el dia", "para el", "para el dia", "on", "on the", "the"],
    // Delante de un día de la semana (con «este», el de hoy cuenta)
    proximo: ["el proximo", "proximo", "next", "on next", "para el proximo"],
    este: ["este", "this", "para este"]
};

// Minúsculas y sin acentos, sin cambiar el largo (las posiciones sirven para cortar el original)
function llano(s) {
    var out = "";
    for (var i = 0; i < s.length; i++) {
        var c = s[i].toLowerCase();
        var d = c.normalize("NFD").replace(/[̀-ͯ]/g, "");
        out += d.length === 1 ? d : (c.length === 1 ? c : s[i]);
    }
    return out;
}

function limpia(palabra) {
    return llano(String(palabra).normalize("NFC")).replace(/^[«»"'(¿¡]+|[»"'),;:!?]+$/g, "");
}

function frases(lista) {
    var out = [];
    for (var i = 0; i < (lista || []).length; i++) {
        var f = limpia(lista[i]).replace(/\s+/g, " ").trim();
        if (f !== "") out.push(f);
    }
    return out;
}

// El vocabulario de aquí más el del idioma del escritorio
function vocabulario(extra) {
    var v = {};
    var e = extra || {};
    var claves = ["hoy", "manana", "pasado", "el", "proximo", "este"];
    for (var i = 0; i < claves.length; i++) v[claves[i]] = frases(BASE[claves[i]].concat(e[claves[i]] || []));
    v.meses = [];
    v.dias = [];
    for (var m = 0; m < 12; m++) v.meses.push(frases(BASE.meses[m].concat((e.meses || [])[m] || []))
                                              .map(function (x) { return x.replace(/\.$/, ""); }));
    for (var d = 0; d < 7; d++) v.dias.push(frases(BASE.dias[d].concat((e.dias || [])[d] || [])));
    v.mesPrimero = e.mesPrimero === true; // «1/15» de Estados Unidos
    return v;
}

function indiceDe(tabla, palabra) {
    var p = palabra.replace(/\.$/, "");
    for (var i = 0; i < tabla.length; i++) if (tabla[i].indexOf(p) >= 0) return i;
    return -1;
}

function fechaValida(a, m, d) {
    var f = new Date(a, m, d, 12);
    return f.getFullYear() === a && f.getMonth() === m && f.getDate() === d ? f : null;
}

function iso(f) {
    var dos = function (n) { return (n < 10 ? "0" : "") + n; };
    return f.getFullYear() + "-" + dos(f.getMonth() + 1) + "-" + dos(f.getDate());
}

// Días de calendario entre dos «aaaa-mm-dd» (sin que el cambio de horario mueva nada)
function dias(fecha, hoy) {
    var a = String(fecha).split("-"), b = String(hoy).split("-");
    return Math.round((Date.UTC(+a[0], a[1] - 1, +a[2]) - Date.UTC(+b[0], b[1] - 1, +b[2])) / 86400000);
}

// Sin año: la próxima vez que caiga ese día y mes (hoy cuenta)
function proximaDelMes(d, m, ahora) {
    var hoy = new Date(ahora.getFullYear(), ahora.getMonth(), ahora.getDate(), 12);
    for (var a = ahora.getFullYear(); a <= ahora.getFullYear() + 8; a++) {
        var f = fechaValida(a, m, d);
        if (f && f >= hoy) return f;
    }
    return null;
}

function conAnio(d, m, a, ahora) {
    var f = fechaValida(a < 100 ? 2000 + a : a, m, d);
    return f && f >= new Date(ahora.getFullYear(), ahora.getMonth(), ahora.getDate(), 12) ? f : null;
}

function numeroDeDia(p) {
    var m = p.match(/^(\d{1,2})(?:st|nd|rd|th|º|°|o|er|e|\.)?$/);
    var n = m ? parseInt(m[1], 10) : 0;
    return n >= 1 && n <= 31 ? n : 0;
}

// «15/01», «15/1/2027», «15.01.» (con punto solo si termina en punto o trae año: «python 3.12» no es fecha)
function numerica(p, v, ahora) {
    var m = p.match(/^(\d{1,2})\/(\d{1,2})(?:\/(\d{2}|\d{4}))?$/) || p.match(/^(\d{1,2})\.(\d{1,2})\.(\d{4})?$/);
    if (!m) return null;
    var x = parseInt(m[1], 10), y = parseInt(m[2], 10);
    var d = x, mes = y;
    if ((v.mesPrimero && x <= 12) || y > 12) { d = y; mes = x; }
    if (mes < 1 || mes > 12 || d < 1 || d > 31) return null;
    return m[3] ? conAnio(d, mes - 1, parseInt(m[3], 10), ahora) : proximaDelMes(d, mes - 1, ahora);
}

// Las palabras (ya llanas) son justo una fecha: devuelve { f: Date, simple } o null.
// «simple» = una sola palabra como «mañana», que tras «de», «la»… no es fecha.
function fechaDe(palabras, v, ahora) {
    var frase = palabras.join(" ");
    var hoy = new Date(ahora.getFullYear(), ahora.getMonth(), ahora.getDate(), 12);
    var dentro = function (n) { var f = new Date(hoy.getTime()); f.setDate(f.getDate() + n); return f; };
    var rel = v.pasado.indexOf(frase) >= 0 ? 2 : v.manana.indexOf(frase) >= 0 ? 1 : v.hoy.indexOf(frase) >= 0 ? 0 : -1;
    if (rel >= 0) return { f: dentro(rel), simple: true };

    var conectores = [""].concat(v.el, v.proximo, v.este);
    for (var i = 0; i < conectores.length; i++) {
        var c = conectores[i];
        if (c !== "" && frase.indexOf(c + " ") !== 0) continue;
        var r = c === "" ? palabras : palabras.slice(c.split(" ").length);
        var f = fechaSinConector(r, c, v, ahora, dentro);
        if (f) return { f: f, simple: false };
    }
    return null;
}

function fechaSinConector(r, conector, v, ahora, dentro) {
    if (r.length === 0 || r.length > 5) return null;
    var esEl = conector !== "" && v.el.indexOf(conector) >= 0;
    if (r.length === 1) {
        var semana = indiceDe(v.dias, r[0]);
        if (semana >= 0) {
            // Sin «el», «on»… no: «black friday» es una búsqueda, no una cuenta
            if (conector === "") return null;
            var n = (semana - ahora.getDay() + 7) % 7;
            return dentro(n === 0 && v.este.indexOf(conector) < 0 ? 7 : n);
        }
        var num = numerica(r[0], v, ahora);
        if (num) return num;
        var solo = numeroDeDia(r[0]);
        if (!solo || !esEl) return null;
        // «el 15» que ya pasó es el del mes que entra (o el siguiente que tenga ese día)
        for (var k = 0; k < 4; k++) {
            var cand = fechaValida(ahora.getFullYear() + Math.floor((ahora.getMonth() + k) / 12),
                                   (ahora.getMonth() + k) % 12, solo);
            if (cand && (k > 0 || solo >= ahora.getDate())) return cand;
        }
        return null;
    }
    // «15 de enero», «15 enero», «january 15», «15th of january», «15 de enero de 2027»
    var anio = 0;
    var t = r.slice();
    if (/^(19|20|21)\d\d$/.test(t[t.length - 1])) {
        anio = parseInt(t.pop(), 10);
        if (t[t.length - 1] === "de" || t[t.length - 1] === "del" || t[t.length - 1] === "of") t.pop();
    }
    var d = 0, m = -1;
    if (t.length === 3 && ["de", "of", "del"].indexOf(t[1]) >= 0) t = [t[0], t[2]];
    if (t.length === 2) {
        if (numeroDeDia(t[0]) && (m = indiceDe(v.meses, t[1])) >= 0) d = numeroDeDia(t[0]);
        else if (numeroDeDia(t[1]) && (m = indiceDe(v.meses, t[0])) >= 0) d = numeroDeDia(t[1]);
    } else if (t.length === 1 && anio) {
        return null;
    }
    if (!d || m < 0) return null;
    return anio ? conAnio(d, m, anio, ahora) : proximaDelMes(d, m, ahora);
}

function nombreLimpio(palabras) {
    var p = palabras.slice();
    var sobra = /^(?:el|la|the|es|is|para|on|for|:|-|–|,)$/;
    while (p.length && sobra.test(limpia(p[p.length - 1]) || p[p.length - 1])) p.pop();
    while (p.length && /^(?:el|la|the|:|-|–)$/.test(limpia(p[0]) || p[0])) p.shift();
    var n = p.join(" ").replace(/^[\s,.;:\-–]+|[\s,.;:\-–]+$/g, "");
    // Un nombre de puros números y signos es una cuenta de la calculadora
    if (n.replace(/[\d\s.,;:+\-*\/()=%^!?'"«»$€]/g, "") === "") return "";
    return n.charAt(0).toUpperCase() + n.slice(1);
}

// Chino, japonés y coreano se escriben sin espacios: «考试15号», «1月15日テスト», «시험 1월 15일»
function sinEspacios(texto, ahora) {
    var m = texto.match(/(?:(\d{1,2})\s*[月월]\s*)?(\d{1,2})\s*[日号號일]/);
    var f = null;
    if (m) {
        var d = parseInt(m[2], 10);
        if (d >= 1 && d <= 31) {
            if (m[1]) f = m[1] >= 1 && m[1] <= 12 ? proximaDelMes(d, m[1] - 1, ahora) : null;
            else for (var k = 0; k < 4 && !f; k++) {
                var c = fechaValida(ahora.getFullYear() + Math.floor((ahora.getMonth() + k) / 12),
                                    (ahora.getMonth() + k) % 12, d);
                if (c && (k > 0 || d >= ahora.getDate())) f = c;
            }
        }
    } else {
        m = texto.match(/(明天|明日|あした|내일)/);
        if (m) f = new Date(ahora.getFullYear(), ahora.getMonth(), ahora.getDate() + 1, 12);
    }
    if (!f) return null;
    var nombre = (texto.slice(0, m.index) + " " + texto.slice(m.index + m[0].length))
        .replace(/\s+/g, " ").trim().replace(/^[的は、,]+|[的は、,]+$/g, "").trim();
    nombre = nombreLimpio(nombre.split(" "));
    return nombre === "" ? null : { nombre: nombre, fecha: iso(f) };
}

// Devuelve { nombre: "Examen", fecha: "2027-01-15" } o null. La fecha va al final o al principio.
function interpretar(frase, ahoraMs, extra) {
    var texto = String(frase).normalize("NFC").trim();
    if (texto === "" || texto.length > 80 || /^[>?]/.test(texto)) return null;
    var ahora = new Date(ahoraMs);
    var v = vocabulario(extra);
    var original = texto.split(/\s+/);
    var llanas = original.map(limpia);
    var total = original.length;
    for (var k = Math.min(7, total - 1); k >= 1; k--) {
        var fin = fechaDe(llanas.slice(total - k), v, ahora);
        // «entrenar 5 de la mañana», «el clima de mañana»: no es una fecha
        if (fin && !(fin.simple && /^(?:la|las|de|por|of|the)$/.test(llanas[total - k - 1]))) {
            var nombre = nombreLimpio(original.slice(0, total - k));
            if (nombre !== "") return { nombre: nombre, fecha: iso(fin.f) };
        }
        var ini = fechaDe(llanas.slice(0, k), v, ahora);
        if (ini) {
            var resto = nombreLimpio(original.slice(k));
            // «mañana de lluvia», «hoy toca pizza» son frases, no fechas
            if (resto !== "" && !ini.simple) return { nombre: resto, fecha: iso(ini.f) };
        }
    }
    return sinEspacios(texto, ahora);
}

// «cuenta regresiva», «countdowns»: pide la lista
function esLista(frase, extra) {
    var f = limpia(String(frase).trim()).replace(/\s+/g, " ");
    return frases(["cuenta regresiva", "cuentas regresivas", "countdown", "countdowns"].concat(extra || [])).indexOf(f) >= 0;
}

// La primera que sigue (hoy cuenta); las pasadas se quitan
function vigentes(lista, hoy) {
    return (Array.isArray(lista) ? lista : [])
        .filter(function (c) {
            return c && typeof c.nombre === "string" && /^\d{4}-\d\d-\d\d$/.test(c.fecha) && dias(c.fecha, hoy) >= 0;
        })
        .sort(function (a, b) { return a.fecha < b.fecha ? -1 : a.fecha > b.fecha ? 1 : 0; });
}

.pragma library

// El buscador de Ajustes: encuentra las cosas como las diría una persona, con o sin acentos, con las
// palabras en cualquier orden y con los nombres de todos los días («letra» es «fuente», «lag» es
// «rendimiento»). Lo usa GuidePopup.qml; pruebas/busqueda-ajustes.js lo prueba con node.

var VACIAS = ["a", "al", "como", "con", "de", "del", "el", "en", "la", "las", "lo", "los", "me", "mi", "mis",
              "no", "o", "para", "pongo", "poner", "por", "que", "quiero", "se", "un", "una", "y",
              "cambiar", "cambio", "tipo", "va", "the", "of", "to", "my", "for", "in", "on", "and", "an", "how"];

// Cada grupo son formas de decir lo mismo. Van sin acentos y en minúsculas.
var SINONIMOS = [
    ["fondo", "wallpaper"],
    ["volumen", "sonido", "audio", "sound", "volume", "sfx"],
    ["notificacion", "aviso", "alerta", "notification"],
    ["suspender", "suspension", "suspend", "reposo", "inactividad", "dormir", "duerma", "idle", "sleep"],
    ["apagar", "apague", "apaga", "inactividad", "dpms"],
    ["pantalla", "monitor", "display", "screen"],
    ["bloqueo", "bloquear", "bloquee", "lock"],
    ["contrasena", "password", "clave"],
    ["huella", "fingerprint"],
    ["letra", "fuente", "tipografia", "font"],
    ["color", "tema", "theme", "paleta"],
    ["oscuro", "claro", "modo de color", "dark mode", "light mode"],
    ["reloj", "hora", "clock", "time format"],
    ["clima", "meteorolog", "weather"],
    ["ciudad", "ubicacion", "location"],
    ["bateria", "battery", "laptop", "portatil"],
    ["lento", "lenta", "lag", "trabado", "trabada", "rendimiento", "performance", "optimizar"],
    ["transparencia", "transparente", "opacidad", "opacity"],
    ["desenfoque", "desenfocado", "blur"],
    ["esquina", "borde", "redonda", "redondeada", "radius", "radio"],
    ["captura", "screenshot", "pantallazo"],
    ["nocturna", "luz azul", "night light"],
    ["idioma", "language", "espanol", "ingles"],
    ["foto", "avatar"],
    ["letra grande", "escala", "zoom"],
    ["grande", "chico", "pequeno", "tamano", "escala", "size"],
    ["esconder", "ocultar", "oculte", "esconda", "autohide"],
    ["raton", "mouse", "cursor"],
    ["actualizar", "actualizacion", "update"],
    ["molestar", "silenciar", "dnd"]
];

function normalizar(texto) {
    return String(texto || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/\s+/g, " ").trim();
}

function palabras(consulta) {
    var todas = normalizar(consulta).split(" ").filter(function (p) { return p !== ""; });
    var utiles = todas.filter(function (p) { return VACIAS.indexOf(p) === -1; });
    // Mientras escribe («de», «no»…) no se queda sin nada que buscar.
    return utiles.length > 0 ? utiles : todas;
}

// «notificaciones» → «notificacion», «colores» → «color», «fondos» → «fondo»
function raices(p) {
    var r = [p];
    if (p.length > 4 && p.slice(-2) === "es") r.push(p.slice(0, -2));
    if (p.length > 3 && p.slice(-1) === "s") r.push(p.slice(0, -1));
    return r;
}

function variantes(p) {
    var formas = raices(p);
    var salida = formas.slice();
    for (var i = 0; i < SINONIMOS.length; i++) {
        var grupo = SINONIMOS[i];
        if (!formas.some(function (f) { return grupo.indexOf(f) !== -1; })) continue;
        for (var j = 0; j < grupo.length; j++)
            if (salida.indexOf(grupo[j]) === -1) salida.push(grupo[j]);
    }
    return salida;
}

// Las siglas cortas («fps», «ocr») y los pedazos a medio escribir valen como parte de una palabra; los
// sinónimos cortos solo al principio de una palabra, para que «lag» no aparezca dentro de otra.
function contiene(texto, forma, escrita) {
    if (escrita || forma.length > 4) return texto.indexOf(forma) !== -1;
    return (" " + texto).replace(/[^a-z0-9]+/g, " ").indexOf(" " + forma) !== -1;
}

function tiene(texto, palabra) {
    var escritas = raices(palabra);
    return variantes(palabra).some(function (f) { return contiene(texto, f, escritas.indexOf(f) !== -1); });
}

// entradas: [{ titulo, texto }] ya normalizados (texto = todo lo que se puede buscar, con el título).
// Devuelve [{ i, lugar }] de las que coinciden; lugar más chico = mejor. Si ninguna tiene todas las
// palabras, salen las que tengan la mayoría.
function buscar(entradas, consulta) {
    var lista = palabras(consulta);
    if (lista.length === 0) return [];
    var q = normalizar(consulta);
    var salida = [];
    var mejor = lista.length > 1 ? Math.floor(lista.length / 2) + 1 : 1;
    for (var i = 0; i < entradas.length; i++) {
        var e = entradas[i];
        var n = 0, enTitulo = 0, literales = 0;
        for (var k = 0; k < lista.length; k++) {
            if (!tiene(e.texto, lista[k])) continue;
            n++;
            if (tiene(e.titulo, lista[k])) enTitulo++;
            if (e.titulo.indexOf(lista[k]) !== -1) literales++;
        }
        if (n < mejor) continue;
        if (n > mejor) { mejor = n; salida = []; }
        var lugar;
        if (e.titulo === q) lugar = 0;
        else if (e.titulo.indexOf(q) === 0) lugar = 1;
        else if (e.titulo.indexOf(q) > 0) lugar = 2;
        else if (literales === n) lugar = 3;
        else if (enTitulo === n) lugar = 4;
        else if (enTitulo > 0) lugar = 5;
        else lugar = 6;
        salida.push({ i: i, lugar: lugar });
    }
    return salida;
}

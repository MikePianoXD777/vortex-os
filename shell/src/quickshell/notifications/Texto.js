.pragma library

// El texto de un aviso lo escribe cualquier app (o una página web): se recorta y se limpia antes
// de enseñarlo, para que no congele el shell ni se interprete como lo que no es.

var TOPE_TITULO = 300;
var TOPE_CUERPO = 4000;

function recortar(texto, tope) {
    var t = String(texto === undefined || texto === null ? "" : texto);
    if (t.length <= tope) return t;
    return t.substring(0, tope) + "…";
}

function _sinEtiquetas(t) {
    return t.replace(/<img\b[^>]*?\balt="([^"]*)"[^>]*>/gi, "$1")
            .replace(/<\/?(a|img|b|i|u|s)\b[^<>]*>/gi, "")
            .replace(/<br\s*\/?>/gi, "\n");
}

// Vista de un renglón: sin marcas y sin entidades.
function plano(cuerpo) {
    return _sinEtiquetas(String(cuerpo || ""))
        .replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, "\"")
        .replace(/&apos;|&#39;/g, "'").replace(/&amp;/g, "&")
        .replace(/\s+/g, " ").trim();
}

// Para Text.StyledText: solo quedan <b>, <i>, <u>, <s> y saltos de renglón. Lo demás («a < b»,
// «<3», imágenes de internet) se enseña como texto o se quita, nunca se carga.
function formato(cuerpo) {
    var t = String(cuerpo || "")
        .replace(/<img\b[^>]*?\balt="([^"]*)"[^>]*>/gi, "$1")
        .replace(/<\/?(a|img)\b[^<>]*>/gi, "")
        .replace(/<br\s*\/?>/gi, "\n");
    t = t.replace(/&(?!(amp|lt|gt|quot|apos|#\d+|#x[0-9a-fA-F]+);)/g, "&amp;")
         .replace(/</g, "&lt;").replace(/>/g, "&gt;");
    t = t.replace(/&lt;(\/?)(b|i|u|s)&gt;/gi, "<$1$2>");
    return t.replace(/\r\n?|\n/g, "<br>");
}

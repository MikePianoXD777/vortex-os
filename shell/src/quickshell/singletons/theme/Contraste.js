// Que las letras se lean con cualquier tema: si un color no llega al contraste mínimo sobre los fondos
// donde se usa (WCAG: 4.5 para texto), se acerca lo justo al color del texto. El que ya se lee no cambia.
// Los colores son {r, g, b} de 0 a 1, como los de QML. Sin .pragma library para probarlo con node.

function luz(c) {
    function l(v) { return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); }
    return 0.2126 * l(c.r) + 0.7152 * l(c.g) + 0.0722 * l(c.b);
}

function contraste(a, b) {
    var x = luz(a), y = luz(b);
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

// Cuánto hay que acercar «c» a «texto» (0 a 1) para que se lea sobre todos los fondos
function cuanto(c, texto, fondos, minimo) {
    for (var p = 0; p < 20; p++) {
        var t = p / 20;
        var m = { r: c.r + (texto.r - c.r) * t, g: c.g + (texto.g - c.g) * t, b: c.b + (texto.b - c.b) * t };
        if (fondos.every(function (f) { return contraste(m, f) >= minimo; })) return t;
    }
    return 1;
}

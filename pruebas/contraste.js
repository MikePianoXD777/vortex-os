#!/usr/bin/env node
// Que las letras se lean en todos los temas (singletons/theme/Contraste.js y ThemeBackend.qml).
//   node pruebas/contraste.js
"use strict";
const fs = require("fs");
const path = require("path");
const qs = path.join(__dirname, "..", "shell", "src", "quickshell");
const temas = path.join(qs, "..", "assets", "themes");
const C = new Function(fs.readFileSync(path.join(qs, "singletons", "theme", "Contraste.js"), "utf8") + "\nreturn { contraste, cuanto };")();
const color = (h) => { const [r, g, b] = h.replace("#", "").slice(-6).match(/../g).map((x) => parseInt(x, 16) / 255); return { r, g, b }; };
const CLAVES = ["base", "mantle", "crust", "surface0", "surface1", "surface2", "overlay0", "overlay1", "overlay2", "text", "subtext0", "subtext1",
    "blue", "sapphire", "peach", "green", "red", "mauve", "pink", "yellow", "maroon", "teal"];
let fallos = 0;
const ver = (bien, que) => { if (!bien) fallos++; console.log(`  ${bien ? "ok " : "MAL"} ${que}`); };

let n = 0, subidos = 0;
for (const f of fs.readdirSync(temas).filter((x) => x.endsWith(".json"))) {
    let t;
    try { t = JSON.parse(fs.readFileSync(path.join(temas, f), "utf8")); } catch (e) { ver(false, `${f} no se puede leer: ${e.message}`); continue; }
    if (t.isMatugen) continue;
    n++;
    const faltan = CLAVES.filter((k) => !/^#[0-9a-f]{6}$/i.test(t.colors[k] || ""));
    if (faltan.length) { ver(false, `${f}: le faltan ${faltan.join(", ")}`); continue; }
    const c = Object.fromEntries(CLAVES.map((k) => [k, color(t.colors[k])]));
    const fondos = [c.base, c.surface0], tope = Math.min(...fondos.map((x) => C.contraste(c.text, x)));
    for (const k of ["subtext0", "subtext1", "overlay1", "overlay2"]) {
        const p = C.cuanto(c[k], c.text, fondos, 4.5);
        const m = Object.fromEntries(["r", "g", "b"].map((x) => [x, c[k][x] + (c.text[x] - c[k][x]) * p]));
        if (p > 0) subidos++;
        // Si ni el texto normal del tema llega a 4.5, se usa ese
        if (fondos.some((x) => C.contraste(m, x) < Math.min(4.5, tope) - 0.001)) ver(false, `${f}: ${k} no se lee`);
    }
}
ver(n >= 94, `${n} temas completos, todas sus letras se leen (${subidos} colores se aclararon u oscurecieron)`);
ver(C.cuanto(color("#c0c0c0"), color("#ffffff"), [color("#000000")], 4.5) === 0, "el que ya se lee no cambia");

// Nadie vuelve a escribir letras con los colores de los bordes
const malas = [];
(function recorrer(d) {
    for (const f of fs.readdirSync(d, { withFileTypes: true })) {
        const r = path.join(d, f.name);
        if (f.isDirectory()) recorrer(r);
        else if (f.name.endsWith(".qml") && f.name !== "ThemeBackend.qml") fs.readFileSync(r, "utf8").split("\n").forEach((l, i) => {
            if (/(textColor|labelColor): .*ThemeBackend\.(overlay[012]|surface[012])\b/.test(l) && !/liquidGlass|isEditing/.test(l)) malas.push(`${f.name}:${i + 1}`);
        });
    }
})(qs);
ver(malas.length === 0, "las letras usan «tenue» o «medio», no overlay ni surface" + (malas.length ? ": " + malas.join(", ") : ""));
console.log(fallos ? "\nHay fallos" : "\nTodo bien");
process.exit(fallos ? 1 : 0);

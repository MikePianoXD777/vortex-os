#!/usr/bin/env node
// El buscador de Ajustes (guide/Busqueda.js) con las filas de verdad: saca de cada QML de Ajustes el
// título, la descripción y las palabras clave de sus filas, en español, y busca como lo diría una persona.
//
//   node pruebas/busqueda-ajustes.js
"use strict";
const fs = require("fs");
const path = require("path");

const src = path.join(__dirname, "..", "shell", "src");
const guide = path.join(src, "quickshell", "guide");

const codigo = fs.readFileSync(path.join(guide, "Busqueda.js"), "utf8").replace(/^\.pragma library$/m, "");
const B = new Function(codigo + "\nreturn { normalizar, buscar };")();

const es = JSON.parse(fs.readFileSync(path.join(src, "assets", "languages", "es.json"), "utf8"));
const texto = (clave) => clave.split(".").reduce((o, k) => (o || {})[k], es) || "";

const filas = [];
(function recorrer(dir) {
    for (const f of fs.readdirSync(dir, { withFileTypes: true })) {
        const ruta = path.join(dir, f.name);
        if (f.isDirectory()) { recorrer(ruta); continue; }
        if (!f.name.endsWith(".qml")) continue;
        const lineas = fs.readFileSync(ruta, "utf8").split("\n");
        lineas.forEach((l, i) => {
            const m = l.match(/(?<![a-zA-Z])title:.*I18n\.t\("([^"]+)"/);
            if (!m) return;
            const bloque = lineas.slice(Math.max(0, i - 6), i + 8).join("\n");
            const d = bloque.match(/description:.*?I18n\.t\("([^"]+)"/);
            const k = bloque.match(/searchKeywords:\s*"([^"]*)"/);
            const titulo = texto(m[1]);
            filas.push({ titulo: B.normalizar(titulo), crudo: titulo,
                         texto: B.normalizar([titulo, d ? texto(d[1]) : "", k ? k[1] : ""].join(" ")) });
        });
    }
})(guide);

// Lo que se escribe → el título que tiene que salir entre los primeros.
const casos = [
    ["posicion del dock", "Posición del dock"],
    ["Posición DEL dock", "Posición del dock"],
    ["dock posicion", "Posición del dock"],
    ["esconder dock", "Ocultar automáticamente"],
    ["fondo de pantalla", "Fondo de pantalla"],
    ["letra", "Fuente"],
    ["tipo de letra", "Fuente"],
    ["tamaño de letra", "Escala de la interfaz"],
    ["letra grande", "Escala de la interfaz"],
    ["luz nocturna", "Filtro de luz azul"],
    ["luz azul", "Filtro de luz azul"],
    ["brillo azul noche", "Filtro de luz azul"],
    ["desbloquear con huella", "Activar inicio con huella dactilar"],
    ["daltonico", "Daltonismo"],
    ["lag", "Rendimiento"],
    ["va lento", "Rendimiento"],
    ["idioma", "Idioma"],
    ["ingles", "Idioma"],
    ["foto de perfil", "Foto de perfil"],
    ["mi foto", "Foto de perfil"],
    ["reloj", "Formato de hora"],
    ["ciudad", "Ubicación"],
    ["clima fahrenheit", "Unidad meteorológica"],
    ["que no se suspenda", "Bloquear antes de suspender"],
    ["silenciar notificaciones", "No molestar"],
    ["sonido de las notificaciones", "Sonido de notificación"],
    ["mac", "Escritorio"],
    ["windows 11", "Escritorio"],
    ["bateria", "Modo laptop"],
    ["transparencia", "Opacidad de los elementos"],
    ["esquinas redondas", "Radio de bordes"],
    ["pantallazo carpeta", "Carpeta de capturas de pantalla"],
    ["ocr", "Idiomas de OCR"],
    ["fps", "Contador de FPS en los juegos"],
];

let fallos = 0;
for (const [consulta, esperado] of casos) {
    const hallados = B.buscar(filas, consulta).sort((a, b) => a.lugar - b.lugar || a.i - b.i).map((h) => filas[h.i].crudo);
    const bien = hallados.slice(0, 6).includes(esperado);
    if (!bien) fallos++;
    console.log(`  ${bien ? "ok " : "MAL"} «${consulta}» → ${esperado}` + (bien ? "" : `: salió ${JSON.stringify(hallados.slice(0, 6))}`));
}
const nada = B.buscar(filas, "xyzzy qwerty");
console.log(`  ${nada.length === 0 ? "ok " : "MAL"} lo que no existe no sale`);
fallos += nada.length !== 0;
console.log(fallos ? "\nHay fallos" : "\nTodo bien");
process.exit(fallos ? 1 : 0);

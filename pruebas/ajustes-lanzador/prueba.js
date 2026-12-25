#!/usr/bin/env node
// Los Ajustes dentro del lanzador (launcher/Ajustes.js y ajustes.json): que la lista esté al día con el
// panel, que se encuentre lo que se escribe y que los de prender y apagar guarden donde deben.
//
//   node pruebas/ajustes-lanzador/prueba.js
"use strict";
const fs = require("fs");
const path = require("path");
const src = path.join(__dirname, "..", "..", "shell", "src");
const qs = path.join(src, "quickshell");
const cargar = (f, salen) => new Function(fs.readFileSync(path.join(qs, f), "utf8").replace(/^\.pragma library$/m, "") + `\nreturn { ${salen} };`)();
const B = cargar("guide/Busqueda.js", "normalizar, buscar");
const A = cargar("launcher/Ajustes.js", "identificador, preparar, buscar, puntaje, leer, encendido, valorPara");
const P = cargar("launcher/Buscar.js", "indice, escalon, puntaje, normalizar");
const lista = JSON.parse(fs.readFileSync(path.join(qs, "launcher", "ajustes.json"), "utf8"));
const idioma = (l) => { const d = JSON.parse(fs.readFileSync(path.join(src, "assets", "languages", l + ".json"), "utf8"));
    return (k) => { const v = k.split(".").reduce((o, p) => (o || {})[p], d); return typeof v === "string" ? v : k; }; };

let fallos = 0;
const ver = (bien, que, extra) => { if (!bien) fallos++; console.log(`  ${bien ? "ok " : "MAL"} ${que}` + (bien || extra === undefined ? "" : `: ${JSON.stringify(extra)}`)); };

// Al día con el panel: cada título de una fila de Ajustes está en la lista, y nada de la lista sobra.
const en = idioma("en");
const codigo = [];
(function recorrer(dir) {
    for (const f of fs.readdirSync(dir, { withFileTypes: true })) {
        const r = path.join(dir, f.name);
        if (f.isDirectory()) recorrer(r); else if (f.name.endsWith(".qml")) codigo.push(fs.readFileSync(r, "utf8"));
    }
})(path.join(qs, "guide"));
const todo = codigo.join("\n");
const filas = new Set();
for (const m of todo.matchAll(/(?:SettingsRow|SettingsGroup) \{([\s\S]{0,700}?)(?<![a-zA-Z])title: I18n\.t\("([^"]+)"/g))
    if (!/searchable: false|SettingsRow \{|SettingsGroup \{/.test(m[1])) filas.add(m[2]);
const tengo = new Set(lista.map((a) => a.t));
const SIN = new Set(["guide.display.enable.title"]); // solo sale con más de un monitor
ver(lista.length > 100, `la lista trae ${lista.length} ajustes`);
const faltan = [...filas].filter((k) => !k.endsWith(".") && !tengo.has(k) && !SIN.has(k));
ver(faltan.length === 0, "están todos los del panel (si falta uno: pruebas/ajustes-lanzador/generar.sh)", faltan);
// (algunos títulos se arman: "guide.weather.kinds." + tipo + ".title")
const dicho = (t) => todo.includes(`"${t}"`) || (t.split(".").length > 3 && todo.includes(`"${t.split(".").slice(0, -2).join(".")}."`));
ver(lista.every((a) => dicho(a.t)), "no sobra ninguno", lista.filter((a) => !dicho(a.t)).map((a) => a.t));
ver(lista.every((a) => en(a.t) !== a.t && (!a.d || en(a.d) !== a.d)), "todos los textos existen");

// Lo que se escribe → el ajuste que sale primero o segundo
const es = A.preparar(lista, idioma("es"), B.normalizar);
const nombres = (q) => A.buscar(es, q, B, 5).map((h) => h.fila.nombre);
for (const [q, n] of [["luz nocturna", "Filtro de luz azul"], ["idioma", "Idioma"], ["escala", "Escala de la interfaz"], ["posicion del dock", "Posición del dock"],
    ["fondos animados", "Fondos animados"], ["modo laptop", "Modo laptop"], ["letra", "Fuente"], ["foto de perfil", "Foto de perfil"]])
    ver(nombres(q).slice(0, 2).includes(n), `«${q}» → ${n}`, nombres(q));
ver(nombres("fi").length === 0, "con dos letras no estorba");
ver(nombres("firefox").length === 0 && nombres("spotify").length === 0, "buscar una app no saca ajustes", nombres("firefox"));

// Una app que se llama así le gana al ajuste; el ajuste le gana a la app que solo se parece
const app = (n, q) => P.puntaje(P.escalon(P.normalizar(q), P.indice({ nombre: n, id: n })), 999999);
ver(app("Idioma", "idioma") > A.puntaje(0, 0), "la app con ese nombre exacto va primero");
ver(app("Editor de mi idioma", "idioma") > 0 && A.puntaje(0, 0) > app("Editor de mi idioma", "idioma"), "el ajuste va antes que lo que solo se parece");

// Prender y apagar
const con = lista.filter((a) => a.c);
ver(con.length >= 25, `${con.length} se prenden desde el lanzador`);
for (const a of con.filter((x) => x.c !== "@luz")) {
    const ida = A.valorPara(a, true), o = {};
    a.c.split(".").reduce((x, p, i, l) => (x[p] = i === l.length - 1 ? ida : {}), o);
    if (A.encendido(a, o) !== true || A.encendido(a, {}) !== (a.f === true)) ver(false, `${a.c} no lee lo que guarda`);
}
ver(con.some((a) => a.c === "@luz"), "la luz nocturna se prende desde el lanzador");
ver(A.encendido({ t: "x" }, {}) === null, "los demás no traen interruptor");
ver(A.identificador({}, "Posición del dock: abajo") === "posición_del_dock__abajo", "el identificador es el del panel");
for (const l of ["en", "ja", "ar", "de"]) {
    const p = A.preparar(lista, idioma(l), B.normalizar), t = idioma(l)("guide.tabs.general_weather");
    ver(p.length === lista.length && A.buscar(p, p[3].nombre, B, 5).some((h) => h.fila.nombre === p[3].nombre), `en ${l} también se encuentran`);
}
console.log(fallos ? "\nHay fallos" : "\nTodo bien");
process.exit(fallos ? 1 : 0);

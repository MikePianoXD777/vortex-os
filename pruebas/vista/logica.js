// Pruebas de shell/src/quickshell/vista/Vista.js. La corre pruebas/vista.sh.
//   node logica.js Vista.js          node logica.js --ventanas N   (ventanas de mentira para Vista.qml)
const fs = require("fs"), vm = require("vm");

const APPS = ["firefox", "kitty", "thunar", "foot", "org.gnome.Calculator", "mpv"];
function cliente(i, mas) {
  const ws = Math.floor(i / 3) + 1;
  return Object.assign({ address: "0x" + (0xa000 + i).toString(16), mapped: true, hidden: false, at: [13 + (i % 3) * 631, 53], size: [620, 1014],
    workspace: { id: ws, name: String(ws) }, floating: false, monitor: 0, "class": APPS[i % 6], title: "Ventana " + i, fullscreen: 0,
    grouped: [], focusHistoryID: i }, mas);
}
const monitor = { id: 0, name: "HEADLESS-1", x: 0, y: 0, width: 1920, height: 1080, scale: 1, transform: 0,
  activeWorkspace: { id: 1, name: "1" }, specialWorkspace: { id: 0, name: "" } };
if (process.argv[2] === "--ventanas") {
  const clientes = Array.from({ length: Number(process.argv[3]) }, (_, i) => cliente(i));
  const ids = [...new Set(clientes.map(c => c.workspace.id))];
  console.log(JSON.stringify({ clientes, monitores: [monitor], espacios: ids.map(id => ({ id, name: String(id), monitorID: 0 })) }));
  process.exit(0);
}

const V = {};
vm.runInNewContext(fs.readFileSync(process.argv[2], "utf8"), V);
let fallos = 0;
function ok(nombre, bien, extra) {
  console.log((bien ? "  ok  " : "  MAL ") + nombre + (bien || extra === undefined ? "" : "  →  " + JSON.stringify(extra)));
  if (!bien) fallos++;
}
const ids = l => l.map(v => v.id.slice(-1)).join("");

// Qué ventanas salen
let vs = V.leerVentanas([cliente(0), cliente(1, { mapped: false }), cliente(2, { hidden: true }), cliente(3, { hidden: true, grouped: ["0x1", "0x2"] }),
  cliente(4, { "class": "vortex-miku" }), cliente(5, { title: "Vortex Web · Imagen en imagen" }), cliente(6, { workspace: { id: -98, name: "special:music" } })], [monitor]);
ok("salen las de verdad: ni sin mostrar, ni escondidas, ni Miku, ni la imagen en imagen; sí las pestañas de un grupo", ids(vs) === "036", ids(vs));
ok("sabe cuáles se ven en la pantalla", vs[0].enPantalla && !vs[1].enPantalla && !vs[2].enPantalla && vs[2].especial);

// Orden
vs = V.leerVentanas([cliente(0, { at: [967, 567], size: [940, 500] }), cliente(1, { at: [13, 53], size: [940, 1014] }), cliente(2, { at: [967, 53], size: [940, 500] }),
  cliente(3, { workspace: { id: 5, name: "5" } }), cliente(4, { workspace: { id: 2, name: "2" } })], [monitor]);
ok("Super+Tab: como se leen en la pantalla, y luego los demás escritorios en orden", ids(V.ordenEspacial(vs, 0, 1080)) === "12043", ids(V.ordenEspacial(vs, 0, 1080)));
ok("Alt+Tab: el orden que mandan; lo desconocido se ignora y lo que falte va al final", ids(V.ordenDe(vs, ["0xa004", "0xffff", "0xa001"])) === "41023");

// Filtro
const v = (app, titulo) => ({ id: app, app, clase: app.toLowerCase(), titulo });
ok("filtra sin acentos ni mayúsculas, por app y título", V.coincide("MUSICA", v("Música", "x")) && V.coincide("fire correo", v("Firefox", "Correo — Vortex")));
ok("todas las palabras tienen que estar", !V.coincide("fire banco", v("Firefox", "Correo")));
ok("vacío deja pasar todo", V.coincide("  ", v("a", "b")));
ok("escoge primero la app que empieza así", V.mejor("fi", [v("kitty", "fichas"), v("GIMP", "wifi"), v("Firefox", "x")]) === 2);
ok("sin coincidencias, ninguna", V.mejor("zz", [v("a", "b")]) === -1);

// Acomodo
const pantalla = { w: 1920, h: 1080 }, area = { x: 56, y: 186, w: 1808, h: 798 }, o = { aire: 36, pie: 40, minimo: 150, tope: 0.68, derecha: false };
const TAM = [[1894, 1014], [940, 1014], [940, 501], [360, 520], [300, 200], [3840, 1000], [200, 1400]];
let mala = null, tardo = 0;
for (let n = 1; n <= 120; n++) for (const mezcla of [i => TAM[0], i => TAM[i % TAM.length], i => TAM[(i * 5 + n) % 4]]) {
  const lista = Array.from({ length: n }, (_, i) => ({ w: mezcla(i)[0], h: mezcla(i)[1] }));
  const t = process.hrtime.bigint(), r = V.acomodar(lista, area, pantalla, o);
  tardo = Math.max(tardo, Number(process.hrtime.bigint() - t) / 1e6);
  if (r.length !== n) mala = mala || [n, "faltan", r.length];
  r.forEach((a, i) => {
    if (a.w < 1 || a.h < 1 || a.x < area.x - 1 || a.y < area.y - 1 || a.x + a.w > area.x + area.w + 1 || a.y + a.h > area.y + area.h + 1) mala = mala || [n, "se sale", i, a];
    if (Math.abs(a.w / a.h - lista[i].w / lista[i].h) > 0.12 * (lista[i].w / lista[i].h) && a.h > 15 && a.w > 15) mala = mala || [n, "deforme", i, a];
    for (let j = 0; j < i; j++) { const b = r[j]; if (a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h) mala = mala || [n, "se enciman", i, j]; }
  });
}
ok("de 1 a 120 ventanas: ni se enciman, ni se salen, ni se deforman", mala === null, mala);
ok("acomodar tarda poco (" + tardo.toFixed(1) + " ms lo más lento)", tardo < 60, tardo);
let r = V.acomodar([{ w: 1894, h: 1014 }, { w: 360, h: 520 }], area, pantalla, o);
ok("una chica se agranda un poco, pero sigue siendo la chica", r[1].h / r[0].h > 520 / 1014 && r[1].h < r[0].h, r);
r = V.acomodar([{ w: 300, h: 200 }], area, pantalla, o);
ok("ninguna sale más grande de lo que es", r[0].w <= 300, r);
r = V.acomodar(Array(7).fill({ w: 940, h: 1014 }), { x: 0, y: 0, w: 1100, h: 1000 }, pantalla, o);
const porFila = r.reduce((m, a) => (m[a.fila] = (m[a.fila] || 0) + 1, m), {});
ok("el último renglón no se queda con una sola", Math.min(...Object.values(porFila)) >= 2, porFila);
const iz = V.acomodar(Array(3).fill({ w: 940, h: 1014 }), area, pantalla, o), de = V.acomodar(Array(3).fill({ w: 940, h: 1014 }), area, pantalla, Object.assign({}, o, { derecha: true }));
ok("en árabe la primera va a la derecha", iz[0].x < iz[2].x && de[0].x > de[2].x && de[0].x === iz[2].x);
ok("sin ventanas o sin lugar no truena", V.acomodar([], area, pantalla, o).length === 0 && V.acomodar([{ w: 1, h: 1 }], { x: 0, y: 0, w: -5, h: 0 }, pantalla, o).length === 0);

// Flechas:  0 1 2
//            3 4
const R = [[0, 0, 0], [100, 0, 0], [200, 0, 0], [50, 100, 1], [150, 100, 1]].map(a => ({ x: a[0], y: a[1], w: 80, h: 80, fila: a[2] }));
ok("derecha e izquierda siguen el renglón y saltan al de al lado", V.vecina(R, 0, "derecha") === 1 && V.vecina(R, 2, "derecha") === 3 && V.vecina(R, 3, "izquierda") === 2 && V.vecina(R, 0, "izquierda") === 4);
ok("abajo y arriba van a la más cercana, y en la orilla no se mueven", V.vecina(R, 2, "abajo") === 4 && V.vecina(R, 3, "arriba") <= 1 && V.vecina(R, 0, "arriba") === 0 && V.vecina(R, 4, "abajo") === 4);
ok("sin nada escogido empieza por la primera", V.vecina(R, -1, "derecha") === 0 && V.vecina([], 0, "derecha") === -1);

// Escritorios
const esp = l => l.map(id => ({ id, name: String(id), monitorID: 0 }));
let e = V.escritorios(esp([3, 1, -98]), [monitor], [{ escritorio: 1 }, { escritorio: 3 }], 0);
ok("la tira va en orden, sin especiales, con uno para estrenar", e.map(x => x.id).join() === "1,3,4" && e[2].nuevo === true && e[0].actual && !e[1].actual, e);
ok("si ya hay uno vacío no ofrece otro", V.escritorios(esp([1, 2]), [monitor], [{ escritorio: 1 }], 0).length === 2);
const g = V.medidasMonitor({ id: 1, name: "x", x: 10, y: 0, width: 3840, height: 2160, scale: 2, transform: 1 });
ok("un monitor girado y con escala mide lo que se ve", g.w === 1080 && g.h === 1920, g);
ok("en su tarjeta, una ventana guarda su lugar", JSON.stringify(V.enTarjeta({ x: 970, y: 540, w: 960, h: 540 }, { x: 10, y: 0, w: 1920, h: 1080 }, { x: 5, y: 5, w: 192, h: 108 })) === '{"x":101,"y":59,"w":96,"h":54}');

process.exit(fallos ? 1 : 0);

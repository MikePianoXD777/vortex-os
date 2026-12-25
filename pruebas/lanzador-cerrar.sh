#!/usr/bin/env bash
# Prueba de «cerrar firefox» en el lanzador: Cerrar.js con node (los verbos de los 23 idiomas, qué
# ventanas coinciden y qué se le pide a vortex-cerrar-app). No cierra nada.
#
#   pruebas/lanzador-cerrar.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
command -v node >/dev/null || { echo "  (sin node: me salto la prueba)"; exit 0; }
node - "$AQUI/shell/src" <<'FIN'
const fs = require("fs"), vm = require("vm");
const src = process.argv[2];
const B = {}, C = {};
vm.runInNewContext(fs.readFileSync(src + "/quickshell/launcher/Buscar.js", "utf8"), B);
vm.runInNewContext(fs.readFileSync(src + "/quickshell/launcher/Cerrar.js", "utf8"), C);
let fallos = 0;
function probar(nombre, ok, extra) {
  console.log((ok ? "  ok  " : "  MAL ") + nombre + (ok || extra === undefined ? "" : "  → " + JSON.stringify(extra)));
  if (!ok) fallos++;
}
const idiomas = fs.readdirSync(src + "/assets/languages").filter(f => f.endsWith(".json")).map(f => f.slice(0, -5));
const verbos = {};
for (const i of idiomas) verbos[i] = JSON.parse(fs.readFileSync(src + "/assets/languages/" + i + ".json")).applauncher.close_verbs || "";
function caso(idioma, frase, esperado) {
  const r = C.interpretar(frase, verbos[idioma], B.normalizar);
  const e = esperado === null ? null : B.normalizar(esperado);
  probar(idioma + " «" + frase + "» → " + esperado, r === e, r);
}

console.log("== lo que se escribe");
caso("es", "cerrar firefox", "firefox");
caso("es", "cierra Steam", "steam");
caso("es", "ciérrame discord", "discord");
caso("es", "CERRAR  visual studio", "visual studio");
caso("en", "close firefox", "firefox");
caso("en", "quit steam", "steam");
caso("de", "firefox schließen", "firefox");
caso("de", "cerrar firefox", "firefox");       // el español y el inglés valen siempre
caso("fr", "fermer firefox", "firefox");
caso("it", "chiudi firefox", "firefox");
caso("pt", "fechar firefox", "firefox");
caso("ru", "закрыть firefox", "firefox");
caso("ua", "закрий firefox", "firefox");
caso("tr", "firefox kapat", "firefox");
caso("az", "firefox bağla", "firefox");
caso("zh", "关闭firefox", "firefox");
caso("zh", "把 firefox 关掉", "firefox");
caso("zh_tw", "關閉 firefox", "firefox");
caso("ja", "firefoxを閉じる", "firefox");
caso("ko", "firefox를 닫아", "firefox");
caso("ko", "firefox 종료", "firefox");
caso("hi", "firefox को बंद करो", "firefox");
caso("fa", "firefox را ببند", "firefox");
caso("ar", "أغلق firefox", "firefox");
caso("vi", "tắt firefox", "firefox");
caso("es", "cerrar", null);
caso("es", "cerrar ", null);
caso("es", "cerrajero", null);
caso("es", "firefox", null);
caso("en", "closet", null);
for (const i of idiomas) {
  const primero = verbos[i].split(",")[0].trim();
  probar(i + " tiene verbo propio y se entiende", primero !== "" && (C.interpretar(primero + " steam", verbos[i], B.normalizar) === "steam"), primero);
}

console.log("== qué se cierra");
const apps = {
  firefox: { id: "firefox", nombre: "Firefox", icono: "firefox", categorias: ["WebBrowser"] },
  "brave-browser": { id: "brave-browser", nombre: "Brave", categorias: ["WebBrowser"] },
  kitty: { id: "kitty", nombre: "kitty", categorias: ["TerminalEmulator"] }
};
const clientes = [
  { address: "0xa1", mapped: true, class: "firefox", title: "Noticias", pid: 100, focusHistoryID: 3 },
  { address: "0xa2", mapped: true, class: "firefox", title: "Correo", pid: 100, focusHistoryID: 1 },
  { address: "0xa3", mapped: true, class: "brave-browser", title: "Video", pid: 200, focusHistoryID: 0 },
  { address: "a4", mapped: true, class: "kitty", title: "firefox.md", pid: -1, focusHistoryID: 2 },
  { address: "0xa5", mapped: false, class: "oculta", title: "x", pid: 300 },
  { address: "0xa6", mapped: true, class: "org.quickshell", title: "Ajustes", pid: 2 },
  { address: "0xa7", mapped: true, class: "quickshell", title: "shell", pid: 3 }
];
const grupos = C.agrupar(clientes, c => apps[c] || null);
probar("agrupa por app, sin el shell ni las ventanas sin mostrar", grupos.map(g => g.nombre).join() === "Firefox,Brave,kitty", grupos.map(g => g.nombre));
const hallar = q => C.coinciden(B.normalizar(q), grupos, B.indice, B.escalon).map(g => g.nombre).join();
probar("«firefox» solo Firefox (el título de otra ventana no cuenta)", hallar("firefox") === "Firefox", hallar("firefox"));
probar("«firefix» perdona el dedazo", hallar("firefix") === "Firefox", hallar("firefix"));
probar("«navegador» enseña los dos, primero el usado hace menos", hallar("navegador") === "Brave,Firefox", hallar("navegador"));
probar("«oculta» y «ajustes» no salen", hallar("oculta") === "" && hallar("ajustes") === "", [hallar("oculta"), hallar("ajustes")]);
probar("letras salteadas no bastan para cerrar", hallar("ffx") === "", hallar("ffx"));
const ff = grupos[0];
probar("Firefox: 2 ventanas y sus títulos", ff.ventanas === 2 && C.titulos(ff) === "Noticias · Correo", [ff.ventanas, C.titulos(ff)]);
probar("un solo --pid por proceso", C.orden(ff).join(" ") === "vortex cerrar-app --nombre Firefox --pid 100", C.orden(ff));
probar("sin pid, la dirección con 0x", C.orden(grupos[2]).join(" ") === "vortex cerrar-app --nombre kitty 0xa4", C.orden(grupos[2]));

console.log("== el lanzador lo usa");
const qml = fs.readFileSync(src + "/quickshell/launcher/Launcher.qml", "utf8");
probar("Launcher.qml llama a Cerrar.js y a vortex-cerrar-app", /CerrarJs\.interpretar/.test(qml) && /CerrarJs\.orden/.test(qml));
console.log(fallos ? "\n" + fallos + " pruebas fallaron." : "\nTodas las pruebas pasaron.");
process.exit(fallos ? 1 : 0);
FIN

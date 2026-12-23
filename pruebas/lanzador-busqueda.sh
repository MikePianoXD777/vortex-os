#!/usr/bin/env bash
# Prueba del orden de resultados del lanzador: Buscar.js con node (acentos, errores de dedo, siglas,
# inglés y español, y que el uso solo desempate).
#
#   pruebas/lanzador-busqueda.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
command -v node >/dev/null || { echo "  (sin node: me salto la prueba)"; exit 0; }
node - "$AQUI/shell/src/quickshell/launcher/Buscar.js" <<'FIN'
const fs = require("fs"), vm = require("vm");
const B = {};
vm.runInNewContext(fs.readFileSync(process.argv[2], "utf8"), B);
// [nombre, id, categorías, uso, descripción]
const apps = [
  ["Firefox", "firefox", ["WebBrowser"], 90000],
  ["Brave", "brave-browser", ["WebBrowser"], 100],
  ["Visual Studio Code", "code", ["IDE"], 5000],
  ["Música", "org.gnome.Music", ["Music"], 10],
  ["Vortex Player", "vortex-player", ["Music", "Player"], 500],
  ["Steam", "steam", ["Game"], 120000, "Application for managing and playing games"],
  ["Ajustes", "vortex-settings", ["Settings"], 0],
  ["LibreOffice Writer", "libreoffice-writer", [], 0],
  ["Discord", "discord", ["InstantMessaging"], 3000],
  ["Disks", "gnome-disks", [], 0],
  ["Archivos", "org.gnome.Nautilus", ["FileManager"], 200],
  ["Sober", "org.vinegarhq.Sober", [], 40000, "Play Roblox on Linux"],
  ["Konsole", "konsole", ["TerminalEmulator"], 0],
  ["Terminator", "terminator", ["TerminalEmulator"], 0]
].map(a => ({ n: a[0], uso: a[3], x: B.indice({ nombre: a[0], id: a[1], categorias: a[2], descripcion: a[4] }) }));
function buscar(q) {
  const nq = B.normalizar(q);
  return apps.map(a => ({ a, e: B.escalon(nq, a.x) })).filter(r => r.e > 0)
    .sort((p, r) => B.puntaje(r.e, r.a.uso) - B.puntaje(p.e, p.a.uso) || p.a.n.localeCompare(r.a.n)).map(r => r.a.n);
}
let fallos = 0;
function primero(q, esperado) {
  const r = buscar(q)[0] || "(nada)";
  console.log((r === esperado ? "  ok  " : "  MAL ") + q + " → " + r + (r === esperado ? "" : " (esperaba " + esperado + ")"));
  if (r !== esperado) fallos++;
}
primero("firefox", "Firefox");
primero("firefix", "Firefox");
primero("fierfox", "Firefox");
primero("musica", "Música");
primero("MÚSICA", "Música");
primero("disks", "Disks");          // exacto y sin uso le gana a Discord y Steam
primero("dis", "Discord");          // mismo escalón: manda el uso
primero("vsc", "Visual Studio Code");
primero("vscode", "Visual Studio Code");
primero("studio code", "Visual Studio Code");
primero("libre office", "LibreOffice Writer");
primero("writer", "LibreOffice Writer");
primero("navegador", "Firefox");
primero("browser", "Firefox");
primero("archivos", "Archivos");
primero("files", "Archivos");
primero("settings", "Ajustes");
primero("configuración", "Ajustes");
primero("nautilus", "Archivos");
primero("roblox", "Sober");
primero("steam", "Steam");
primero("stema", "Steam");
primero("terminal", "Konsole");       // alias: le gana a un nombre parecido
primero("zzzz", "(nada)");
// El panel del metrónomo se busca por «metronomo», no por su id «musica»: antes le ganaba a Vortex Player.
const panel = B.indice({ nombre: "Metrónomo y afinador", descripcion: "Tempo, compás y tap", id: "metronomo" });
for (const [q, bien] of [["musica", e => e === 0], ["metronomo", e => e >= 5], ["afinador", e => e >= 4]]) {
  const ok = bien(B.escalon(q, panel));
  console.log((ok ? "  ok  " : "  MAL ") + "metrónomo con «" + q + "»");
  if (!ok) fallos++;
}
for (const [q, e] of [["corazón", "heart"], ["coraz", "heart"], ["cara triste", "face sad"], ["heart", ""]]) {
  const r = B.emojiEnIngles(q);
  console.log((r === e ? "  ok  " : "  MAL ") + "emoji «" + q + "» → «" + r + "»");
  if (r !== e) fallos++;
}
console.log(fallos ? "\n" + fallos + " pruebas fallaron." : "\nTodas las pruebas pasaron.");
process.exit(fallos ? 1 : 0);
FIN

#!/usr/bin/env bash
# shellcheck disable=SC2015  # bien() y mal() nunca fallan
# «Restablecer esta página» en Ajustes: que cada página diga qué ajustes son suyos (campo «ajustes»
# en GuidePopup.qml), que lo que escriben las páginas esté cubierto, y que Restablecer.js solo toque
# lo de la página y se pueda deshacer.
#
#   pruebas/restablecer.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
command -v node >/dev/null || { echo "  (sin node: no se puede probar)"; exit 0; }
command -v jq >/dev/null || { echo "  (sin jq: no se puede probar)"; exit 0; }
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-restablecer.XXXXXX")"
trap 'rm -rf "$T"' EXIT
fallos=0

# Fábrica de verdad, con un «vortex» en el PATH que apunte a este repo
mkdir -p "$T/bin" && ln -s "$AQUI/bin/vortex" "$T/bin/vortex"
if PATH="$T/bin:$PATH" bash "$AQUI/shell/src/quickshell/guide/fabrica.sh" >"$T/fabrica.json" &&
  [[ "$(jq -r '.notifications.dnd, .theme.activePreset, .general.weatherInterval' "$T/fabrica.json" | tr '\n' ' ')" == "false Obsidian 15 " ]]; then
  echo "  ok  fabrica.sh junta los de fábrica con la semilla (sin «No molestar»)"
else
  echo "  MAL fabrica.sh no da los ajustes de fábrica"; fallos=1
fi

# Instalado, «vortex» es una copia fuera del repo: la semilla se encuentra por /etc/vortex-release
mkdir -p "$T/copia"; cp "$AQUI/bin/vortex" "$T/copia/vortex"
printf 'VORTEX_REPO="%s"\n' "$AQUI" >"$T/release"
if PATH="$T/copia:$PATH" VORTEX_RELEASE="$T/release" bash "$AQUI/shell/src/quickshell/guide/fabrica.sh" | cmp -s - "$T/fabrica.json"; then
  echo "  ok  con el comando copiado en /usr/local/bin también los encuentra"
else
  echo "  MAL con el comando copiado en /usr/local/bin no los encuentra"; fallos=1
fi

node - "$AQUI/shell/src/quickshell/guide" "$T/fabrica.json" <<'JS' || fallos=1
const fs = require("fs"), path = require("path");
const guia = process.argv[2];
const fabrica = JSON.parse(fs.readFileSync(process.argv[3], "utf8"));
let fallos = 0;
const comprobar = (bien, texto) => { console.log((bien ? "  ok  " : "  MAL ") + texto); if (!bien) fallos++; };

const R = new Function(fs.readFileSync(guia + "/Restablecer.js", "utf8").replace(".pragma library", "")
    + "; return { calcular, igual };")();

// La lista de páginas, tal como está en GuidePopup.qml
const popup = fs.readFileSync(guia + "/GuidePopup.qml", "utf8");
const bloque = popup.match(/property var tabsModel: (\[\n[\s\S]*?\n    \])\n/);
comprobar(!!bloque, "se encuentra la lista de páginas");
const tabs = new Function("return " + bloque[1])();
const paginas = tabs.flatMap(t => t.subtabs ? t.subtabs : [t]);
const sin = paginas.filter(p => !Array.isArray(p.ajustes)).map(p => p.key);
comprobar(sin.length === 0, "cada página declara sus «ajustes» ([] si no tiene)" + (sin.length ? ": faltan " + sin.join(", ") : ""));
const rutas = paginas.flatMap(p => p.ajustes || []);
const propias = rutas.filter(r => r[0] !== "!");
const repetidas = propias.filter((r, i) => propias.indexOf(r) !== i);
comprobar(repetidas.length === 0, "ningún ajuste está en dos páginas" + (repetidas.length ? ": " + repetidas : ""));

// Lo que escriben las páginas tiene que estar en alguna (o aquí, con su porqué)
const LO_TUYO = {
    wallpaperDir: "tu carpeta de fondos", screenshotDir: "tu carpeta de capturas",
    display: "tus monitores guardados", modoLaptop: "lo único de Pantalla que vive aquí: el botón prometería más de lo que hace", wellbeing: "tus límites de apps", reimagined: "tarjeta cerrada",
    "general.language": "tu idioma", "general.avatarPath": "tu foto",
    "general.screenshotCaptureOnRelease": "", "bar.time": ""
};
const qml = [];
(function recorre(d) {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
        const f = path.join(d, e.name);
        if (e.isDirectory()) recorre(f); else if (f.endsWith(".qml")) qml.push(f);
    }
})(guia);
const cubierta = r => propias.some(p => r === p || r.startsWith(p + ".") || p.startsWith(r + "."));
const claves = new Set();
for (const f of qml) {
    const s = fs.readFileSync(f, "utf8");
    for (const m of s.matchAll(/Config\.setSetting\("([A-Za-z_]+)"/g)) claves.add(m[1]);
    // general y bar se reparten entre varias páginas: se revisa cada ajuste
    const de = /GeneralTab|GeneralWeatherTab|ScreenshotTab/.test(f) ? "general" : /BarGeneralState|BarModulesSettings/.test(f) ? "bar" : "";
    if (de) for (const m of s.matchAll(/current\.([A-Za-z_]+) = /g)) claves.add(de + "." + m[1]);
}
const sueltas = [...claves].filter(c => !(c in LO_TUYO) && !cubierta(c));
comprobar(claves.size > 40 && sueltas.length === 0, "todo lo que escriben las páginas se puede restablecer (" + claves.size + " ajustes)"
    + (sueltas.length ? ": faltan " + sueltas.join(", ") : ""));

// Restablecer solo toca lo de la página
const de = k => paginas.find(p => p.key === k).ajustes;
const mio = {
    wallpaperDir: "/mis/fondos", general: { language: "es", muteSfx: true, weatherInterval: 60 },
    dock: { apps: ["firefox"], position: "left" }, lockscreen: { attemptLimitEnabled: false },
    idle: { enabled: false, actions: { dim: { timeout: 9 }, mio: { id: "mio", isCustom: true, command: "x" } } },
    display: { monitors: { "DP-1": { scale: 2 } } }, notifications: { dnd: true }
};
const antes = JSON.stringify(mio);
let n = R.calcular(mio, fabrica, de("dock"));
comprobar(n.dock.position === "bottom" && n.dock.apps[0] === "firefox", "el dock vuelve a fábrica sin perder tus apps ancladas");
const sinDock = o => JSON.stringify(Object.assign({}, o, { dock: 0 }));
comprobar(sinDock(n) === sinDock(mio), "y ninguna otra cosa cambia");
comprobar(JSON.stringify(mio) === antes, "sin tocar el original");
n = R.calcular(mio, fabrica, de("general_main"));
comprobar(n.general.muteSfx === false && n.general.language === "es" && n.general.weatherInterval === 60, "General no toca el idioma ni el clima");
n = R.calcular(mio, fabrica, de("display_lockscreen"));
comprobar(!("lockscreen" in n) && n.display.monitors["DP-1"].scale === 2, "lo que no viene de fábrica se quita (vale el del shell), y los monitores se quedan");
n = R.calcular(mio, fabrica, de("idle"));
comprobar(n.idle.enabled === true && n.idle.actions.dim.timeout === 150 && n.idle.actions.mio.command === "x", "Inactividad conserva las acciones que creaste");
n = R.calcular(mio, fabrica, de("notifications"));
const despues = Object.assign({}, n, { wallpaperDir: "/otra" });
const vuelta = R.calcular(despues, mio, de("notifications"));
comprobar(n.notifications.dnd === false && vuelta.notifications.dnd === true && vuelta.wallpaperDir === "/otra",
    "«Deshacer» regresa lo de la página y deja lo que cambiaste después");
comprobar(R.igual(R.calcular(mio, mio, de("idle")), mio), "sin nada que cambiar, se nota");
process.exit(fallos ? 1 : 0);
JS
((fallos == 0)) && echo "Todo bien" || { echo "hay fallos"; exit 1; }

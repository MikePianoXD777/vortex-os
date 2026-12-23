#!/usr/bin/env bash
# Prueba de los monitores (5.1.8): cambiar la escala, los Hz o prender una pantalla no la mueve de
# lugar. Posiciones.js con node y vortex-pantallas con un hyprctl falso: no toca tus pantallas.
#
#   pruebas/monitores.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-monitores.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }

echo "== Posiciones.js"
if ! command -v node >/dev/null; then
  echo "  (sin node: me salto Posiciones.js)"
else
  cat >"$T/correr.js" <<'FIN'
const fs = require("fs"), vm = require("vm");
const P = vm.createContext({});
vm.runInContext(fs.readFileSync(process.argv[2], "utf8"), P);
const m = (name, x, y, o) => Object.assign({ name, x, y, width: 1920, height: 1080, refreshRate: 59.94, scale: 1, transform: 0, disabled: false, mirrorOf: "none" }, o);
const izq = m("DP-2", 0, 0), der = m("HDMI-A-2", 1920, 0);
let fallos = 0;
const ver = (que, sale, debe) => {
  const a = JSON.stringify(sale), b = JSON.stringify(debe);
  if (a !== b) fallos++;
  console.log(a === b ? `  ok  ${que}` : `  MAL ${que}: ${a}, debía ser ${b}`);
};
ver("escalar la izquierda recorre la derecha", P.alCambiarEscala([izq, der], "DP-2", 1.25), { "DP-2": "0x0", "HDMI-A-2": "1536x0" });
ver("escalar la derecha no mueve nada más", P.alCambiarEscala([izq, der], "HDMI-A-2", 1.5), { "HDMI-A-2": "1920x0" });
ver("al bajar la escala no se enciman", P.alCambiarEscala([m("A", 0, 0, { scale: 2 }), m("B", 960, 0)], "A", 1), { A: "0x0", B: "1920x0" });
ver("la de abajo sube", P.alCambiarEscala([izq, m("C", 0, 1080)], "DP-2", 1.5), { "DP-2": "0x0", C: "0x720" });
ver("girada 90°", P.alCambiarEscala([m("A", 0, 0, { transform: 1 }), m("B", 1080, 0)], "A", 1.5), { A: "0x0", B: "720x0" });
ver("la apagada no cuenta", P.alCambiarEscala([izq, m("B", 1920, 0, { disabled: true })], "DP-2", 2), { "DP-2": "0x0" });
ver("si se enciman, decide Hyprland", P.alCambiarEscala([izq, m("B", 1920, -500), m("E", 0, -1080)], "DP-2", 2), null);
ver("prender: vuelve a su lugar", P.alPrender([m("DP-2", 0, 0, { disabled: true }), der], "DP-2", izq), "0x0");
ver("prender: si está ocupado, auto", P.alPrender([m("HDMI-A-2", 0, 0)], "DP-2", izq), "auto");
ver("prender: si no se sabe, auto", P.alPrender([der], "DP-2", undefined), "auto");
ver("el comando conserva giro y 10 bits", P.comando(m("DP-1", 0, 0, { transform: 3, currentFormat: "XRGB2101010" }), "1920x1080@59.940", "-1920x0", 1.5),
  'hl.monitor({ output = "DP-1", mode = "1920x1080@59.940", position = "-1920x0", scale = 1.5, transform = 3, bitdepth = 10, disabled = false })');
process.exit(fallos ? 1 : 0);
FIN
  node "$T/correr.js" "$AQUI/shell/src/quickshell/guide/display/Posiciones.js" || FALLOS=$((FALLOS + 1))
fi

echo "== vortex-pantallas"
mkdir -p "$T/bin" "$T/config"
cat >"$T/bin/hyprctl" <<FIN
#!/bin/sh
[ "\$1" = -i ] && shift 2
if [ "\$1" = eval ]; then echo "\$2" >>"$T/registro"; else cat "$T/monitores.json"; fi
FIN
chmod +x "$T/bin/hyprctl"
cat >"$T/monitores.json" <<'FIN'
[{"name":"DP-2","x":-1920,"y":0,"width":1920,"height":1080,"refreshRate":60.0,"scale":1,"disabled":false,"availableModes":["1920x1080@60.00Hz","1920x1080@199.98Hz"]}]
FIN
XDG_CONFIG_HOME="$T/config" PATH="$T/bin:$PATH" bash "$AQUI/bin/vortex-pantallas"
grep -q 'mode = "1920x1080@199.98", position = "-1920x0"' "$T/registro" && bien "sube los Hz sin moverla" || mal "sube los Hz sin moverla: $(cat "$T/registro" 2>/dev/null)"

((FALLOS == 0)) && echo "Todo bien." || { echo "$FALLOS fallo(s)."; exit 1; }

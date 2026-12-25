#!/usr/bin/env bash
# shellcheck disable=SC2015  # bien() y mal() nunca fallan
# «Olvidar» una red Wi-Fi: la confirmación en dos pasos del panel de red. Sin NetworkManager: corre la
# función pedirOlvidar() tal cual está en NetworkPopup.qml con redes de mentira (node).
#
#   pruebas/olvidar-red.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RED="$AQUI/shell/src/quickshell/network"
command -v node >/dev/null || { echo "  (sin node: no se puede probar)"; exit 0; }

node - "$RED" <<'JS'
const fs = require("fs");
const red = process.argv[2];
const popup = fs.readFileSync(red + "/NetworkPopup.qml", "utf8");
const cartas = fs.readFileSync(red + "/NetworkCardLayer.qml", "utf8");
let fallos = 0;
const comprobar = (bien, texto) => { console.log((bien ? "  ok  " : "  MAL ") + texto); if (!bien) fallos++; };

const fuente = popup.match(/^    function pedirOlvidar\(ssid\) \{\n[\s\S]*?\n    \}$/m);
comprobar(!!fuente, "el panel tiene pedirOlvidar()");
if (!fuente) process.exit(1);

const olvidadas = [];
const casa = (nombre, known) => ({ name: nombre, known, forget() { olvidadas.push(nombre); } });
let esperando = false;
const ventana = { olvidarSsid: "", olvidarTimer: { restart() { esperando = true; }, stop() { esperando = false; } },
    wifiDevice: { networks: { values: [casa("Casa", true), casa("Escuela", true), casa("Vecino", false)] } } };
const pedir = new Function("v", "with (v) { " + fuente[0].trim() + "; return pedirOlvidar; }")(ventana);

pedir("Casa");
comprobar(olvidadas.length === 0 && ventana.olvidarSsid === "Casa" && esperando, "la primera vez solo pregunta");
pedir("Escuela");
comprobar(olvidadas.length === 0 && ventana.olvidarSsid === "Escuela", "tocar otra red cambia la pregunta, no olvida");
pedir("Escuela");
comprobar(olvidadas.join() === "Escuela" && ventana.olvidarSsid === "" && !esperando, "la segunda vez olvida esa");
pedir("Vecino"); pedir("Vecino");
comprobar(olvidadas.join() === "Escuela", "una red que no está guardada no se toca");

comprobar(/id: "forget_wifi_" \+ i[^\n]*"WIFI_FORGET_" \+ obj\.ssid/.test(popup), "la red en uso tiene su botón «Olvidar»");
comprobar(/network\.actions\.forget_connected/.test(cartas), "y avisa antes de desconectarte");
comprobar(/porOlvidar \|\| currentCmd\.indexOf\("WIFI_FORGET_"\) === 0\) \{\s*window\.pedirOlvidar/.test(cartas),
    "el botón pasa por la pregunta (nunca ejecuta nada con sh)");
comprobar(/onTriggered: popupWindowRoot\.olvidarSsid = ""/.test(popup) && /if \(!visible\) olvidarSsid = ""/.test(popup),
    "la pregunta se quita sola y al cerrar el panel");
console.log(fallos ? fallos + " fallos" : "Todo bien");
process.exit(fallos ? 1 : 0);
JS

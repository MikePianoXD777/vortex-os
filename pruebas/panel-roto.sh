#!/usr/bin/env bash
# Un panel que no puede cargar no se reintenta sin fin: se avisa una vez y se cierra.
# Medido el 23/12/2026 con volume/VolumePopup.qml roto a propósito: el shell pasó de 105 % de un núcleo a 0 %.
#   bash pruebas/panel-roto.sh
set -u
R="$(cd "$(dirname "$0")/.." && pwd)"
python3 - "$R" <<'P'
import re, sys, json, glob, os
r = sys.argv[1]; s = open(r + "/shell/src/quickshell/Main.qml", encoding="utf-8").read(); mal = 0
def ve(si, t):
    global mal
    print(("  ok   " if si else "  MAL  ") + t); mal |= not si
crear = s[s.index("function ensureWidgetItem("):]; crear = crear[:crear.index("\n    }\n")]
ve(crear.count("panelRoto = name") == 2, "se marca roto si no compila y si no se puede crear")
cambio = s[s.index("function executeSwitch("):]; cambio = cambio[:cambio.index("\n    }\n")]
roto, otra = cambio.find("panelRoto === newWidget"), cambio.find("if (!cachedItem) {\n            Qt.callLater")
ve(0 < roto < otra, "un panel roto se corta antes de volver a intentar")
aviso = s[s.index("function avisarPanelRoto("):]; aviso = aviso[:aviso.index("\n    }\n")]
ve("delete componentCache[name]" in aviso and 'panelRoto = ""' in aviso, "al volver a abrirlo se prueba otra vez")
ve('switchWidget("hidden", "")' in aviso, "el panel se cierra")
faltan = [os.path.basename(f) for f in glob.glob(r + "/shell/src/assets/languages/*.json")
          if not all(json.load(open(f, encoding="utf-8")).get("widgets", {}).get("broken", {}).get(k) for k in ("title", "body"))]
ve(not faltan, "el aviso está en todos los idiomas " + " ".join(faltan))
print("Hay fallas" if mal else "Todo bien"); sys.exit(mal)
P

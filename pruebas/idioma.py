#!/usr/bin/env python3
"""Las claves de idioma del shell: cada I18n.t("clave") del QML existe en es.json y en en.json.

Si falta en los dos, el shell enseña la clave cruda (o el texto en inglés de respaldo); si solo falta en
es.json, sale en inglés con el sistema en español. Las claves que se arman en vivo («guide.tabs.» + id)
no se pueden revisar así y se saltan. También revisa que los 23 idiomas tengan todas las claves de en.json
(la que falte sale en inglés) y que las variables ({cmd}, {n}…) de cada texto sean las mismas que en inglés.

  python3 -I pruebas/idioma.py
"""

import json
import re
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent / "shell" / "src"
LLAMADA = re.compile(r'I18n\.t\(\s*"([^"]+)"')
VARIABLE = re.compile(r"\{(\w+)\}")


def plano(d: dict, prefijo: str = "") -> dict:
    salida = {}
    for k, v in d.items():
        clave = f"{prefijo}.{k}" if prefijo else k
        if isinstance(v, dict):
            salida.update(plano(v, clave))
        else:
            salida[clave] = v
    return salida


def main() -> int:
    idiomas = {i: plano(json.loads((RAIZ / f"assets/languages/{i}.json").read_text(encoding="utf-8")))
               for i in ("es", "en")}
    usadas: dict[str, str] = {}
    for qml in sorted((RAIZ / "quickshell").rglob("*.qml")):
        for clave in LLAMADA.findall(qml.read_text(encoding="utf-8")):
            if not clave.endswith((".", "_")):
                usadas.setdefault(clave, str(qml.relative_to(RAIZ)))
    fallos = 0
    for idioma, textos in idiomas.items():
        faltan = sorted(k for k in usadas if k not in textos)
        print(f"  {'ok ' if not faltan else 'MAL'} {len(usadas)} claves usadas, todas en {idioma}.json"
              + (f": faltan {len(faltan)}" if faltan else ""))
        for k in faltan:
            print(f"        {k}   ({usadas[k]})")
        fallos += bool(faltan)
    ingles = idiomas["en"]
    # La hoja de atajos (Super+F1) arma sus claves en vivo: «atajos.<id>» de assets/atajos.json
    hoja = json.loads((RAIZ / "assets/atajos.json").read_text(encoding="utf-8"))
    sin = [x["id"] for s in hoja for x in [s, *s["atajos"]] if f"atajos.{x['id']}" not in ingles]
    print(f"  {'ok ' if not sin else 'MAL'} cada renglón de la hoja de atajos tiene su texto" + (f": faltan {sin}" if sin else ""))
    fallos += bool(sin)
    for archivo in sorted((RAIZ / "assets/languages").glob("*.json")):
        textos = plano(json.loads(archivo.read_text(encoding="utf-8")))
        faltan = sorted(k for k in ingles if k not in textos)
        distintas = sorted(k for k, v in textos.items() if isinstance(v, str) and isinstance(ingles.get(k), str)
                           and set(VARIABLE.findall(v)) != set(VARIABLE.findall(ingles[k])))
        print(f"  {'ok ' if not faltan and not distintas else 'MAL'} {archivo.name}: completo y con las mismas variables {{…}}"
              + (f": faltan {len(faltan)}" if faltan else "") + (f", {len(distintas)} con otras variables" if distintas else ""))
        for k in faltan[:10]:
            print(f"        falta {k}")
        for k in distintas:
            print(f"        {k}: {textos[k]!r} en={ingles[k]!r}")
        fallos += bool(faltan or distintas)
    print("\nTodo bien" if not fallos else "\nHay fallos")
    return 1 if fallos else 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Cada QML del shell importa la carpeta de los singletons que usa (I18n, ThemeBackend…).

Sin el import, QML no avisa al cargar: truena hasta que esa línea corre. Así se quedó vacío el centro de avisos al llegar
uno del clima. Uso: python3 pruebas/singletons.py
"""
import glob
import os
import re
import sys

R = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../shell/src/quickshell")
R = os.path.normpath(R)


def leer(f):
    with open(f, encoding="utf-8") as a:
        return a.read()


# Qué singletons da cada carpeta, según su qmldir.
da = {}
for q in glob.glob(R + "/**/qmldir", recursive=True):
    da[os.path.dirname(q)] = set(re.findall(r"^\s*singleton\s+(\w+)", leer(q), re.M))
todos = set().union(*da.values())
if len(todos) < 30:
    sys.exit(f"Solo encontré {len(todos)} singletons: ¿cambiaron de lugar los qmldir?")

mal = 0
archivos = glob.glob(R + "/**/*.qml", recursive=True)
for f in sorted(archivos):
    d, s = os.path.dirname(f), leer(f)
    limpio = re.sub(r'//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\\n])*"', "", s, flags=re.S)
    tiene = set(da.get(d, ())) | {os.path.basename(f)[:-4]}
    for ruta, alias in re.findall(r'^\s*import\s+"([^"]+)"(?:\s+as\s+(\w+))?', s, re.M):
        if not alias:
            tiene |= da.get(os.path.normpath(os.path.join(d, ruta)), set())
    falta = (set(re.findall(r"(?<![\w.])([A-Z]\w+)\.", limpio)) & todos) - tiene
    if falta:
        mal += 1
        print(f"  MAL {os.path.relpath(f, R)} usa {', '.join(sorted(falta))} sin importarlo")

print(f"{len(archivos)} archivos: " + ("todo bien" if not mal else f"{mal} mal"))
sys.exit(bool(mal))

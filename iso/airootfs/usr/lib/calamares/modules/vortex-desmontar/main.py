#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Módulo de Calamares de Vortexine's OS: el último paso, soltar el disco. Va en lugar de «umount».

El de Calamares le da 10 segundos a cada partición y, si se pasa, dice «Instalación fallida: Could not unmount the
root of the target system» con todo ya instalado y sirviendo (visto en la VM, 24/12/2026; a un disco mecánico le
puede pasar igual). Aquí se espera lo que el disco necesite. Lo que decide si salió bien es que todo haya quedado
guardado, no que se haya soltado: si algo sigue usándolo, se suelta solo al reiniciar.
"""

import os
import subprocess

import libcalamares

GUARDAR = 1800  # segundos: escribir lo que falte en un disco mecánico o una USB lenta
SOLTAR = 600


def pretty_name():
    return "Guardando todo en el disco"


def di(es, en):
    try:
        idioma = libcalamares.utils.gettext_languages()[0]
    except Exception:
        idioma = "es"
    return es if str(idioma).startswith("es") else en


def corre(*orden, espera):
    """(salió bien, lo que dijo). Nunca lanza."""
    try:
        r = subprocess.run(orden, capture_output=True, text=True, errors="replace", timeout=espera,
                           env={**os.environ, "LC_ALL": "C.UTF-8"})
        return r.returncode == 0, (r.stderr or r.stdout).strip()
    except subprocess.TimeoutExpired:
        return False, "{}: {} s".format(orden[0], espera)
    except OSError as e:
        return False, str(e)


def montados(raiz):
    """Lo montado en la raíz y adentro, lo de más adentro primero: en el orden contrario al que se montó."""
    with open("/proc/self/mountinfo", encoding="utf-8", errors="surrogateescape") as f:
        puntos = [x.split()[4].replace("\\040", " ") for x in f]
    return [p for p in reversed(puntos) if p == raiz or p.startswith(raiz + "/")]


def run():
    gs = libcalamares.globalstorage
    raiz = (gs.value("rootMountPoint") or "").rstrip("/")
    # Sin carpeta (o si fuera la del propio live) no hay nada que soltar.
    if not raiz:
        return None

    # «sync -f» sí dice si el disco no pudo escribir; «sync» a secas, no.
    for punto in montados(raiz):
        if punto != raiz and not punto.startswith((raiz + "/boot", raiz + "/efi", raiz + "/home", raiz + "/var")):
            continue
        bien, dijo = corre("sync", "-f", punto, espera=GUARDAR)
        if not bien:
            return (di("El disco no terminó de guardar", "The disk did not finish saving"),
                    di("Algo de lo instalado no se pudo escribir ({}). El disco o la conexión pueden estar fallando.\n\n{}\n\n"
                       "Tómale una foto a esta pantalla para pedir ayuda.",
                       "Part of the installation could not be written ({}). The disk or its connection may be failing.\n\n{}\n\n"
                       "Take a photo of this screen to ask for help.").format(punto, dijo))

    for punto in montados(raiz):
        bien, dijo = corre("umount", punto, espera=SOLTAR)
        if not bien:
            libcalamares.utils.debug("vortex-desmontar: {} sigue en uso ({}); se suelta al final".format(punto, dijo))
            corre("umount", "-l", punto, espera=SOLTAR)
    quedan = montados(raiz)
    if quedan:
        # Ya está guardado: se suelta al reiniciar.
        libcalamares.utils.debug("vortex-desmontar: quedaron {}".format(", ".join(quedan)))
    else:
        gs.remove("rootMountPoint")
        try:
            os.rmdir(raiz)
        except OSError:
            pass
    return None

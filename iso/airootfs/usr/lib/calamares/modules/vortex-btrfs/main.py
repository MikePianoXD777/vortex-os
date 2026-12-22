#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Módulo de Calamares de Vortexine's OS: que un disco btrfs arranque y monte sus subvolúmenes.

El módulo partition guarda en globalstorage["partitions"] el nombre del sistema de archivos tal como lo
llama KPMcore, que ahora escribe «Btrfs». El módulo mount lo pasa a minúsculas y sí crea los subvolúmenes
(@, @home, @cache, @log), pero fstab, grubcfg, initcpiocfg y bootloader de Calamares 3.4.2 lo comparan
tal cual con "btrfs". Entonces fstab no monta /home, /var/cache ni /var/log, el kernel arranca sin
rootflags=subvol=/@ y se queda en «Root device mounted successfully, but /sbin/init does not exist»
(visto en la VM, 22/12/2026).

Este trabajo corre justo después de partition y deja el nombre en minúsculas. Con otro sistema de
archivos no hace nada.
"""

import libcalamares


def pretty_name():
    return "Preparando el disco"


def run():
    gs = libcalamares.globalstorage
    particiones = gs.value("partitions") or []
    cambios = 0
    for particion in particiones:
        if particion.get("fs") != "btrfs" and str(particion.get("fs", "")).lower() == "btrfs":
            particion["fs"] = "btrfs"
            cambios += 1
    if cambios:
        gs.insert("partitions", particiones)
        libcalamares.utils.debug("vortex-btrfs: {} partición(es) con el nombre en minúsculas".format(cambios))
    return None

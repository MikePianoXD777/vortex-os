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

Este trabajo corre justo después de partition y deja el nombre en minúsculas.

También monta cada partición una vez antes que el módulo mount, porque ese módulo falla mal: solo espera
10 segundos a cada una y, si no montó, con btrfs truena con «Script principal erróneo» sin decir por qué, y
con ext4 sigue como si nada y copia el sistema a la RAM. Aquí se espera al disco lo que haga falta (lo que
llega a montar aquí ya monta rápido allá) y, si de plano no se puede, la instalación se detiene con la razón.
"""

import os
import re
import subprocess
import tempfile
import time

import libcalamares

ESPERA_DISCO = 20  # segundos para que aparezca la partición recién hecha
ESPERA_MONTAR = 120  # un disco mecánico viejo, recién formateado, puede tardar
INTENTOS = 3
# Lo que crea el módulo mount en la partición raíz (btrfsSubvolumes de su mount.conf).
SUBVOLUMENES = {"/": "@", "/home": "@home", "/var/cache": "@cache", "/var/log": "@log"}


def pretty_name():
    return "Preparando el disco"


def di(es, en):
    try:
        idioma = libcalamares.utils.gettext_languages()[0]
    except Exception:
        idioma = "es"
    return es if str(idioma).startswith("es") else en


def corre(*orden, espera=60):
    """(salió bien, lo que dijo). Nunca lanza: aquí todo error se tiene que poder leer en la pantalla."""
    try:
        r = subprocess.run(orden, capture_output=True, text=True, errors="replace", timeout=espera,
                           env={**os.environ, "LC_ALL": "C.UTF-8"})
        return r.returncode == 0, (r.stderr or r.stdout).strip()
    except subprocess.TimeoutExpired:
        return False, "{}: {} s".format(orden[0], espera)
    except OSError as e:
        return False, str(e)


def avisos_del_kernel(dispositivo):
    """Las últimas líneas del kernel sobre ese disco: ahí sale si está fallando."""
    nombre = os.path.basename(dispositivo)
    disco = re.sub(r"(?<=[0-9])p[0-9]+$|(?<=[a-z])[0-9]+$", "", nombre)
    lineas = corre("dmesg", "--notime")[1].splitlines()
    return [x for x in lineas if disco in x or nombre in x][-6:]


def error(dispositivo, punto, razon):
    kernel = avisos_del_kernel(dispositivo)
    partes = [di("No se pudo usar la partición {} ({}).", "Could not use partition {} ({}).").format(dispositivo, punto), razon]
    if any("I/O error" in x or "critical medium error" in x for x in kernel):
        partes.append(di("El disco está dando errores al leer o escribir: puede estar fallando.",
                         "The disk is returning read or write errors: it may be failing."))
    if kernel:
        partes.append("\n".join(kernel))
    partes.append(di("Tómale una foto a esta pantalla para pedir ayuda.", "Take a photo of this screen to ask for help."))
    return di("No se pudo preparar el disco", "Could not prepare the disk"), "\n\n".join(p for p in partes if p)


def revisa_btrfs(carpeta, con_particion):
    """Lo que haría tronar al módulo mount en la raíz: subvolúmenes que ya están, o un disco que no se deja escribir."""
    ya = [s for punto, s in SUBVOLUMENES.items() if punto not in con_particion and os.path.exists(os.path.join(carpeta, s))]
    if ya:
        return di("Ya tiene un sistema instalado ({}). Vuelve a empezar y marca «Formatear» en esa partición, o elige otra.",
                  "It already has a system installed ({}). Start again and choose “Format” for that partition, or pick another one."
                  ).format(", ".join(ya))
    prueba = os.path.join(carpeta, "vortex-prueba")
    bien, dijo = corre("btrfs", "subvolume", "create", prueba, espera=ESPERA_MONTAR)
    if bien:
        bien, dijo = corre("btrfs", "subvolume", "delete", prueba, espera=ESPERA_MONTAR)
    return "" if bien else dijo


def revisa(particion, con_particion):
    """None si se puede montar; si no, (título, detalle) como lo pide Calamares."""
    punto = particion["mountPoint"]
    fs = particion["fs"].lower()
    dispositivo = particion["device"]
    if particion.get("luksMapperName"):
        dispositivo = os.path.join("/dev/mapper", particion["luksMapperName"])
    limite = time.monotonic() + ESPERA_DISCO
    while not os.path.exists(dispositivo) and time.monotonic() < limite:
        time.sleep(0.5)
    if not os.path.exists(dispositivo):
        return error(dispositivo, punto, di("La partición no apareció después de crearla.", "The partition did not show up after it was created."))

    carpeta = tempfile.mkdtemp(prefix="vortex-disco-")
    dijo = ""
    try:
        for intento in range(INTENTOS):
            if intento:
                corre("udevadm", "settle", "--timeout=30")
                time.sleep(2)
            bien, dijo = corre("mount", "-t", "vfat" if fs in ("fat16", "fat32") else fs, dispositivo, carpeta, espera=ESPERA_MONTAR)
            if bien:
                break
            libcalamares.utils.debug("vortex-btrfs: {} no montó: {}".format(dispositivo, dijo))
        else:
            return error(dispositivo, punto, dijo)
        dijo = revisa_btrfs(carpeta, con_particion) if fs == "btrfs" and punto == "/" else ""
        return error(dispositivo, punto, dijo) if dijo else None
    finally:
        # Un mount que se cortó por tiempo pudo alcanzar a montar.
        if os.path.ismount(carpeta) and not corre("umount", carpeta, espera=ESPERA_MONTAR)[0]:
            corre("umount", "-l", carpeta)
        try:
            os.rmdir(carpeta)
        except OSError:
            pass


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

    corre("udevadm", "settle", "--timeout=30")
    montables = [p for p in particiones if p.get("mountPoint") and p.get("device")
                 and str(p.get("fs") or "").lower() not in ("", "unformatted", "zfs", "linuxswap")]
    con_particion = {p["mountPoint"] for p in montables if p["mountPoint"] != "/"}
    for particion in sorted(montables, key=lambda p: p["mountPoint"]):
        falla = revisa(particion, con_particion)
        if falla:
            return falla
    return None

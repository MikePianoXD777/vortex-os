#!/usr/bin/env bash
# Los pasos «vortex-btrfs» y «vortex-desmontar» del instalador (iso/) montando y soltando de verdad: un disco en un
# archivo, con lo que hizo tronar a Calamares. Pide root, un dispositivo loop y btrfs-progs; sin eso se salta. No toca tus discos.
#
#   sudo pruebas/instalador-disco.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
[[ $EUID == 0 ]] && command -v mkfs.btrfs mkfs.ext4 losetup >/dev/null || { echo "  --  sin root, mkfs o losetup: se salta"; exit 0; }
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-disco-prueba.XXXXXX")"
truncate -s 400M "$T/disco"
D="$(losetup -f --show "$T/disco")" || { rm -rf "$T"; echo "  --  sin loop: se salta"; exit 0; }
trap 'losetup -d "$D"; rm -rf "$T"' EXIT
python3 -I - "$AQUI/iso/airootfs/usr/lib/calamares/modules/vortex-btrfs/main.py" "$D" <<'PY'
import glob, importlib.util, os, subprocess, sys, tempfile, threading, time, types

D = sys.argv[2]
fallas = 0

def ver(que, bien, dato=""):
    global fallas
    fallas += not bien
    print("  ok  " + que if bien else "  MAL {}  → {}".format(que, dato))

def correr(fs, dev=D, **mas):
    cal = types.ModuleType("libcalamares")
    d = {"partitions": [{"fs": "linuxswap", "device": "/dev/no", "mountPoint": ""}, dict(fs=fs, device=dev, mountPoint="/", **mas)]}
    cal.globalstorage = types.SimpleNamespace(value=d.get, insert=d.__setitem__)
    cal.utils = types.SimpleNamespace(debug=lambda *a: None, gettext_languages=lambda: ["es_MX"])
    sys.modules["libcalamares"] = cal
    spec = importlib.util.spec_from_file_location("vortex_btrfs", sys.argv[1])
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    m.ESPERA_DISCO = 3
    return m.run()

def hacer(*orden):
    subprocess.run(orden, check=True, capture_output=True)

hacer("mkfs.btrfs", "-qf", D)
r = correr("Btrfs")
ver("btrfs recién formateado: sigue", r is None, r)
r = correr("Btrfs")
ver("y no deja nada en el disco", r is None, r)
r = correr("Btrfs", "/dev/vortex-no-esta")
ver("una partición que no aparece lo dice", r and "no apareció" in r[1], r)
enlace = tempfile.mktemp(prefix="vortex-tarde-")
threading.Thread(target=lambda: (time.sleep(1), os.symlink(D, enlace))).start()
r = correr("Btrfs", enlace)
os.unlink(enlace)
ver("una que tarda en aparecer se espera", r is None, r)
p = tempfile.mkdtemp()
hacer("mount", D, p); hacer("btrfs", "subvolume", "create", p + "/@"); hacer("umount", p); os.rmdir(p)
r = correr("Btrfs")
ver("con otro sistema ya instalado pide formatear, sin borrarlo", r and "Formatear" in r[1], r)
hacer("wipefs", "-qa", D)
for fs in ("Btrfs", "ext4"):
    r = correr(fs)
    ver("{} que no monta detiene la instalación con la razón".format(fs), r and "wrong fs type" in r[1] and D in r[1], r)
hacer("mkfs.ext4", "-qF", D)
r = correr("ext4")
ver("ext4 bueno: sigue", r is None, r)
ver("sin carpetas ni montajes de sobra", not glob.glob(tempfile.gettempdir() + "/vortex-disco-????????") and D not in open("/proc/mounts").read())

# ── Soltar el disco al final ──
SOLTAR = os.path.join(os.path.dirname(os.path.dirname(sys.argv[1])), "vortex-desmontar", "main.py")
T = os.path.dirname(subprocess.run(["losetup", "-nO", "BACK-FILE", D], capture_output=True, text=True).stdout.strip())
raiz = T + "/raiz con espacio"
camino = os.environ["PATH"]

def soltar(guion=None, usando=False):
    """Un sistema «instalado» en su disco, con su /boot y su /dev aparte, y a soltarlo."""
    os.makedirs(raiz, exist_ok=True)
    hacer("mount", D, raiz)
    for c in ("boot", "dev"):
        os.makedirs(raiz + "/" + c, exist_ok=True)
        hacer("mount", "-t", "tmpfs", "prueba", raiz + "/" + c)
    open(raiz + "/algo", "w").write("x" * 9999)
    cal = types.ModuleType("libcalamares")
    d = {"rootMountPoint": raiz}
    cal.globalstorage = types.SimpleNamespace(value=d.get, remove=d.pop)
    cal.utils = types.SimpleNamespace(debug=lambda *a: None, gettext_languages=lambda: ["es_MX"])
    sys.modules["libcalamares"] = cal
    spec = importlib.util.spec_from_file_location("vortex_desmontar", SOLTAR)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    if guion:
        os.makedirs(T + "/bin", exist_ok=True)
        for nombre, texto in guion.items():
            open(T + "/bin/" + nombre, "w").write("#!/bin/sh\n" + texto + "\n")
            os.chmod(T + "/bin/" + nombre, 0o755)
        os.environ["PATH"] = T + "/bin:" + camino
    abierto = open(raiz + "/algo") if usando else None
    try:
        return m.run()
    finally:
        os.environ["PATH"] = camino
        subprocess.run(["rm", "-rf", T + "/bin"])
        if abierto:
            abierto.close()

def limpio():
    return "/raiz\\040con" not in open("/proc/self/mountinfo").read() and not os.path.exists(raiz)

r = soltar()
ver("suelta todo, con lo de adentro primero", r is None and limpio(), r)
real = subprocess.run(["sh", "-c", "command -v umount"], capture_output=True, text=True).stdout.strip()
r = soltar({"umount": 'case "$*" in *espacio) sleep 11;; esac; exec {} "$@"'.format(real)})
ver("un disco que tarda más de 10 segundos no es una falla", r is None and limpio(), r)
r = soltar(usando=True)
ver("algo que lo sigue usando tampoco", r is None and limpio(), r)
r = soltar({"sync": "echo 'sync: Input/output error' >&2; exit 1"})
ver("si no se pudo guardar sí, y dice por qué", r and "Input/output error" in r[1] and "fallando" in r[1], r)
subprocess.run(["umount", "-R", raiz]); os.path.isdir(raiz) and os.rmdir(raiz)
sys.exit(fallas > 0)
PY
r=$?
echo; ((r == 0)) && echo "Todo bien." || echo "Hay fallas."
exit "$r"

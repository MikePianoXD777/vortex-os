#!/usr/bin/env bash
# Pruebas de las piezas de la ISO (iso/, Calamares, Claude por usuario), sin construir la ISO, sin
# root, sin red y sin tocar tu HOME ni tu sistema: todo pasa en carpetas temporales. La única
# salvedad es el YAML de Calamares, que necesita pyyaml: si no está (python3) ni se puede traer con
# uv, esa prueba se salta, no falla.
#   1. sintaxis (bash -n) y YAML de Calamares (pyyaml), y que los paquetes de la lista existan;
#   2. «vortex claude instalar» (install/claude.sh) con un instalador y un «claude» de mentira:
#      lo instala, registra el MCP, deja la voz sin pisar ajustes, es idempotente, reintenta, y
#      avisa con una notificación (también si el bus de la sesión aún no está en el entorno);
#      «vortex claude» (Super+A) sin Claude instalado lo termina de instalar en la terminal;
#   3. vortex-sesion: lanza esa instalación en segundo plano solo con la marca /etc/vortex/claude
#      (/etc se simula con un overlay en un user namespace);
#   4. iso/paquetes.sh: no recompila un paquete del AUR si el repo ya tiene esa versión, ni si lo
#      compilado sigue enlazando con las bibliotecas del sistema (binarios de verdad, con cc); sí
#      si algún ELF pide más que x86-64 básico (nota «x86 ISA needed»), y revisar_isa falla con él;
#      lo «any» se compila aquí y lo demás en el chroot de Arch (sin construir el chroot);
#   5. vortex-post-instalacion: el autologin de Calamares pasa a greetd ([initial_session]);
#   6. el hook de pacman que activa RemoveMake en paru, con pacman de verdad en una raíz falsa;
#   7. ISO general: las dos listas (imagen y descarga), el driver de NVIDIA del live y del sistema
#      instalado, la clave de Vortex Reimagined (del USB al disco, activar o dejar la marca) y la página
#      «Reimagined» del instalador dibujada sin ventanas.
#
#   pruebas/iso.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-iso-prueba.XXXXXX")"
FALLOS=0
trap 'rm -rf "$T"' EXIT

bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
salto() { printf '  --  %s\n' "$*"; }
probar() { local d="$1"; shift; if "$@"; then bien "$d"; else mal "$d"; fi; }
# El archivo contiene el texto (literal, no regex).
contiene() { grep -qF -- "$2" "$1" 2>/dev/null; }
lineas() { local n; n="$(grep -c -- "$2" "$1" 2>/dev/null || true)"; [[ "${n:-0}" == "$3" ]]; }

# Entorno limpio para correr comandos de Vortex con otro HOME y un PATH sin tu «claude» de verdad.
en_casa() { # en_casa HOME [VAR=valor ...] -- comando...
  local casa="$1"; shift
  local extra=()
  while [[ "$1" != -- ]]; do extra+=("$1"); shift; done
  shift
  env -u XDG_STATE_HOME -u XDG_CONFIG_HOME -u XDG_CACHE_HOME -u XDG_DATA_HOME -u TMPDIR -u HYPRLAND_INSTANCE_SIGNATURE \
    -u DBUS_SESSION_BUS_ADDRESS -u TERMINAL \
    HOME="$casa" PATH="$T/shim:/usr/bin:/bin" "${extra[@]}" "$@"
}

# ---------------------------------------------------------------------------------------------
echo "== Sintaxis y YAML"
for f in bin/vortex bin/vortex-sesion install/claude.sh install/60-claude.sh iso/paquetes.sh iso/construir.sh \
  iso/airootfs/usr/local/bin/vortex-post-instalacion iso/airootfs/usr/local/bin/vortex-live \
  iso/airootfs/usr/local/bin/vortex-instalador pruebas/iso.sh; do
  probar "bash -n $f" bash -n "$AQUI/$f"
done
if command -v shellcheck >/dev/null; then
  probar "shellcheck" shellcheck -x -S warning "$AQUI/bin/vortex-sesion" "$AQUI/install/claude.sh" "$AQUI/iso/paquetes.sh" \
    "$AQUI/iso/airootfs/usr/local/bin/vortex-post-instalacion" "$AQUI/pruebas/iso.sh"
else
  salto "shellcheck no está instalado: se salta"
fi

cat >"$T/yaml.py" <<'PY'
import glob, os, re, subprocess, sys
import yaml
raiz = sys.argv[1]
mal = []
# Todo lo de Calamares es YAML.
for f in sorted(glob.glob(raiz + "/iso/airootfs/etc/calamares/**/*.conf", recursive=True)
                + glob.glob(raiz + "/iso/airootfs/etc/calamares/**/*.yaml", recursive=True)
                + glob.glob(raiz + "/iso/airootfs/etc/calamares/branding/vortex/branding.desc")):
    try:
        yaml.safe_load(open(f, encoding="utf-8"))
    except Exception as e:
        mal.append(f"YAML roto: {f}: {e}")
grupos = yaml.safe_load(open(raiz + "/iso/airootfs/etc/calamares/modules/netinstall_vortex.yaml", encoding="utf-8"))
subs = [s for g in grupos for s in g.get("subgroups", [])]
claude = [s for s in subs if s["name"].startswith("Claude")]
if len(claude) != 1:
    mal.append("tiene que haber una sola app «Claude» en netinstall_vortex.yaml")
else:
    c = claude[0]
    if c["name"] != "Claude (asistente, Super+A, le hablas con el micrófono)":
        mal.append("nombre de Claude: " + c["name"])
    if c.get("selected") is not False:
        mal.append("Claude viene apagado: debe ir desmarcado por defecto (selected: false)")
    if c.get("packages") != ["vortex-claude"]:
        mal.append("Claude debe instalar vortex-claude: %r" % c.get("packages"))
# Controles de Xbox: cada driver en su casilla, sin marcar y con los headers del kernel (DKMS compila con ellos).
# xone-dkms apaga xpad (Xbox 360 y genéricos por cable): no puede ir con xpadneo ni venir marcado.
for driver, otro in (("xpadneo-dkms", "xone-dkms"), ("xone-dkms", "xpadneo-dkms")):
    casillas = [s for s in subs if driver in s.get("packages", [])]
    if len(casillas) != 1:
        mal.append(f"{driver}: tiene que estar en una sola casilla de netinstall_vortex.yaml")
        continue
    c = casillas[0]
    if c.get("selected") is not False:
        mal.append(f"{driver}: su casilla va sin marcar (selected: false)")
    if "linux-cachyos-headers" not in c["packages"]:
        mal.append(f"{driver}: sin linux-cachyos-headers DKMS no lo compila")
    if otro in c["packages"]:
        mal.append(f"{driver} y {otro} van en casillas distintas (xone apaga xpad)")
# Los paquetes vortex-* de la lista salen de algún PKGBUILD de packaging/.
nombres = set()
for pkgbuild in glob.glob(raiz + "/packaging/*/PKGBUILD"):
    out = subprocess.run(["bash", "-c", 'source "$1" >/dev/null 2>&1; printf "%s\\n" "${pkgname[@]}"', "_", pkgbuild],
                         capture_output=True, text=True).stdout
    nombres.update(out.split())
for s in subs:
    for p in s.get("packages", []):
        if p.startswith("vortex-") and p not in nombres:
            mal.append(f"{s['name']}: el paquete {p} no sale de ningún PKGBUILD de packaging/")
u = yaml.safe_load(open(raiz + "/iso/airootfs/etc/calamares/modules/users_vortex.conf", encoding="utf-8"))
if u.get("displayAutologin") is not True:
    mal.append("users_vortex.conf: la casilla de inicio automático debe verse (displayAutologin: true)")
if u.get("doAutologin") is not False:
    mal.append("users_vortex.conf: la casilla debe empezar sin marcar (doAutologin: false)")
if u.get("autologinGroup") != "autologin":
    mal.append("users_vortex.conf: autologinGroup debe ser autologin")

# --- Instalación con pacman: orden de los pasos, actualización completa y espejos de CachyOS ---
import tempfile, stat, shlex
cal = raiz + "/iso/airootfs/etc/calamares"
def cargar(n):
    return yaml.safe_load(open(f"{cal}/{n}", encoding="utf-8"))
def comandos(n):
    # (comando, ¿lleva «-»?) de cada línea del script, con el «-» ya quitado (como hace Calamares).
    out = []
    for it in cargar(n)["script"]:
        c = it["command"] if isinstance(it, dict) else it
        out.append((c[1:] if c.startswith("-") else c, c.startswith("-")))
    return out
# Calamares sustituye todo «$nombre» y «${nombre}» de los comandos de shellprocess (también entre
# comillas simples) y, si no conoce la variable, el paso entero falla sin correr nada: solo
# ${ROOT}, ${USER} y ${gs[...]} son suyas.
for f in sorted(glob.glob(raiz + "/iso/airootfs/etc/calamares/modules/shellprocess_*.conf")):
    for c, _ in comandos(os.path.relpath(f, cal)):
        for v in re.findall(r"\$\{?([A-Za-z_][A-Za-z0-9_]*)", c):
            if v not in ("ROOT", "USER", "gs"):
                mal.append(f"{os.path.basename(f)}: usa ${v}, que Calamares no conoce (el paso fallaría)")
st = cargar("settings.conf")
ejec = next(x["exec"] for x in st["sequence"] if "exec" in x)
for paso in ("shellprocess@vortex-pacman", "shellprocess@vortex-actualizar", "packages@vortex", "shellprocess@vortex-final"):
    if paso not in ejec:
        mal.append(f"settings.conf: falta {paso} en la secuencia exec")
if all(p in ejec for p in ("shellprocess@vortex-pacman", "shellprocess@vortex-actualizar", "packages@vortex")):
    if not ejec.index("shellprocess@vortex-pacman") < ejec.index("shellprocess@vortex-actualizar") < ejec.index("packages@vortex"):
        mal.append("settings.conf: el orden tiene que ser vortex-pacman, vortex-actualizar, packages@vortex")
inst = [i for i in st["instances"] if i["id"] == "vortex-actualizar"]
if len(inst) != 1 or inst[0]["module"] != "shellprocess" or not os.path.exists(f"{cal}/modules/{inst[0]['config']}"):
    mal.append("settings.conf: la instancia vortex-actualizar (shellprocess) debe existir y apuntar a un archivo real")
if cargar("modules/packages_vortex.conf").get("update_db") is not False:
    mal.append("packages_vortex.conf: update_db debe ser false (el -Sy a secas es una actualización parcial; sincroniza vortex-actualizar)")
# Ningún script de shellprocess usa ${...} que Calamares no conozca (si falta, falla todo el paso).
for f in sorted(glob.glob(cal + "/modules/shellprocess_vortex-*.conf")):
    for c, _ in comandos("modules/" + os.path.basename(f)):
        for v in re.findall(r"\$\{([^}]*)\}", c):
            if v not in ("ROOT", "USER") and not v.startswith("gs["):
                mal.append(f"{os.path.basename(f)}: ${{{v}}} no lo sustituye Calamares")

def correr(cmd, path, **kw):
    env = dict(os.environ, PATH=path)
    return subprocess.run(["/bin/sh", "-c", cmd], capture_output=True, text=True, env=env, **kw)

# vortex-actualizar (ISO general): dentro del disco nuevo, estricto (sin estos paquetes no hay sistema):
# espera la red, llaveros, -Syu con reintentos, y sin red falla con un texto claro.
act = cargar("modules/shellprocess_vortex-actualizar.conf")
if act.get("dontChroot") is not False:
    mal.append("shellprocess_vortex-actualizar.conf: tiene que correr en el chroot (dontChroot: false)")
(cmd_act, tolerante), = comandos("modules/shellprocess_vortex-actualizar.conf")
if tolerante:
    mal.append("vortex-actualizar: con la ISO general no puede llevar «-» (sin red no hay sistema)")
if cmd_act.strip() != "/usr/local/bin/vortex-post-instalacion actualizar":
    mal.append("vortex-actualizar: el comando debe ser «vortex-post-instalacion actualizar»: " + cmd_act)
with tempfile.TemporaryDirectory() as t:
    bin_ = t + "/bin"; os.mkdir(bin_)
    def falso(nombre, cuerpo):
        open(f"{bin_}/{nombre}", "w").write("#!/bin/sh\n" + cuerpo + "\n")
        os.chmod(f"{bin_}/{nombre}", 0o755)
    log = t + "/llamadas.log"
    # PACMAN_FALLA=n: los primeros n «-Syu» fallan (cuenta en un archivo).
    falso("pacman", f'echo "pacman $*" >>{log}; if [ "$2" = --noconfirm ] && [ "$1" = -Syu ]; then n=$(cat {t}/n 2>/dev/null || echo 0); n=$((n+1)); echo $n >{t}/n; [ $n -gt "${{PACMAN_FALLA:-0}}" ]; fi')
    open(t + "/lista", "w").write("# red\nfirefox  # navegador\n\nrust\n")
    W = "pacman -Sw --noconfirm --noprogressbar --needed firefox rust"
    S, U = "pacman -Sy --noconfirm --noprogressbar --needed archlinux-keyring cachyos-keyring", "pacman -Syu --noconfirm --noprogressbar"
    for red, falla, esperado, rc in (
        (0, 0, [S, U, W], 0),
        (0, 1, [S, U, S, U, W], 0),
        (0, 3, [S, U] * 3, 1),
        (1, 0, [], 1),
    ):
        falso("curl", f'echo "curl $*" >>{log}; exit {red}')
        open(log, "w").close()
        if os.path.exists(t + "/n"): os.remove(t + "/n")
        r = subprocess.run([raiz + "/iso/airootfs/usr/local/bin/vortex-post-instalacion", "actualizar"], capture_output=True, text=True,
                           env=dict(os.environ, PATH=bin_ + ":/usr/bin:/bin", PACMAN_FALLA=str(falla), VORTEX_ESPERA_RED="0", VORTEX_PAUSA="0", VORTEX_LISTA_RED=t + "/lista"))
        llamadas = [l for l in open(log).read().splitlines() if not l.startswith("curl")]
        caso = f"red={'sí' if red == 0 else 'no'}, fallan {falla}"
        if llamadas != esperado:
            mal.append(f"vortex-post-instalacion actualizar ({caso}): pacman recibió {llamadas!r}, esperaba {esperado!r}")
        if (r.returncode != 0) != bool(rc):
            mal.append(f"vortex-post-instalacion actualizar ({caso}): salió con {r.returncode}")
        if red == 1 and "Se perdió la conexión a internet" not in r.stderr:
            mal.append("vortex-post-instalacion actualizar sin red: falta el aviso claro: " + r.stderr.strip())

# Sin internet no se instala: la bienvenida lo exige y packages ya no se salta sin red.
w = cargar("modules/welcome_vortex.conf")["requirements"]
if "internet" not in w.get("required", []):
    mal.append("welcome_vortex.conf: internet tiene que ser obligatorio (ISO general)")
if cargar("modules/packages_vortex.conf").get("skip_if_no_internet") is not False:
    mal.append("packages_vortex.conf: skip_if_no_internet debe ser false (ISO general)")
# Reimagined: la página va antes del resumen y sus dos pasos después de vortex-final.
mostrar = next(x["show"] for x in st["sequence"] if "show" in x)
if "notesqml@vortex-reimagined" not in mostrar or mostrar.index("notesqml@vortex-reimagined") > mostrar.index("summary"):
    mal.append("settings.conf: falta la página notesqml@vortex-reimagined antes de summary")
for paso in ("shellprocess@vortex-reimagined-clave", "shellprocess@vortex-reimagined"):
    if paso not in ejec or ejec.index(paso) < ejec.index("shellprocess@vortex-final"):
        mal.append(f"settings.conf: {paso} va después de shellprocess@vortex-final")
if cargar("modules/notesqml_vortex-reimagined.conf").get("qmlFilename") != "vortex-reimagined" or \
        not os.path.exists(cal + "/branding/vortex/vortex-reimagined.qml"):
    mal.append("notesqml_vortex-reimagined.conf: tiene que abrir branding/vortex/vortex-reimagined.qml")
# Tu disco: qué se borra, justo después de elegirlo y antes de que se toque nada.
if "notesqml@vortex-disco" not in mostrar or mostrar.index("notesqml@vortex-disco") != mostrar.index("partition@vortex") + 1:
    mal.append("settings.conf: la página notesqml@vortex-disco va justo después de partition@vortex")
if cargar("modules/notesqml_vortex-disco.conf").get("qmlFilename") != "vortex-disco" or \
        not os.path.exists(cal + "/branding/vortex/vortex-disco.qml"):
    mal.append("notesqml_vortex-disco.conf: tiene que abrir branding/vortex/vortex-disco.qml")
# Edición (Completa o Lite): la página va antes de «Apps y juegos», sus pasos después de packages, y
# Vortex Studio ya no es casilla de netinstall (lo pone la Completa).
if "notesqml@vortex-edicion" not in mostrar or mostrar.index("notesqml@vortex-edicion") > mostrar.index("netinstall@vortex"):
    mal.append("settings.conf: falta la página notesqml@vortex-edicion antes de netinstall@vortex")
for paso in ("shellprocess@vortex-edicion", "shellprocess@vortex-edicion-paquetes"):
    if paso not in ejec or ejec.index(paso) < ejec.index("packages@vortex"):
        mal.append(f"settings.conf: {paso} va después de packages@vortex")
if ejec.index("shellprocess@vortex-edicion") > ejec.index("shellprocess@vortex-edicion-paquetes"):
    mal.append("settings.conf: shellprocess@vortex-edicion va antes de vortex-edicion-paquetes")
if cargar("modules/notesqml_vortex-edicion.conf").get("qmlFilename") != "vortex-edicion" or \
        not os.path.exists(cal + "/branding/vortex/vortex-edicion.qml"):
    mal.append("notesqml_vortex-edicion.conf: tiene que abrir branding/vortex/vortex-edicion.qml")
if "vortex-studio" in open(cal + "/modules/netinstall_vortex.yaml").read():
    mal.append("netinstall_vortex.yaml: Vortex Studio lo instala la Completa, no una casilla")
# Programación: opcional y marcada; Rust y base-devel van siempre.
prog = [g for g in grupos if g["name"] == "Programación"]
if len(prog) != 1 or prog[0].get("selected") is not True:
    mal.append("netinstall_vortex.yaml: falta el grupo «Programación» marcado")
red_txt = open(raiz + "/iso/paquetes-red.txt").read().split()
for p in ("rust", "base-devel", "vortex-web"):
    if p not in red_txt:
        mal.append(f"paquetes-red.txt: {p} tiene que ir siempre («vortex actualizar» compila)")

# vortex-pacman: cdn.cachyos.org y mirror.cachyos.org primero en las tres listas de CachyOS.
LISTA = """## CDN77 (World Wide Datacenters)
Server = https://cdn77.cachyos.org/repo/$ARCH/$repo
## Rerouted to mirror
# Server = https://cdn.cachyos.org/repo/$ARCH/$repo
## Germany, disabled due Netcup issues:
# Server = https://mirror.cachyos.org/repo/$ARCH/$repo
## USA Mirror much thanks to corpdecker!
Server = https://us.cachyos.org/repo/$ARCH/$repo
Server = https://mirror.lesviallon.fr/cachy/repo/$ARCH/$repo
"""
def local(c, t):
    # El comando de Calamares, con ${ROOT} = t y el script del repo en vez del de la imagen.
    return c.replace("${ROOT}", shlex.quote(t)).replace("/usr/local/bin/vortex-post-instalacion",
        shlex.quote(raiz + "/iso/airootfs/usr/local/bin/vortex-post-instalacion"))
cmds = [c for c, _ in comandos("modules/shellprocess_vortex-pacman.conf") if "vortex-post-instalacion espejos" in c]
if len(cmds) != 1:
    mal.append("shellprocess_vortex-pacman.conf: tiene que haber un comando «vortex-post-instalacion espejos ${ROOT}»")
else:
    with tempfile.TemporaryDirectory() as t:
        d = t + "/etc/pacman.d"; os.makedirs(d)
        arch = {"cachyos-mirrorlist": "arch", "cachyos-v3-mirrorlist": "arch_v3", "cachyos-v4-mirrorlist": "arch_v4"}
        for n, a in arch.items():
            open(f"{d}/{n}", "w").write(LISTA.replace("$ARCH", "$" + a))
        os.chmod(f"{d}/cachyos-mirrorlist", 0o600)
        ya = "Server = https://cdn.cachyos.org/repo/$arch/$repo\nServer = https://otro.example/x\n"
        open(f"{d}/otra-cachyos-mirrorlist", "w").write(ya)          # ya con cdn activo: no se toca
        open(f"{d}/cachyos-mirrorlist-backup", "w").write(LISTA.replace("$ARCH", "$arch"))   # no es una lista
        open(f"{d}/cachyos-mirrorlist.pacnew", "w").write(LISTA.replace("$ARCH", "$arch"))
        sin = "Server = https://mirror.example.org/x\n"
        open(f"{d}/cachyos-sin-cachy-mirrorlist", "w").write(sin)      # ningún espejo de cachyos.org
        cmd = local(cmds[0], t)
        r = correr(cmd, "/usr/bin:/bin")
        if r.returncode != 0:
            mal.append("espejos de CachyOS: el comando terminó con error: " + r.stderr.strip())
        for n, a in arch.items():
            lineas = [l for l in open(f"{d}/{n}").read().splitlines() if l.startswith("Server")]
            esperado = [f"Server = https://cdn.cachyos.org/repo/${a}/$repo", f"Server = https://mirror.cachyos.org/repo/${a}/$repo",
                        f"Server = https://cdn77.cachyos.org/repo/${a}/$repo", f"Server = https://us.cachyos.org/repo/${a}/$repo"]
            if lineas[:4] != esperado:
                mal.append(f"espejos de CachyOS: {n} quedó con {lineas[:4]!r}")
            if "# Server = https://mirror.cachyos.org" not in open(f"{d}/{n}").read():
                mal.append(f"espejos de CachyOS: {n} perdió las líneas comentadas")
        if stat.S_IMODE(os.stat(f"{d}/cachyos-mirrorlist").st_mode) != 0o600:
            mal.append("espejos de CachyOS: cambió los permisos de la lista")
        if open(f"{d}/otra-cachyos-mirrorlist").read() != ya:
            mal.append("espejos de CachyOS: tocó una lista que ya tenía cdn.cachyos.org activo")
        if open(f"{d}/cachyos-sin-cachy-mirrorlist").read() != sin:
            mal.append("espejos de CachyOS: tocó una lista sin ningún espejo de cachyos.org")
        for n in ("cachyos-mirrorlist-backup", "cachyos-mirrorlist.pacnew"):
            if open(f"{d}/{n}").read() != LISTA.replace("$ARCH", "$arch"):
                mal.append(f"espejos de CachyOS: tocó {n}, que no es una lista de espejos")
        if sorted(os.listdir(d)) != sorted(set(arch) | {"otra-cachyos-mirrorlist", "cachyos-mirrorlist-backup", "cachyos-mirrorlist.pacnew", "cachyos-sin-cachy-mirrorlist"}):
            mal.append("espejos de CachyOS: dejó archivos temporales: " + repr(sorted(os.listdir(d))))
        antes = {n: open(f"{d}/{n}").read() for n in os.listdir(d)}
        r = correr(cmd, "/usr/bin:/bin")
        if {n: open(f"{d}/{n}").read() for n in os.listdir(d)} != antes:
            mal.append("espejos de CachyOS: no es idempotente (al repetirlo cambió algo)")
    # Sin ninguna lista (el chroot no tiene cachyos-mirrorlist): no falla.
    with tempfile.TemporaryDirectory() as t:
        os.makedirs(t + "/etc/pacman.d")
        if correr(local(cmds[0], t), "/usr/bin:/bin").returncode != 0:
            mal.append("espejos de CachyOS: sin listas debe terminar bien")

# TRIM semanal: en los servicios de Calamares.
unidades = {u["name"]: u for u in cargar("modules/services-systemd_vortex.conf")["units"]}
if unidades.get("fstrim.timer", {}).get("action") != "enable" or unidades["fstrim.timer"].get("mandatory") is not False:
    mal.append("services-systemd_vortex.conf: fstrim.timer debe activarse (action: enable, mandatory: false)")
print("\n".join(mal))
sys.exit(1 if mal else 0)
PY
# Con python3 + pyyaml no hace falta red; si no, uv lo trae (y se necesita red la primera vez). Si
# no hay de dónde sacar pyyaml no es un error del código: esta prueba se salta.
python_yaml=()
if python3 -I -c 'import yaml' 2>/dev/null; then
  python_yaml=(python3 -I)
elif command -v uv >/dev/null && timeout 90 uv run --no-project --with pyyaml python -I -c 'import yaml' >/dev/null 2>&1; then
  python_yaml=(uv run --no-project --with pyyaml python -I)
fi
# sof-firmware (sonido de las laptops Intel con SOF) va en la imagen, como paquete de verdad (no comentado).
probar "paquetes.txt: lleva sof-firmware" grep -qx 'sof-firmware' "$AQUI/iso/paquetes.txt"
# fstrim.timer encendido en el preset que construir.sh deja en la imagen (y no solo en un comentario).
preset_tiene() { grep -qx "$1" <<<"$(sed -n '/10-vortex\.preset" <</,/^PRESET$/p' "$AQUI/iso/construir.sh")"; }
probar "construir.sh: el preset de la imagen enciende fstrim.timer" preset_tiene 'enable fstrim.timer'
probar "(y el preset sigue apagando networkd: se está leyendo el bloque correcto)" preset_tiene 'disable systemd-networkd.service'
if ((${#python_yaml[@]})); then
  yaml_rc=1
  "${python_yaml[@]}" "$T/yaml.py" "$AQUI" >"$T/yaml.out" 2>&1 && yaml_rc=0
  probar "YAML de Calamares válido; Claude apagado por defecto; paquetes vortex-*; autologin; actualización completa antes de las apps; espejos de CachyOS; fstrim" test "$yaml_rc" -eq 0
  sed 's/^/      /' "$T/yaml.out"
else
  salto "sin pyyaml (ni uv con red para traerlo): se salta la validación del YAML de Calamares"
fi

# ---------------------------------------------------------------------------------------------
echo "== ISO general: listas de paquetes, NVIDIA del live y Vortex Reimagined"
POST2="$AQUI/iso/airootfs/usr/local/bin/vortex-post-instalacion"
lista_pkgs() { sed 's/#.*//' "$@" | tr -s ' \n' '\n' | grep -v '^$' | sort -u; }
probar "paquetes.txt y paquetes-red.txt no repiten paquetes" test -z "$(cat <(lista_pkgs "$AQUI/iso/paquetes.txt") <(lista_pkgs "$AQUI/iso/paquetes-red.txt") | sort | uniq -d)"
probar "la imagen trae el driver abierto de NVIDIA (Mike, 19/12)" grep -qx 'linux-cachyos-nvidia-open' "$AQUI/iso/paquetes.txt"
probar "la imagen trae NetworkManager y linux-firmware (Wi-Fi para poder instalar)" \
  bash -c 'grep -qx networkmanager "$1" && grep -qx linux-firmware "$1"' _ "$AQUI/iso/paquetes.txt"
probar "pipewire-jack va en la imagen (si no, la imagen trae jack2 y la instalación choca con él)" \
  bash -c 'grep -qx pipewire-jack "$1" && ! grep -qx pipewire-jack "$2"' _ "$AQUI/iso/paquetes.txt" "$AQUI/iso/paquetes-red.txt"
# Que cada paquete exista en los repos (los de [vortex] salen de packaging/*/PKGBUILD). Con las bases de
# pacman de este equipo; sin pacman se salta.
if command -v pacman >/dev/null && [[ -d /var/lib/pacman/sync ]]; then
  propios="$(for pb in "$AQUI"/packaging/*/PKGBUILD; do bash -c 'source "$1" >/dev/null 2>&1; printf "%s\n" "${pkgname[@]}"' _ "$pb"; done; echo calamares; echo shim-signed)"
  faltan=""
  while read -r p; do
    grep -qx "$p" <<<"$propios" && continue
    pacman -Si "$p" >/dev/null 2>&1 || pacman -Sg "$p" >/dev/null 2>&1 || faltan+=" $p"
  done < <(lista_pkgs "$AQUI/iso/paquetes.txt" "$AQUI/iso/paquetes-red.txt")
  probar "todos los paquetes de las dos listas existen${faltan:+ (faltan:$faltan)}" test -z "$faltan"
else
  salto "sin pacman: no reviso que los paquetes existan"
fi

# tipo_nvidia (vortex-live y vortex-post-instalacion): con las listas de chwd de mentira y un lspci falso.
mkdir -p "$T/chwd" "$T/shim-nv"
printf '1340 1b80 1c82\n' >"$T/chwd/nvidia-580.ids"
printf '0fc6 1180\n' >"$T/chwd/nvidia-470.ids"
printf '0020 0640\n' >"$T/chwd/nouveau.ids"
lspci_falso() { printf '#!/bin/sh\nprintf "%%b" "%s"\n' "$1" >"$T/shim-nv/lspci"; chmod +x "$T/shim-nv/lspci"; }
tipo_con() { # tipo_con SCRIPT
  VORTEX_CHWD_IDS="$T/chwd" VORTEX_LSPCI="$T/shim-nv/lspci" bash -c 'source "$1"; tipo_nvidia' _ "$1"
}
for script in "$AQUI/iso/airootfs/usr/local/bin/vortex-live" "$POST2"; do
  n="${script##*/}"
  lspci_falso '01:00.0 0300: 10de:2216 (rev a1)\n';                  probar "$n: RTX 3080 → driver abierto" test "$(tipo_con "$script")" = open
  lspci_falso '01:00.0 0300: 10de:1B80 (rev a1)\n';                  probar "$n: GTX 1080 → vieja (nouveau en el live)" test "$(tipo_con "$script")" = vieja
  lspci_falso '00:02.0 0300: 10de:1c82\n01:00.0 0302: 10de:2860\n'; probar "$n: una vieja y una nueva → driver abierto" test "$(tipo_con "$script")" = open
  lspci_falso '';                                                   probar "$n: sin NVIDIA → nada" test -z "$(tipo_con "$script")"
done
probar "construir.sh apaga nouveau y nvidia en el live (vortex-live escoge)" \
  bash -c 'grep -qx "blacklist nouveau" "$1" && grep -qx "blacklist nvidia" "$1"' _ "$AQUI/iso/construir.sh"
probar "vortex-post-instalacion borra ese archivo antes del initramfs (paso kernel)" \
  bash -c 'sed -n "/^paso_kernel()/,/^}/p" "$1" | grep -q "etc/modprobe.d/vortex-live-gpu.conf"' _ "$POST2"

# paso_gpu: sin NVIDIA para el driver abierto se quita el del USB antes de chwd; con una RTX se queda.
mkdir -p "$T/shim-gpu"
printf '#!/bin/sh\necho "pacman $*" >>"%s/gpu.log"\n' "$T" >"$T/shim-gpu/pacman"
printf '#!/bin/sh\necho "chwd $*" >>"%s/gpu.log"\n' "$T" >"$T/shim-gpu/chwd"
chmod +x "$T/shim-gpu/pacman" "$T/shim-gpu/chwd"
gpu_con() { : >"$T/gpu.log"; PATH="$T/shim-gpu:$PATH" VORTEX_RAIZ="$T/raiz-gpu" VORTEX_CHWD_IDS="$T/chwd" VORTEX_GPU=true VORTEX_LSPCI="$T/shim-nv/lspci" bash "$POST2" gpu >/dev/null 2>&1; }
lspci_falso ''; gpu_con
probar "paso gpu sin NVIDIA: quita linux-cachyos-nvidia-open y nvidia-utils y luego corre chwd" \
  bash -c 'grep -q "pacman -Rns --noconfirm linux-cachyos-nvidia-open nvidia-utils" "$1" && tail -n1 "$1" | grep -qx "chwd -a"' _ "$T/gpu.log"
lspci_falso '01:00.0 0300: 10de:2216\n'; gpu_con
probar "paso gpu con una RTX: deja el driver del USB (chwd pone los mismos)" bash -c '! grep -q -- "-Rns" "$1" && grep -qx "chwd -a" "$1"' _ "$T/gpu.log"

# Reimagined: la clave pasa del USB al disco (600) y se activa con vortex-utiles; si falla o se eligió
# «la activo cuando entre», queda la marca para vortex-sesion. La clave nunca sale en la bitácora.
mkdir -p "$T/shim-rm"
cat >"$T/shim-rm/vortex-utiles" <<EOF
#!/bin/sh
echo "\$* uid=\$PKEXEC_UID clave=\$(cat)" >"$T/utiles.log"
exit \${UTILES_SALE:-0}
EOF
chmod +x "$T/shim-rm/vortex-utiles"
reim_n=0
reim_preparar() { # reim_preparar CLAVE DESPUES: una carpeta nueva del USB y del disco cada vez
  reim_n=$((reim_n + 1))
  RM_LIVE="$T/live-rm$reim_n" RM_RAIZ="$T/raiz-rm$reim_n"
  mkdir -p "$RM_LIVE" "$RM_RAIZ/root"
  [[ -n "$1" ]] && printf '%s' "$1" >"$RM_LIVE/clave"
  [[ -n "$2" ]] && printf '1' >"$RM_LIVE/despues"
  : >"$T/utiles.log"
  VORTEX_REIMAGINED_LIVE="$RM_LIVE" bash "$POST2" reimagined-clave "$RM_RAIZ" >/dev/null 2>&1
}
reim_activar() { VORTEX_RAIZ="$RM_RAIZ" VORTEX_UTILES="$T/shim-rm/vortex-utiles" UTILES_SALE="${1:-0}" bash "$POST2" reimagined "$(id -un)" >"$T/reim.out" 2>&1; }
reim_preparar "CLAVE-de-prueba-123" ""
probar "reimagined-clave: la clave pasa al disco nuevo con permisos 600" test "$(stat -c %a "$RM_RAIZ/root/.vortex-reimagined/clave" 2>/dev/null)" = 600
probar "reimagined-clave: y se borra del USB" test ! -e "$RM_LIVE"
reim_activar 0
probar "reimagined: con clave llama a «vortex-utiles reimagined activar-raiz» con la clave y el uid" \
  grep -qx "reimagined activar-raiz uid=$(id -u) clave=CLAVE-de-prueba-123" "$T/utiles.log"
probar "reimagined: activada, sin marca y sin la carpeta de la clave" bash -c '[[ ! -e "$1/var/lib/vortex/reimagined-pendiente" && ! -e "$1/root/.vortex-reimagined" ]]' _ "$RM_RAIZ"
probar "reimagined: la clave no sale en la bitácora" bash -c '! grep -q CLAVE-de-prueba "$1"' _ "$T/reim.out"
reim_preparar "CLAVE-mala-123" ""; reim_activar 3
probar "reimagined: clave mala → marca con el código 3 (al entrar se ofrece otra vez)" grep -qx 3 "$RM_RAIZ/var/lib/vortex/reimagined-pendiente"
reim_preparar "" 1; reim_activar 0
probar "reimagined: «la activo cuando entre» → marca «despues», sin llamar a vortex-utiles" \
  bash -c 'grep -qx despues "$1/var/lib/vortex/reimagined-pendiente" && [[ ! -s "$2" ]]' _ "$RM_RAIZ" "$T/utiles.log"
reim_preparar "" ""; reim_activar 0
probar "reimagined: sin elegir nada no deja marca" test ! -e "$RM_RAIZ/var/lib/vortex/reimagined-pendiente"

# Edición: Completa o Lite.
ed_n=0
ed_preparar() { # ed_preparar CONTENIDO: lo que guardó la página (vacío = no se guardó nada)
  ed_n=$((ed_n + 1))
  ED_LIVE="$T/live-ed$ed_n" ED_RAIZ="$T/raiz-ed$ed_n"
  mkdir -p "$ED_LIVE" "$ED_RAIZ/etc"
  [[ -n "$1" ]] && printf '%s' "$1" >"$ED_LIVE/edicion"
  VORTEX_EDICION_LIVE="$ED_LIVE" bash "$POST2" edicion "$ED_RAIZ" >/dev/null 2>&1
}
ed_preparar "lite"
probar "edicion: Lite deja /etc/vortex/lite en el disco nuevo" test -f "$ED_RAIZ/etc/vortex/lite"
probar "edicion: y borra lo elegido del USB" test ! -e "$ED_LIVE"
ed_preparar "completa"
probar "edicion: Completa no deja la marca" test ! -e "$ED_RAIZ/etc/vortex/lite"
ed_preparar ""
probar "edicion: sin nada guardado es la Completa" test ! -e "$ED_RAIZ/etc/vortex/lite"
mkdir -p "$T/shim-ed"
printf '#!/bin/bash\necho "$*" >>"%s"\nexit ${PACMAN_SALE:-0}\n' "$T/pacman-ed.log" >"$T/shim-ed/pacman"
chmod +x "$T/shim-ed/pacman"
: >"$T/pacman-ed.log"
PATH="$T/shim-ed:$PATH" VORTEX_LITE_MARCA="$T/no-hay-lite" bash "$POST2" edicion-paquetes >/dev/null 2>&1
probar "edicion-paquetes: la Completa instala vortex-studio" grep -q -- '-S --needed .*vortex-studio' "$T/pacman-ed.log"
: >"$T/pacman-ed.log"; : >"$T/marca-lite"
PATH="$T/shim-ed:$PATH" VORTEX_LITE_MARCA="$T/marca-lite" bash "$POST2" edicion-paquetes >/dev/null 2>&1
probar "edicion-paquetes: la Lite no toca pacman" test ! -s "$T/pacman-ed.log"
probar "edicion-paquetes: si Studio no se instala, no detiene la instalación" \
  env PATH="$T/shim-ed:$PATH" PACMAN_SALE=1 VORTEX_PAUSA=0 VORTEX_LITE_MARCA="$T/no-hay-lite" bash "$POST2" edicion-paquetes

# La página del instalador: se dibuja sin ventanas y guarda lo elegido (PUT de XMLHttpRequest).
if command -v qml6 >/dev/null; then
  mkdir -p "$T/qml/datos"
  cp "$AQUI/iso/airootfs/etc/calamares/branding/vortex/vortex-reimagined.qml" "$AQUI/iso/airootfs/etc/calamares/branding/vortex/reimagined-comprar.svg" "$T/qml/"
  cat >"$T/qml/probar.qml" <<'EOF'
import QtQuick
import QtQuick.Window
Window {
    width: 860; height: 580; visible: true
    Loader {
        id: l
        anchors.fill: parent
        source: Qt.resolvedUrl("vortex-reimagined.qml")
        onLoaded: { item.carpeta = Qt.resolvedUrl("datos"); item.textoClave = "  CLAVE-qml-123 \n"; item.activarDespues = true; t.start() }
    }
    Timer { id: t; interval: 1200; onTriggered: l.item.grabToImage(function (r) { r.saveToFile("pagina.png"); Qt.quit() }) }
}
EOF
  (cd "$T/qml" && env -u WAYLAND_DISPLAY LC_ALL=C.UTF-8 QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 QML_XHR_ALLOW_FILE_WRITE=1 timeout 30 qml6 probar.qml >"$T/qml.out" 2>&1)
  probar "página Reimagined: se dibuja sin errores de QML" bash -c '[[ -s "$1/pagina.png" ]] && ! grep -qi "error\|invalid\|is not" "$2"' _ "$T/qml" "$T/qml.out"
  probar "página Reimagined: guarda la clave sin espacios" test "$(cat "$T/qml/datos/clave" 2>/dev/null)" = CLAVE-qml-123
  probar "página Reimagined: guarda «la activo cuando entre»" test "$(cat "$T/qml/datos/despues" 2>/dev/null)" = 1
else
  salto "sin qml6: no dibujo la página de Reimagined"
fi
if command -v qml6 >/dev/null; then
  mkdir -p "$T/qml-ed/datos"
  cp "$AQUI/iso/airootfs/etc/calamares/branding/vortex/vortex-edicion.qml" "$T/qml-ed/"
  sed 's/vortex-reimagined.qml/vortex-edicion.qml/; s/item.textoClave = "  CLAVE-qml-123 \\n"; item.activarDespues = true;/item.edicion = "lite";/' \
    "$T/qml/probar.qml" >"$T/qml-ed/probar.qml"
  (cd "$T/qml-ed" && env -u WAYLAND_DISPLAY LC_ALL=C.UTF-8 QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 QML_XHR_ALLOW_FILE_WRITE=1 timeout 30 qml6 probar.qml >"$T/qml-ed.out" 2>&1)
  probar "página Edición: se dibuja sin errores de QML" bash -c '[[ -s "$1/pagina.png" ]] && ! grep -qi "error\\|invalid\\|is not" "$2"' _ "$T/qml-ed" "$T/qml-ed.out"
  probar "página Edición: guarda «lite»" test "$(cat "$T/qml-ed/datos/edicion" 2>/dev/null)" = lite
  if [[ -n "${VORTEX_PRUEBA_PNG:-}" ]]; then cp "$T/qml-ed/pagina.png" "$VORTEX_PRUEBA_PNG"; fi
else
  salto "sin qml6: no dibujo la página de Edición"
fi
# Tu disco: con un Calamares de mentira que contesta lo elegido, cada opción tiene que decir lo suyo.
if command -v qml6 >/dev/null; then
  mkdir -p "$T/qml-disco/io/calamares/core"
  cp "$AQUI/iso/airootfs/etc/calamares/branding/vortex/vortex-disco.qml" "$T/qml-disco/"
  printf 'module io.calamares.core\nsingleton Global 1.0 Global.qml\n' >"$T/qml-disco/io/calamares/core/qmldir"
  cat >"$T/qml-disco/io/calamares/core/Global.qml" <<'EOF'
pragma Singleton
import QtQuick
QtObject {
    property string elegido: ""
    function value(clave) { return clave === "partitionChoices" && elegido !== "" ? { install: elegido, swap: "none" } : undefined }
}
EOF
  cat >"$T/qml-disco/probar.qml" <<'EOF'
import QtQuick
import QtQuick.Window
import io.calamares.core 1.0
Window {
    id: v
    width: 860; height: 580; visible: true
    property var faltan: ["erase", "alongside", "chica", "replace", "manual", ""]
    function buscar(o) { if (o.objectName === "titulo") return o; for (const h of o.children) { const r = buscar(h); if (r) return r } return null }
    function sigue() {
        if (!faltan.length) return Qt.quit();
        const e = faltan.shift();
        l.item.efiMb = e === "chica" ? 100 : 500;
        Global.elegido = e === "chica" ? "alongside" : e; l.item.onActivate();
        console.log("DISCO [" + e + "] " + buscar(l.item).text);
        Qt.callLater(() => l.item.grabToImage(r => { r.saveToFile("disco-" + (e || "nada") + ".png"); v.sigue() }));
    }
    Loader { id: l; anchors.fill: parent; source: Qt.resolvedUrl("vortex-disco.qml"); onLoaded: t.start() }
    Timer { id: t; interval: 600; onTriggered: v.sigue() }
}
EOF
  (cd "$T/qml-disco" && env -u WAYLAND_DISPLAY LC_ALL=C.UTF-8 QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 QML_IMPORT_PATH="$PWD:${QML_IMPORT_PATH:-}" timeout 30 qml6 probar.qml >"$T/qml-disco.out" 2>&1)
  dice() { grep -qF "DISCO [$1] $2" "$T/qml-disco.out"; }
  probar "página Tu disco: se dibuja sin errores de QML" bash -c '[[ -s "$1/disco-nada.png" ]] && ! grep -qi "error\\|invalid\\|is not" "$2"' _ "$T/qml-disco" "$T/qml-disco.out"
  probar "página Tu disco: borrar disco dice que se borra TODO" dice erase "Se va a borrar TODO ese disco"
  probar "página Tu disco: instalar junto dice que lo tuyo se queda" dice alongside "Lo que ya tienes se queda"
  probar "página Tu disco: junto a Windows con su EFI de 100 MB avisa antes de tocar nada" dice chica "Así no va a caber: elige «Particionado manual»"
  probar "página Tu disco: reemplazar dice qué partición se borra" dice replace "Se borra solo la partición que elegiste"
  probar "página Tu disco: a mano no promete nada de más" dice manual "Se hará justo lo que marcaste"
  probar "página Tu disco: si no sabe qué se eligió, no lo adivina" dice "" "Revisa bien qué se va a borrar"
  if [[ -n "${VORTEX_PRUEBA_DISCO:-}" ]]; then cp "$T/qml-disco"/disco-*.png "$VORTEX_PRUEBA_DISCO/"; fi
else
  salto "sin qml6: no dibujo la página Tu disco"
fi

# ---------------------------------------------------------------------------------------------
echo "== vortex claude instalar"
mkdir -p "$T/shim" "$T/claude"
# Instalador de mentira: deja un «claude» de mentira en ~/.local/bin y cuenta cuántas veces corrió.
cat >"$T/claude/install.sh" <<'EOF'
mkdir -p "$HOME/.local/bin"
cat >"$HOME/.local/bin/claude" <<'FIN'
#!/usr/bin/env bash
echo "$*" >>"$HOME/claude-args.log"
case "$1 $2" in
  "mcp get") [[ -f "$HOME/mcp-vortex" ]] ;;
  "mcp add") touch "$HOME/mcp-vortex" ;;
esac
FIN
chmod +x "$HOME/.local/bin/claude"
echo x >>"$HOME/instalaciones"
EOF
cat >"$T/shim/notify-send" <<'EOF'
#!/usr/bin/env bash
echo "$*" >>"$HOME/notificaciones.log"
echo "${DBUS_SESSION_BUS_ADDRESS:-}" >>"$HOME/notificaciones-bus.log"
EOF
chmod +x "$T/shim/notify-send"
URL_BUENA="file://$T/claude/install.sh"
VORTEX="$AQUI/bin/vortex"
RAPIDO=(VORTEX_CLAUDE_ESPERA=0 VORTEX_CLAUDE_INTENTOS_RED=2 VORTEX_CLAUDE_PAUSA_RED=0)

H="$T/c1"; mkdir -p "$H"
en_casa "$H" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude instalar >"$T/c1.out" 2>&1
probar "instalar: termina bien" test $? -eq 0
probar "instalar: deja claude en ~/.local/bin" test -x "$H/.local/bin/claude"
probar "instalar: registra el MCP «vortex» (alcance user)" contiene "$H/claude-args.log" "mcp add --scope user vortex -- /usr/local/bin/vortex-mcp"
probar "instalar: voz en tap y español" jq -e '.voice == {"enabled": true, "mode": "tap"} and .language == "spanish"' "$H/.claude/settings.json" >/dev/null
probar "instalar: deja la marca claude-listo" test -f "$H/.local/state/vortex/claude-listo"
en_casa "$H" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude instalar >"$T/c1b.out" 2>&1
probar "repetir: no vuelve a correr el instalador" lineas "$H/instalaciones" x 1
probar "repetir: no vuelve a registrar el MCP" lineas "$H/claude-args.log" "mcp add" 1
probar "repetir: lo dice" contiene "$T/c1b.out" "ya está instalado"

H="$T/c2"; mkdir -p "$H/.claude"
echo '{"language":"french","otro":1}' >"$H/.claude/settings.json"
en_casa "$H" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude instalar >"$T/c2.out" 2>&1
probar "ajustes de Claude: respeta el idioma que ya había" jq -e '.language == "french" and .otro == 1 and .voice.mode == "tap"' "$H/.claude/settings.json" >/dev/null
H="$T/c2b"; mkdir -p "$H/.claude"
echo '{roto' >"$H/.claude/settings.json"
en_casa "$H" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude instalar >"$T/c2b.out" 2>&1
probar "ajustes de Claude: JSON roto no se pisa y solo avisa" contiene "$H/.claude/settings.json" "{roto"
probar "ajustes de Claude: JSON roto no impide la marca" test -f "$H/.local/state/vortex/claude-listo"

H="$T/c3"; mkdir -p "$H"
en_casa "$H" VORTEX_CLAUDE_INSTALADOR="file://$T/no-existe.sh" -- "$VORTEX" claude instalar >"$T/c3.out" 2>&1
probar "sin red: sale con error" test $? -ne 0
probar "sin red: no deja la marca ni claude" test ! -e "$H/.local/state/vortex/claude-listo" -a ! -e "$H/.local/bin/claude"

H="$T/c4"; mkdir -p "$H"
en_casa "$H" "${RAPIDO[@]}" VORTEX_CLAUDE_INSTALADOR="file://$T/no-existe.sh" -- "$VORTEX" claude instalar --al-entrar >"$T/c4.out" 2>&1
probar "--al-entrar sin red: sale bien, avisa y no deja marca" test $? -eq 0 -a ! -e "$H/.local/state/vortex/claude-listo" -a ! -e "$H/.local/bin/claude"
probar "--al-entrar sin red: dice que reintenta en el próximo inicio" contiene "$T/c4.out" "próximo inicio"

# El bus de usuario de systemd (lo que ve la sesión): un socket en $XDG_RUNTIME_DIR/bus. Se crea el
# archivo-socket y basta; nadie le habla.
mkdir -p "$T/rt" "$T/sin-bus"
python3 -I -c 'import socket, sys; socket.socket(socket.AF_UNIX).bind(sys.argv[1])' "$T/rt/bus" 2>/dev/null

H="$T/c5"; mkdir -p "$H"
en_casa "$H" "${RAPIDO[@]}" XDG_RUNTIME_DIR="$T/rt" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude instalar --al-entrar >"$T/c5.out" 2>&1
probar "--al-entrar con red: instala y deja la marca" test $? -eq 0 -a -x "$H/.local/bin/claude" -a -f "$H/.local/state/vortex/claude-listo"
probar "--al-entrar con red: avisa con una notificación" contiene "$H/notificaciones.log" "Claude está listo"
if [[ -S "$T/rt/bus" ]]; then
  # vortex-sesion lo lanza antes de Hyprland: sin DBUS_SESSION_BUS_ADDRESS en el entorno.
  probar "la notificación encuentra el bus de la sesión aunque el entorno no lo traiga" contiene "$H/notificaciones-bus.log" "unix:path=$T/rt/bus"
  H="$T/c5b"; mkdir -p "$H"
  en_casa "$H" "${RAPIDO[@]}" XDG_RUNTIME_DIR="$T/rt" DBUS_SESSION_BUS_ADDRESS=unix:path=/otro/bus VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- \
    "$VORTEX" claude instalar --al-entrar >"$T/c5b.out" 2>&1
  probar "si el entorno ya trae el bus, no lo cambia" contiene "$H/notificaciones-bus.log" "unix:path=/otro/bus"
else
  salto "no se pudo crear un socket de prueba: se salta la prueba del bus de la notificación"
fi
H="$T/c5c"; mkdir -p "$H"
en_casa "$H" "${RAPIDO[@]}" XDG_RUNTIME_DIR="$T/sin-bus" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude instalar --al-entrar >"$T/c5c.out" 2>&1
probar "sin bus de sesión: avisa igual y no inventa uno" test "$(head -n1 "$H/notificaciones-bus.log" 2>/dev/null || echo x)" = "" -a -s "$H/notificaciones.log"

H="$T/c6"; mkdir -p "$H/.local/state/vortex"
( exec 9>"$H/.local/state/vortex/claude.lock"; flock 9; sleep 4 ) &
sleep 0.5
inicio=$SECONDS
en_casa "$H" "${RAPIDO[@]}" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude instalar --al-entrar >"$T/c6.out" 2>&1
probar "candado: con otra instalación en curso, --al-entrar no hace nada" test $? -eq 0 -a $((SECONDS - inicio)) -lt 3 -a ! -e "$H/.local/bin/claude" -a ! -e "$H/.local/state/vortex/claude-listo"
wait

H="$T/c8"; mkdir -p "$H/.local/state/vortex"
( exec 9>"$H/.local/state/vortex/claude.lock"; flock 9; sleep 2 ) &
sleep 0.5
en_casa "$H" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude instalar >"$T/c8.out" 2>&1
probar "a mano con otra instalación en curso: avisa, espera y termina" test $? -eq 0 -a -f "$H/.local/state/vortex/claude-listo"
probar "a mano con otra instalación en curso: lo dice" contiene "$T/c8.out" "Ya hay otra instalación de Claude en curso"
wait

H="$T/c7"; mkdir -p "$H"
en_casa "$H" VORTEX_DRY_RUN=1 VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude instalar >"$T/c7.out" 2>&1
probar "modo prueba: no instala nada ni deja marca" test $? -eq 0 -a ! -e "$H/.local/bin/claude" -a ! -e "$H/.local/state/vortex/claude-listo"
probar "vortex ayuda: lista «claude instalar»" contiene <(en_casa "$T/c7" -- "$VORTEX" ayuda) "claude instalar"

# ---------------------------------------------------------------------------------------------
echo "== vortex claude (Super+A) sin Claude instalado"
# Terminales de mentira: corren de verdad lo que Vortex les pide (bash -lc ...), con la entrada vacía.
cat >"$T/shim/kitty" <<'EOF'
#!/usr/bin/env bash
echo "kitty $*" >>"$HOME/terminal.log"
shift 4   # --title TÍTULO --directory CARPETA
exec "$@"
EOF
cat >"$T/shim/terminal-falsa" <<'EOF'
#!/usr/bin/env bash
echo "terminal-falsa $*" >>"$HOME/terminal.log"
shift     # -e
exec "$@"
EOF
chmod +x "$T/shim/kitty" "$T/shim/terminal-falsa"

# Claude viene apagado: sin elegirlo al instalar ni activarlo, Super+A solo avisa y no instala nada.
: >"$T/marca-claude"
H="$T/a0"; mkdir -p "$H"
en_casa "$H" TERMINAL=kitty VORTEX_MARCA_CLAUDE="$T/no-hay-marca" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude </dev/null >"$T/a0.out" 2>&1
probar "apagado: Super+A dice cómo activarlo" contiene "$T/a0.out" "Claude está apagado"
probar "apagado: no instala nada ni abre terminal" test ! -e "$H/instalaciones" -a ! -e "$H/terminal.log"
probar "apagado: «vortex claude activado» dice no" test "$(en_casa "$H" VORTEX_MARCA_CLAUDE="$T/no-hay-marca" -- "$VORTEX" claude activado)" = no
en_casa "$H" VORTEX_MARCA_CLAUDE="$T/no-hay-marca" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude activar </dev/null >"$T/a0b.out" 2>&1
probar "activar: lo instala y queda activado" test -x "$H/.local/bin/claude" -a "$(en_casa "$H" VORTEX_MARCA_CLAUDE="$T/no-hay-marca" -- "$VORTEX" claude activado)" = si
en_casa "$H" VORTEX_MARCA_CLAUDE="$T/no-hay-marca" -- "$VORTEX" claude desactivar </dev/null >"$T/a0c.out" 2>&1
probar "desactivar: queda apagado" test "$(en_casa "$H" VORTEX_MARCA_CLAUDE="$T/no-hay-marca" -- "$VORTEX" claude activado)" = no
probar "desactivar: le quita el servidor MCP «vortex»" contiene "$H/claude-args.log" "mcp remove --scope user vortex"

# Elegido al instalar (la ISO lo instala ~30 s después de entrar): la terminal lo instala y luego lo abre.
H="$T/a1"; mkdir -p "$H"
en_casa "$H" TERMINAL=kitty VORTEX_MARCA_CLAUDE="$T/marca-claude" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude </dev/null >"$T/a1.out" 2>&1
probar "sin Claude: la terminal lo instala (y deja la marca)" test -x "$H/.local/bin/claude" -a -f "$H/.local/state/vortex/claude-listo"
probar "sin Claude: la instalación corre una sola vez" lineas "$H/instalaciones" x 1
probar "sin Claude: después de instalar lo abre" lineas "$H/claude-args.log" '^$' 1
probar "sin Claude: le dice a la persona que se está instalando" contiene "$T/a1.out" "Claude todavía no está instalado"
probar "sin Claude: no queda en «orden no encontrada»" bash -c "! grep -qiE 'no encontrada|not found' '$T/a1.out'"
probar "sin Claude: abre kitty con el título de siempre" contiene "$H/terminal.log" "kitty --title Claude · Vortex --directory $H bash -lc"
# Con otra terminal ($TERMINAL) pasa lo mismo.
H="$T/a2"; mkdir -p "$H"
en_casa "$H" TERMINAL=terminal-falsa VORTEX_MARCA_CLAUDE="$T/marca-claude" VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude </dev/null >"$T/a2.out" 2>&1
probar "sin Claude, otra terminal: lo instala y lo abre" test -x "$H/.local/bin/claude" -a "$(grep -c '^$' "$H/claude-args.log" 2>/dev/null || true)" = 1
probar "sin Claude, otra terminal: se abrió con -e" contiene "$H/terminal.log" "terminal-falsa -e bash -lc"
# Sin red: lo dice en la terminal en vez de quedarse mudo, y no abre nada que no existe.
H="$T/a3"; mkdir -p "$H"
en_casa "$H" TERMINAL=kitty VORTEX_MARCA_CLAUDE="$T/marca-claude" VORTEX_CLAUDE_INSTALADOR="file://$T/no-existe.sh" -- "$VORTEX" claude </dev/null >"$T/a3.out" 2>&1
probar "sin Claude y sin red: avisa que no pudo instalarlo" contiene "$T/a3.out" "No pude instalar Claude Code"
probar "sin Claude y sin red: no deja marca ni claude" test ! -e "$H/.local/state/vortex/claude-listo" -a ! -e "$H/.local/bin/claude"
probar "sin Claude y sin red: no queda en «orden no encontrada»" bash -c "! grep -qiE 'no encontrada|not found' '$T/a3.out'"
# Con Claude ya instalado: abre directo, sin instalar nada.
H="$T/a4"; mkdir -p "$H/.local/bin"
printf '#!/usr/bin/env bash\necho abrio >>"$HOME/claude-abrio"\n' >"$H/.local/bin/claude"; chmod +x "$H/.local/bin/claude"
en_casa "$H" TERMINAL=kitty VORTEX_CLAUDE_INSTALADOR="$URL_BUENA" -- "$VORTEX" claude </dev/null >"$T/a4.out" 2>&1
probar "con Claude instalado: lo abre" test -f "$H/claude-abrio"
probar "con Claude instalado: no instala nada" test ! -e "$H/instalaciones" -a ! -e "$H/.local/state/vortex/claude-listo"
probar "con Claude instalado: no avisa de ninguna instalación" bash -c "! grep -q 'todavía no está instalado' '$T/a4.out'"

# ---------------------------------------------------------------------------------------------
echo "== vortex-sesion: la primera vez pone Vortexine's en la última versión"
# kitty, vortex y start-hyprland falsos; el socket de Hyprland y la marca en carpetas temporales.
AE="$T/al-entrar"
mkdir -p "$AE/bin" "$AE/run/hypr/x" "$AE/casa/.config/vortex" "$AE/marca"
: >"$AE/run/hypr/x/.socket.sock"
: >"$AE/run/wayland-1"
echo 5.1 >"$AE/casa/.config/vortex/version"   # ya configurado: no corre configurar-usuario
: >"$AE/marca/actualizar-al-entrar"
printf '#!/bin/bash\nexit 0\n' >"$AE/bin/start-hyprland"
printf '#!/bin/bash\necho "$WAYLAND_DISPLAY $*" >>"%s/kitty.log"\nwhile [[ $# -gt 0 && "$1" != -e ]]; do shift; done\nshift\nexec "$@"\n' "$AE" >"$AE/bin/kitty"
printf '#!/bin/bash\necho "$*" >>"%s/vortex.log"\nexit ${VORTEX_FALSO_SALE:-0}\n' "$AE" >"$AE/bin/vortex"
chmod +x "$AE/bin/"*
ae_sesion() { # ae_sesion SALIDA_DE_VORTEX: corre vortex-sesion y espera a su segundo plano
  : >"$AE/vortex.log"; : >"$AE/kitty.log"
  env -u XDG_STATE_HOME -u XDG_CONFIG_HOME -u WAYLAND_DISPLAY HOME="$AE/casa" XDG_RUNTIME_DIR="$AE/run" \
    PATH="$AE/bin:/usr/bin:/bin" VORTEX_ACTUALIZAR_MARCA="$AE/marca/actualizar-al-entrar" VORTEX_SESION_ESPERA=0 \
    VORTEX_FALSO_SALE="$1" bash "$AQUI/bin/vortex-sesion" </dev/null >/dev/null 2>&1
  for _ in $(seq 50); do
    [[ -s "$AE/vortex.log" ]] && break
    sleep 0.1
  done
  sleep 0.3
}
ae_sesion 1
probar "al entrar: abre kitty en la pantalla de Hyprland con «vortex actualizar»" \
  bash -c 'grep -q "^wayland-1 --title Actualizar" "$1/kitty.log" && grep -qx actualizar "$1/vortex.log"' _ "$AE"
probar "al entrar: si falla, no se da por hecho (se repite en el próximo inicio)" test ! -e "$AE/casa/.local/state/vortex/actualizado-al-entrar"
ae_sesion 0
probar "al entrar: si termina bien, queda hecho" test -e "$AE/casa/.local/state/vortex/actualizado-al-entrar"
ae_sesion 0
probar "al entrar: ya hecho, no lo vuelve a abrir" test ! -s "$AE/vortex.log"
rm -f "$AE/casa/.local/state/vortex/actualizado-al-entrar"; : >"$AE/marca/reimagined"
export VORTEX_REIMAGINED_MARCA="$AE/marca/reimagined"
ae_sesion 0
probar "al entrar: Reimagined se ofrece después de actualizar" \
  test "$(paste -sd, "$AE/vortex.log")" = "actualizar,reimagined abrir"
rm -f "$AE/casa/.local/state/vortex/reimagined-ofrecido"
ae_sesion 0
probar "al entrar: sin nada que actualizar, Reimagined se ofrece igual" test "$(cat "$AE/vortex.log")" = "reimagined abrir"
ae_sesion 0
probar "al entrar: Reimagined se ofrece una sola vez" test ! -s "$AE/vortex.log"
unset VORTEX_REIMAGINED_MARCA
rm -f "$AE/marca/actualizar-al-entrar" "$AE/casa/.local/state/vortex/actualizado-al-entrar"
ae_sesion 0
probar "al entrar: sin la marca de la ISO no hace nada" test ! -s "$AE/vortex.log"
probar "vortex-post-instalacion final deja la marca para vortex-sesion" \
  grep -q 'install -Dm644 /dev/null /var/lib/vortex/actualizar-al-entrar' "$POST2"
# Una ISO de prueba (código sin publicar) no se «actualiza» a lo de internet, que es más viejo. Se corre el pedazo
# de construir.sh con un «main público» de mentira.
SP="$T/sin-publicar"; mkdir -p "$SP"
sed -n '/^# Una ISO de prueba con código que todavía no está publicado/,/^version=/p' "$AQUI/iso/construir.sh" | sed '$d' >"$SP/pedazo.sh"
g_sp() { git -C "$SP/arbol" -c user.name=x -c user.email=x@x -c commit.gpgsign=false "$@"; }
git init -q -b main "$SP/arbol"; g_sp commit -q --allow-empty -m publicado
git clone -q --bare "$SP/arbol" "$SP/publico.git"
marca_sp() { # marca_sp URL: ¿construir.sh deja la marca?
  rm -rf "$SP/raiz"; mkdir -p "$SP/raiz"
  RAIZ="$SP/arbol" raiz="$SP/raiz" URL_PUBLICO="$1" bash -euo pipefail -c \
    'git_raiz() { git -C "$RAIZ" "$@"; }; source "$1"' _ "$SP/pedazo.sh" 2>/dev/null || return 2
  [[ -e "$SP/raiz/etc/vortex/sin-publicar" ]]
}
probar "ISO desde lo publicado: sin marca, se actualiza al entrar" bash -c '[[ $1 == 1 ]]' _ "$(marca_sp "$SP/publico.git"; echo $?)"
g_sp commit -q --allow-empty -m nuevo
probar "ISO adelante de lo publicado: queda la marca" marca_sp "$SP/publico.git"
probar "ISO sin red: sin marca y sin fallar" bash -c '[[ $1 == 1 ]]' _ "$(marca_sp "$SP/no-existe.git"; echo $?)"
probar "vortex-post-instalacion respeta la marca de una ISO sin publicar" \
  grep -q 'if \[\[ -e /etc/vortex/sin-publicar \]\]' "$POST2"

# ---------------------------------------------------------------------------------------------
echo "== vortex-sesion lanza Claude en segundo plano"
# /etc se simula con un overlay en un user namespace: la marca /etc/vortex/claude solo existe ahí.
cat >"$T/shim-sesion-vortex" <<'EOF'
#!/usr/bin/env bash
echo "vortex $*" >>"$HOME/llamadas.log"
if [[ "$1 $2" == "claude instalar" ]]; then sleep 1; echo "vortex-fin" >>"$HOME/llamadas.log"; fi
EOF
cat >"$T/shim-sesion-hypr" <<'EOF'
#!/usr/bin/env bash
echo "start-hyprland" >>"$HOME/llamadas.log"
EOF
mkdir -p "$T/sesion/bin" "$T/ov/up" "$T/ov/wk"
cp "$T/shim-sesion-vortex" "$T/sesion/bin/vortex"; cp "$T/shim-sesion-hypr" "$T/sesion/bin/start-hyprland"
chmod +x "$T/sesion/bin/"*
# Dentro del namespace: caso 1 con marca, caso 2 con marca y claude-listo, caso 3 sin marca.
cat >"$T/sesion/dentro.sh" <<EOF
set -u
mount -t overlay overlay -o lowerdir=/etc,upperdir=$T/ov/up,workdir=$T/ov/wk /etc || exit 3
correr() { # correr HOME
  mkdir -p "\$1/.config/vortex"; touch "\$1/.config/vortex/version"   # sin «configurar-usuario»
  env -u XDG_STATE_HOME -u XDG_CONFIG_HOME HOME="\$1" PATH="$T/sesion/bin:/usr/bin:/bin" bash "$AQUI/bin/vortex-sesion"
  sleep 1.6
}
mkdir -p /etc/vortex && touch /etc/vortex/claude
mkdir -p $T/s1; correr $T/s1
mkdir -p $T/s2/.local/state/vortex; touch $T/s2/.local/state/vortex/claude-listo; correr $T/s2
rm -f /etc/vortex/claude
mkdir -p $T/s3; correr $T/s3
EOF
if unshare -rm bash "$T/sesion/dentro.sh" >"$T/sesion.out" 2>&1; then
  probar "con la marca y sin claude-listo: corre «vortex claude instalar --al-entrar»" contiene "$T/s1/llamadas.log" "vortex claude instalar --al-entrar"
  probar "no retrasa el escritorio: start-hyprland entra antes de que termine la instalación" \
    bash -c "grep -n . '$T/s1/llamadas.log' | grep -E 'start-hyprland|vortex-fin' | head -n1 | grep -q start-hyprland"
  probar "su registro queda en ~/.local/state/vortex/claude.log" test -e "$T/s1/.local/state/vortex/claude.log"
  probar "con claude-listo: no vuelve a intentarlo" bash -c "! grep -q 'claude instalar' '$T/s2/llamadas.log'"
  probar "con claude-listo: igual entra al escritorio" contiene "$T/s2/llamadas.log" "start-hyprland"
  probar "sin la marca /etc/vortex/claude: no instala Claude" bash -c "! grep -q 'claude instalar' '$T/s3/llamadas.log'"
  probar "sin la marca: igual entra al escritorio" contiene "$T/s3/llamadas.log" "start-hyprland"
else
  salto "no hay user namespaces con overlay: se salta vortex-sesion ($(head -n1 "$T/sesion.out"))"
fi
[[ -e /etc/vortex/claude ]] && mal "¡/etc/vortex/claude real existe en este equipo!" || bien "el /etc real quedó intacto"

# ---------------------------------------------------------------------------------------------
echo "== iso/paquetes.sh no recompila lo que ya está en el repo"
# paquetes.sh define su propio AQUI (la carpeta iso/): se restaura el de esta prueba.
AQUI_REPO="$AQUI"
# shellcheck source=iso/paquetes.sh
source "$AQUI/iso/paquetes.sh"
AQUI="$AQUI_REPO"
P="$T/p"; mkdir -p "$P/repo" "$P/aur"
nuevo_pkgbuild() { # nuevo_pkgbuild DIR PKGREL [DEPENDS] [pkgver()]
  mkdir -p "$1"
  {
    printf 'pkgname=falso\npkgver=1.0\npkgrel=%s\narch=(any)\ndepends=(%s)\n' "$2" "${3:-bash}"
    printf 'package() { install -Dm644 /dev/null "$pkgdir/usr/share/falso/%s"; }\n' "$2"
    [[ -z "${4:-}" ]] || printf 'pkgver() { echo 1.0; }\n'
  } >"$1/PKGBUILD"
}
armar() { # armar DIR [opciones de makepkg]
  local d="$1"; shift
  (cd "$d" && PKGDEST="$P/repo" BUILDDIR="$P/build" PACKAGER="$PACKAGER_GENERICO" makepkg -f --nodeps "$@" >/dev/null 2>&1)
}
nuevo_pkgbuild "$P/f1" 1; armar "$P/f1"
probar "mismo PKGBUILD y el repo ya lo tiene: no se recompila" ya_en_repo "$P/f1" "$P/repo"
probar "VORTEX_PAQUETES_FORZAR=1 obliga a recompilar" bash -c "VORTEX_PAQUETES_FORZAR=1; source '$AQUI/iso/paquetes.sh'; ! ya_en_repo '$P/f1' '$P/repo'"
nuevo_pkgbuild "$P/f2" 2
probar "el AUR trae otro pkgrel: sí se compila" bash -c "source '$AQUI/iso/paquetes.sh'; ! ya_en_repo '$P/f2' '$P/repo'"
nuevo_pkgbuild "$P/f3" 1 bash pkgver
probar "con pkgver() (paquetes -git) siempre se compila" bash -c "source '$AQUI/iso/paquetes.sh'; ! ya_en_repo '$P/f3' '$P/repo'"
mkdir -p "$P/repo-vacio"
probar "repo sin el archivo: se compila" bash -c "source '$AQUI/iso/paquetes.sh'; ! ya_en_repo '$P/f1' '$P/repo-vacio'"
# Un paquete que no salió de la config genérica (de antes, o compilado a mano con el makepkg.conf del
# constructor: en CachyOS, -march=native) no se reutiliza aunque la versión sea la misma.
rm -rf "$P/repo5"; mkdir -p "$P/repo5"
(cd "$P/f1" && PKGDEST="$P/repo5" BUILDDIR="$P/build" PACKAGER="Unknown Packager" makepkg -f --nodeps >/dev/null 2>&1)
probar "(el paquete de la misma versión compilado con otro packager está en el repo)" test -f "$P/repo5/falso-1.0-1-any.pkg.tar.zst"
probar "misma versión pero no compilado con la config genérica (packager ajeno): se compila" \
  bash -c "source '$AQUI/iso/paquetes.sh'; ! ya_en_repo '$P/f1' '$P/repo5'"
# Compilado contra una biblioteca que el sistema ya cambió (soname distinto): no se reutiliza.
rm -rf "$P/repo2"; mkdir -p "$P/repo2"
nuevo_pkgbuild "$P/f4" 1 "bash libvortex-que-no-existe.so=9-64"
(cd "$P/f4" && PKGDEST="$P/repo2" BUILDDIR="$P/build" PACKAGER="$PACKAGER_GENERICO" makepkg -f --nodeps >/dev/null 2>&1)
probar "sus dependencias ya no se cumplen (soname cambiado): se compila" bash -c "source '$AQUI/iso/paquetes.sh'; ! ya_en_repo '$P/f4' '$P/repo2'"

# El caso real: un makepkg normal NO escribe sonames en el .PKGINFO (solo lo que el PKGBUILD declare,
# p. ej. boost-libs sin versión), así que pacman -T no se entera de que el soname cambió. Se prueba con
# binarios de verdad: un programa que pide libvortex-prueba.so.9, con la biblioteca dentro del paquete
# (se reutiliza) o sin ella en el sistema (como un Calamares contra un boost de otro soname: se compila).
if command -v cc >/dev/null && command -v readelf >/dev/null; then
  C="$P/c"; mkdir -p "$C"
  echo 'int vortex_prueba(void) { return 7; }' >"$C/lib.c"
  echo 'int vortex_prueba(void); int main(void) { return vortex_prueba() == 7 ? 0 : 1; }' >"$C/prog.c"
  cc -shared -fPIC -Wl,-soname,libvortex-prueba.so.9 -o "$C/libvortex-prueba.so.9" "$C/lib.c" \
    && cc -o "$C/prog" "$C/prog.c" "$C/libvortex-prueba.so.9" 2>/dev/null
  # Sin la nota de CPU: en un equipo con el glibc v3 de CachyOS saldrían marcados x86-64-v3 y
  # ya_en_repo los recompilaría por eso (eso se prueba aparte, abajo).
  objcopy --remove-section=.note.gnu.property "$C/prog" 2>/dev/null
  objcopy --remove-section=.note.gnu.property "$C/libvortex-prueba.so.9" 2>/dev/null
  probar "(el programa de prueba pide libvortex-prueba.so.9)" bash -c "readelf -d '$C/prog' | grep -q 'NEEDED.*libvortex-prueba.so.9'"
  elf_pkgbuild() { # elf_pkgbuild DIR [con-biblioteca]: depende de «bash», como un PKGBUILD cualquiera
    mkdir -p "$1"; cp "$C/prog" "$1/"
    {
      printf 'pkgname=falso\npkgver=1.0\npkgrel=1\narch=(any)\ndepends=(bash)\noptions=(!strip !debug)\n'
      printf 'package() {\n  install -Dm755 "$startdir/prog" "$pkgdir/usr/bin/falso-prog"\n'
      if [[ "${2:-}" == con-biblioteca ]]; then
        cp "$C/libvortex-prueba.so.9" "$1/"
        printf '  install -Dm755 "$startdir/libvortex-prueba.so.9" "$pkgdir/usr/lib/libvortex-prueba.so.9"\n'
      fi
      printf '}\n'
    } >"$1/PKGBUILD"
  }
  rm -rf "$P/repo3" "$P/repo4"; mkdir -p "$P/repo3" "$P/repo4"
  elf_pkgbuild "$P/e1" con-biblioteca
  (cd "$P/e1" && PKGDEST="$P/repo3" BUILDDIR="$P/build" PACKAGER="$PACKAGER_GENERICO" makepkg -f --nodeps >/dev/null 2>&1)
  elf_pkgbuild "$P/e2"
  (cd "$P/e2" && PKGDEST="$P/repo4" BUILDDIR="$P/build" PACKAGER="$PACKAGER_GENERICO" makepkg -f --nodeps >/dev/null 2>&1)
  probar "(su .PKGINFO no declara el soname: pacman -T no lo vería)" bash -c "! bsdtar -xOf '$P'/repo4/falso-1.0-1-any.pkg.tar.zst .PKGINFO | grep -q libvortex-prueba"
  probar "(y pacman -T de sus dependencias pasa)" bash -c "bsdtar -xOf '$P'/repo4/falso-1.0-1-any.pkg.tar.zst .PKGINFO | sed -n 's/^depend = //p' | xargs pacman -T >/dev/null"
  probar "pide una biblioteca que trae el propio paquete: no hace falta compilar" bash -c "source '$AQUI/iso/paquetes.sh'; ya_en_repo '$P/e1' '$P/repo3'"
  probar "pide una biblioteca que el sistema ya no tiene (soname cambiado, sin sonames en el .PKGINFO): se compila" \
    bash -c "source '$AQUI/iso/paquetes.sh'; ! ya_en_repo '$P/e2' '$P/repo4'"
else
  salto "sin compilador de C ni readelf: se salta la prueba de bibliotecas (NEEDED) de ya_en_repo"
fi

# La nota «x86 ISA needed» (GNU_PROPERTY_X86_ISA_1_NEEDED): un ELF marcado x86-64-v3 (como el Calamares
# de la 1.3, por el crt1.o del glibc v3 de CachyOS) no se reutiliza y hace fallar revisar_isa. Los ELF
# de prueba se arman en ensamblador, sin crt1.o ni glibc, para que la nota sea justo la que se escribe
# (1 = básico, 4 = v3) y no la del glibc de quien corre la prueba.
if command -v cc >/dev/null && command -v readelf >/dev/null; then
  I="$P/isa"; mkdir -p "$I"
  elf_isa() { # elf_isa NIVEL SALIDA
    cat >"$I/isa.S" <<ASM
.globl _start
.text
_start:
  mov \$60, %eax
  xor %edi, %edi
  syscall
.section .note.gnu.property,"a"
.p2align 3
.long 4, 16, 5
.asciz "GNU"
.long 0xc0008002, 4, $1
.p2align 3
ASM
    cc -nostdlib -static -o "$2" "$I/isa.S" 2>/dev/null
  }
  elf_isa 4 "$I/prog-v3"; elf_isa 1 "$I/prog-basico"
  probar "(el ELF de prueba v3 lleva la nota x86-64-v3)" bash -c "LC_ALL=C readelf -n '$I/prog-v3' | grep -q 'ISA needed:.*x86-64-v3'"
  probar "(el ELF de prueba básico solo pide x86-64-baseline)" bash -c "LC_ALL=C readelf -n '$I/prog-basico' | grep 'ISA needed' | grep -q baseline && ! LC_ALL=C readelf -n '$I/prog-basico' | grep 'ISA needed' | grep -q -- '-v[2-9]'"
  isa_pkgbuild() { # isa_pkgbuild DIR PROGRAMA
    mkdir -p "$1"; cp "$2" "$1/prog"
    printf 'pkgname=falso\npkgver=1.0\npkgrel=1\narch=(any)\ndepends=(bash)\noptions=(!strip !debug)\npackage() { install -Dm755 "$startdir/prog" "$pkgdir/usr/bin/falso-prog"; }\n' >"$1/PKGBUILD"
  }
  rm -rf "$P/repo6" "$P/repo7"; mkdir -p "$P/repo6" "$P/repo7"
  isa_pkgbuild "$P/i1" "$I/prog-v3"
  (cd "$P/i1" && PKGDEST="$P/repo6" BUILDDIR="$P/build" PACKAGER="$PACKAGER_GENERICO" makepkg -f --nodeps >/dev/null 2>&1)
  isa_pkgbuild "$P/i2" "$I/prog-basico"
  (cd "$P/i2" && PKGDEST="$P/repo7" BUILDDIR="$P/build" PACKAGER="$PACKAGER_GENERICO" makepkg -f --nodeps >/dev/null 2>&1)
  probar "elf_no_genericos señala el ELF marcado x86-64-v3" \
    bash -c "source '$AQUI/iso/paquetes.sh'; elf_no_genericos '$P/repo6/falso-1.0-1-any.pkg.tar.zst' | grep -q '^usr/bin/falso-prog: .*x86-64-v3'"
  probar "elf_no_genericos no dice nada de un ELF de x86-64 básico" \
    bash -c "source '$AQUI/iso/paquetes.sh'; [[ -z \"\$(elf_no_genericos '$P/repo7/falso-1.0-1-any.pkg.tar.zst')\" ]]"
  probar "misma versión y marca, pero un ELF pide x86-64-v3: se compila" bash -c "source '$AQUI/iso/paquetes.sh'; ! ya_en_repo '$P/i1' '$P/repo6'"
  probar "misma versión y marca, ELF de x86-64 básico: no se recompila" bash -c "source '$AQUI/iso/paquetes.sh'; ya_en_repo '$P/i2' '$P/repo7'"
  probar "revisar_isa falla con un paquete v3 en el repo y lo nombra" \
    bash -c "source '$AQUI/iso/paquetes.sh'; ! revisar_isa '$P/repo6' 2>'$T/isa.err' && grep -q 'falso-1.0-1-any' '$T/isa.err'"
  probar "revisar_isa pasa con un repo de x86-64 básico" bash -c "source '$AQUI/iso/paquetes.sh'; revisar_isa '$P/repo7'"
  probar "construir.sh corre revisar_isa sobre el repo antes de armar la ISO" contiene "$AQUI/iso/construir.sh" 'revisar_isa "$REPO"'
else
  salto "sin compilador de C ni readelf: se salta la prueba de la nota x86 ISA needed"
fi

# Qué se compila dónde: lo «any» en este equipo (marca genérica), lo demás en el chroot de Arch.
mkdir -p "$P/q1" "$P/q2"
printf 'pkgname=falso\npkgver=1.0\npkgrel=1\narch=(any)\npackage() { :; }\n' >"$P/q1/PKGBUILD"
printf 'pkgname=falso\npkgver=1.0\npkgrel=1\narch=(i686 x86_64)\npackage() { :; }\n' >"$P/q2/PKGBUILD"
probar "un PKGBUILD «any» lleva la marca genérica (se compila en este equipo)" \
  bash -c "source '$AQUI/iso/paquetes.sh'; [[ \"\$(marca_de '$P/q1')\" == \"\$PACKAGER_GENERICO\" ]]"
probar "uno con arch=(… x86_64) lleva la marca del chroot de Arch" \
  bash -c "source '$AQUI/iso/paquetes.sh'; [[ \"\$(marca_de '$P/q2')\" == \"\$PACKAGER_CHROOT\" ]]"
probar "el pacman.conf del chroot solo tiene core, extra y multilib (nada de CachyOS)" \
  bash -c "source '$AQUI/iso/paquetes.sh'; [[ \"\$(pacman_conf_arch /c | grep '^\[' | tr '\n' ' ')\" == '[options] [core] [extra] [multilib] ' ]] && ! pacman_conf_arch /c | grep -qi cachyos"

# Compilar para un x86-64 genérico aunque el makepkg.conf del constructor sea el de CachyOS
# (-march=native, rust.conf con target-cpu=native). Se prueba con makepkg de verdad: un PKGBUILD cuyo
# build() anota las banderas que recibe, y una config «de CachyOS» fingida (la de este equipo más las
# banderas nativas al final, escritas de varias formas) para no depender de cómo sea la de quien corra
# la prueba.
Mk="$P/mk"; mkdir -p "$Mk/sin-rust" "$Mk/pk"
cat /etc/makepkg.conf >"$Mk/makepkg.conf"
cat >>"$Mk/makepkg.conf" <<'MK'
CFLAGS="-march=native -mtune=native -O3 -pipe \
        -fstack-clash-protection"
CXXFLAGS="$CFLAGS -Wp,-D_GLIBCXX_ASSERTIONS"
MK
mkdir -p "$Mk/makepkg.conf.d"
echo 'RUSTFLAGS="-C opt-level=3 -C target-cpu=native"' >"$Mk/makepkg.conf.d/rust.conf"
echo 'RUSTFLAGS+=" -Ctarget-cpu=x86-64-v3"' >"$Mk/makepkg.conf.d/sobre.conf"
cat /etc/makepkg.conf >"$Mk/sin-rust/makepkg.conf"
cat >"$Mk/pk/PKGBUILD" <<'PKG'
pkgname=falso
pkgver=1.0
pkgrel=1
arch=(any)
build() { printf '%s\n%s\n%s\n' "$CFLAGS" "$CXXFLAGS" "${RUSTFLAGS:-}" >"$startdir/banderas.txt"; }
package() { install -Dm644 /dev/null "$pkgdir/usr/share/falso/x"; }
PKG
banderas() { # banderas CONFIG [VAR=valor ...]: build() de un paquete con esa config, vía makepkg_generico
  local conf="$1"; shift
  rm -rf "$Mk/pk/banderas.txt" "$Mk/pk/out" "$Mk/pk/b"
  ( cd "$Mk/pk" && env "$@" VORTEX_MAKEPKG_CONF="$conf" PKGDEST="$Mk/pk/out" BUILDDIR="$Mk/pk/b" \
      bash -c "source '$AQUI/iso/paquetes.sh'; makepkg_generico -f --nodeps" >"$T/mk.out" 2>&1 )
}
# Control: con el makepkg normal esa config sí compila para la CPU de quien construye (si no, la
# prueba de abajo no probaría nada).
(cd "$Mk/pk" && rm -rf banderas.txt && PKGDEST="$Mk/pk/out0" BUILDDIR="$Mk/pk/b0" makepkg --config "$Mk/makepkg.conf" -f --nodeps >/dev/null 2>&1)
probar "(control: con la config del constructor, makepkg pasa -march=native y target-cpu=native)" \
  bash -c "grep -q -- '-march=native' '$Mk/pk/banderas.txt' && grep -q 'target-cpu=native' '$Mk/pk/banderas.txt'"
banderas "$Mk/makepkg.conf" PACKAGER=Mike
probar "makepkg_generico compila" test -f "$Mk/pk/banderas.txt"
probar "CFLAGS y CXXFLAGS: -march=x86-64, sin native ni mtune=native" \
  bash -c "! grep -qE 'native|x86-64-v' <(sed -n 1,2p '$Mk/pk/banderas.txt') && [[ \$(sed -n 1,2p '$Mk/pk/banderas.txt' | grep -c -- '-march=x86-64 ') == 2 ]]"
probar "CFLAGS: sigue con el resto de las banderas (-O3, -pipe, stack-clash)" \
  bash -c "sed -n 1p '$Mk/pk/banderas.txt' | grep -q -- '-O3 -pipe.*-fstack-clash-protection'"
probar "RUSTFLAGS: target-cpu=x86-64 (sin native ni v3, lo que ponga rust.conf u otro .conf de makepkg.conf.d)" \
  bash -c "sed -n 3p '$Mk/pk/banderas.txt' | grep -q 'opt-level=3' && ! sed -n 3p '$Mk/pk/banderas.txt' | grep -qE 'native|v3' && sed -n 3p '$Mk/pk/banderas.txt' | grep -q 'target-cpu=x86-64'"
probar "el paquete lleva el packager genérico aunque quien construye tenga PACKAGER en el entorno" \
  bash -c "bsdtar -xOf '$Mk/pk/out/falso-1.0-1-any.pkg.tar.zst' .PKGINFO | grep -qx 'packager = $PACKAGER_GENERICO'"
banderas "$Mk/sin-rust/makepkg.conf" RUSTFLAGS='-C target-cpu=native'
probar "RUSTFLAGS heredado del entorno: también se vuelve genérico" \
  bash -c "! sed -n 3p '$Mk/pk/banderas.txt' | grep -q native && sed -n 3p '$Mk/pk/banderas.txt' | grep -q 'target-cpu=x86-64'"
banderas "$Mk/sin-rust/makepkg.conf" -u RUSTFLAGS
probar "sin RUSTFLAGS en ninguna parte: queda target-cpu=x86-64 explícito (para que ~/.cargo/config.toml no lo cambie)" \
  bash -c "grep -qx -- '-C target-cpu=x86-64' <(sed -n 3p '$Mk/pk/banderas.txt')"
banderas "$Mk/no-existe.conf"
probar "sin makepkg.conf que leer: falla con un aviso, no compila" bash -c "grep -q 'No puedo leer' '$T/mk.out' && [[ ! -e '$Mk/pk/banderas.txt' ]]"
rm -rf "$Mk"

# construir_aur de punta a punta con un «AUR» local (repos git) y un solo paquete falso.
export GIT_AUTHOR_NAME=prueba GIT_AUTHOR_EMAIL=p@p GIT_COMMITTER_NAME=prueba GIT_COMMITTER_EMAIL=p@p
rm -rf "$P/repo" "$P/aur"; mkdir -p "$P/repo" "$P/aur/falso.git"
nuevo_pkgbuild "$P/aur/falso.git" 1
git -C "$P/aur/falso.git" init -q && git -C "$P/aur/falso.git" add PKGBUILD && git -C "$P/aur/falso.git" commit -q -m v1
aur_corre() { ( AUR=(falso); AUR_URL="file://$P/aur"; export PKGDEST="$P/repo" BUILDDIR="$P/build"; construir_aur "$P/repo" ); }
aur_corre >"$T/aur1.out" 2>&1
probar "AUR: la primera vez compila" test -f "$P/repo/falso-1.0-1-any.pkg.tar.zst"
primero="$(stat -c %Y "$P/repo/falso-1.0-1-any.pkg.tar.zst")"
sleep 1.1
aur_corre >"$T/aur2.out" 2>&1
probar "AUR: la segunda vez dice que no recompila" contiene "$T/aur2.out" "no se vuelve a compilar"
probar "AUR: y no toca el paquete" test "$(stat -c %Y "$P/repo/falso-1.0-1-any.pkg.tar.zst")" == "$primero"
sed -i 's/^pkgrel=1/pkgrel=2/' "$P/aur/falso.git/PKGBUILD"
git -C "$P/aur/falso.git" commit -q -am v2
aur_corre >"$T/aur3.out" 2>&1
probar "AUR: con una versión nueva sí compila" test -f "$P/repo/falso-1.0-2-any.pkg.tar.zst"

# ---------------------------------------------------------------------------------------------
echo "== vortex-post-instalacion: autologin de Calamares → greetd"
POST="$AQUI/iso/airootfs/usr/local/bin/vortex-post-instalacion"
YO="$(id -un)"
NEG=""
for g in root nobody daemon bin; do
  getent group "$g" >/dev/null && [[ " $(id -nG) " != *" $g "* ]] && { NEG="$g"; break; }
done
if [[ ! "$YO" =~ ^[a-z_][a-z0-9_-]*$ || -z "$NEG" ]]; then
  salto "este usuario no sirve para la prueba ($YO)"
else
  base_greetd() { sed 's|start-hyprland </dev/null|vortex-sesion|' "$AQUI/config/sistema/greetd.toml"; }
  hacer_raiz() { rm -rf "$T/raiz"; mkdir -p "$T/raiz/etc/greetd"; base_greetd >"$T/raiz/etc/greetd/config.toml"; }
  # tomllib (Python 3.11+): el archivo sigue siendo TOML y dice lo que debe.
  toml() { python3 -I -c "import sys,tomllib; d=tomllib.load(open(sys.argv[1],'rb')); $2" "$T/raiz/etc/greetd/config.toml"; }
  auto() { VORTEX_RAIZ="$T/raiz" VORTEX_GRUPO_AUTOLOGIN="$1" bash "$POST" inicio-automatico "$2" >"$T/auto.out" 2>&1; }

  hacer_raiz; cp "$T/raiz/etc/greetd/config.toml" "$T/greetd.antes"
  auto "$NEG" "$YO"
  probar "casilla sin marcar (el usuario no es del grupo): greetd no cambia" cmp -s "$T/greetd.antes" "$T/raiz/etc/greetd/config.toml"
  auto grupo-que-no-existe "$YO"
  probar "no existe el grupo autologin (nadie marcó la casilla): greetd no cambia" cmp -s "$T/greetd.antes" "$T/raiz/etc/greetd/config.toml"
  auto "$(id -gn)" ""
  probar "sin usuario: no hace nada" cmp -s "$T/greetd.antes" "$T/raiz/etc/greetd/config.toml"
  auto "$(id -gn)" "$YO"
  probar "casilla marcada: agrega [initial_session] con «entrar» (la salida de emergencia) y el usuario" \
    toml x "assert d['initial_session'] == {'command': '/usr/share/vortex/greeter/entrar', 'user': '$YO'}"
  probar "casilla marcada: la pantalla de inicio (vortex-greeter) sigue igual" \
    toml x "assert d['default_session']['user'] == 'greeter' and 'vortex-greeter' in d['default_session']['command'] and d['terminal']['vt'] == 1"
  auto "$(id -gn)" "$YO"
  probar "repetirlo no duplica la sección" lineas "$T/raiz/etc/greetd/config.toml" '^\[initial_session\]' 1
  # Como lo deja vortex-live (liveuser) en el live: se reemplaza, no se suma.
  hacer_raiz; printf '\n[initial_session]\ncommand = "vortex-sesion"\nuser = "liveuser"\n' >>"$T/raiz/etc/greetd/config.toml"
  auto "$(id -gn)" "$YO"
  probar "reemplaza un [initial_session] anterior (el del live)" toml x "assert d['initial_session']['user'] == '$YO' and 'liveuser' not in open(sys.argv[1]).read()"
  # Si [initial_session] no es la última sección, lo que viene después se conserva.
  hacer_raiz; printf '\n[initial_session]\ncommand = "x"\nuser = "otro"\n\n[extra]\nclave = 1\n' >>"$T/raiz/etc/greetd/config.toml"
  auto "$(id -gn)" "$YO"
  probar "conserva las secciones que vienen después" toml x "assert d['extra'] == {'clave': 1} and d['initial_session']['user'] == '$YO'"
  rm -rf "$T/raiz"; mkdir -p "$T/raiz"
  auto "$(id -gn)" "$YO"
  probar "sin /etc/greetd/config.toml: avisa y no falla la instalación" contiene "$T/auto.out" "no activo el inicio automático"
fi

# ---------------------------------------------------------------------------------------------
echo "== Hook de pacman: RemoveMake en paru"
HOOK="$AQUI/iso/airootfs/etc/pacman.d/hooks/paru-removemake.hook"
probar "lleva la marca «remove from airootfs» (releng lo borra al terminar la imagen)" grep -qF 'remove from airootfs' "$HOOK"
probar "construir.sh copia todo airootfs (incluidos los hooks)" grep -qF 'cp -a "$AQUI/airootfs/." "$raiz/"' "$AQUI/iso/construir.sh"
if command -v pacman >/dev/null && unshare -rm true 2>/dev/null; then
  Hk="$T/hook"; mkdir -p "$Hk/pk/paru" "$Hk/pk/sed" "$Hk/out"
  cp /etc/paru.conf "$Hk/pk/paru/paru.conf" 2>/dev/null || printf '[options]\n#RemoveMake\n#SudoLoop\n' >"$Hk/pk/paru/paru.conf"
  grep -q '^#RemoveMake' "$Hk/pk/paru/paru.conf" || printf '[options]\n#RemoveMake\n#SudoLoop\n' >"$Hk/pk/paru/paru.conf"
  cat >"$Hk/pk/paru/PKGBUILD" <<'EOF'
pkgname=paru
pkgver=1
pkgrel=1
arch=(any)
backup=(etc/paru.conf)
package() { install -Dm644 "$startdir/paru.conf" "$pkgdir/etc/paru.conf"; }
EOF
  # Un «sed» con sus bibliotecas, porque el hook corre dentro de la raíz (chroot).
  cat >"$Hk/pk/sed/PKGBUILD" <<'EOF'
pkgname=sed
pkgver=1
pkgrel=1
arch=(any)
package() {
  local lib
  install -Dm755 /usr/bin/sed "$pkgdir/usr/bin/sed"
  while read -r lib; do
    install -Dm755 "$lib" "$pkgdir/usr/lib/${lib##*/}"
  done < <(ldd /usr/bin/sed | awk '$3 ~ /^\// {print $3}')
  install -Dm755 "$(readlink -f /usr/lib64/ld-linux-x86-64.so.2)" "$pkgdir/usr/lib/ld-linux-x86-64.so.2"
  ln -s usr/lib "$pkgdir/lib64"
}
EOF
  for p in paru sed; do
    (cd "$Hk/pk/$p" && PKGDEST="$Hk/out" BUILDDIR="$Hk/b" makepkg -f --nodeps >/dev/null 2>&1)
  done
  R="$Hk/root"
  mkdir -p "$R/etc/pacman.d/gnupg" "$R/etc/pacman.d/hooks" "$R/var/lib/pacman" "$R/var/cache/pacman/pkg" "$R/var/log"
  cp "$HOOK" "$R/etc/pacman.d/hooks/"
  cat >"$Hk/pacman.conf" <<EOF
[options]
RootDir = $R
DBPath = $R/var/lib/pacman/
CacheDir = $R/var/cache/pacman/pkg/
LogFile = $R/var/log/pacman.log
GPGDir = $R/etc/pacman.d/gnupg/
HookDir = $R/etc/pacman.d/hooks/
Architecture = auto
SigLevel = Never
LocalFileSigLevel = Never
EOF
  unshare -rm pacman --config "$Hk/pacman.conf" -U --noconfirm --noscriptlet \
    "$Hk"/out/sed-1-1-any.pkg.tar.zst "$Hk"/out/paru-1-1-any.pkg.tar.zst >"$Hk/pacman.out" 2>&1
  probar "pacman instala paru y corre el hook" contiene "$Hk/pacman.out" "Activando RemoveMake"
  probar "/etc/paru.conf de la raíz queda con RemoveMake activo" grep -qx 'RemoveMake' "$R/etc/paru.conf"
  probar "no toca otras líneas (#SudoLoop sigue comentada)" grep -qx '#SudoLoop' "$R/etc/paru.conf"
else
  salto "sin pacman o sin user namespaces: se salta la prueba del hook con pacman de verdad"
fi

echo
if ((FALLOS)); then
  echo "$FALLOS pruebas fallaron (salidas de lo que corrieron, abajo)"
  for f in "$T"/aur?.out "$T"/auto.out "$T"/sesion.out "$T"/c?.out; do
    [[ -s "$f" ]] && { echo "--- ${f##*/}"; sed 's/^/    /' "$f"; }
  done
  exit 1
fi
echo "Todas las pruebas pasaron."

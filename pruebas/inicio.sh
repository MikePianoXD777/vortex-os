#!/usr/bin/env bash
# Pruebas del inicio de la 4.0 (pantalla_inicio y plymouth_vortex de bin/vortex): directo a Vortex Shell
# bloqueado, el login gráfico al cerrar sesión y la animación de arranque. Todo en una raíz falsa
# (VORTEX_INICIO_RAIZ) con sudo y plymouth-set-default-theme falsos: no toca tu sistema, no arranca
# Hyprland ni Quickshell, no corre mkinitcpio ni grub-mkconfig.
#
#   pruebas/inicio.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-inicio-prueba.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0

bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
probar() { if eval "$2"; then bien "$1"; else mal "$1"; fi; }

mkdir -p "$T/bin"
cat >"$T/bin/sudo" <<FALSO
#!/usr/bin/env bash
echo "\$*" >>"$T/sudo.log"
"\$@"
FALSO
cat >"$T/bin/plymouth-set-default-theme" <<FALSO
#!/usr/bin/env bash
if ((\$#)); then echo "\$1" >"$T/tema"; else cat "$T/tema" 2>/dev/null || echo cachyos; fi
FALSO
chmod +x "$T/bin/"*
export PATH="$T/bin:$PATH"

export VORTEX_DIR="$AQUI" VORTEX_INICIO_RAIZ="$T/raiz" USER=mike
aviso() { echo "aviso: $*" >>"$T/avisos.log"; }
eval "$(sed -n '/^greetd_config() {/,/^}/p; /^pantalla_inicio() {/,/^}/p; /^plymouth_vortex() {/,/^}/p; /^grub_btrfs_nombre() {/,/^}/p' "$AQUI/bin/vortex")"
R="$T/raiz"
G="$R/etc/greetd/config.toml"

nueva_raiz() {
  rm -rf "$R" "$T/sudo.log" "$T/tema"
  mkdir -p "$R/etc/greetd" "$R/etc/mkinitcpio.conf.d" "$R/etc/default"
  cp "$AQUI/config/sistema/greetd.toml" "$G"
  echo 'HOOKS=(base systemd autodetect microcode modconf kms keyboard sd-vconsole block filesystems fsck)' >"$R/etc/mkinitcpio.conf"
  echo "GRUB_CMDLINE_LINUX_DEFAULT='loglevel=3 quiet'" >"$R/etc/default/grub"
}

echo "== Instalación de la ISO (sin Plymouth ni entrada directa)"
nueva_raiz
pantalla_inicio
probar "greetd entra directo con el shell bloqueado (mike)" \
  "grep -q '^\[initial_session\]' '$G' && grep -q 'entrar-bloqueado' '$G' && grep -q 'user = \"mike\"' '$G'"
probar "al cerrar sesión sale el login gráfico" "grep -q 'command = \"/usr/local/bin/vortex-greeter\"' '$G'"
probar "un solo [initial_session]" "[[ \$(grep -c '^\[initial_session\]' '$G') == 1 ]]"
probar "instala el login en /usr/share/vortex/greeter" \
  "[[ -f '$R/usr/share/vortex/greeter/shell.qml' && -x '$R/usr/share/vortex/greeter/entrar-bloqueado' && -x '$R/usr/local/bin/vortex-greeter' ]]"
probar "instala el tema de Plymouth" "[[ -f '$R/usr/share/plymouth/themes/vortex/vortex.script' && -f '$R/usr/share/plymouth/themes/vortex/logo.png' ]]"
probar "lo pone de tema" "[[ \$(cat '$T/tema') == vortex ]]"
probar "el hook de Plymouth va justo después de systemd" "grep -q '^HOOKS=(base systemd plymouth autodetect' '$R/etc/mkinitcpio.conf'"
probar "GRUB lleva splash" "grep -q \"^GRUB_CMDLINE_LINUX_DEFAULT='splash loglevel=3 quiet'\" '$R/etc/default/grub'"

echo "== grub-btrfs y el apóstrofo de «Vortexine's OS»"
GB="$R/etc/default/grub-btrfs/config"; mkdir -p "${GB%/*}"
# shellcheck disable=SC1090
nombre() { ( unset GRUB_BTRFS_SUBMENUNAME; . "$GB"; echo "${GRUB_BTRFS_SUBMENUNAME:-}" ); }
gb() { printf '#GRUB_BTRFS_SUBMENUNAME="Arch Linux snapshots"\n%s\n' "$2" >"$GB"; echo "$1" >"$R/etc/os-release"; grub_btrfs_nombre; }
gb "NAME=\"Vortexine's OS\"" ""
probar "le pone un nombre sin apóstrofo" "[[ \"\$(nombre)\" == 'Vortexine OS snapshots' ]]"
cp "$GB" "$T/gb"; grub_btrfs_nombre
probar "la segunda vez no toca nada" "cmp -s '$GB' '$T/gb'"
gb "NAME=\"Vortexine's OS\"" "GRUB_BTRFS_SUBMENUNAME='Mis fotos'"
probar "si ya tiene uno que sirve, se respeta" "[[ \"\$(nombre)\" == 'Mis fotos' ]]"
gb "NAME=\"Vortexine's OS\"" "GRUB_BTRFS_SUBMENUNAME=\"Vortexine's\""
probar "si el que tiene trae apóstrofo, se cambia" "[[ \"\$(nombre)\" == 'Vortexine OS snapshots' ]]"
gb "NAME='CachyOS Linux'" ""
probar "con un sistema sin apóstrofo no hace nada" "[[ -z \"\$(nombre)\" ]]"
rm -r "${GB%/*}" "$R/etc/os-release"; grub_btrfs_nombre
probar "sin grub-btrfs no hace nada" "[[ ! -e '$GB' ]]"

echo "== Otra vez, sin cambios"
rm -f "$T/sudo.log"
pantalla_inicio
probar "no pide sudo si ya está todo" "[[ ! -s '$T/sudo.log' ]]"
probar "no repite plymouth ni splash" \
  "[[ \$(grep -o plymouth '$R/etc/mkinitcpio.conf' | wc -l) == 1 && \$(grep -o splash '$R/etc/default/grub' | wc -l) == 1 ]]"

echo "== Quien eligió entrar sin contraseña"
nueva_raiz
printf '\n[initial_session]\ncommand = "vortex-sesion"\nuser = "ana"\n' >>"$G"
pantalla_inicio
probar "se respeta: ana entra sin bloqueo" \
  "grep -q 'user = \"ana\"' '$G' && grep -q 'command = \"/usr/share/vortex/greeter/entrar\"' '$G' && ! grep -q 'entrar-bloqueado' '$G'"

echo "== CachyOS (como la PC de Mike): Plymouth ya puesto, HOOKS en conf.d y GRUB con comillas simples"
nueva_raiz
echo 'HOOKS=(base udev autodetect kms block filesystems)' >"$R/etc/mkinitcpio.conf.d/10-otro.conf"
echo 'HOOKS=(base systemd autodetect microcode kms modconf block keyboard sd-vconsole plymouth filesystems)' >"$R/etc/mkinitcpio.conf"
echo "GRUB_CMDLINE_LINUX_DEFAULT='nowatchdog nvme_load=YES splash loglevel=3'" >"$R/etc/default/grub"
pantalla_inicio
probar "cambia el HOOKS que vale (el de conf.d)" "grep -q '^HOOKS=(base udev plymouth autodetect' '$R/etc/mkinitcpio.conf.d/10-otro.conf'"
probar "no duplica splash con comillas simples" "[[ \$(grep -o splash '$R/etc/default/grub' | wc -l) == 1 ]]"

echo "== systemd-boot (las instalaciones de la ISO)"
nueva_raiz
rm -f "$R/etc/default/grub"
mkdir -p "$R/boot/loader/entries" "$R/etc/kernel"
printf 'title Vortexine'"'"'s OS\nlinux /vmlinuz-linux-cachyos\noptions root=PARTUUID=abc rw quiet nowatchdog\n' >"$R/boot/loader/entries/vortex-os.conf"
echo 'root=PARTUUID=abc rw quiet nowatchdog' >"$R/etc/kernel/cmdline"
pantalla_inicio
probar "la entrada lleva splash" "grep -q '^options splash root=PARTUUID=abc' '$R/boot/loader/entries/vortex-os.conf'"
probar "y /etc/kernel/cmdline también" "grep -q '^splash root=PARTUUID=abc' '$R/etc/kernel/cmdline'"
pantalla_inicio
probar "no lo repite" "[[ \$(grep -o splash '$R/boot/loader/entries/vortex-os.conf' | wc -l) == 1 && \$(grep -o splash '$R/etc/kernel/cmdline' | wc -l) == 1 ]]"

echo "== Un nombre de usuario raro no se escribe en greetd"
nueva_raiz
USER='x"; rm -rf /' pantalla_inicio
probar "greetd sin cambios" "cmp -s '$AQUI/config/sistema/greetd.toml' '$G'"

echo "== La entrada bloqueada"
mkdir -p "$T/g"
cp "$AQUI/config/greeter/entrar-bloqueado" "$T/g/"
printf '#!/bin/sh\necho entro >"%s/entro"\n' "$T" >"$T/g/entrar"
chmod +x "$T/g/"*
HOME="$T/casa" XDG_CONFIG_HOME='' XDG_RUNTIME_DIR="$T" "$T/g/entrar-bloqueado"
probar "deja la marca para que el shell arranque bloqueado" "[[ -e '$T/vortex-bloquear-al-entrar' ]]"
probar "y entra a la sesión" "[[ -e '$T/entro' ]]"
# 4.0: si la última vez eligió otro escritorio, no entra directo (sale y greetd muestra el login). Esto es
# sin vortex-escritorio (lo de la 4.8 va abajo): con un PATH donde no está, aunque la PC lo tenga instalado.
mkdir -p "$T/sinve"
for b in cat dirname id; do ln -sf "$(command -v "$b")" "$T/sinve/$b"; done
rm -f "$T/entro" "$T/vortex-bloquear-al-entrar"
mkdir -p "$T/r/var/cache/vortex-greeter" "$T/r/usr/share/wayland-sessions"
echo plasma >"$T/r/var/cache/vortex-greeter/sesion-ana"
: >"$T/r/usr/share/wayland-sessions/plasma.desktop"
PATH="$T/sinve" USER=ana HOME="$T/casa" XDG_CONFIG_HOME='' VORTEX_INICIO_RAIZ="$T/r" XDG_RUNTIME_DIR="$T" "$T/g/entrar-bloqueado"
probar "con otro escritorio elegido no entra directo ni bloquea" "[[ ! -e '$T/entro' && ! -e '$T/vortex-bloquear-al-entrar' ]]"
rm "$T/r/usr/share/wayland-sessions/plasma.desktop"
PATH="$T/sinve" USER=ana HOME="$T/casa" XDG_CONFIG_HOME='' VORTEX_INICIO_RAIZ="$T/r" XDG_RUNTIME_DIR="$T" "$T/g/entrar-bloqueado"
probar "si ese escritorio ya no está, entra a Vortex Shell" "[[ -e '$T/entro' && -e '$T/vortex-bloquear-al-entrar' ]]"
# 4.8: lo que se eligió en Ajustes (~/.config/vortex/escritorio) manda sobre lo que recuerda el login; lo
# decide vortex-escritorio (el compilado en rust/target, si está; si no, se saltan).
mkdir -p "$T/casa/.config/vortex" "$T/bin"
printf '[Desktop Entry]\nName=Plasma\nExec=/usr/bin/startplasma-wayland\nDesktopNames=KDE\n' >"$T/r/usr/share/wayland-sessions/plasma.desktop"
# 4.9: Windows 11 va sobre GNOME (el escritorio de Zorin OS).
printf '[Desktop Entry]\nName=GNOME\nExec=/usr/bin/gnome-session\nDesktopNames=GNOME\n' >"$T/r/usr/share/wayland-sessions/gnome.desktop"
for b in "$AQUI/rust/target/release/vortex-escritorio" "$AQUI/rust/target/debug/vortex-escritorio"; do
  [[ -x "$b" ]] && { ln -sf "$b" "$T/bin/vortex-escritorio"; break; }
done
if [[ -e "$T/bin/vortex-escritorio" ]]; then
echo windows >"$T/casa/.config/vortex/escritorio"
rm -f "$T/entro" "$T/vortex-bloquear-al-entrar"
PATH="$T/bin:$PATH" USER=bea HOME="$T/casa" XDG_CONFIG_HOME='' VORTEX_INICIO_RAIZ="$T/r" XDG_RUNTIME_DIR="$T" "$T/g/entrar-bloqueado"
probar "con Windows 11 elegido en Ajustes sale el login (GNOME no arranca bloqueado)" "[[ ! -e '$T/entro' ]]"
echo vortex >"$T/casa/.config/vortex/escritorio"
PATH="$T/bin:$PATH" USER=ana HOME="$T/casa" XDG_CONFIG_HOME='' VORTEX_INICIO_RAIZ="$T/r" XDG_RUNTIME_DIR="$T" "$T/g/entrar-bloqueado"
probar "con Vortex Shell elegido en Ajustes entra directo aunque el login recuerde Plasma" "[[ -e '$T/entro' && -e '$T/vortex-bloquear-al-entrar' ]]"
else
  echo "  --  sin vortex-escritorio compilado (cargo build -p vortex-escritorio): se saltan 2"
fi
ENT="$AQUI/config/greeter/entrar"
probar "entrar deja la sesión a vortex-escritorio (con lo elegido en el login)" "grep -q 'vortex-escritorio sesion \"\$1\"' '$ENT'"
probar "entrar detiene lo que quedó de una sesión gráfica cortada" "grep -q 'systemctl --user stop graphical-session.target' '$ENT'"
probar "el login lista los escritorios y recuerda el de cada quien" \
  "grep -q 'vortex-escritorio\", \"sesiones' '$AQUI/config/greeter/shell.qml' && grep -q '/sesion-' '$AQUI/config/greeter/shell.qml' && grep -q '/.config/vortex/escritorio' '$AQUI/config/greeter/shell.qml'"
probar "el gestor no arranca con otros escritorios" \
  "grep -q '^ConditionEnvironment=XDG_CURRENT_DESKTOP=Hyprland' '$AQUI/config/systemd/vortex-gestor.service'"
LOCK="$AQUI/shell/src/quickshell/lock/Lock.qml"
probar "el bloqueo del shell lee y borra esa marca, y bloquea" \
  "grep -q 'vortex-bloquear-al-entrar' '$LOCK' && grep -q 'rm -f' '$LOCK' && grep -q 'root.lockStatic()' '$LOCK'"
probar "al desbloquear se abre el llavero (PAM del shell)" \
  "grep -q 'pam_gnome_keyring.so' '$AQUI/packaging/vortex-shell/PKGBUILD'"

echo "== Respaldo del login: si falla, la de texto"
probar "la ISO trae vortex-greeter (issue #3)" "grep -q 'install -Dm755 \"\$g/vortex-greeter\" \"\$raiz/usr/local/bin/vortex-greeter\"' '$AQUI/iso/construir.sh'"
probar "la ISO no se arma si greetd abre algo que no trae" "grep -q 'greetd abre \$prog y la imagen no lo trae' '$AQUI/iso/construir.sh'"
for f in entrar entrar-bloqueado; do
  probar "la ISO deja $f ejecutable (mkarchiso borra los permisos)" "grep -qF '[\"/usr/share/vortex/greeter/$f\"]=\"0:0:755\"' '$AQUI/iso/construir.sh'"
done
probar "vortex-greeter cae a tuigreet" "grep -q 'exec tuigreet' '$AQUI/config/greeter/vortex-greeter'"
probar "solo sale bien si el login entregó la sesión (rc 0)" "grep -q '\"\$rc\" == 0' '$AQUI/config/greeter/vortex-greeter'"

echo "== La salida de emergencia (todo falso: el PATH solo tiene lo de la prueba, nada toca tu sesión)"
E="$T/emergencia"
mkdir -p "$E/bin" "$E/vacio" "$E/rt" "$E/tmp" "$E/casa" "$E/drm/card0-DP-1"
for b in sh bash cat date dirname grep head id kill ls mkdir mv rm sed sleep stty timeout tr; do ln -s "$(command -v "$b")" "$E/bin/$b"; done
falso() { printf '#!/bin/sh\n%s\n' "$2" >"$E/bin/$1"; chmod +x "$E/bin/$1"; }
falso lspci 'echo "01:00.0 VGA compatible controller: Gráfica de prueba"'
falso systemctl 'exit 1'
falso serpantinumd ':'
falso quickshell ':'
falso kitty ':'
falso vortex 'echo "$@" >>"$REG/vortex"'
# Hyprland contesta si existe «arriba»; pgrep ve lo que haya en «vivos».
falso hyprctl 'case "$*" in *version*) [ -e "$REG/arriba" ];; *layers*) cat "$REG/capas" 2>/dev/null;; *) echo "$*" >>"$REG/hyprctl";; esac'
falso pgrep 'for x; do :; done; grep -qx "$x" "$REG/vivos" 2>/dev/null'
falso pkill 'echo "$*" >>"$REG/pkill"; [ -e "$REG/pid" ] && kill "$(cat "$REG/pid")" 2>/dev/null; :'
falso start-hyprland 'echo $$ >"$REG/pid"; echo inicio >>"$REG/inicios"; exec sleep "${DURA:-0}"'
falso tuigreet 'echo texto >>"$REG/texto"'
falso Hyprland 'exec sleep "${DURA:-0}"'
export REG="$E/reg"
entrar() { # entrar «teclas» [VAR=valor…]: corre «entrar» en una terminal de mentira y guarda lo que se ve
  local teclas="$1"; shift
  printf "$teclas" | timeout 40 script -qec "env -i PATH=$E/bin REG=$REG HOME=$E/casa TMPDIR=$E/tmp XDG_RUNTIME_DIR=$E/rt $* sh $ENT $CUAL" /dev/null >"$E/ve" 2>&1
}
limpio() { rm -rf "$REG" "$E/tmp"/*; mkdir -p "$REG"; CUAL=""; }

limpio; mv "$E/bin/serpantinumd" "$E/guardado"
entrar '\n'
probar "sin vortex-shell: dice qué falta y ni lo intenta" "grep -q 'paquete vortex-shell' '$E/ve' && [[ ! -e '$REG/inicios' ]]"
probar "el menú dice la gráfica y que no se borró nada" "grep -q 'Gráfica de prueba' '$E/ve' && grep -q 'archivos están bien' '$E/ve'"
entrar '2\n\n\n'
probar "«Reparar» corre vortex actualizar" "grep -qx actualizar '$REG/vortex'"
limpio
entrar '' VORTEX_SIN_CLAVE=1
probar "sin contraseña puesta no enseña el menú (daría una terminal)" "! grep -q 'Escribe tu opción' '$E/ve'"
mkdir -p "$E/casa/.config/hypr"; echo 'hl.monitor({})' >"$E/casa/.config/hypr/hyprland.lua"
limpio
entrar '\n'
probar "quien usa su propio hyprland.lua sin el panel entra como siempre" "grep -q inicio '$REG/inicios' && ! grep -q 'Escribe tu opción' '$E/ve'"
rm -rf "$E/casa/.config"; mv "$E/guardado" "$E/bin/serpantinumd"

limpio
entrar '1\n\n'
probar "se cierra antes de aparecer: sale el menú y «1» intenta otra vez" "grep -q 'antes de aparecer' '$E/ve' && [[ \$(wc -l <'$REG/inicios') == 2 ]]"
limpio; echo quickshell >"$REG/vivos"
entrar '\n' DURA=8
probar "con el panel arriba, salir pronto no es una falla" "! grep -q 'Escribe tu opción' '$E/ve'"
entrar '\n' DURA=8; entrar '\n' DURA=8
probar "a la tercera cortada seguida sí sale el menú" "grep -q '3 veces seguidas' '$E/ve'"
limpio
entrar '\n' DURA=30 VORTEX_ENTRAR_LIMITE=3
probar "Hyprland colgado: lo cierra (primero start-hyprland) y sale el menú" \
  "head -1 '$REG/pkill' | grep -q start-hyprland && grep -q 'no apareció' '$E/ve'"
limpio; : >"$REG/arriba"
entrar '\n' DURA=20 VORTEX_ENTRAR_LIMITE=3
probar "Hyprland sí, panel no: lo avisa ahí mismo sin cerrar nada" "grep -q -- '--ayuda' '$REG/hyprctl' && [[ ! -e '$REG/pkill' ]] && ! grep -q 'Escribe tu opción' '$E/ve'"
limpio; : >"$REG/arriba"
entrar '\n' DURA=30 VORTEX_ENTRAR_LIMITE=3 VORTEX_SIN_CLAVE=1
probar "Hyprland sin panel y sin contraseña: se cierra (sale el login)" "[[ -e '$REG/pkill' ]] && ! grep -q 'Escribe tu opción' '$E/ve'"

# El login gráfico que se queda en negro.
mkdir -p "$E/dir"; sed "s#^dir=.*#dir=$E/dir#" "$AQUI/config/greeter/vortex-greeter" >"$E/vortex-greeter"; : >"$E/dir/shell.qml"
login() { timeout 30 env -i PATH="$E/bin" REG="$REG" XDG_RUNTIME_DIR="$E/rt" VORTEX_DRM="$E/drm" VORTEX_GREETER_LIMITE=2 "$@" bash "$E/vortex-greeter"; }
echo connected >"$E/drm/card0-DP-1/status"
limpio; login DURA=20
probar "login en negro: se cierra y sale el de texto" "[[ -e '$REG/texto' ]]"
limpio; echo '  Layer 1: xywh: 0 0 1 1, namespace: vortex-greeter, pid: 1' >"$REG/capas"
printf 0 >"$E/rt/rc"; falso Hyprland 'sleep "${DURA:-0}"; echo 0 >"$XDG_RUNTIME_DIR/vortex-greeter.rc"'
login DURA=6
probar "login visible: se le espera y sale bien" "[[ ! -e '$REG/texto' ]]"
unset REG

echo "== Llega a todos"
probar "«vortex actualizar» lo llama" "sed -n '/^poner_lo_nuevo() {/,/^}/p' '$AQUI/bin/vortex' | grep '^  paso pantalla_inicio$' >/dev/null && grep -q ' poner_lo_nuevo$' '$AQUI/bin/vortex'"
probar "el instalador lo llama" "grep -q 'vortex\" inicio-sistema' '$AQUI/install/20-sistema.sh'"
probar "plymouth está en los paquetes nuevos" "grep -q '^  plymouth #' '$AQUI/bin/vortex'"

if [[ -s "$T/avisos.log" ]]; then echo "Avisos:"; cat "$T/avisos.log"; fi
echo
((FALLOS == 0)) && echo "Todo bien." || echo "$FALLOS fallas."
exit $((FALLOS > 0))

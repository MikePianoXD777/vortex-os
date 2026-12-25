#!/usr/bin/env bash
# Construye la ISO de Vortexine's OS: un live que arranca en el escritorio de Vortex y se instala
# con un instalador gráfico (Calamares). Se corre como root en un Arch (o Vortex) con archiso
# y con los repos de CachyOS; antes, como usuario normal, iso/paquetes.sh arma el repo local.
#
#   iso/paquetes.sh                       # repo [vortex] en /var/tmp/vortex-repo
#   sudo iso/construir.sh [carpeta-de-salida]
#
# Del perfil oficial «releng» de archiso solo se usa el arranque (UEFI y BIOS) y el llavero
# del live; el sistema es el de Vortex: los paquetes de iso/paquetes.txt y lo mismo que deja
# install.sh en /etc y /usr/local. ISO general (5.1.6): la imagen es lo mínimo (~2.5 GB); lo que se
# instala con Calamares es una copia de ella más iso/paquetes-red.txt, que se baja de internet al instalar.
set -euo pipefail

AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RAIZ="$(dirname "$AQUI")"
SALIDA="$(realpath -m "${1:-$AQUI/out}")"
TRABAJO="${VORTEX_ISO_TRABAJO:-/var/tmp/vortex-iso}"
REPO="${VORTEX_REPO_LOCAL:-/var/tmp/vortex-repo}"

[[ $EUID -eq 0 ]] || { echo "Corre esto como root (sudo)." >&2; exit 1; }
command -v mkarchiso >/dev/null || pacman -S --needed --noconfirm archiso
[[ -f "$REPO/vortex.db" ]] || { echo "No encuentro el repo local en $REPO: corre antes iso/paquetes.sh" >&2; exit 1; }
grep -q '^\[cachyos\]' /etc/pacman.conf || { echo "Este equipo no tiene el repo [cachyos] en /etc/pacman.conf." >&2; exit 1; }
# Ningún programa del repo [vortex] puede pedir más que x86-64 básico (nota «x86 ISA needed»): el
# glibc del live no lo abriría en una CPU sin AVX2, como al Calamares de la 1.3. Ver iso/paquetes.sh.
# (paquetes.sh se puede cargar sin armar nada; define el mismo AQUI y RAIZ que este script.)
# shellcheck source=iso/paquetes.sh
source "$AQUI/paquetes.sh"
revisar_isa "$REPO" || { echo "El repo $REPO trae programas que no abrirían sin AVX2: vuelve a correr iso/paquetes.sh" >&2; exit 1; }

rm -rf "$TRABAJO"
mkdir -p "$TRABAJO" "$SALIDA"
perfil="$TRABAJO/perfil"
releng=/usr/share/archiso/configs/releng
raiz="$perfil/airootfs"

# --- Perfil: el arranque de releng, el resto de Vortex ---
mkdir -p "$perfil"
cp -a "$releng/efiboot" "$releng/syslinux" "$releng/grub" "$releng/profiledef.sh" "$releng/bootstrap_packages" "$perfil/"
mkdir -p "$raiz/etc/systemd/system/multi-user.target.wants" "$raiz/etc/mkinitcpio.conf.d"
# El initramfs del live (hooks de archiso) y el llavero de pacman en RAM del live.
# Sin los hooks de arranque por red (PXE): un USB no los usa y piden paquetes que no van
# (nbd, mkinitcpio-nfs-utils); sin ellos mkinitcpio da errores.
sed -E 's/ archiso_pxe_[a-z]+//g' "$releng/airootfs/etc/mkinitcpio.conf.d/archiso.conf" >"$raiz/etc/mkinitcpio.conf.d/archiso.conf"
cp -a "$releng/airootfs/etc/systemd/system/pacman-init.service" \
  "$releng/airootfs/etc/systemd/system/etc-pacman.d-gnupg.mount" "$raiz/etc/systemd/system/"
ln -s ../pacman-init.service "$raiz/etc/systemd/system/multi-user.target.wants/pacman-init.service"
# El mirrorlist de Arch viene todo comentado: este hook de releng activa los espejos HTTPS al
# instalarse en la imagen (sin él pacman no tiene servidores, ni en el live ni en lo instalado).
# El otro hook borra los hooks marcados «remove from airootfs» al terminar de armar la imagen;
# los nuestros (iso/airootfs/etc/pacman.d/hooks, p. ej. paru-removemake.hook: RemoveMake en
# /etc/paru.conf) llevan esa marca y se copian abajo con el resto de airootfs.
mkdir -p "$raiz/etc/pacman.d/hooks"
cp -a "$releng/airootfs/etc/pacman.d/hooks/uncomment-mirrors.hook" \
  "$releng/airootfs/etc/pacman.d/hooks/zzzz99-remove-custom-hooks-from-airootfs.hook" "$raiz/etc/pacman.d/hooks/"
cp -a "$AQUI/airootfs/." "$raiz/"

# Paquetes: los de Vortex + lo que releng necesita para arrancar el USB.
{
  sed 's/#.*//; s/[[:space:]]*$//' "$AQUI/paquetes.txt" | grep -v '^$'
  printf '%s\n' syslinux memtest86+ memtest86+-efi arch-install-scripts
} | sort -u >"$perfil/packages.x86_64"

# --- pacman: [cachyos] genérico (la ISO debe arrancar en cualquier x86-64), multilib y [vortex] ---
repos_pacman() {
  local vortex_server="$1"
  cat <<EOF
[options]
HoldPkg     = pacman glibc
Architecture = auto
ParallelDownloads = 5
SigLevel    = Required DatabaseOptional
LocalFileSigLevel = Optional

[vortex]
SigLevel = Optional TrustAll
Server = $vortex_server

[cachyos]
Include = /etc/pacman.d/cachyos-mirrorlist

[core]
Include = /etc/pacman.d/mirrorlist

[extra]
Include = /etc/pacman.d/mirrorlist

[multilib]
Include = /etc/pacman.d/mirrorlist
EOF
}
repos_pacman "file://$REPO" >"$perfil/pacman.conf"
# El sistema instalado sigue viendo [vortex] (Vortex Studio, apps de Flatpak) sin internet, y el
# instalador saca de ahí los paquetes propios de iso/paquetes-red.txt (Miku, Player, Shop…).
mkdir -p "$raiz/usr/share/vortex/repo"
cp -a "$REPO/." "$raiz/usr/share/vortex/repo/"
repos_pacman "file:///usr/share/vortex/repo" >"$raiz/etc/pacman.conf"

# --- ISO general (5.1.6): lo que se baja al instalar ---
# iso/paquetes-red.txt va como un grupo escondido y obligatorio («critical») al principio de «Apps y juegos»
# (netinstall): el módulo packages lo instala junto con las apps elegidas, con su barra de avance, y si
# falla se detiene la instalación. «selected: true» y «hidden: true»: no se ve ni se puede desmarcar.
red=()
mapfile -t red < <(sed 's/#.*//; s/[[:space:]]*$//' "$AQUI/paquetes-red.txt" | grep -v '^$')
((${#red[@]})) || { echo "construir: iso/paquetes-red.txt está vacío" >&2; exit 1; }
yaml="$raiz/etc/calamares/modules/netinstall_vortex.yaml"
{
  echo "# Generado por iso/construir.sh desde iso/paquetes-red.txt: el resto del sistema base, que se baja al instalar."
  echo '- name: "Vortexine'"'"'s OS"'
  echo '  description: "El sistema completo"'
  echo "  hidden: true"
  echo "  selected: true"
  echo "  critical: true"
  printf '  packages:\n'
  printf '    - %s\n' "${red[@]}"
  echo
  cat "$AQUI/airootfs/etc/calamares/modules/netinstall_vortex.yaml"
} >"$yaml"
# Los dos drivers de NVIDIA del live (el abierto y nouveau) van apagados: vortex-live carga el que toca
# según la tarjeta. vortex-post-instalacion borra este archivo antes de armar el initramfs del sistema.
install -Dm644 /dev/stdin "$raiz/etc/modprobe.d/vortex-live-gpu.conf" <<'MODPROBE'
# Vortexine's OS (solo el USB): vortex-live escoge el driver de NVIDIA (ver /usr/local/bin/vortex-live).
blacklist nouveau
blacklist nvidia
blacklist nvidia_drm
blacklist nvidia_modeset
blacklist nvidia_uvm
MODPROBE

# --- Lo que install.sh deja en el sistema ---
cfg="$RAIZ/config/sistema"
install -Dm644 "$cfg/sysctl.conf" "$raiz/etc/sysctl.d/90-vortex.conf"
install -Dm644 "$cfg/thp.conf" "$raiz/etc/tmpfiles.d/thp.conf"
install -Dm644 "$cfg/mglru.conf" "$raiz/etc/tmpfiles.d/90-vortex-mglru.conf"
install -Dm644 "$cfg/journald.conf" "$raiz/etc/systemd/journald.conf.d/90-vortex.conf"
install -Dm644 "$cfg/scx_loader.toml" "$raiz/etc/scx_loader.toml"
# greetd: entra con vortex-sesion (configura a cada usuario nuevo en su primer inicio).
sed 's|start-hyprland </dev/null|vortex-sesion|' "$cfg/greetd.toml" | install -Dm644 /dev/stdin "$raiz/etc/greetd/config.toml"
# La pantalla de inicio gráfica que greetd abre al cerrar sesión (o al prender sin entrar solo). Sin esto,
# una instalación sin «Iniciar sesión automáticamente» arrancaba en negro: «vortex-greeter: no existe el
# fichero» (issue #3, ISO 4.5.2). Lo mismo que copia «vortex inicio-sistema» (pantalla_inicio en bin/vortex).
g="$RAIZ/config/greeter"
install -Dm644 -t "$raiz/usr/share/vortex/greeter" "$g/shell.qml" "$g/hyprland.lua" "$g/logo.svg"
install -Dm755 -t "$raiz/usr/share/vortex/greeter" "$g/entrar" "$g/entrar-bloqueado"
install -Dm755 "$g/vortex-greeter" "$raiz/usr/local/bin/vortex-greeter"
# Lo demás que esa pantalla necesita, igual que «vortex inicio-sistema»: su carpeta de caché (el usuario
# «greeter» no tiene casa), que logind la vea como sesión gráfica y que un proceso sin memoria no cierre la app.
install -Dm644 /dev/stdin "$raiz/etc/tmpfiles.d/90-vortex-greeter.conf" <<<"d /var/cache/vortex-greeter 0755 greeter greeter -"
install -Dm644 "$cfg/greetd-wayland.conf" "$raiz/etc/systemd/system/greetd.service.d/90-vortex-wayland.conf"
install -Dm644 "$cfg/oom-usuario.conf" "$raiz/etc/systemd/user.conf.d/90-vortex-oom.conf"
# Todo lo que greetd abre tiene que estar en la imagen: si falta, la ISO no se arma.
while read -r prog; do
  [[ -x "$raiz$prog" ]] || { echo "construir: greetd abre $prog y la imagen no lo trae" >&2; exit 1; }
done < <(sed -n 's|^command = "\(/[^" ]*\).*|\1|p' "$raiz/etc/greetd/config.toml")
install -Dm644 "$RAIZ/config/systemd/vortex-gestor.service" "$raiz/etc/systemd/user/vortex-gestor.service"
install -Dm644 "$RAIZ/config/systemd/vortex-flatpaks.service" "$raiz/etc/systemd/system/vortex-flatpaks.service"
# Los mismos comandos que instala install.sh (se leen de ahí: con una lista aparte se quedaron fuera 20 y sus
# atajos y menús no hacían nada hasta el primer «vortex actualizar»), más los que solo usa la ISO.
read -ra comandos < <(sed -n 's/^for comando in \(.*\); do$/\1/p' "$RAIZ/install/30-escritorio.sh")
((${#comandos[@]})) || { echo "construir: no encuentro la lista de comandos en install/30-escritorio.sh" >&2; exit 1; }
for c in "${comandos[@]}" vortex-flatpaks vortex-sesion vortex-os-release; do
  install -Dm755 "$RAIZ/bin/$c" "$raiz/usr/local/bin/$c"
done

# Servicios encendidos (en el live y en lo instalado): los mismos que deja install.sh. Van como
# presets de systemd: al instalarse systemd en la imagen se aplican los presets («preset-all») y
# los enlaces sueltos se pierden. networkd y homed se apagan (chocarían con NetworkManager).
mkdir -p "$raiz/etc/systemd/system-preset"
cat >"$raiz/etc/systemd/system-preset/10-vortex.preset" <<'PRESET'
# Vortexine's OS: lo que deja encendido install.sh. fstrim.timer (TRIM semanal) viene apagado en Arch y
# nada más lo enciende: en un SSD con ext4 o xfs no habría TRIM nunca (con btrfs Calamares ya monta
# con discard=async, y ambos juntos no estorban). En discos que no lo soportan no hace nada.
enable NetworkManager.service
enable NetworkManager-wait-online.service
enable NetworkManager-dispatcher.service
enable systemd-resolved.service
enable greetd.service
enable scx_loader.service
enable power-profiles-daemon.service
enable vortex-flatpaks.service
# Termina los drivers de la GPU si la instalación no tuvo red (marca chwd-pendiente; si no hay marca, no corre).
enable vortex-gpu.service
enable fstrim.timer
disable systemd-networkd.service
disable systemd-networkd.socket
disable systemd-networkd-wait-online.service
disable systemd-homed.service
disable ananicy-cpp.service
PRESET
# Solo del live (vortex-post-instalacion lo borra).
cat >"$raiz/etc/systemd/system-preset/05-vortex-live.preset" <<'PRESET'
enable vortex-live.service
enable pacman-init.service
PRESET
# Sin preguntas de primer arranque (systemd-firstboot) en el live: la imagen no tiene machine-id
# a propósito. En lo instalado no hace falta: Calamares pone idioma, zona y machine-id.
ln -sfn /dev/null "$raiz/etc/systemd/system/systemd-firstboot.service"
echo "LANG=C.UTF-8" >"$raiz/etc/locale.conf"
echo "KEYMAP=us" >"$raiz/etc/vconsole.conf"
ln -sfn /usr/share/zoneinfo/UTC "$raiz/etc/localtime"

quiere() { # quiere OBJETIVO UNIDAD [RUTA]
  local d="$raiz/etc/systemd/system/$1.wants"
  mkdir -p "$d"
  ln -sfn "${3:-/usr/lib/systemd/system/$2}" "$d/$2"
}
quiere multi-user NetworkManager.service
quiere multi-user systemd-resolved.service
quiere multi-user scx_loader.service
quiere multi-user power-profiles-daemon.service
quiere multi-user vortex-flatpaks.service /etc/systemd/system/vortex-flatpaks.service
quiere multi-user vortex-gpu.service /etc/systemd/system/vortex-gpu.service
quiere network-online NetworkManager-wait-online.service
ln -sfn /usr/lib/systemd/system/greetd.service "$raiz/etc/systemd/system/display-manager.service"
ln -sfn /usr/lib/systemd/system/NetworkManager-dispatcher.service "$raiz/etc/systemd/system/dbus-org.freedesktop.nm-dispatcher.service"
ln -sfn /usr/lib/systemd/system/systemd-resolved.service "$raiz/etc/systemd/system/dbus-org.freedesktop.resolve1.service"

# Solo para probar la ISO en una VM: VORTEX_ISO_LLAVE_PRUEBA=archivo.pub deja entrar por SSH como
# root (en el live y en lo que se instale con ella) y la ISO se llama «vortexines-os-prueba».
# La ISO que se publica NUNCA lleva esto.
prueba=0
if [[ -n "${VORTEX_ISO_LLAVE_PRUEBA:-}" ]]; then
  prueba=1
  echo openssh >>"$perfil/packages.x86_64"
  install -Dm600 "$VORTEX_ISO_LLAVE_PRUEBA" "$raiz/root/.ssh/authorized_keys"
  quiere multi-user sshd.service
  echo "enable sshd.service" >>"$raiz/etc/systemd/system-preset/05-vortex-live.preset"
  echo "AVISO: ISO DE PRUEBA, con una llave SSH de root. No la publiques." >&2
fi

# El código de Vortex (para «vortex configurar-usuario» y «vortex actualizar»), sin .git ni el
# dueño de quien construye. Solo lo que está en git (con los cambios sin commit): la 4.5.2 copiaba la
# carpeta entera y se llevaba lo que no va en git (rust/target, compilaciones de packaging/, .wrangler,
# tarballs…), por eso pesaba 8.6 GB. Sin git (raro) se copia todo menos eso.
copia="$raiz/usr/share/vortex-os"
mkdir -p "$copia"
if command -v git >/dev/null && git -c safe.directory="$RAIZ" -C "$RAIZ" rev-parse --git-dir >/dev/null 2>&1; then
  # --cached: lo que tiene seguimiento; los borrados sin commit no se copian (tar se quejaría).
  git -c safe.directory="$RAIZ" -C "$RAIZ" ls-files -z --cached |
    while IFS= read -r -d '' f; do [[ -e "$RAIZ/$f" || -L "$RAIZ/$f" ]] && printf '%s\0' "$f"; done |
    tar -C "$RAIZ" --null --no-recursion -T - -cf - | tar -C "$copia" --no-same-owner -xf -
else
  tar -C "$RAIZ" --exclude=./.git --exclude=./iso/out --exclude=./vortex-shell --exclude=./.claude \
    --exclude=./rust/target --exclude=./.wrangler --exclude='*.pkg.tar.*' --exclude='*.tar.gz' -cf - . |
    tar -C "$copia" --no-same-owner -xf -
fi
# Nada de Vortex Reimagined en la ISO pública (es código cerrado, va en su repo privado): si la copia trae su
# código (vortex-licencia, el paquete vortex-reimagined o una carpeta reimagined/), la ISO no se arma. Lo
# que sí va es lo gratis que activa la licencia: la tarjeta de Ajustes, vortex-utiles y la página del
# instalador.
if [[ -n "$(find "$copia" -type d \( -name vortex-licencia -o -name vortex-reimagined -o -name reimagined \) -print -quit)" ]]; then
  echo "construir: la copia del código trae Vortex Reimagined (no va en la ISO pública):" >&2
  find "$copia" -type d \( -name vortex-licencia -o -name vortex-reimagined -o -name reimagined \) >&2
  exit 1
fi

# Para que «vortex actualizar» pueda hacer «git pull», la copia lleva un repo limpio: un clon de
# lo que tiene commit, con origin público (HTTPS) y sin la config local de quien construye. Solo
# si el árbol coincide con HEAD y ese commit ya está publicado; si no, sale sin .git y se avisa.
URL_PUBLICO="https://github.com/MikePianoXD777/vortex-os.git"
git_raiz() { git -c safe.directory="$RAIZ" -C "$RAIZ" --no-optional-locks "$@"; }
if ! command -v git >/dev/null || ! git_raiz rev-parse --git-dir >/dev/null 2>&1; then
  echo "Aviso: no hay git o $RAIZ no es un repo; la ISO sale sin .git y «vortex actualizar» no podrá actualizar Vortex." >&2
elif [[ -n "$(git_raiz status --porcelain --untracked-files=no)" ]]; then   # lo sin seguimiento no va en la copia de git
  echo "Aviso: el árbol tiene cambios sin commit; la ISO sale sin .git (haz commit y reconstruye para incluirlo)." >&2
elif ! rama="$(git_raiz symbolic-ref --short HEAD 2>/dev/null)"; then
  echo "Aviso: HEAD está desprendido (sin rama); la ISO sale sin .git." >&2
else
  cabeza="$(git_raiz rev-parse HEAD)"
  remoto="$(GIT_TERMINAL_PROMPT=0 timeout 30 git ls-remote "$URL_PUBLICO" "refs/heads/$rama" 2>/dev/null | cut -f1 || true)"
  if [[ -z "$remoto" ]]; then
    echo "Aviso: no pude consultar $URL_PUBLICO (¿sin red o sin publicar?); la ISO sale sin .git." >&2
  elif [[ "$remoto" != "$cabeza" ]] && ! git_raiz merge-base --is-ancestor "$cabeza" "$remoto" 2>/dev/null; then
    echo "Aviso: el commit ${cabeza:0:7} no está publicado en la rama $rama de origin; la ISO sale sin .git (haz push y reconstruye)." >&2
  else
    clon="$TRABAJO/clon-git"
    git -c safe.directory="$RAIZ" clone -q --no-checkout --no-local --no-tags --single-branch \
      --branch "$rama" --template= "$RAIZ" "$clon"
    mv "$clon/.git" "$copia/.git"
    rm -rf "$clon"
    git -C "$copia" remote set-url origin "$URL_PUBLICO"
    git -C "$copia" config branch."$rama".remote origin
    git -C "$copia" config branch."$rama".merge "refs/heads/$rama"
    git -C "$copia" config core.fileMode false
    git -C "$copia" reset -q
    rm -rf "$copia/.git/logs" "$copia/.git/ORIG_HEAD" "$copia/.git/FETCH_HEAD"
  fi
fi

# Una ISO de prueba con código que todavía no está publicado: lo instalado no debe correr «vortex actualizar» solo al
# entrar, porque lo «último» de internet es más viejo que lo que trae y lo regresaría. Se marca únicamente si main
# público es un commit de antes de este (sin red, o si no se conoce ese commit, se queda como siempre).
if git_raiz rev-parse --git-dir >/dev/null 2>&1; then
  publicado="$(GIT_TERMINAL_PROMPT=0 timeout 30 git ls-remote "$URL_PUBLICO" refs/heads/main 2>/dev/null | cut -f1 || true)"
  if [[ -n "$publicado" && "$publicado" != "$(git_raiz rev-parse HEAD)" ]] &&
    git_raiz merge-base --is-ancestor "$publicado" HEAD 2>/dev/null; then
    install -Dm644 /dev/null "$raiz/etc/vortex/sin-publicar"
    echo "Aviso: esta ISO va adelante de lo publicado (${publicado:0:7}): lo instalado no se actualiza solo al entrar." >&2
  fi
fi

version="$(sed -n 's/^VORTEX_VERSION="\(.*\)"$/\1/p' "$RAIZ/install/lib.sh")"
printf 'NAME="Vortexine'\''s OS"\nVERSION="%s"\nVORTEX_REPO="/usr/share/vortex-os"\n' "$version" >"$raiz/etc/vortex-release"
# Marca del live: vortex-sesion abre el instalador. vortex-post-instalacion la borra.
install -Dm644 /dev/null "$raiz/etc/vortex/live"
mkdir -p "$raiz/etc/vortex/flatpaks.d"
echo vortex-live >"$raiz/etc/hostname"

# --- Nombre, permisos y menús de arranque ---
sed -i \
  -e 's/^iso_name=.*/iso_name="vortexines-os"/' \
  -e 's/^iso_label=.*/iso_label="VORTEX_$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y%m)"/' \
  -e 's|^iso_publisher=.*|iso_publisher="Vortexine'\''s OS <https://github.com/MikePianoXD777/vortex-os>"|' \
  -e 's/^iso_application=.*/iso_application="Vortexine'\''s OS Live"/' \
  -e '/^file_permissions=(/,/^)/d' \
  "$perfil/profiledef.sh"
# mkarchiso copia airootfs sin conservar los permisos (todo queda en 644): cada ejecutable va en esta lista. Sin
# los dos «entrar», el login gráfico acepta la contraseña y regresa a la misma pantalla (ISO 5.1.8, 22/12/2026).
cat >>"$perfil/profiledef.sh" <<'EOF'
file_permissions=(
  ["/usr/local/bin/"]="0:0:755"
  ["/usr/share/vortex-os/"]="0:0:755"
  ["/usr/share/vortex/greeter/entrar"]="0:0:755"
  ["/usr/share/vortex/greeter/entrar-bloqueado"]="0:0:755"
)
EOF
if ((prueba)); then
  sed -i 's/^iso_name=.*/iso_name="vortexines-os-prueba"/' "$perfil/profiledef.sh"
  echo 'file_permissions+=(["/root"]="0:0:750" ["/root/.ssh"]="0:0:700" ["/root/.ssh/authorized_keys"]="0:0:600")' >>"$perfil/profiledef.sh"
fi
grep -rl 'Arch Linux install medium' "$perfil"/efiboot "$perfil"/syslinux "$perfil"/grub 2>/dev/null |
  xargs -r sed -i 's/Arch Linux install medium/Vortexine'\''s OS/g'
# copytoram=n en todas las entradas: archiso copia el sistema a la RAM si la imagen pesa menos de 4 GiB y
# sobra memoria (casi cualquier PC con 8 GB) y entonces desmonta la USB, y el instalador (unpackfs) ya no
# encuentra /run/archiso/bootmnt/arch/x86_64/airootfs.sfs: «Falló la instalación» (había que editar la
# línea de arranque a mano). En la VM no se veía: desde un CD archiso nunca copia a la RAM. Si otro
# cargador (Ventoy) arma su propia línea, «vortex-post-instalacion imagen» lo salva antes de unpackfs.
entradas="$(grep -rl 'archisobasedir=%INSTALL_DIR%' "$perfil"/efiboot "$perfil"/syslinux "$perfil"/grub 2>/dev/null)"
[[ -n "$entradas" ]] || { echo "No encontré las entradas de arranque de releng (archisobasedir=%INSTALL_DIR%)." >&2; exit 1; }
xargs -r sed -i 's/archisobasedir=%INSTALL_DIR%/& copytoram=n/' <<<"$entradas"
if grep -vq 'copytoram=n' < <(grep -rh 'archisobasedir=' "$perfil"/efiboot "$perfil"/syslinux "$perfil"/grub); then
  echo "Hay entradas de arranque sin copytoram=n (¿cambiaron las plantillas de releng?):" >&2
  grep -rn 'archisobasedir=' "$perfil"/efiboot "$perfil"/syslinux "$perfil"/grub | grep -v 'copytoram=n' >&2
  exit 1
fi

# Miku (vortex-miku): el modelo 3D no va en git ni en el paquete, se pone aquí desde la carpeta
# VORTEX_MIKU_MODELO (modelo.vrm y CREDITO.txt) a /usr/share/vortex-miku/modelo/, 0644 root. Sin
# modelo avisa y sigue: el asistente funciona y la app dice cómo poner uno. Ver iso/miku-modelo.sh.
# shellcheck source=iso/miku-modelo.sh
source "$AQUI/miku-modelo.sh"
miku_poner_modelo "$raiz"
for archivo in "${MIKU_ARCHIVOS[@]}"; do
  echo "file_permissions+=([\"$archivo\"]=\"0:0:644\")" >>"$perfil/profiledef.sh"
done

# --- Secure Boot sin tocar la BIOS: shim (firmado por Microsoft) + la llave de Vortexine's ---
# VORTEX_SB_LLAVE = carpeta con MOK.key, MOK.crt y vortexines.cer (la llave de la ISO; NO va en
# git). La firma va en una copia de mkarchiso: justo después de copiar systemd-boot al arranque
# UEFI, systemd-boot pasa a llamarse grubx64.efi (el que shim abre) firmado con la llave, shim va
# como BOOTx64.EFI, MokManager (mmx64.efi) a su lado, y los kernels quedan firmados. La primera
# vez que el USB arranca con Secure Boot, shim no conoce la llave y abre MokManager: «Enroll key
# from disk» → EFI → vortexines.cer. Sin VORTEX_SB_LLAVE la ISO sale como antes (sin firmar).
mkarchiso_bin=mkarchiso
if [[ -n "${VORTEX_SB_LLAVE:-}" ]]; then
  for f in MOK.key MOK.crt vortexines.cer; do
    [[ -f "$VORTEX_SB_LLAVE/$f" ]] || { echo "Secure Boot: falta $VORTEX_SB_LLAVE/$f" >&2; exit 1; }
  done
  pacman -S --needed --noconfirm sbsigntools mtools >/dev/null
  shim="$(compgen -G "$REPO/shim-signed-*.pkg.tar.*" | grep -v '\.sig$' | sort -V | tail -n 1 || true)"
  [[ -n "$shim" ]] || { echo "Secure Boot: falta shim-signed en el repo [vortex] (corre iso/paquetes.sh)" >&2; exit 1; }
  export VORTEX_SB_DIR="$TRABAJO/secureboot"
  mkdir -p "$VORTEX_SB_DIR"
  chmod 700 "$VORTEX_SB_DIR"
  bsdtar -xf "$shim" -C "$VORTEX_SB_DIR" usr/share/shim-signed/shimx64.efi usr/share/shim-signed/mmx64.efi
  install -m 600 "$VORTEX_SB_LLAVE/MOK.key" "$VORTEX_SB_LLAVE/MOK.crt" "$VORTEX_SB_LLAVE/vortexines.cer" "$VORTEX_SB_DIR/"
  mkarchiso_bin="$TRABAJO/mkarchiso"
  cat >"$TRABAJO/secureboot.sh" <<'SBEOF'
# Vortexine's OS: Secure Boot con shim (lo agrega iso/construir.sh).
_vortex_firmar() {
    sbsign --key "${VORTEX_SB_DIR}/MOK.key" --cert "${VORTEX_SB_DIR}/MOK.crt" --output "$1.firmado" "$1" &&
        mv -f -- "$1.firmado" "$1"
}
_vortex_secureboot() {
    local k
    _msg_info "Vortexine's OS: arranque con shim y firmas para Secure Boot..."
    install -m 0644 -- "${isofs_dir}/EFI/BOOT/BOOTx64.EFI" "${isofs_dir}/EFI/BOOT/grubx64.efi"
    _vortex_firmar "${isofs_dir}/EFI/BOOT/grubx64.efi" || exit 1
    install -m 0644 -- "${VORTEX_SB_DIR}/usr/share/shim-signed/shimx64.efi" "${isofs_dir}/EFI/BOOT/BOOTx64.EFI"
    install -m 0644 -- "${VORTEX_SB_DIR}/usr/share/shim-signed/mmx64.efi" "${isofs_dir}/EFI/BOOT/mmx64.efi"
    install -m 0644 -- "${VORTEX_SB_DIR}/vortexines.cer" "${isofs_dir}/EFI/vortexines.cer"
    for k in "${boot_dir}/vmlinuz-"* "${isofs_dir}/${install_dir}/boot/${arch}/vmlinuz-"*; do
        [[ -e "$k" ]] || continue
        _vortex_firmar "$k" || exit 1
    done
    _msg_info "Done!"
}
SBEOF
  awk -v sb="$TRABAJO/secureboot.sh" '
    /^_make_bootmode_uefi\.systemd-boot\(\) \{$/ { while ((getline l < sb) > 0) print l; antes++ }
    { print }
    /_make_common_bootmode_uefi\.systemd-boot_copy_files "\$\{uefi_arch\[\$arch\]\}"/ && !hecho { print "    _vortex_secureboot"; hecho = 1 }
    END { if (antes != 1 || !hecho) exit 1 }' "$(command -v mkarchiso)" >"$mkarchiso_bin" ||
    { echo "Secure Boot: esta versión de mkarchiso no se dejó modificar (¿cambió archiso?)" >&2; exit 1; }
  chmod 755 "$mkarchiso_bin"
fi

"$mkarchiso_bin" -v -w "$TRABAJO/work" -o "$SALIDA" "$perfil"
rm -rf "$TRABAJO"
ls -la "$SALIDA"

# shellcheck shell=bash
paso "Sistema base: kernel CachyOS, drivers y ajustes"

mapfile -t pkgs < <(leer_paquetes "$VORTEX_DIR/packages/sistema.txt"; leer_paquetes "$VORTEX_DIR/packages/extra.txt")
instalar_pacman "${pkgs[@]}"

# Las laptops Intel desde ~2019 usan SOF: sin su firmware no hay tarjeta de sonido.
if tiene lspci && lspci -nn 2>/dev/null | grep -Ei '(audio device|multimedia audio)' | grep -q '\[8086:'; then
  instalar_pacman sof-firmware
fi

# --- Gestor de arranque ---
# El kernel original de Arch se queda como respaldo; el de CachyOS va primero.
# /boot suele ser 0700 root (la ESP de archinstall), así que todo se revisa con sudo.
# En --prueba no se pide contraseña: sin sudo ya autenticado, no se puede revisar.
puedo_revisar=1
if [[ "$VORTEX_DRY_RUN" == 1 ]] && ! sudo -n true 2>/dev/null; then puedo_revisar=0; fi

grub_dir=""
if ((!VORTEX_ES_CACHYOS && puedo_revisar)) && tiene grub-mkconfig; then
  for d in /boot/grub /efi/grub /boot/efi/grub; do
    if sudo test -d "$d"; then grub_dir="$d"; break; fi
  done
fi

if ((VORTEX_ES_CACHYOS)); then
  bien "CachyOS ya arranca con su kernel"
elif ((!puedo_revisar)); then
  info "Prueba sin sudo activo: no reviso el gestor de arranque (en la instalación real sí)."
elif [[ -n "$grub_dir" ]]; then
  srun grub-mkconfig -o "$grub_dir/grub.cfg"
  bien "GRUB actualizado"
elif tiene bootctl && sudo bootctl is-installed >/dev/null 2>&1; then
  # Las entradas están en la ESP o, si hay una partición XBOOTLDR, en esa.
  entradas="" base="" ya_hay=0
  for raiz in "$(sudo bootctl -x 2>/dev/null || true)" "$(sudo bootctl -p 2>/dev/null || true)"; do
    [[ -n "$raiz" ]] || continue
    # La entrada que crea este mismo paso (vortex-os.conf) también cuenta: así es idempotente.
    if sudo ls "$raiz/loader/entries" 2>/dev/null | grep -qE 'cachyos|^vortex-os\.conf$'; then ya_hay=1; break; fi
    if [[ -z "$base" ]]; then
      candidata="$(sudo ls "$raiz/loader/entries" 2>/dev/null | grep -v -e fallback -e '^vortex-os\.conf$' | head -1 || true)"
      if [[ -n "$candidata" ]]; then entradas="$raiz/loader/entries" base="$candidata"; fi
    fi
  done
  if ((ya_hay)); then
    bien "systemd-boot ya tiene una entrada con linux-cachyos"
  elif [[ -n "$base" ]]; then
    # Copia la entrada actual y le cambia el kernel por linux-cachyos.
    run sudo sh -c "sed -e 's/^title.*/title   Vortexine'\''s OS/' \
      -e 's/vmlinuz-linux[^ ]*/vmlinuz-linux-cachyos/' \
      -e 's/initramfs-linux[^ ]*\\.img/initramfs-linux-cachyos.img/' \
      '$entradas/$base' > '$entradas/vortex-os.conf'"
    srun bootctl set-default vortex-os.conf
    bien "Entrada de systemd-boot «Vortexine's OS» creada"
  else
    aviso "No encontré entradas de systemd-boot (¿imagen unificada?); agrega linux-cachyos a mano."
  fi
elif tiene limine-update || tiene limine-mkinitcpio; then
  bien "Limine se actualiza solo con el hook de mkinitcpio"
else
  aviso "No reconocí tu gestor de arranque: agrega el kernel linux-cachyos a mano."
fi

# La ESP (vfat) de archinstall se monta con fmask=0022: todos pueden leer la semilla
# aleatoria del arranque y systemd lo avisa en cada inicio («world accessible, which is
# a security hole»). Con 0077 solo root la lee; nada más cambia.
for esp in /boot /efi /boot/efi; do
  [[ "$(findmnt -n -o FSTYPE "$esp" 2>/dev/null)" == vfat ]] || continue
  [[ "$(findmnt -n -o OPTIONS "$esp")" == *fmask=0022* ]] || continue
  srun sed -i -E "\\|^[^#][^[:space:]]*[[:space:]]+${esp}[[:space:]]+vfat[[:space:]]| { s/fmask=0022/fmask=0077/; s/dmask=0022/dmask=0077/ }" /etc/fstab
  # vfat no cambia la máscara con «remount»: se desmonta y se vuelve a montar (systemd
  # tiene que releer el fstab antes).
  srun systemctl daemon-reload
  if srun umount "$esp" && srun mount "$esp"; then
    bien "Partición de arranque $esp solo legible por root"
  else
    aviso "No pude volver a montar $esp; los permisos nuevos se aplican al reiniciar."
  fi
done

# --- Drivers de GPU ---
# chwd (de CachyOS) detecta NVIDIA/AMD/Intel, híbridas y portátiles.
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run sudo chwd -a
else
  sudo chwd -a || aviso "chwd no pudo instalar los drivers: revisa con «chwd --list»."
  # ¿Una NVIDIA se quedó sin módulo? Se compila o se regresa a nouveau: si no, arrancaría en negro.
  sudo "$VORTEX_DIR/iso/airootfs/usr/local/bin/vortex-gpu" comprobar || aviso "No pude comprobar el driver de NVIDIA."
fi

# --- Ajustes propios (encima de cachyos-settings) ---
escribir_sistema /etc/sysctl.d/90-vortex.conf <"$VORTEX_DIR/config/sistema/sysctl.conf"
# Vortex: memoria sin tirones (THP y MGLRU no son sysctl: van por systemd-tmpfiles).
# thp.conf lleva el mismo nombre que el de cachyos-settings para reemplazarlo.
escribir_sistema /etc/tmpfiles.d/thp.conf <"$VORTEX_DIR/config/sistema/thp.conf"
escribir_sistema /etc/tmpfiles.d/90-vortex-mglru.conf <"$VORTEX_DIR/config/sistema/mglru.conf"
# Se aplican ya (el reinicio del final también lo haría); --boot porque las líneas
# «w!» de THP solo corren con él. Si fallan no se aborta.
srun sysctl -q -p /etc/sysctl.d/90-vortex.conf || aviso "no pude aplicar los sysctl ahora; se aplican al reiniciar"
srun systemd-tmpfiles --boot --create /etc/tmpfiles.d/thp.conf /etc/tmpfiles.d/90-vortex-mglru.conf \
  || aviso "no pude aplicar THP/MGLRU ahora; se aplican al reiniciar"
escribir_sistema /etc/systemd/journald.conf.d/90-vortex.conf <"$VORTEX_DIR/config/sistema/journald.conf"
# Vortex 3.3.4: el Wi-Fi MediaTek (ASUS Vivobook Go…) se cae con el ahorro de energía: se apaga solo en
# esas tarjetas (PCIe 14c3, clase de red, o SDIO 037a). «vortex actualizar» hace lo mismo en las viejas.
for d in /sys/bus/pci/devices/* /sys/bus/sdio/devices/*; do
  v="$(cat "$d/vendor" 2>/dev/null)" || continue
  if [[ "$v" == 0x037a || ( "$v" == 0x14c3 && "$(cat "$d/class" 2>/dev/null)" == 0x0280* ) ]]; then
    escribir_sistema /etc/NetworkManager/conf.d/90-vortex-wifi-mediatek.conf <"$VORTEX_DIR/config/sistema/wifi-mediatek.conf"
    break
  fi
done
escribir_sistema /etc/scx_loader.toml <"$VORTEX_DIR/config/sistema/scx_loader.toml"

# --- Pantalla de inicio (4.0): directo a Vortex Shell, que arranca bloqueado ---
# Con «iniciar sesión automáticamente» se entra sin contraseña; si no, la contraseña se pone en el
# bloqueo del shell. «vortex inicio-sistema» instala el login gráfico (al cerrar sesión), la animación de
# arranque (Plymouth) y completa la config de greetd (respeta el [initial_session] de aquí abajo).
greetd_conf="$(cat "$VORTEX_DIR/config/sistema/greetd.toml")"
if ((VORTEX_AUTOLOGIN)); then
  printf -v greetd_conf '%s\n\n[initial_session]\ncommand = "/usr/share/vortex/greeter/entrar"\nuser = "%s"' "$greetd_conf" "$USER"
fi
escribir_sistema /etc/greetd/config.toml <<<"$greetd_conf"
# Antes de Plymouth: el teclado con el que se pide la contraseña del disco cifrado (si no, sale «us»).
srun "$VORTEX_DIR/iso/airootfs/usr/local/bin/vortex-post-instalacion" teclado || true
"$VORTEX_DIR/bin/vortex" inicio-sistema || aviso "no pude instalar la pantalla de inicio de la 4.0"
# greetd se enciende al final de 30-escritorio.sh, cuando el escritorio ya está: si la instalación se corta antes,
# la PC sigue arrancando como estaba (y no en un login que no lleva a ningún lado).

# --- Servicios: solo lo que hace falta ---
srun systemctl enable NetworkManager.service scx_loader.service
# bluez no viene en las listas: sin él, «enable bluetooth.service» abortaría el instalador.
if tiene_bluetooth; then
  instalar_pacman bluez bluez-utils
  srun systemctl enable bluetooth.service
fi
# Servicios que otras distros traen encendidos. En una instalación nueva no existen;
# si ya estaban, se pregunta (cups = impresoras, avahi = descubrir equipos en la red).
for s in cups.service avahi-daemon.service ModemManager.service; do
  if systemctl is-enabled "$s" >/dev/null 2>&1 && preguntar "¿Desactivar ${s%.service}?" n; then
    srun systemctl disable --now "$s"
  fi
done

# cachyos-settings enciende servicios que aquí sobran (no se quita el paquete).
# En una CachyOS que ya usabas se pregunta; en una instalación nueva se apagan.
apagar_de_cachyos() {
  local servicio="$1" motivo="$2"
  systemctl is-enabled "$servicio" >/dev/null 2>&1 || return 0
  if ((VORTEX_ES_CACHYOS)) && ! preguntar "¿Desactivar ${servicio%.service} ($motivo)?" n; then
    return 0
  fi
  srun systemctl disable --now "$servicio"
  info "Desactivado ${servicio%.service}: $motivo"
}
# scx_lavd ya reparte la CPU; las reglas de nice de ananicy sobran (~15 MB de RAM).
apagar_de_cachyos ananicy-cpp.service "scx_lavd ya planifica"
# systemd-resolved NO se apaga: cachyos-settings configura NetworkManager con
# dns=systemd-resolved (resolv.conf apunta a 127.0.0.53); sin él no habría DNS.
# oomd sí ayuda con poca RAM: se queda en equipos de menos de 8 GB. Una laptop de 8 GB reporta menos de
# 8000 MB (el firmware y la gráfica integrada se quedan con una parte): el corte va en 7000.
# Se enmascara porque «disable» no basta: user-.slice lo pide y arrancaba solo. Mata scopes completos.
if (($(ram_mb) >= 7000)); then
  if ! ((VORTEX_ES_CACHYOS)) || preguntar "¿Desactivar systemd-oomd (cierra apps completas)?" n; then
    srun systemctl mask --now systemd-oomd.service systemd-oomd.socket
    info "systemd-oomd enmascarado: el kernel se encarga si falta memoria"
  fi
fi
# Si falta memoria y el kernel mata un proceso de una app, que no se cierre la app entera.
escribir_sistema /etc/systemd/user.conf.d/90-vortex-oom.conf <"$VORTEX_DIR/config/sistema/oom-usuario.conf"
bien "Servicios mínimos activados"

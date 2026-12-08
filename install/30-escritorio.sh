# shellcheck shell=bash
paso "Escritorio: Hyprland + el shell de Vortex (Serpantinum)"

# Comandos de Vortex para todos (también para los atajos de Hyprland). Son copias y no
# enlaces: lo que está en /usr/local/bin no debe poder cambiarlo el usuario sin sudo.
for comando in vortex vortex-bench vortex-mcp vortex-gestor vortex-otaku vortex-pantallas vortex-limpiar vortex-captura vortex-usb vortex-texto vortex-arreglar vortex-onedrive vortex-restore vortex-mods vortex-clips vortex-partida vortex-camara vortex-exe vortex-tareas vortex-enlace vortex-pdf vortex-reporte vortex-memoria vortex-disco vortex-sesiones vortex-guardados vortex-ia vortex-qr vortex-dictar vortex-bt-agente vortex-android vortex-cerrar-app vortex-firmar; do
  srun install -Dm755 "$VORTEX_DIR/bin/$comando" "/usr/local/bin/$comando"
done

# Gestor de recursos automático: prioridad a la ventana enfocada, modo juego solo al abrir
# un juego y respuesta a la presión de memoria. Su ayudante en C (escucha a Hyprland y al
# kernel sin despertar la CPU) se compila aquí; el compilador viene en base-devel (paso 10).
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run cc -O2 -s -o /usr/local/bin/vortex-eventos "$VORTEX_DIR/src/vortex-eventos.c"
else
  tmp_eventos="$(mktemp -d)"
  if cc -O2 -s -o "$tmp_eventos/vortex-eventos" "$VORTEX_DIR/src/vortex-eventos.c"; then
    srun install -Dm755 "$tmp_eventos/vortex-eventos" /usr/local/bin/vortex-eventos
  else
    aviso "No se pudo compilar vortex-eventos: el gestor de recursos automático no funcionará"
  fi
  rm -rf "$tmp_eventos"
fi
escribir_sistema /etc/systemd/user/vortex-gestor.service <"$VORTEX_DIR/config/systemd/vortex-gestor.service"
if [[ "$VORTEX_DRY_RUN" != 1 ]]; then
  # Si ya estaba corriendo (reinstalación), que tome la versión nueva.
  systemctl --user daemon-reload 2>/dev/null && systemctl --user try-restart vortex-gestor.service 2>/dev/null || true
fi
bien "Gestor de recursos automático instalado (vortex gestor estado)"

# Audio con PipeWire: si otro paquete trae jack2 primero, choca con pipewire-jack y pacman
# no lo resuelve solo con --noconfirm.
if pacman -Qq jack2 >/dev/null 2>&1; then
  srun pacman -Rdd --noconfirm jack2
fi
# Lo mismo con PulseAudio (p. ej. archinstall con «Audio: pulseaudio»): pipewire-pulse choca
# con él y, con --noconfirm, pacman responde «no» a «¿Eliminar pulseaudio?».
mapfile -t pulse < <(pacman -Qq pulseaudio pulseaudio-bluetooth pulseaudio-alsa pulseaudio-jack \
  pulseaudio-zeroconf pulseaudio-lirc pulseaudio-rtp pulseaudio-equalizer 2>/dev/null || true)
if ((${#pulse[@]})); then
  info "Se reemplaza PulseAudio por PipeWire: ${pulse[*]}"
  srun pacman -Rdd --noconfirm "${pulse[@]}"
fi
instalar_pacman pipewire pipewire-pulse pipewire-alsa pipewire-jack wireplumber

# Vortex 0.1 usaba Caelestia: se quita (y su quickshell-git o noctalia-qs) para que
# entre el quickshell de los repos que usa Serpantinum.
mapfile -t viejos < <(pacman -Qq caelestia-shell caelestia-cli quickshell-git noctalia-qs 2>/dev/null || true)
if ((${#viejos[@]})); then
  info "Se quita el shell anterior: ${viejos[*]}"
  srun pacman -Rdd --noconfirm "${viejos[@]}"
fi

mapfile -t pkgs < <(leer_paquetes "$VORTEX_DIR/packages/escritorio.txt")
instalar_pacman "${pkgs[@]}"

# El shell: Serpantinum con los parches de Vortex, empaquetado desde shell/ de este repo.
# Antes van serpantinum-core (el demonio y la CLI en Rust que el shell 2.5 necesita para casi todo) y
# serpantinum-gamma (la luz azul): se COMPILAN desde su código fuente, sin binarios ya hechos.
# makepkg instala solo las dependencias (todas de los repos oficiales).
for paquete in serpantinum-core serpantinum-gamma vortex-shell; do
  if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
    run makepkg -sif --noconfirm "(en $VORTEX_DIR/packaging/$paquete)"
  else
    (cd "$VORTEX_DIR/packaging/$paquete" && con_reintentos makepkg -sif --noconfirm) \
      || error "No se pudo construir $paquete (packaging/$paquete)"
    rm -rf "$VORTEX_DIR/packaging/$paquete/"{pkg,src} "$VORTEX_DIR/packaging/$paquete/"*.pkg.tar.*
  fi
done
bien "Shell de Vortex instalado"

# Vortexine's Shop: la tienda de apps (Flathub, se instalan para tu usuario sin contraseña).
# Igual que el shell: empaquetada desde apps/shop de este repo; sus dependencias son de los repos.
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run makepkg -sif --noconfirm "(en $VORTEX_DIR/packaging/vortex-shop)"
else
  if (cd "$VORTEX_DIR/packaging/vortex-shop" && con_reintentos makepkg -sif --noconfirm); then
    bien "Vortexine's Shop instalada (vortex-shop)"
  else
    aviso "No se pudo instalar Vortexine's Shop (packaging/vortex-shop): sigues sin la tienda de apps"
  fi
  rm -rf "$VORTEX_DIR/packaging/vortex-shop/"{pkg,src} "$VORTEX_DIR/packaging/vortex-shop/"*.pkg.tar.*
fi
# Vortex App Installer (1.10): abre lo que descargas y lo instala o descomprime sin terminal. Las
# asociaciones de archivos las pone «vortex primer-inicio»/«vortex actualizar» (asociar_app_installer).
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run makepkg -sif --noconfirm "(en $VORTEX_DIR/packaging/vortex-app-installer)"
else
  if (cd "$VORTEX_DIR/packaging/vortex-app-installer" && con_reintentos makepkg -sif --noconfirm); then
    bien "Vortex App Installer instalado (vortex-app-installer)"
  else
    aviso "No se pudo instalar Vortex App Installer (packaging/vortex-app-installer)"
  fi
  rm -rf "$VORTEX_DIR/packaging/vortex-app-installer/"{pkg,src} "$VORTEX_DIR/packaging/vortex-app-installer/"*.pkg.tar.*
fi
# Vortex Player (2.0): música a la máxima calidad (FLAC, YouTube Music, Spotify, LDAC).
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run makepkg -sif --noconfirm "(en $VORTEX_DIR/packaging/vortex-player)"
else
  if (cd "$VORTEX_DIR/packaging/vortex-player" && con_reintentos makepkg -sif --noconfirm); then
    bien "Vortex Player instalado (vortex-player)"
  else
    aviso "No se pudo instalar Vortex Player (packaging/vortex-player)"
  fi
  rm -rf "$VORTEX_DIR/packaging/vortex-player/"{pkg,src} "$VORTEX_DIR/packaging/vortex-player/"*.pkg.tar.*
fi
# Vortexine Task Manager (2.3): el administrador de tareas (Ctrl+Shift+Esc).
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run makepkg -sif --noconfirm "(en $VORTEX_DIR/packaging/vortex-task-manager)"
else
  if (cd "$VORTEX_DIR/packaging/vortex-task-manager" && con_reintentos makepkg -sif --noconfirm); then
    bien "Vortexine Task Manager instalado (vortex-task-manager)"
  else
    aviso "No se pudo instalar Vortexine Task Manager (packaging/vortex-task-manager)"
  fi
  rm -rf "$VORTEX_DIR/packaging/vortex-task-manager/"{pkg,src} "$VORTEX_DIR/packaging/vortex-task-manager/"*.pkg.tar.*
fi
# 4.0: los programas ya reescritos en Rust (por ahora, el agente de Bluetooth). Si no compila, se queda
# el de Python: nada se pierde.
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run makepkg -sif --noconfirm "(en $VORTEX_DIR/packaging/vortex-rust)"
else
  if (cd "$VORTEX_DIR/packaging/vortex-rust" && con_reintentos makepkg -sif --noconfirm); then
    bien "Programas en Rust instalados (vortex-rust)"
  else
    aviso "No se pudieron compilar los programas en Rust (packaging/vortex-rust): se usan los de Python"
  fi
  rm -rf "$VORTEX_DIR/packaging/vortex-rust/"{pkg,src} "$VORTEX_DIR/packaging/vortex-rust/"*.pkg.tar.*
fi
# 5.1.8: memoria de respaldo en disco (después de zram) en PCs de 16 GB o menos: que no se congelen sin RAM.
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run vortex-utiles swap poner
elif command -v vortex-utiles >/dev/null && vortex-utiles swap hace-falta >/dev/null 2>&1; then
  srun vortex-utiles swap poner || aviso "No se pudo poner la memoria de respaldo en disco (vortex swap estado)"
fi
# Vortex Web: el navegador ligero (Rust + WebKitGTK). Si no compila, se queda Firefox: nada se pierde.
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run makepkg -sif --noconfirm "(en $VORTEX_DIR/packaging/vortex-web)"
else
  if (cd "$VORTEX_DIR/packaging/vortex-web" && con_reintentos makepkg -sif --noconfirm); then
    bien "Vortex Web instalado"
  else
    aviso "No se pudo compilar Vortex Web (packaging/vortex-web): se queda Firefox"
  fi
  rm -rf "$VORTEX_DIR/packaging/vortex-web/"{pkg,src} "$VORTEX_DIR/packaging/vortex-web/"*.pkg.tar.*
fi
# Vortexine Video (2.7): la cámara, como la de Windows.
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run makepkg -sif --noconfirm "(en $VORTEX_DIR/packaging/vortex-video)"
else
  if (cd "$VORTEX_DIR/packaging/vortex-video" && con_reintentos makepkg -sif --noconfirm); then
    bien "Vortexine Video instalado (vortex-video)"
  else
    aviso "No se pudo instalar Vortexine Video (packaging/vortex-video)"
  fi
  rm -rf "$VORTEX_DIR/packaging/vortex-video/"{pkg,src} "$VORTEX_DIR/packaging/vortex-video/"*.pkg.tar.*
fi
# Vortexine Shared (2.7): pasar archivos a otra compu, cerca o lejos.
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run makepkg -sif --noconfirm "(en $VORTEX_DIR/packaging/vortex-shared)"
else
  if (cd "$VORTEX_DIR/packaging/vortex-shared" && con_reintentos makepkg -sif --noconfirm); then
    bien "Vortexine Shared instalado (vortex-shared)"
  else
    aviso "No se pudo instalar Vortexine Shared (packaging/vortex-shared)"
  fi
  rm -rf "$VORTEX_DIR/packaging/vortex-shared/"{pkg,src} "$VORTEX_DIR/packaging/vortex-shared/"*.pkg.tar.*
fi
# Vortexine Connect: entrar a redes abiertas de viaje y cifrar con Cloudflare WARP.
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run makepkg -sif --noconfirm "(en $VORTEX_DIR/packaging/vortex-connect)"
else
  if (cd "$VORTEX_DIR/packaging/vortex-connect" && con_reintentos makepkg -sif --noconfirm); then
    bien "Vortexine Connect instalado (vortex-connect)"
  else
    aviso "No se pudo instalar Vortexine Connect (packaging/vortex-connect)"
  fi
  rm -rf "$VORTEX_DIR/packaging/vortex-connect/"{pkg,src} "$VORTEX_DIR/packaging/vortex-connect/"*.pkg.tar.*
fi
# La luz nocturna ya no pide nada del AUR: la hace serpantinum-gamma (arriba, compilado desde su fuente).

# Lo de tu usuario (Hyprland, teclado, fondos, ajustes del shell, kitty, gestor): va en
# usuario.sh porque la ISO lo corre aparte, en el primer inicio de cada usuario nuevo.
# shellcheck source=install/usuario.sh
source "$VORTEX_DIR/install/usuario.sh"

# El panel del sistema cambia el perfil de energía (rendimiento/equilibrado/ahorro).
# Con «tuned» (archinstall) el perfil lo da tuned-ppd y no existe esa unidad.
if systemctl list-unit-files power-profiles-daemon.service 2>/dev/null | grep -q '^power-profiles-daemon'; then
  srun systemctl enable power-profiles-daemon.service
else
  info "power-profiles-daemon no está instalado (¿tuned-ppd?); se deja el control de energía como esté"
fi

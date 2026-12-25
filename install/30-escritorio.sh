# shellcheck shell=bash
paso "Escritorio: Hyprland + el shell de Vortex (Serpantinum)"

# Comandos de Vortex para todos (también para los atajos de Hyprland). Son copias y no
# enlaces: lo que está en /usr/local/bin no debe poder cambiarlo el usuario sin sudo.
for comando in vortex vortex-bench vortex-mcp vortex-gestor vortex-otaku vortex-pantallas vortex-limpiar vortex-captura vortex-usb vortex-texto vortex-arreglar vortex-onedrive vortex-restore vortex-mods vortex-clips vortex-partida vortex-camara vortex-exe vortex-tareas vortex-enlace vortex-pdf vortex-reporte vortex-memoria vortex-disco vortex-sesiones vortex-guardados vortex-ia vortex-qr vortex-dictar vortex-bt-agente vortex-android vortex-cerrar-app vortex-firmar vortex-terminal; do
  srun install -Dm755 "$VORTEX_DIR/bin/$comando" "/usr/local/bin/$comando"
done

# Gestor de recursos automático: prioridad a la ventana enfocada, modo juego solo al abrir
# un juego y respuesta a la presión de memoria. El programa (vortex-gestor-rs) viene en vortex-rust.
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
# También antes, vortex-rust (4.0): los programas ya reescritos en Rust. Sin él no hay shell (usa vortex-shell-rs) y
# la tienda y las demás apps no abren: sus lanzadores solo ejecutan el binario de Rust.
# makepkg instala solo las dependencias (todas de los repos oficiales).
# Compilar esto con poca RAM necesita la memoria comprimida (zram), que en un Arch recién instalado todavía no
# está encendida: la acaba de instalar el paso anterior.
if [[ "$VORTEX_DRY_RUN" != 1 ]] && ! swapon --show=NAME --noheadings 2>/dev/null | grep -q zram; then
  sudo systemctl daemon-reload || true
  sudo systemctl start systemd-zram-setup@zram0.service 2>/dev/null \
    || info "No se pudo encender zram ahora; se enciende al reiniciar"
fi
# Si algo de esto no compila NO se aborta: antes la instalación se paraba aquí, a medias. Se instala el shell con
# lo que haya, y al final se dice qué faltó.
for paquete in serpantinum-core serpantinum-gamma vortex-rust; do
  instalar_propio "$paquete" || aviso "No se pudo construir $paquete (packaging/$paquete)"
done
if ((${#FALTAN_PROPIOS[@]} == 0)); then
  instalar_propio vortex-shell || error "No se pudo instalar el escritorio (packaging/vortex-shell)"
  bien "Shell de Vortex y programas en Rust instalados"
else
  instalar_shell_incompleto "${FALTAN_PROPIOS[@]}" || error "No se pudo instalar el escritorio (packaging/vortex-shell)"
  aviso "El escritorio quedó instalado, pero le falta: ${FALTAN_PROPIOS[*]}"
fi

# Vortexine's Shop: la tienda de apps (Flathub, se instalan para tu usuario sin contraseña).
# Igual que el shell: empaquetada desde apps/shop de este repo (el programa, en Rust, lo trae vortex-rust);
# sus dependencias son de los repos.
if instalar_propio vortex-shop; then
  bien "Vortexine's Shop instalada (vortex-shop)"
else
  aviso "No se pudo instalar Vortexine's Shop (packaging/vortex-shop): sigues sin la tienda de apps"
fi
# Vortex App Installer (1.10): abre lo que descargas y lo instala o descomprime sin terminal. Las
# asociaciones de archivos las pone «vortex primer-inicio»/«vortex actualizar» (asociar_app_installer).
if instalar_propio vortex-app-installer; then
  bien "Vortex App Installer instalado (vortex-app-installer)"
else
  aviso "No se pudo instalar Vortex App Installer (packaging/vortex-app-installer)"
fi
# Vortex Player (2.0): música a la máxima calidad (FLAC, YouTube Music, Spotify, LDAC).
if instalar_propio vortex-player; then
  bien "Vortex Player instalado (vortex-player)"
else
  aviso "No se pudo instalar Vortex Player (packaging/vortex-player)"
fi
# Vortexine Task Manager (2.3): el administrador de tareas (Ctrl+Shift+Esc).
if instalar_propio vortex-task-manager; then
  bien "Vortexine Task Manager instalado (vortex-task-manager)"
else
  aviso "No se pudo instalar Vortexine Task Manager (packaging/vortex-task-manager)"
fi
# 5.1.8: memoria de respaldo en disco (después de zram) en PCs de 16 GB o menos: que no se congelen sin RAM.
if [[ "$VORTEX_DRY_RUN" == 1 ]]; then
  run vortex-utiles swap poner
elif command -v vortex-utiles >/dev/null && vortex-utiles swap hace-falta >/dev/null 2>&1; then
  srun vortex-utiles swap poner || aviso "No se pudo poner la memoria de respaldo en disco (vortex swap estado)"
fi
# Vortex Web: el navegador ligero (Rust + WebKitGTK). Si no compila, se queda Firefox: nada se pierde.
if instalar_propio vortex-web; then
  bien "Vortex Web instalado"
else
  aviso "No se pudo compilar Vortex Web (packaging/vortex-web): se queda Firefox"
fi
# Vortexine Video (2.7): la cámara, como la de Windows.
if instalar_propio vortex-video; then
  bien "Vortexine Video instalado (vortex-video)"
else
  aviso "No se pudo instalar Vortexine Video (packaging/vortex-video)"
fi
# Vortexine Shared (2.7): pasar archivos a otra compu, cerca o lejos.
if instalar_propio vortex-shared; then
  bien "Vortexine Shared instalado (vortex-shared)"
else
  aviso "No se pudo instalar Vortexine Shared (packaging/vortex-shared)"
fi
# Vortexine Connect: entrar a redes abiertas de viaje y cifrar con Cloudflare WARP.
if instalar_propio vortex-connect; then
  bien "Vortexine Connect instalado (vortex-connect)"
else
  aviso "No se pudo instalar Vortexine Connect (packaging/vortex-connect)"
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

# --- La pantalla de inicio, ahora que ya hay a dónde entrar (su configuración la dejó 20-sistema.sh) ---
dm_actual="$(basename "$(readlink -f /etc/systemd/system/display-manager.service 2>/dev/null)" 2>/dev/null || true)"
if [[ -z "$dm_actual" || "$dm_actual" == greetd.service || "$dm_actual" == display-manager.service ]]; then
  srun systemctl enable greetd.service
elif preguntar "Ya usas ${dm_actual%.service}. ¿Cambiarlo por greetd (más ligero)?" n; then
  srun systemctl disable "$dm_actual"
  srun systemctl enable greetd.service
else
  info "Se queda ${dm_actual%.service} como pantalla de inicio."
fi

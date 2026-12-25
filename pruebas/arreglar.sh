#!/usr/bin/env bash
# shellcheck disable=SC2015
# Prueba de vortex-arreglar (1.9, «Algo no funciona») con un equipo falso: pactl, nmcli, systemctl,
# timedatectl, df, pgrep, rfkill y pkexec de mentira en un PATH temporal, un /sys falso (VORTEX_SYS)
# y el candado de pacman en una raíz falsa (VORTEX_RAIZ). No toca el sonido, la red ni nada de verdad.
#
#   pruebas/arreglar.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-arreglar-prueba.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }

mkdir -p "$T/bin" "$T/home" "$T/sys/class/bluetooth/hci0" "$T/sys/class/ieee80211/phy0" \
  "$T/sys/class/rfkill/rfkill0" "$T/sys/class/rfkill/rfkill1" "$T/raiz/var/lib/pacman"
echo bluetooth >"$T/sys/class/rfkill/rfkill0/type"
echo wlan >"$T/sys/class/rfkill/rfkill1/type"

# El estado del equipo falso: variables que leen los programas de mentira.
normal() {
  cat >"$T/estado" <<'FIN'
PACTL_OK=1 SINK=alsa_output.pci MUTE=no VOL=80 SRC=alsa_input.usb SRC_MUTE=no SRC_VOL=100
RED=enabled CONEX=full DISPOSITIVO="ethernet:connected:Cable" WIFI=enabled
BT_ACTIVO=1 USO=40 NTP=yes PACMAN_CORRE=0 FALLAS=""
FIN
  echo 0 >"$T/sys/class/rfkill/rfkill0/soft"; echo 0 >"$T/sys/class/rfkill/rfkill0/hard"
  echo 0 >"$T/sys/class/rfkill/rfkill1/soft"; echo 0 >"$T/sys/class/rfkill/rfkill1/hard"
  rm -f "$T/raiz/var/lib/pacman/db.lck"
}
cambiar() { echo "$*" >>"$T/estado"; }

falso() { # NOMBRE CUERPO
  printf '#!/usr/bin/env bash\n. "%s/estado"\necho "%s $*" >>"%s/registro"\n%s\n' "$T" "$1" "$T" "$2" >"$T/bin/$1"
  chmod +x "$T/bin/$1"
}
falso pactl '
case "$1" in
  info) ((PACTL_OK)) ;;
  get-default-sink) echo "$SINK" ;;
  get-default-source) echo "$SRC" ;;
  get-sink-mute) echo "Mute: $MUTE" ;;
  get-source-mute) echo "Mute: $SRC_MUTE" ;;
  get-sink-volume) echo "Volume: front-left: 1 /  $VOL% / 0 dB" ;;
  get-source-volume) echo "Volume: front-left: 1 /  $SRC_VOL% / 0 dB" ;;
  -f) echo "[{\"name\": \"$SINK\", \"description\": \"Bocinas de prueba\"}]" ;;
esac'
falso nmcli '
case "$*" in
  networking) echo "$RED" ;;
  "networking connectivity check") echo "$CONEX" ;;
  "-t -f TYPE,STATE,CONNECTION device") echo "$DISPOSITIVO" ;;
  "radio wifi") echo "$WIFI" ;;
esac'
falso systemctl '
case "$*" in
  "is-active --quiet bluetooth") ((BT_ACTIVO)); exit ;;
  "--failed --no-legend --plain") [[ -n "$FALLAS" ]] && echo "$FALLAS loaded failed failed algo" ;;
esac
exit 0'
falso timedatectl 'echo "$NTP"'
falso df '[[ "$*" == *--output=avail* ]] && { echo Avail; echo 1000000; exit 0; }
echo "Filesystem 1024-blocks Used Available Capacity Mounted"; echo "/dev/x 100000000 1 2097152 $USO% /"'
falso pgrep '((PACMAN_CORRE))'
falso rfkill 'exit 0'
falso pkexec 'exit 0'
falso flatpak 'exit 0'
falso sleep 'exit 0'

# ss y systemd-analyze de mentira (4.0): lo que dicen sale de $T/ss y de $T/analyze-*
cat >"$T/ss" <<F
#!/bin/sh
cat "$T/ss.txt" 2>/dev/null
F
cat >"$T/analyze" <<F
#!/bin/sh
case "\$*" in
  *time*) cat "$T/analyze-time" ;;
  *critical-chain*) cat "$T/analyze-chain" ;;
  *blame*) cat "$T/analyze-blame" ;;
esac
F
chmod +x "$T/ss" "$T/analyze"
echo 'Startup finished in 4.1s (firmware) + 2.0s (loader) + 1.5s (kernel) + 9.4s (userspace) = 17.0s' >"$T/analyze-time"
printf 'graphical.target @9.0s\n└─multi-user.target @9.0s\n' >"$T/analyze-chain"
: >"$T/analyze-blame"
: >"$T/ss.txt"

arreglar() {
  VORTEX_SS="$T/ss" VORTEX_ANALYZE="$T/analyze" HOME="$T/home" XDG_CACHE_HOME="$T/home/.cache" VORTEX_SYS="$T/sys" VORTEX_RAIZ="$T/raiz" PATH="$T/bin:$PATH" \
    bash "$AQUI/bin/vortex-arreglar" "$@"
}
estado_de() { arreglar revisar | jq -r --arg id "$1" '.[] | select(.id == $id) | "\(.estado) \(.arreglo)"'; }

echo "== vortex-arreglar revisar"
normal
salida="$(arreglar revisar)"
jq -e 'type == "array"' >/dev/null <<<"$salida" && bien "JSON válido" || mal "JSON: $salida"
[[ "$(jq -r '[.[] | select(.estado != "bien")] | length' <<<"$salida")" == 0 ]] &&
  bien "un equipo sano: todo bien ($(jq -r '[.[].id] | join(", ")' <<<"$salida"))" || mal "algo salió mal: $salida"
[[ "$(jq -r '.[] | select(.id == "sonido") | .detalle' <<<"$salida")" == *"Bocinas de prueba"* ]] &&
  bien "dice por dónde sale el sonido" || mal "detalle del sonido"

normal; cambiar MUTE=yes
[[ "$(estado_de sonido)" == "mal sonido" ]] && bien "sonido silenciado → Arreglar" || mal "silenciado: $(estado_de sonido)"
normal; cambiar VOL=0
[[ "$(estado_de sonido)" == "mal sonido" ]] && bien "volumen en 0 → Arreglar" || mal "volumen 0"
normal; cambiar PACTL_OK=0
[[ "$(estado_de sonido)" == "mal sonido" ]] && bien "PipeWire caído → Arreglar" || mal "pipewire caído"
normal; cambiar SINK=auto_null
[[ "$(estado_de sonido)" == "mal sonido" ]] && bien "sin salida de sonido (auto_null) → Arreglar" || mal "auto_null"
normal; cambiar SRC=alsa_output.pci.monitor
[[ "$(estado_de microfono)" == "aviso " ]] && bien "sin micrófono: solo aviso" || mal "sin micrófono: $(estado_de microfono)"
normal; cambiar SRC=@DEFAULT_SOURCE@
[[ "$(estado_de microfono)" == "aviso " ]] && bien "sin micrófono (PipeWire contesta @DEFAULT_SOURCE@): solo aviso" || mal "@DEFAULT_SOURCE@: $(estado_de microfono)"
normal; cambiar SINK=@NONE@
[[ "$(estado_de sonido)" == "mal sonido" ]] && bien "sin salida de sonido (@NONE@) → Arreglar" || mal "@NONE@: $(estado_de sonido)"
normal; cambiar SRC_MUTE=yes
[[ "$(estado_de microfono)" == "mal microfono" ]] && bien "micrófono silenciado → Arreglar" || mal "micrófono"

normal; cambiar RED=disabled
[[ "$(estado_de internet)" == "mal red" ]] && bien "red apagada → Arreglar" || mal "red apagada: $(estado_de internet)"
normal; cambiar CONEX=limited
[[ "$(estado_de internet)" == "mal red" ]] && bien "conectado sin internet → Arreglar (reconecta)" || mal "limited"
normal; cambiar CONEX=portal
[[ "$(estado_de internet)" == "aviso portal" ]] && bien "red con inicio de sesión → Abrir" || mal "portal"
normal; cambiar CONEX=none DISPOSITIVO="wifi:disconnected:" WIFI=disabled
[[ "$(estado_de internet)" == "mal wifi" ]] && bien "Wi-Fi apagado → Arreglar" || mal "wifi apagado: $(estado_de internet)"
normal; cambiar CONEX=none DISPOSITIVO="wifi:disconnected:"; echo 1 >"$T/sys/class/rfkill/rfkill1/hard"
[[ "$(estado_de internet)" == "mal " ]] && bien "Wi-Fi apagado con la tecla: lo explica (no se puede desde aquí)" || mal "hard block: $(estado_de internet)"
normal; cambiar CONEX=none DISPOSITIVO="wifi:disconnected:"
[[ "$(estado_de internet)" == "mal elegir-red" ]] && bien "sin red elegida → Abrir el panel de red" || mal "sin red: $(estado_de internet)"
normal; cambiar CONEX=none DISPOSITIVO="wifi:unavailable:" WIFI=disabled
echo 1 >"$T/sys/class/rfkill/rfkill1/soft"; cambiar 'DISPOSITIVO="ethernet:connected:Cable"' CONEX=full
[[ "$(estado_de internet)" == "bien " ]] && bien "con cable e internet, el Wi-Fi apagado no es problema" || mal "cable: $(estado_de internet)"

normal; echo 1 >"$T/sys/class/rfkill/rfkill0/soft"
[[ "$(estado_de bluetooth)" == "mal bluetooth" ]] && bien "Bluetooth apagado → Arreglar" || mal "bt soft: $(estado_de bluetooth)"
normal; cambiar BT_ACTIVO=0
[[ "$(estado_de bluetooth)" == "mal bluetooth" ]] && bien "servicio de Bluetooth apagado → Arreglar" || mal "bt servicio"
normal; rm -rf "$T/sys/class/bluetooth/hci0"
[[ -z "$(estado_de bluetooth)" ]] && bien "sin Bluetooth en el equipo: no se muestra" || mal "sin bt: $(estado_de bluetooth)"
mkdir -p "$T/sys/class/bluetooth/hci0"

normal; cambiar USO=96
[[ "$(estado_de disco)" == "mal disco" ]] && bien "disco al 96 % → Arreglar" || mal "disco: $(estado_de disco)"
normal; cambiar USO=91
[[ "$(estado_de disco)" == "aviso disco" ]] && bien "disco al 91 %: aviso" || mal "disco 91"
normal; cambiar NTP=no
[[ "$(estado_de hora)" == "mal hora" ]] && bien "hora que no se pone sola → Arreglar" || mal "hora"
normal; touch "$T/raiz/var/lib/pacman/db.lck"
[[ "$(estado_de pacman)" == "mal pacman" ]] && bien "actualización trabada → Arreglar" || mal "candado: $(estado_de pacman)"
cambiar PACMAN_CORRE=1
[[ "$(estado_de pacman)" == "aviso " ]] && bien "con pacman corriendo: solo «espera»" || mal "pacman corriendo"
normal; cambiar 'FALLAS=cups.service'
[[ "$(arreglar revisar | jq -r '.[] | select(.id == "servicios") | "\(.estado) \(.detalle)"')" == "aviso Fallaron al arrancar: cups."* ]] &&
  bien "servicios que fallaron: aviso con su nombre" || mal "servicios"

echo "== vortex-arreglar arreglar"
hizo() { : >"$T/registro"; arreglar arreglar "$1" >/dev/null 2>&1; grep -q -- "$2" "$T/registro"; }
normal; cambiar MUTE=yes VOL=0
hizo sonido "pactl set-sink-mute @DEFAULT_SINK@ 0" && grep -q "pactl set-sink-volume @DEFAULT_SINK@ 50%" "$T/registro" &&
  ! grep -q "systemctl --user restart" "$T/registro" && bien "sonido: quita el silencio y sube a 50 % (sin reiniciar PipeWire)" || mal "arreglar sonido: $(cat "$T/registro")"
normal; cambiar PACTL_OK=0
hizo sonido "systemctl --user restart wireplumber pipewire pipewire-pulse" && bien "sonido caído: reinicia PipeWire" || mal "reinicio pipewire"
normal; hizo microfono "pactl set-source-mute @DEFAULT_SOURCE@ 0" && bien "micrófono: quita el silencio" || mal "micrófono"
normal; hizo red "nmcli networking on" && bien "red: la apaga y la prende" || mal "red"
normal; echo 1 >"$T/sys/class/rfkill/rfkill1/soft"
hizo wifi "nmcli radio wifi on" && grep -q "rfkill unblock wlan" "$T/registro" && bien "Wi-Fi: lo desbloquea y lo enciende" || mal "wifi: $(cat "$T/registro")"
normal; cambiar BT_ACTIVO=0
hizo bluetooth "pkexec systemctl enable --now bluetooth" && bien "Bluetooth: enciende el servicio (con pkexec)" || mal "bluetooth"
normal; hizo hora "pkexec timedatectl set-ntp true" && bien "hora: la pone automática (con pkexec)" || mal "hora"
normal; touch "$T/raiz/var/lib/pacman/db.lck"
hizo pacman "pkexec sh -c pgrep -x pacman" && grep -q "_ $T/raiz/var/lib/pacman/db.lck" "$T/registro" && bien "actualización trabada: quita el candado (con pkexec)" || mal "candado"
cambiar PACMAN_CORRE=1
hizo pacman "pkexec" && mal "quitó el candado con pacman corriendo" || bien "con pacman corriendo no toca el candado"
normal; mkdir -p "$T/home/.cache/thumbnails/normal"
hizo disco "pkexec sh -c" && [[ ! -e "$T/home/.cache/thumbnails" ]] && grep -q "flatpak uninstall --unused" "$T/registro" &&
  bien "disco: miniaturas, Flatpak sin usar y caché de pacman" || mal "disco: $(cat "$T/registro")"
arreglar arreglar inventado >/dev/null 2>&1; [[ $? == 2 ]] && bien "un arreglo que no existe: error" || mal "arreglo inventado"

echo "== «Este juego no abre»"
normal
falso journalctl '[[ "$*" == *oom-kill* && -n "${OOM:-}" ]] && echo oom; [[ "$*" == *Xid* && -n "${XID:-}" ]] && echo xid; exit 0'
falso coredumpctl '[[ -n "${TRONO:-}" ]] && echo "x 1 1 1 SIGSEGV present /juegos/steamapps/common/Prueba/juego 1M"; exit 0'
falso pacman 'echo "nvidia-utils ${NVIDIA_PAQUETE:-500.1-2}"'
falso steam 'echo "steam $*" >>"'"$T"'/steam-corrio"; [[ "$1" == steam://* ]] && echo "PROTON_LOG=${PROTON_LOG:-}" >>"'"$T"'/steam-corrio"; exit 0'
J="$T/home/.local/share/Steam"
mkdir -p "$J/logs" "$J/steamapps/common/Prueba"
printf '"AppState"\n{\n\t"name"\t\t"Mi Juego"\n\t"installdir"\t\t"Prueba"\n}\n' >"$J/steamapps/appmanifest_77.acf"
sesion() { # SEGUNDOS_QUE_DURO HACE_CUANTO
  local fin=$(($(date +%s) - $2)) ini
  ini=$((fin - $1))
  {
    printf '[%s] AppID 77 adding PID 10 as a tracked process "x"\n' "$(date -d "@$ini" '+%F %T')"
    printf '[%s] AppID 77 adding PID 11 as a tracked process\n' "$(date -d "@$ini" '+%F %T')"
    printf '[%s] AppID 77 no longer tracking PID 10, exit code 0\n' "$(date -d "@$fin" '+%F %T')"
    printf '[%s] Remove 77 from running list\n' "$(date -d "@$fin" '+%F %T')"
  } >"$J/logs/gameprocess_log.txt"
}
juego() { arreglar juego | jq -r '"\(.estado)|\(.arreglo)|\(.detalle)"'; }
contiene() { [[ "$1" == *"$2"* ]]; }

sesion 600 30
contiene "$(juego)" 'bien||El último, «Mi Juego», abrió bien.' && bien "un juego que duró: bien" || mal "duró: $(juego)"
sesion 6 30000
contiene "$(juego)" 'bien|' && bien "uno de hace más de 6 h ya no se menciona" || mal "viejo: $(juego)"
sesion 6 30
contiene "$(juego)" 'aviso|juego-registro|«Mi Juego» se cerró a los 6 s y no dejó la causa' &&
  bien "sin pistas: ofrece abrirlo con registro" || mal "sin pistas: $(juego)"
[[ "$(jq -r '.[] | select(.id == "juego") | .estado' <<<"$(arreglar revisar)")" == aviso ]] &&
  bien "sale en la lista del panel" || mal "no sale en revisar"

mkdir -p "$T/sys/module/nvidia"; echo 500.1 >"$T/sys/module/nvidia/version"
contiene "$(juego)" 'aviso|' && bien "driver al día: no lo culpa" || mal "driver igual: $(juego)"
cambiar NVIDIA_PAQUETE=510.2-1
contiene "$(juego)" 'falta reiniciar' && bien "driver actualizado sin reiniciar" || mal "driver: $(juego)"
rm -rf "$T/sys/module/nvidia"; normal
falso df '[[ "$*" == *--output=avail* ]] && { echo Avail; echo 1000000; exit 0; }
echo "Filesystem 1024-blocks Used Available Capacity Mounted"; echo "/dev/x 100000000 1 ${LIBRE:-2097152} $USO% /"'
cambiar LIBRE=500000
contiene "$(juego)" 'mal|disco|' && bien "poco disco: lo dice y ofrece arreglarlo" || mal "disco: $(juego)"
normal
cambiar OOM=1
contiene "$(juego)" 'sin memoria' && bien "se quedó sin memoria" || mal "memoria: $(juego)"
normal; cambiar XID=1
contiene "$(juego)" 'tarjeta de video' && bien "error de la tarjeta de video" || mal "xid: $(juego)"
normal; cambiar TRONO=1
contiene "$(juego)" 'tronó' && bien "un juego de Linux que tronó" || mal "trono: $(juego)"
normal
mkdir -p "$J/steamapps/common/Prueba/EasyAntiCheat"
contiene "$(juego)" 'anti-trampas' && bien "anti-trampas" || mal "anti-trampas: $(juego)"
rmdir "$J/steamapps/common/Prueba/EasyAntiCheat"
for caso in \
  'err:module:import_dll Library VCRUNTIME140.dll (which is needed)|VCRUNTIME140.dll (de Visual C++)' \
  'err:module:import_dll Library d3dx9_43.dll|d3dx9_43.dll (de DirectX)' \
  'DXVK: No adapters found|Vulkan' \
  'std::bad_alloc|sin memoria' \
  'wine: Unhandled page fault|tronó al arrancar'; do
  echo "${caso%%|*}" >"$T/home/steam-77.log"
  contiene "$(juego)" "${caso##*|}" && bien "registro de Proton: ${caso##*|}" || mal "proton ${caso##*|}: $(juego)"
done
touch -d '2 days ago' "$T/home/steam-77.log"
contiene "$(juego)" 'no dejó la causa' && bien "un registro de otra vez no cuenta" || mal "registro viejo: $(juego)"
rm -f "$T/home/steam-77.log"

rm -f "$T/steam-corrio"
msg="$(arreglar arreglar juego-registro)"
# Va con setsid -f: se le da un momento (sleep es de mentira en esta prueba).
for _ in {1..30}; do grep -qs PROTON_LOG "$T/steam-corrio" && break; /usr/bin/sleep 0.1; done
grep -qx 'steam steam://rungameid/77' "$T/steam-corrio" && grep -qx 'PROTON_LOG=1' "$T/steam-corrio" && contiene "$msg" 'con registro' &&
  bien "«Abrir con registro» lo abre con PROTON_LOG" || mal "registro: $msg $(cat "$T/steam-corrio" 2>/dev/null)"
printf '[%s] AppID 77 adding PID 12 as a tracked process\n' "$(date '+%F %T')" >>"$J/logs/gameprocess_log.txt"
[[ -z "$(arreglar juego)" ]] && bien "con el juego abierto no dice nada" || mal "abierto: $(juego)"
rm -f "$T/steam-corrio"
contiene "$(arreglar arreglar juego-registro)" 'sigue abierto' && [[ ! -e "$T/steam-corrio" ]] &&
  bien "con el juego abierto no reinicia Steam" || mal "reinició Steam con el juego abierto"
rm -f "$J/logs/gameprocess_log.txt"
[[ -z "$(arreglar juego)" ]] && bien "sin Steam no sale la fila" || mal "sin Steam: $(arreglar juego)"

echo "== puerto ocupado (4.0)"
sleep 300 & DORMIDO=$!
trap 'kill $DORMIDO 2>/dev/null; rm -rf "$T"' EXIT
printf 'LISTEN 0 511 0.0.0.0:3000 0.0.0.0:* users:(("node",pid=%s,fd=20))\nLISTEN 0 4096 127.0.0.1:631 0.0.0.0:*\n' "$DORMIDO" >"$T/ss.txt"
normal
[[ "$(estado_de puerto-3000)" == "aviso puerto-3000" ]] && bien "puerto de desarrollo ocupado → Cerrar" || mal "puerto: $(estado_de puerto-3000)"
contiene "$(arreglar revisar | jq -r '.[] | select(.id == "puerto-3000") | .detalle')" "«node» (proceso $DORMIDO) tiene ocupado el puerto 3000" &&
  bien "dice quién lo tiene, en palabras normales" || mal "detalle del puerto"
[[ -z "$(estado_de puerto-631)" ]] && bien "un puerto que no es de desarrollo no estorba" || mal "631 apareció"
contiene "$(arreglar puerto 3000)" "«node»" && contiene "$(arreglar puerto 4321)" "libre" && bien "vortex-arreglar puerto N" || mal "cmd puerto"
printf 'LISTEN 0 511 127.0.0.1:8080 0.0.0.0:* users:(("quickshell",pid=%s,fd=9))\n' "$DORMIDO" >"$T/ss.txt"
[[ -z "$(estado_de puerto-8080)" ]] && bien "lo del escritorio no se ofrece cerrar" || mal "quickshell listado"
contiene "$(arreglar arreglar puerto-8080)" "lo necesita el sistema" && kill -0 "$DORMIDO" && bien "y si se pide, no lo cierra" || mal "cerró quickshell"
printf 'LISTEN 0 511 0.0.0.0:3000 0.0.0.0:* users:(("node",pid=%s,fd=20))\n' "$DORMIDO" >"$T/ss.txt"
contiene "$(arreglar arreglar puerto-3000)" "Listo: cerré «node»" && ! kill -0 "$DORMIDO" 2>/dev/null && bien "Cerrar termina el proceso" || mal "no cerró"
: >"$T/ss.txt"
contiene "$(arreglar arreglar puerto-3000)" "ya está libre" && bien "puerto ya libre: lo dice" || mal "libre"
contiene "$(arreglar arreglar 'puerto-3000;ls' 2>&1)" "no es válido" && bien "un puerto raro no pasa" || mal "puerto raro"

echo "== diagnóstico de arranque (4.0)"
[[ "$(estado_de arranque)" == "bien " ]] && bien "arranque de 17 s: bien" || mal "arranque rápido: $(estado_de arranque)"
echo 'Startup finished in 6.0s (firmware) + 2.0s (loader) + 3.0s (kernel) + 1min 5.5s (userspace) = 1min 16.5s' >"$T/analyze-time"
cat >"$T/analyze-chain" <<'F'
graphical.target @1min 5.0s
└─multi-user.target @1min 5.0s
  └─docker.service @40.0s +25.1s
    └─NetworkManager-wait-online.service @10.0s +30.2s
      └─NetworkManager.service @9.0s +900ms
F
[[ "$(estado_de arranque)" == "aviso arranque-red" ]] && bien "arranque lento con wait-online → ofrece acelerar" || mal "lento: $(estado_de arranque)"
d="$(arreglar revisar | jq -r '.[] | select(.id == "arranque") | .detalle')"
contiene "$d" "tarda 76 s en encender" && contiene "$d" "«NetworkManager-wait-online» (30 s): espera a que haya internet" && contiene "$d" "«docker» (25 s)" &&
  ! contiene "$d" "NetworkManager.service" && bien "explica qué tarda, sin jerga" || mal "detalle: $d"
echo 'Startup finished in 50s (firmware) + 2.0s (loader) + 3.0s (kernel) + 6.0s (userspace) = 1min 1s' >"$T/analyze-time"
printf 'graphical.target @6.0s\n' >"$T/analyze-chain"
d="$(arreglar revisar | jq -r '.[] | select(.id == "arranque") | .detalle')"
contiene "$d" "La BIOS del equipo tarda 50 s" && bien "si es la BIOS, lo dice" || mal "bios: $d"
: >"$T/registro"
arreglar arreglar arranque-red >/dev/null 2>&1; grep -q "systemctl is-enabled" "$T/registro" && bien "Acelerar usa systemctl (con pkexec para apagar la espera)" || mal "arranque-red"
rm -f "$T/analyze"
[[ -z "$(estado_de arranque)" ]] && bien "sin systemd-analyze: no se muestra" || mal "sin analyze"

echo
((FALLOS)) && { echo "$FALLOS pruebas fallaron."; exit 1; }
echo "Todas las pruebas pasaron."

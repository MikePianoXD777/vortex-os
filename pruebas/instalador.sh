#!/usr/bin/env bash
# Pruebas del instalador (install/): qué pasa si un paquete propio no compila en una instalación nueva. Con
# makepkg, pacman y sudo falsos y un HOME temporal: no instala ni compila nada.
#
#   pruebas/instalador.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-instalador-prueba.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0

bien_() { printf '  ok  %s\n' "$*"; }
mal_() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
probar() { if eval "$2"; then bien_ "$1"; else mal_ "$1"; fi; }

mkdir -p "$T/bin" "$T/casa" "$T/repo/packaging"
for p in serpantinum-core vortex-rust vortex-shell vortex-shop; do
  mkdir -p "$T/repo/packaging/$p"
  cp "$AQUI/packaging/$p/PKGBUILD" "$T/repo/packaging/$p/"
done
cat >"$T/bin/makepkg" <<'F'
#!/usr/bin/env bash
p="${PWD##*/}"
[[ "$1" == --packagelist ]] && { echo "$PWD/$p-1-1-x86_64.pkg.tar.zst"; echo "$PWD/$p-debug-1-1-x86_64.pkg.tar.zst"; exit 0; }
echo "$p jobs=${CARGO_BUILD_JOBS:-} $*" >>"$LOG_FALSO"
[[ " $FALLAN " != *" $p "* ]]
F
printf '#!/bin/sh\necho "sudo $*" >>"$LOG_FALSO"\n' >"$T/bin/sudo"
printf '#!/bin/sh\n:\n' >"$T/bin/sleep"
chmod +x "$T/bin/"*
export LOG_FALSO="$T/log"

# correr «paquetes que fallan» 'órdenes': con lib.sh cargada como lo hace install.sh.
correr() {
  : >"$LOG_FALSO"
  FALLAN="$1" HOME="$T/casa" VORTEX_DIR="$T/repo" VORTEX_DRY_RUN="${SECO:-0}" PATH="$T/bin:$PATH" \
    bash -Eeuo pipefail -c "source '$AQUI/install/lib.sh'; ram_mb() { echo ${RAM:-16000}; }; $2" >"$T/sale" 2>&1
}

echo "== Un paquete propio que no compila"
correr "" 'instalar_propio vortex-rust'
probar "compila sin correr las pruebas del paquete" "grep -qx 'vortex-rust jobs= -sif --noconfirm --nocheck' '$LOG_FALSO'"
RAM=3800 correr "" 'instalar_propio vortex-rust'
probar "con 4 GB de RAM compila de a un archivo" "grep -q '^vortex-rust jobs=1 ' '$LOG_FALSO'"
correr vortex-rust 'instalar_propio vortex-rust || echo "falta: ${FALTAN_PROPIOS[*]}"'
probar "lo intenta 3 veces, las últimas con menos memoria" \
  "[[ \$(grep -c '^vortex-rust ' '$LOG_FALSO') == 3 && \$(grep -c '^vortex-rust jobs=1' '$LOG_FALSO') == 2 ]]"
probar "queda anotado y no aborta" "grep -qx 'falta: vortex-rust' '$T/sale'"
correr vortex-rust 'instalar_propio vortex-rust || true; instalar_propio vortex-shell || true'
probar "el que depende de vortex-rust ni se intenta" "! grep -q '^vortex-shell' '$LOG_FALSO'"
correr vortex-rust 'instalar_propio vortex-rust || true; instalar_shell_incompleto "${FALTAN_PROPIOS[@]}"'
probar "el escritorio se instala igual, dando por puesto lo que falta" \
  "grep -q '^sudo pacman -U --noconfirm --assume-installed vortex-rust=9999 .*/vortex-shell-1-1-x86_64.pkg.tar.zst$' '$LOG_FALSO'"
correr "vortex-rust vortex-shell" 'instalar_shell_incompleto vortex-rust || echo no'
probar "si ni el escritorio se puede armar, lo dice" "grep -qx no '$T/sale'"
SECO=1 correr "" 'instalar_propio vortex-rust'
probar "en modo de prueba no corre nada" "[[ ! -s '$LOG_FALSO' ]]"

echo "== La primera entrada de un usuario nuevo"
mkdir -p "$T/ses/bin" "$T/ses/casa"
# Un «vortex» que pregunta en la terminal, como sudo: sin terminal tiene que fallar, no quedarse esperando.
printf '#!/bin/sh\necho configurando\nread -r x </dev/tty\n' >"$T/ses/bin/vortex"
printf '#!/bin/sh\necho entro >"%s/ses/entro"\n' "$T" >"$T/ses/bin/start-hyprland"
chmod +x "$T/ses/bin/"*
if [[ ! -e /etc/vortex/live ]]; then
  timeout 20 script -qec "env -i PATH=$T/ses/bin:/usr/bin:/bin HOME=$T/ses/casa XDG_RUNTIME_DIR=$T/ses VORTEX_ACTUALIZAR_MARCA=/no VORTEX_REIMAGINED_MARCA=/no bash $AQUI/bin/vortex-sesion" /dev/null >/dev/null 2>&1 <<<""
  probar "si la configuración pide una contraseña, no se queda en negro: entra" "[[ -e '$T/ses/entro' ]] && grep -q configurando '$T/ses/casa/.local/state/vortex/configurar-usuario.log'"
fi

echo "== Los ajustes del shell"
mkdir -p "$T/u/bin" "$T/u/casa/.config/serpantinum" "$T/u/serp/config/kitty"
for b in sudo gsettings localectl xdg-user-dirs-update; do printf '#!/bin/sh\nexit 1\n' >"$T/u/bin/$b"; chmod +x "$T/u/bin/$b"; done
printf '#!/bin/sh\n:\n' >"$T/u/bin/xdg-user-dirs-update"
usuario() {
  env -i PATH="$T/u/bin:/usr/bin:/bin" HOME="$T/u/casa" VORTEX_DIR="$AQUI" VORTEX_RESPALDO="$T/u/casa/r" VORTEX_SERPANTINUM="$T/u/serp" \
    bash -Eeuo pipefail -c "source '$AQUI/install/lib.sh'; source '$AQUI/install/usuario.sh'" >"$T/u/sale" 2>&1
}
A="$T/u/casa/.config/serpantinum/settings.json"
: >"$A"
usuario; rc=$?
probar "sin el shell instalado no se corta ni deja un settings.json vacío" "[[ $rc == 0 && ! -s '$A' && ! -e '$A.nuevo' ]]"
mkdir -p "$T/u/serp/config/serpantinum"; echo '{"dnd":true}' >"$T/u/serp/config/serpantinum/settings.json"; : >"$T/u/serp/config/kitty/kitty.conf"
usuario
probar "uno vacío (de un intento que falló) se rehace" "jq -e .wallpaperDir '$A' >/dev/null"
jq '.mio = 1' "$A" >"$T/u/x" && mv "$T/u/x" "$A"; usuario
probar "los tuyos se respetan" "jq -e '.mio == 1' '$A' >/dev/null"

echo "== El orden"
probar "greetd se enciende al final de 30-escritorio.sh, no antes de tener escritorio" \
  "! grep -q 'enable greetd' '$AQUI/install/20-sistema.sh' && [[ \$(grep -n 'enable greetd' '$AQUI/install/30-escritorio.sh' | head -1 | cut -d: -f1) -gt \$(grep -n 'instalar_shell_incompleto' '$AQUI/install/30-escritorio.sh' | cut -d: -f1) ]]"
probar "al final dice qué faltó" "grep -q 'FALTAN_PROPIOS' '$AQUI/install/90-final.sh'"

echo
((FALLOS == 0)) && echo "Todo bien." || echo "$FALLOS fallas."
exit $((FALLOS > 0))

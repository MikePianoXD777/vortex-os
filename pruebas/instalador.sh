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

echo "== El orden"
probar "greetd se enciende al final de 30-escritorio.sh, no antes de tener escritorio" \
  "! grep -q 'enable greetd' '$AQUI/install/20-sistema.sh' && [[ \$(grep -n 'enable greetd' '$AQUI/install/30-escritorio.sh' | head -1 | cut -d: -f1) -gt \$(grep -n 'instalar_shell_incompleto' '$AQUI/install/30-escritorio.sh' | cut -d: -f1) ]]"
probar "al final dice qué faltó" "grep -q 'FALTAN_PROPIOS' '$AQUI/install/90-final.sh'"

echo
((FALLOS == 0)) && echo "Todo bien." || echo "$FALLOS fallas."
exit $((FALLOS > 0))

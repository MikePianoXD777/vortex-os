#!/usr/bin/env bash
# Pruebas de Vortexine's Shop (rust/apps/vortex-shop, apps/shop y packaging/vortex-shop), sin tocar el sistema:
#   1. sintaxis: bash -n del lanzador y de los scripts, el .desktop y el ícono;
#   2. el motor (cargo test -p vortex-shop): el catálogo contra un Flathub FALSO en 127.0.0.1 con respuestas
#      reales guardadas (búsqueda, categorías, fichas, caché, sin red, timeouts, descripciones a texto, ids
#      raros), flatpak contra un «flatpak» FALSO (instalar con progreso, quitar, listar, actualizar, errores en
#      español, apps del sistema), las apps propias, Android, la cola y una sola ventana;
#   3. la interfaz (cargo test -p vortex-shop-qt, Qt Quick sin pantalla): recorre la tienda con el Flathub y
#      el flatpak falsos, y sin red. VORTEX_TIENDA_SIN_UI=1 la salta;
#   3b. el lanzador (apps/shop/vortex-shop): ejecuta vortex-shop-rs y le pasa los argumentos;
#   4. el paquete: makepkg --verifysource, --nobuild y un paquete armado en una carpeta temporal (sin
#      instalarlo ni usar sudo), con lo que debe llevar;
#   5. una prueba REAL de solo lectura contra la API de Flathub (búsqueda «minecraft», la ficha de Prism
#      Launcher, categorías), si hay internet. VORTEX_TIENDA_SIN_RED=1 la salta.
# El flatpak de verdad nunca instala, quita ni agrega remotos aquí: todo lo que cambia algo va al falso.
#
#   pruebas/tienda.sh
#
# Lo que esto NO cubre (se prueba a mano en la VM, con Flathub de verdad): empaquetar con makepkg dentro de
# la VM e instalar (sudo pacman -U), abrir la tienda en la sesión gráfica (por SSH: XDG_RUNTIME_DIR,
# WAYLAND_DISPLAY y HYPRLAND_INSTANCE_SIGNATURE del usuario; «setsid vortex-shop &»), sacar capturas con
# «grim» dentro de la VM y manejarla con «vm/vm.sh clic X Y» y «vm/vm.sh escribir TEXTO» (coordenadas de
# 1920x1080, las mismas de la captura): buscar, entrar a una app, Instalar (progreso), Abrir, Quitar,
# Super+I y el lanzador (Super+Espacio). Ojo: si la sesión de la VM se bloquea por inactividad grim solo
# ve la pantalla de bloqueo; reiniciar la VM la desbloquea (el autologin vuelve a entrar).
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TIENDA="$AQUI/apps/shop"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-tienda-prueba.XXXXXX")"
FALLOS=0
trap 'rm -rf "$T"; rm -rf "$AQUI/packaging/vortex-shop/"{pkg,src}' EXIT

bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
probar() { if eval "$2"; then bien "$1"; else mal "$1"; fi; }

echo "== Sintaxis"
for f in apps/shop/vortex-shop pruebas/tienda.sh packaging/vortex-shop/PKGBUILD install/30-escritorio.sh iso/paquetes.sh \
  rust/apps/vortex-shop/tests/falsos/flatpak_falso; do
  probar "bash -n $f" "bash -n '$AQUI/$f'"
done
if command -v shellcheck >/dev/null; then
  probar "shellcheck del lanzador y de las pruebas" \
    "shellcheck -x -S warning '$TIENDA/vortex-shop' '$AQUI/rust/apps/vortex-shop/tests/falsos/flatpak_falso' '$AQUI/pruebas/tienda.sh'"
else
  echo "  --  shellcheck no está instalado: se salta"
fi
if command -v desktop-file-validate >/dev/null; then
  probar "el .desktop es válido" "desktop-file-validate '$TIENDA/share/applications/vortexines-shop.desktop' >/dev/null"
fi
probar "el .desktop: nombre, categorías, clase de ventana y palabras clave en español" \
  "grep -qx \"Name=Vortexine's Shop\" '$TIENDA/share/applications/vortexines-shop.desktop' &&
   grep -qx 'Categories=System;PackageManager;' '$TIENDA/share/applications/vortexines-shop.desktop' &&
   grep -qx 'StartupWMClass=vortexines-shop' '$TIENDA/share/applications/vortexines-shop.desktop' &&
   grep -q '^Keywords=.*tienda.*juegos.*instalar.*flatpak' '$TIENDA/share/applications/vortexines-shop.desktop'"
probar "el ícono es un SVG válido con los colores de Vortexine's" \
  "python3 -I -c 'import sys, xml.dom.minidom as m; m.parse(sys.argv[1])' '$TIENDA/share/icons/hicolor/scalable/apps/vortexines-shop.svg' &&
   grep -qi '#9ec5ff' '$TIENDA/share/icons/hicolor/scalable/apps/vortexines-shop.svg' &&
   grep -qi '#c6a8ff' '$TIENDA/share/icons/hicolor/scalable/apps/vortexines-shop.svg' &&
   grep -qi '#0b0d1a' '$TIENDA/share/icons/hicolor/scalable/apps/vortexines-shop.svg'"

echo "== Motor (catálogo contra un Flathub falso, flatpak falso)"
# Las pruebas no ven tu flatpak ni tu caché: HOME y PATH propios los ponen las mismas pruebas.
if (cd "$AQUI/rust" && cargo test -p vortex-shop) >"$T/motor.log" 2>&1; then
  bien "cargo test -p vortex-shop: $(grep -E '^test result' "$T/motor.log" | awk '{s += $4} END {print s}') pruebas"
else
  mal "cargo test -p vortex-shop falló:"
  grep -E '^test .* FAILED|panicked' "$T/motor.log" | sed 's/^/        /'
  tail -n 40 "$T/motor.log" | sed 's/^/        /'
fi

echo "== Interfaz (Qt Quick sin pantalla: QT_QPA_PLATFORM=offscreen)"
if [[ -n "${VORTEX_TIENDA_SIN_UI:-}" ]]; then
  echo "  --  VORTEX_TIENDA_SIN_UI: se salta"
elif (cd "$AQUI/rust" && env -u WAYLAND_DISPLAY QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
  cargo test -p vortex-shop-qt) >"$T/interfaz.log" 2>&1; then
  bien "cargo test -p vortex-shop-qt: la ventana recorre la tienda sin errores de QML"
else
  mal "cargo test -p vortex-shop-qt falló (mira $T/interfaz.log):"
  grep -E '^test .* FAILED|panicked|qml' "$T/interfaz.log" | head -n 8 | sed 's/^/        /'
fi

echo "== Lanzador"
LAN="$T/lanzador"
mkdir -p "$LAN/lib" "$LAN/vacio"
printf '#!/bin/sh\nfor a in "$@"; do printf "ARG=%%s\\n" "$a"; done\n' >"$LAN/lib/vortex-shop-rs"
chmod +x "$LAN/lib/vortex-shop-rs"
# shellcheck disable=SC2034  # salida la lee probar (eval)
salida="$(VORTEX_RUST_BIN="$LAN/lib" "$TIENDA/vortex-shop" --uno "dos tres" 2>&1)"
probar "ejecuta vortex-shop-rs y le pasa los argumentos tal cual (con espacios)" \
  "[[ \"\$salida\" == \$'ARG=--uno\\nARG=dos tres' ]]"
# Por un enlace simbólico (como /usr/bin/vortex-shop).
ln -s "$TIENDA/vortex-shop" "$LAN/enlace"
# shellcheck disable=SC2034
salida="$(VORTEX_RUST_BIN="$LAN/lib" "$LAN/enlace" b 2>&1)"
probar "por un enlace simbólico también" "[[ \"\$salida\" == 'ARG=b' ]]"
# Sin el programa de Rust: avisa en español y sale con 1.
# shellcheck disable=SC2034
salida="$(VORTEX_RUST_BIN="$LAN/vacio" "$TIENDA/vortex-shop" 2>&1)"
rc=$?
probar "sin vortex-shop-rs: sale con 1" "[[ $rc == 1 ]]"
probar "sin vortex-shop-rs: lo dice en español" "grep -q 'no está instalada del todo' <<<\"\$salida\""

echo "== Paquete (packaging/vortex-shop)"
if command -v makepkg >/dev/null && [[ $EUID -ne 0 ]]; then
  PK="$AQUI/packaging/vortex-shop"
  export BUILDDIR="$T/build" PKGDEST="$T/paquetes" SRCDEST="$T/fuentes" SRCPKGDEST="$T/fuentes-paquete"
  mkdir -p "$BUILDDIR" "$PKGDEST" "$SRCDEST"
  probar "makepkg --verifysource" "(cd '$PK' && makepkg --verifysource >'$T/verify.log' 2>&1)"
  probar "makepkg --nobuild" "(cd '$PK' && makepkg --nobuild --force >'$T/nobuild.log' 2>&1)"
  if (cd "$PK" && makepkg --force --nodeps >"$T/paquete.log" 2>&1); then
    bien "makepkg arma el paquete (sin instalarlo)"
    pkg="$(compgen -G "$PKGDEST/vortex-shop-*.pkg.tar.*" | head -n1)"
    # shellcheck disable=SC2034  # lista la lee probar (eval)
    lista="$(bsdtar -tf "$pkg")"
    for archivo in usr/bin/vortex-shop usr/share/applications/vortexines-shop.desktop \
      usr/share/icons/hicolor/scalable/apps/vortexines-shop.svg usr/share/licenses/vortex-shop/LICENSE; do
      probar "el paquete lleva $archivo" "grep -qx '$archivo' <<<\"\$lista\""
    done
    probar "el paquete no lleva restos de pruebas ni de caché de otros" \
      "! grep -E 'pruebas/|\.tmp$|/pkg/|/src/' <<<\"\$lista\" >/dev/null"
    probar "el paquete ya no lleva Python (el programa viene en vortex-rust)" \
      "! grep -E '\.py$|usr/share/vortex-shop/' <<<\"\$lista\" >/dev/null"
    # shellcheck disable=SC2034  # info la lee probar (eval)
    info="$(bsdtar -xOf "$pkg" .PKGINFO)"
    probar "arch=any" "grep -qx 'arch = any' <<<\"\$info\""
    for dependencia in qt6-declarative qt6-svg flatpak; do
      probar "depende de $dependencia" "grep -qx 'depend = $dependencia' <<<\"\$info\""
    done
    for dependencia in python pyside6 python-gobject; do
      probar "ya no depende de $dependencia" "! grep -qx 'depend = $dependencia' <<<\"\$info\""
    done
    probar "el lanzador instalado es el mismo del repo y ejecutable" \
      "[[ \"\$(bsdtar -xOf '$pkg' usr/bin/vortex-shop | sha256sum)\" == \"\$(sha256sum <'$TIENDA/vortex-shop')\" ]] && bsdtar -tvf '$pkg' usr/bin/vortex-shop | grep -q '^-rwxr-xr-x'"
  else
    mal "makepkg no armó el paquete (mira $T/paquete.log):"
    tail -n 15 "$T/paquete.log" | sed 's/^/        /'
  fi
  unset BUILDDIR PKGDEST SRCDEST SRCPKGDEST
else
  echo "  --  sin makepkg (o corriendo como root): se salta el paquete"
fi
probar "iso/paquetes.sh arma vortex-shop con los demás paquetes propios" \
  "grep -E '^PROPIOS=.*\\bvortex-shop\\b' '$AQUI/iso/paquetes.sh' >/dev/null"
probar "la ISO lleva vortex-shop (iso/paquetes.txt o iso/paquetes-red.txt)" \
  "grep -qx 'vortex-shop' '$AQUI/iso/paquetes.txt' '$AQUI/iso/paquetes-red.txt'"
probar "install/30-escritorio.sh instala la tienda como el shell" \
  "grep -q 'packaging/vortex-shop' '$AQUI/install/30-escritorio.sh' && grep -q 'makepkg -sif --noconfirm' '$AQUI/install/30-escritorio.sh'"

echo "== Flathub de verdad (solo lectura)"
if [[ -n "${VORTEX_TIENDA_SIN_RED:-}" ]]; then
  echo "  --  VORTEX_TIENDA_SIN_RED: se salta"
else
  if (cd "$AQUI/rust" && cargo test -p vortex-shop --test flathub_real -- --ignored --nocapture) >"$T/real.log" 2>&1; then
    if grep -q 'sin internet' "$T/real.log"; then
      echo "  --  sin internet: se salta la prueba real"
    else
      bien "la API real de Flathub responde como espera la tienda"
    fi
  else
    mal "la prueba real contra Flathub falló:"
    grep -E '^  MAL|panicked' "$T/real.log" | sed 's/^/        /'
  fi
fi

echo
if ((FALLOS == 0)); then
  echo "Todas las pruebas de la tienda pasaron."
else
  echo "$FALLOS prueba(s) de la tienda fallaron."
  exit 1
fi

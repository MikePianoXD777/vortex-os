#!/usr/bin/env bash
# shellcheck disable=SC2015,SC2053  # bien() y mal() nunca fallan; $salida_py es un patrón a propósito
# Los lanzadores de las apps ya pasadas a Rust (4.0) ejecutan el binario de Rust. Las que ya no tienen
# Python (RETIRADAS) solo corren el de Rust y, si falta, lo dicen; las demás todavía saltan al de Python
# si no está el de Rust (o con VORTEX_<APP>_PYTHON=1). Usa binarios falsos y un python3 falso: nunca abre
# una app de verdad.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
fallos=0
bien() { printf '  ok  %s\n' "$1"; }
mal() { printf '  MAL %s\n' "$1"; fallos=$((fallos + 1)); }
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/lib" "$tmp/bin" "$tmp/home" "$tmp/config"
export HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/config"
printf '#!/bin/sh\necho "python $*"\n' >"$tmp/bin/python3"
chmod +x "$tmp/bin/python3"

# Ya sin Python: el lanzador solo ejecuta el binario de Rust.
RETIRADAS=(runner video camera local-ai shop app-installer shared task-manager)
for a in "${RETIRADAS[@]}"; do
  echo "vortex-$a (solo Rust)"
  lanzador="apps/vortex-$a/vortex-$a"
  [[ -f "$lanzador" ]] || lanzador="apps/$a/vortex-$a"
  var="VORTEX_$(echo "$a" | tr 'a-z-' 'A-Z_')_PYTHON"
  printf '#!/bin/sh\necho "rust $*"\n' >"$tmp/lib/vortex-$a-rs"
  chmod +x "$tmp/lib/vortex-$a-rs"
  r="$(PATH="$tmp/bin:$PATH" VORTEX_RUST_BIN="$tmp/lib" "$lanzador" --hola 2>&1)"
  [[ "$r" == "rust --hola" ]] && bien "ejecuta el binario de Rust (y le pasa los argumentos)" || mal "no ejecutó Rust: $r"
  r="$(PATH="$tmp/bin:$PATH" VORTEX_RUST_BIN="$tmp/lib" env "$var=1" "$lanzador" --hola 2>&1)"
  [[ "$r" == "rust --hola" ]] && bien "$var ya no hace nada (no queda Python)" || mal "$var cambió algo: $r"
  rm "$tmp/lib/vortex-$a-rs"
  r="$(PATH="$tmp/bin:$PATH" VORTEX_RUST_BIN="$tmp/lib" "$lanzador" --hola 2>&1)"
  codigo=$?
  [[ $codigo -ne 0 && "$r" == *"falta $tmp/lib/vortex-$a-rs"* && "$r" != python* ]] &&
    bien "sin el binario de Rust, lo dice y sale con error" || mal "sin Rust no avisó: ($codigo) $r"
done

for a in connect player; do
  echo "vortex-$a"
  lanzador="apps/vortex-$a/vortex-$a"
  py="$tmp/bin"
  salida_py="python*"
  arg="--hola"
  var="VORTEX_$(echo "$a" | tr 'a-z-' 'A-Z_')_PYTHON"
  printf '#!/bin/sh\necho "rust $*"\n' >"$tmp/lib/vortex-$a-rs"
  chmod +x "$tmp/lib/vortex-$a-rs"
  r="$(PATH="$py:$PATH" VORTEX_RUST_BIN="$tmp/lib" "$lanzador" "$arg" 2>&1)"
  [[ "$r" == "rust $arg" ]] && bien "con el binario de Rust, salta a él (y le pasa los argumentos)" || mal "no saltó a Rust: $r"
  r="$(PATH="$py:$PATH" VORTEX_RUST_BIN="$tmp/lib" env "$var=1" "$lanzador" "$arg" 2>&1)"
  [[ "$r" == $salida_py ]] && bien "$var=1 obliga a usar la de Python" || mal "$var=1 no forzó Python: $r"
  rm "$tmp/lib/vortex-$a-rs"
  r="$(PATH="$py:$PATH" VORTEX_RUST_BIN="$tmp/lib" "$lanzador" "$arg" 2>&1)"
  [[ "$r" == $salida_py ]] && bien "sin el binario de Rust, sigue con la de Python" || mal "sin Rust no usó Python: $r"
done

# Los ayudantes de bin/ ya sin Python ni bash viejo: solo ejecutan su binario de Rust (el del gestor sale con 3
# si falta, para que systemd no lo reintente).
for par in bt-agente:vortex-bt-agente tareas:vortex-tareas-rs usb:vortex-usb-rs enlace:vortex-enlace-rs \
  pdf:vortex-pdf-rs memoria:vortex-memoria-rs gestor:vortex-gestor-rs mcp:vortex-mcp-rs bench:vortex-bench-rs ia:vortex-ia-rs qr:vortex-qr-rs dictar:vortex-dictar-rs \
  partida:vortex-partida-rs clips:vortex-clips-rs disco:vortex-disco-rs guardados:vortex-guardados-rs pantallas:vortex-pantallas-rs cerrar-app:vortex-cerrar-app-rs sesiones:vortex-sesiones-rs mods:vortex-mods-rs onedrive:vortex-onedrive-rs otaku:vortex-otaku-rs; do
  a="${par%%:*}" binario="${par#*:}"
  echo "bin/vortex-$a (solo Rust)"
  printf '#!/bin/sh\necho "rust $*"\n' >"$tmp/lib/$binario"
  chmod +x "$tmp/lib/$binario"
  r="$(VORTEX_RUST_BIN="$tmp/lib" "bin/vortex-$a" --hola </dev/null 2>&1)"
  [[ "$r" == "rust --hola" ]] && bien "ejecuta el binario de Rust (y le pasa los argumentos)" || mal "no ejecutó Rust: $r"
  for var in "VORTEX_$(echo "$a" | tr 'a-z-' 'A-Z_')_PYTHON" "VORTEX_$(echo "$a" | tr 'a-z-' 'A-Z_')_BASH"; do
    r="$(VORTEX_RUST_BIN="$tmp/lib" env "$var=1" "bin/vortex-$a" --hola </dev/null 2>&1)"
    [[ "$r" == "rust --hola" ]] || mal "$var cambió algo: $r"
  done
  bien "VORTEX_…_PYTHON / VORTEX_…_BASH ya no hacen nada"
  rm "$tmp/lib/$binario"
  r="$(VORTEX_RUST_BIN="$tmp/lib" "bin/vortex-$a" --hola </dev/null 2>&1)"
  codigo=$?
  esperado=1
  [[ "$a" == gestor ]] && esperado=3
  [[ $codigo -eq $esperado && "$r" == *"falta $tmp/lib/$binario"* ]] &&
    bien "sin el binario, lo dice y sale con $esperado" || mal "sin Rust no avisó: ($codigo) $r"
  [[ "$(head -1 "bin/vortex-$a")" == *python* ]] && mal "bin/vortex-$a sigue siendo de Python"
done

echo "vortex-shared: el servicio va al motor sin Qt"
printf '#!/bin/sh\necho "rust $*"\n' >"$tmp/lib/vortex-shared-rs"
printf '#!/bin/sh\necho "motor $*"\n' >"$tmp/lib/vortex-shared-motor"
chmod +x "$tmp/lib/vortex-shared-rs" "$tmp/lib/vortex-shared-motor"
r="$(PATH="$tmp/bin:$PATH" VORTEX_RUST_BIN="$tmp/lib" apps/vortex-shared/vortex-shared escuchar 2>&1)"
[[ "$r" == "motor escuchar" ]] && bien "«escuchar» (el socket) lo atiende vortex-shared-motor" || mal "escuchar no fue al motor: $r"
r="$(PATH="$tmp/bin:$PATH" VORTEX_RUST_BIN="$tmp/lib" apps/vortex-shared/vortex-shared foto.png 2>&1)"
[[ "$r" == "rust foto.png" ]] && bien "con archivos abre la ventana de Rust" || mal "con archivos no abrió la ventana: $r"

echo "Paquete vortex-rust"
grep -q 'vortex-shared-motor' packaging/vortex-rust/PKGBUILD && bien "instala vortex-shared-motor" || mal "no instala vortex-shared-motor"
for a in task-manager runner video shop app-installer connect shared camera local-ai player tareas usb enlace memoria pdf ia shell qr dictar partida clips disco guardados pantallas cerrar-app sesiones mods onedrive otaku; do
  grep -q "vortex-$a-rs" packaging/vortex-rust/PKGBUILD && bien "instala vortex-$a-rs" || mal "no instala vortex-$a-rs"
done

grep -q 'vortex-gestor-rs' packaging/vortex-rust/PKGBUILD && bien "instala vortex-gestor-rs" || mal "no instala vortex-gestor-rs"
grep -q '"$b/vortex-mcp-rs"' packaging/vortex-rust/PKGBUILD && bien "instala vortex-mcp-rs" || mal "no instala vortex-mcp-rs"
grep -q '_crates=(.*vortex-mcp' <(tr -d '\n' <packaging/vortex-rust/PKGBUILD) && bien "compila vortex-mcp" || mal "no compila vortex-mcp"
grep -q '_crates=(.*vortex-gestor' packaging/vortex-rust/PKGBUILD && bien "compila vortex-gestor" || mal "no compila vortex-gestor"

((fallos == 0)) && echo "Todo bien" || { echo "$fallos fallos"; exit 1; }

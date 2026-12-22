#!/usr/bin/env bash
# Pruebas del gestor de recursos (bin/vortex-gestor, que ejecuta vortex-gestor-rs), sin VM:
#   1. sintaxis (bash -n) y shellcheck si está instalado;
#   2. el gestor entero (cargo test -p vortex-gestor) con /proc, cgroups, busctl, renice, vortex, quickshell,
#      nvidia-smi y un Hyprland falsos: foco, scopes, nice, modo juego (propio y ajeno), modo IA (Miku fuera,
#      CPU, CUDA, Vulkan, AMD y su pelea con el modo juego), presión de memoria y salida. Era la simulación
#      de este archivo cuando el gestor era de bash (con su ayudante en C, src/vortex-eventos.c);
#   3. «vortex gestor estado» con un estado escrito a mano.
# No toca el sistema: todo pasa en una carpeta temporal.
#
#   pruebas/gestor.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-gestor-prueba.XXXXXX")"
FALLOS=0
trap 'rm -rf "$T"' EXIT

bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
probar() { if eval "$2"; then bien "$1"; else mal "$1"; fi; }

echo "== Sintaxis"
for f in bin/vortex bin/vortex-gestor install/30-escritorio.sh pruebas/gestor.sh; do
  probar "bash -n $f" "bash -n '$AQUI/$f'"
done
if command -v shellcheck >/dev/null; then
  probar "shellcheck" "shellcheck -x -S warning '$AQUI/bin/vortex-gestor' '$AQUI/bin/vortex' '$AQUI/pruebas/gestor.sh'"
else
  echo "  --  shellcheck no está instalado: se salta"
fi

echo "== Gestor entero (cargo test -p vortex-gestor, en un mundo falso)"
if (cd "$AQUI/rust" && cargo test -p vortex-gestor) >"$T/cargo.log" 2>&1; then
  bien "cargo test -p vortex-gestor: $(grep -E '^test result' "$T/cargo.log" | awk '{s += $4} END {print s}') pruebas"
else
  mal "cargo test -p vortex-gestor falló:"
  grep -E '^test .* FAILED|panicked' "$T/cargo.log" | sed 's/^/        /'
fi
mkdir -p "$T/lib"
VORTEX_RUST_BIN="$T/lib" "$AQUI/bin/vortex-gestor" 2>"$T/sin-rust"
rc=$?
probar "sin el programa de Rust, el comando lo dice y sale con 3" "[[ $rc == 3 ]] && grep -q 'falta' '$T/sin-rust'"
probar "el servicio no reintenta con 3" "grep -qx 'RestartPreventExitStatus=3' '$AQUI/config/systemd/vortex-gestor.service'"

echo "== vortex gestor estado"
mkdir -p "$T/shim" "$T/run2/vortex"
cat >"$T/shim/systemctl" <<'EOF'
#!/usr/bin/env bash
case "$*" in
  *is-active*) echo active ;;
  *is-enabled*) echo enabled ;;
  *MemoryCurrent*) echo 4718592 ;;
esac
EOF
chmod +x "$T/shim/systemctl"
cat >"$T/run2/vortex/gestor" <<'EOF'
inicio=1700000000
pid=1
foco_pid=4001
foco_clase=kitty
foco_cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/app-vortex-kitty-4001.scope
foco_nice=-5
apps=3
juegos=1
modo_juego=propio
fondo_pausado=1
psi=vigilada
psi_eventos=2
psi_ultimo=1700000100
psi_valor=some avg10=3.10 avg60=1.00 avg300=0.20, full avg10=1.00 avg60=0.10 avg300=0.00
reclamos=1
shell_soltar=no sabe
modo_ia=propio
ia_programa=Ollama
ia_pid=9701
EOF
PATH="$T/shim:$PATH" XDG_RUNTIME_DIR="$T/run2" "$AQUI/bin/vortex" gestor estado >"$T/estado.txt" 2>&1
probar "estado: corre y lo cuenta" "grep -q 'activo desde las .*(usa 5 MB)' '$T/estado.txt' && grep -q 'kitty (pid 4001), con prioridad en app-vortex-kitty-4001.scope y nice -5' '$T/estado.txt' && grep -q 'modo juego: encendido por el gestor · fondo animado: en pausa' '$T/estado.txt'"
probar "estado: el modo IA" "grep -q 'Modo IA: encendido por el gestor (Ollama, pid 9701)' '$T/estado.txt'"
sed 's/^/      /' "$T/estado.txt"
rm "$T/run2/vortex/gestor"
PATH="$T/shim:$PATH" XDG_RUNTIME_DIR="$T/run2" "$AQUI/bin/vortex" gestor estado >"$T/estado.txt" 2>&1
probar "estado: sin el gestor corriendo" "grep -q 'no está corriendo' '$T/estado.txt'"

echo
if ((FALLOS)); then
  echo "$FALLOS pruebas fallaron"
  exit 1
fi
echo "Todas las pruebas pasaron."

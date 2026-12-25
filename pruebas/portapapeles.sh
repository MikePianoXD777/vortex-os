#!/usr/bin/env bash
# shellcheck disable=SC2015  # bien() y mal() nunca fallan
# Ctrl+Z en el portapapeles: clipboard/olvidar.sh (lo que borra de verdad, con un cliphist y un
# serpantinum-core falsos en una carpeta temporal) y que Clipboard.qml lo use. No toca tu historial.
#
#   pruebas/portapapeles.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SH="$AQUI/shell/src/quickshell/clipboard/olvidar.sh"
QML="$AQUI/shell/src/quickshell/clipboard/Clipboard.qml"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-portapapeles.XXXXXX")"
trap 'rm -rf "$T"' EXIT
fallos=0
bien() { printf '  ok  %s\n' "$1"; }
mal() { printf '  MAL %s\n' "$1"; fallos=$((fallos + 1)); }

mkdir -p "$T/bin" "$T/cache"
# El historial falso: «ID<TAB>texto», lo más nuevo primero
cat >"$T/bin/cliphist" <<FIN
#!/usr/bin/env bash
case "\$1" in
list) cat "$T/historial" ;;
delete) cut -f1 >"$T/quitar"; awk -F'\t' 'NR==FNR{q[\$1]=1;next} !(\$1 in q)' "$T/quitar" "$T/historial" >"$T/n"; mv "$T/n" "$T/historial" ;;
esac
FIN
cat >"$T/bin/serpantinum-core" <<FIN
#!/usr/bin/env bash
echo "\$*" >>"$T/core"
case "\$2" in
delete) grep -v "^\$3	" "$T/historial" >"$T/n"; mv "$T/n" "$T/historial" ;;
wipe) : >"$T/historial" ;;
esac
FIN
chmod +x "$T/bin/"*
export PATH="$T/bin:$PATH"
nuevo() { printf '4\tcuarto\n3\ttercero\n2\t[[ imagen ]]\n1\tprimero\n' >"$T/historial"; : >"$T/core"; touch "$T/cache/2.png" "$T/cache/4.png" "$T/cache/pinned.json"; }
ids() { cut -f1 "$T/historial" | tr '\n' ' '; }

nuevo
bash "$SH" "$T/m1" 0 "$T/cache" uno 3
[[ "$(ids)" == "4 2 1 " ]] && bien "al cerrar, se borra la entrada" || mal "no borró: $(ids)"

nuevo
mkdir "$T/m2" # Ctrl+Z
bash "$SH" "$T/m2" 0 "$T/cache" uno 3
bash "$SH" "$T/m2" 1 "$T/cache" uno 3
[[ "$(ids)" == "4 3 2 1 " ]] && bien "con Ctrl+Z no se borra nada, tampoco después" || mal "borró aunque se deshizo: $(ids)"
[[ ! -e "$T/m2" ]] && bien "el respaldo quita su marca" || mal "quedó la marca"

nuevo
bash "$SH" "$T/m3" 1 "$T/cache" uno 4
[[ "$(ids)" == "3 2 1 " ]] && bien "si el shell se reinicia, el respaldo lo olvida igual" || mal "el respaldo no borró: $(ids)"
[[ ! -e "$T/m3" ]] && bien "y no deja marcas" || mal "quedó la marca del respaldo"

nuevo
bash "$SH" "$T/m4" 0 "$T/cache" hasta 4
grep -q "clipboard wipe" "$T/core" && [[ -z "$(ids)" ]] && bien "«Limpiar» sin nada nuevo: se vacía todo" || mal "no vació: $(ids)"

nuevo
printf '5\tcopiado después\n%s\n' "$(cat "$T/historial")" >"$T/n" && mv "$T/n" "$T/historial"
bash "$SH" "$T/m5" 0 "$T/cache" hasta 4
[[ "$(ids)" == "5 " ]] && bien "«Limpiar» deja lo que copiaste después" || mal "quedó: $(ids)"
[[ ! -e "$T/cache/2.png" && ! -e "$T/cache/4.png" && -e "$T/cache/pinned.json" ]] && bien "y borra las imágenes sacadas de lo borrado" || mal "quedaron imágenes: $(ls "$T/cache")"

nuevo
bash "$SH" "$T/m6" 0 "$T/cache" uno '3; rm -rf /'
[[ "$(ids)" == "4 3 2 1 " ]] && bien "un número raro no hace nada" || mal "hizo algo con un id raro"

echo "== Clipboard.qml"
grep -q 'olvidar.sh' "$QML" && grep -q 'function deshacer' "$QML" && bien "borra con olvidar.sh y se puede deshacer" || mal "no usa olvidar.sh"
! grep -q '"clipboard", "delete"\|"clipboard", "wipe"' "$QML" && bien "nada se borra al momento" || mal "todavía borra al momento"
grep -q 'onDestruction: olvidar()' "$QML" && bien "al descargar el panel también se olvida" || mal "falta olvidar al descargar"

((fallos == 0)) && echo "Todo bien" || { echo "$fallos fallos"; exit 1; }

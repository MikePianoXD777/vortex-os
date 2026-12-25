#!/usr/bin/env bash
# Olvida de verdad lo que se borró en el portapapeles (Clipboard.qml lo esconde primero, para Ctrl+Z).
#
#   olvidar.sh MARCA ESPERA CACHÉ uno ID     una entrada
#   olvidar.sh MARCA ESPERA CACHÉ hasta ID   «Limpiar»: todo lo que había (lo copiado después se queda)
#
# Con ESPERA > 0 es el respaldo: aunque el shell se reinicie, pasado ese rato se olvida. MARCA es una
# carpeta que se crea para quedarse con el turno (mkdir es atómico): quien la crea decide, y los demás
# ya no hacen nada. Ctrl+Z la crea sin borrar nada. El respaldo, que es el último, la quita.
marca="$1" espera="$2" cache="$3" que="$4" id="$5"
[[ "$id" =~ ^[0-9]+$ ]] || exit 1
if ((espera > 0)); then
  sleep "$espera"
  if ! mkdir "$marca" 2>/dev/null; then
    rmdir "$marca" 2>/dev/null
    exit 0
  fi
  trap 'rmdir "$marca" 2>/dev/null' EXIT
else
  mkdir "$marca" 2>/dev/null || exit 0
fi

if [[ "$que" == uno ]]; then
  serpantinum-core clipboard delete "$id" --cache-dir "$cache"
  exit
fi
ultimo="$(cliphist list | head -n 1 | cut -f1)"
[[ -n "$ultimo" ]] || exit 0
if ((ultimo <= id)); then
  serpantinum-core clipboard wipe --cache-dir "$cache"
  exit
fi
viejas="$(cliphist list | awk -F'\t' -v hasta="$id" '$1 + 0 <= hasta')"
[[ -n "$viejas" ]] || exit 0
cliphist delete <<<"$viejas"
# Las imágenes que se sacaron de esas entradas para enseñarlas
while IFS=$'\t' read -r n _; do rm -f "$cache/$n".*; done <<<"$viejas"

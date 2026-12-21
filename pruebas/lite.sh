#!/usr/bin/env bash
# Pruebas de Vortexine's Lite (5.1.7): «vortex lite» marca la PC, quita Vortex Studio y Android (preguntando)
# y deja la caché de pacman en una sola versión; «vortex completa» lo regresa. Con sudo, pacman, paccache,
# systemctl y df falsos, y un HOME, una marca y una carpeta de Android temporales: no toca tu sistema.
#
#   pruebas/lite.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-lite-prueba.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
probar() { if eval "$2"; then bien "$1"; else mal "$1"; fi; }

mkdir -p "$T/bin" "$T/casa" "$T/android/images"
# sudo falso: corre lo que le piden como tú (todo apunta a carpetas temporales).
printf '#!/usr/bin/env bash\nexec "$@"\n' >"$T/bin/sudo"
# pacman falso: «instalados» es la lista de paquetes; -Rns los quita de ahí y lo anota.
cat >"$T/bin/pacman" <<FALSO
#!/usr/bin/env bash
case "\$1" in
  -Q) grep -qx "\$2" "$T/instalados" 2>/dev/null ;;
  -Rns) shift; for p in "\$@"; do [[ "\$p" == -* ]] && continue; echo "\$p" >>"$T/quitados"
          grep -vx "\$p" "$T/instalados" >"$T/i.tmp"; mv "$T/i.tmp" "$T/instalados"; done ;;
  *) exit 0 ;;
esac
FALSO
printf '#!/usr/bin/env bash\necho "$*" >>"%s/paccache.log"\n' "$T" >"$T/bin/paccache"
printf '#!/usr/bin/env bash\nexit 0\n' >"$T/bin/systemctl"
printf '#!/usr/bin/env bash\nexit 0\n' >"$T/bin/waydroid"
chmod +x "$T/bin/"*

vortex() {
  env -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u XDG_DATA_HOME HOME="$T/casa" XDG_CACHE_HOME="$T/cache" \
    XDG_RUNTIME_DIR="$T/run" VORTEX_LITE_MARCA="$T/etc/vortex/lite" VORTEX_ANDROID_VAR="$T/android" \
    VORTEX_PACCACHE_CONF="$T/etc/paccache.d/vortex.conf" PATH="$T/bin:$PATH" bash "$AQUI/bin/vortex" "$@"
}

echo "== Completa de fábrica =="
probar "estado: completa" "vortex lite estado | grep -q 'completo'"

echo "== Lite sin terminal y con Android: no toca nada =="
printf 'vortex-studio\nwaydroid\n' >"$T/instalados"
vortex lite </dev/null >/dev/null 2>&1
probar "no marca la PC" "[[ ! -e '$T/etc/vortex/lite' ]]"
probar "no borra Android" "[[ -d '$T/android/images' ]]"

echo "== Lite, diciendo que no =="
echo n | script -qec "env -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u XDG_DATA_HOME HOME='$T/casa' XDG_RUNTIME_DIR='$T/run' VORTEX_LITE_MARCA='$T/etc/vortex/lite' VORTEX_ANDROID_VAR='$T/android' VORTEX_PACCACHE_CONF='$T/etc/paccache.d/vortex.conf' PATH='$T/bin:$PATH' bash '$AQUI/bin/vortex' lite" /dev/null >/dev/null 2>&1
probar "no marca la PC" "[[ ! -e '$T/etc/vortex/lite' ]]"
probar "Studio se queda" "grep -qx vortex-studio '$T/instalados'"

echo "== Lite, diciendo que sí =="
mkdir -p "$T/casa/.local/share/waydroid" "$T/casa/.local/share/applications"
: >"$T/casa/.local/share/applications/waydroid.com.whatsapp.desktop"
echo s | script -qec "env -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u XDG_DATA_HOME HOME='$T/casa' XDG_RUNTIME_DIR='$T/run' VORTEX_LITE_MARCA='$T/etc/vortex/lite' VORTEX_ANDROID_VAR='$T/android' VORTEX_PACCACHE_CONF='$T/etc/paccache.d/vortex.conf' PATH='$T/bin:$PATH' bash '$AQUI/bin/vortex' lite" /dev/null >"$T/salida" 2>&1
probar "marca la PC como Lite" "[[ -e '$T/etc/vortex/lite' ]]"
probar "quita Vortex Studio" "grep -qx vortex-studio '$T/quitados'"
probar "quita Waydroid" "grep -qx waydroid '$T/quitados'"
probar "borra la imagen de Android" "[[ ! -e '$T/android' ]]"
probar "borra los datos y accesos de Android" "[[ ! -e '$T/casa/.local/share/waydroid' && ! -e '$T/casa/.local/share/applications/waydroid.com.whatsapp.desktop' ]]"
probar "Studio no vuelve con actualizar" "[[ -e '$T/casa/.local/state/vortex/studio-ofrecido' ]]"
probar "caché de pacman: 1 versión y nada de lo quitado" "grep -q -- '-qrk1' '$T/paccache.log' && grep -q -- '-qruk0' '$T/paccache.log'"
probar "…y así se queda cada semana" "grep -q 'paccache -rk1' '$T/etc/paccache.d/vortex.conf'"
probar "dice cuánto liberó" "grep -q 'más libres' '$T/salida'"
probar "estado: Lite" "vortex lite estado | grep -q 'Lite'"
VORTEX_LITE_MARCA="$T/etc/vortex/lite" bash "$AQUI/bin/vortex-android" preparar >"$T/android.out" 2>&1
probar "Android no se instala en la Lite (ni pide contraseña)" "grep -q 'vortex completa' '$T/android.out'"

echo "== Completa =="
vortex completa >/dev/null 2>&1
probar "quita la marca" "[[ ! -e '$T/etc/vortex/lite' ]]"
probar "Studio vuelve con la próxima actualización" "[[ ! -e '$T/casa/.local/state/vortex/studio-ofrecido' ]]"

if ((FALLOS)); then echo "$FALLOS pruebas fallaron"; exit 1; fi
echo "Todo bien"

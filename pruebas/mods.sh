#!/usr/bin/env bash
# shellcheck disable=SC2015,SC2034
# Prueba de «vortex mods» (1.10, botones Modrinth y CurseForge del calendario) en un HOME temporal con
# instancias falsas de Prism, TLauncher y una carpeta agregada a mano: no toca tu Minecraft. Lo de
# Modrinth (buscar e instalar) se prueba con uno de mentira y, si hay internet, también con el de verdad (baja a la
# carpeta temporal).
#
#   pruebas/mods.sh
set -uo pipefail
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# El binario de Rust que prueba: el compilado en rust/target (VORTEX_RUST_BIN=… prueba otro). Si falta, se compila.
export VORTEX_RUST_BIN="${VORTEX_RUST_BIN:-${CARGO_TARGET_DIR:-$AQUI/rust/target}/debug}"
[[ -x "$VORTEX_RUST_BIN/vortex-mods-rs" ]] || (cd "$AQUI/rust" && cargo build -q -p vortex-extras) || exit 1
T="$(mktemp -d "${TMPDIR:-/tmp}/vortex-mods.XXXXXX")"
trap 'rm -rf "$T"' EXIT
FALLOS=0
bien() { printf '  ok  %s\n' "$*"; }
mal() { printf '  MAL %s\n' "$*"; FALLOS=$((FALLOS + 1)); }
probar() { if eval "$2"; then bien "$1"; else mal "$1"; fi; }

H="$T/home"
mkdir -p "$T/bin" "$H/Descargas"
printf '#!/bin/sh\necho "%s"\n' "$H/Descargas" >"$T/bin/xdg-user-dir"
chmod +x "$T/bin/xdg-user-dir"
mods() {
  HOME="$H" XDG_CONFIG_HOME="$H/.config" XDG_DATA_HOME="$H/.local/share" PATH="$T/bin:$PATH" \
    bash "$AQUI/bin/vortex" mods "$@"
}

# Prism (Flatpak): una con NeoForge y otra con Fabric (carpeta «.minecraft», como las viejas)
P="$H/.var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/instances"
mkdir -p "$P/Mi pack/minecraft" "$P/Fabricosa/.minecraft"
printf 'name=Mi pack\n' >"$P/Mi pack/instance.cfg"
echo '{"components":[{"uid":"net.minecraft","version":"1.21.1"},{"uid":"net.neoforged","version":"21.1.77"}]}' >"$P/Mi pack/mmc-pack.json"
printf 'name=Fabricosa\n' >"$P/Fabricosa/instance.cfg"
echo '{"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.16"}]}' >"$P/Fabricosa/mmc-pack.json"
# TLauncher: .minecraft con su versión de Fabric (la más nueva manda)
mkdir -p "$H/.tlauncher" "$H/.minecraft/versions/1.20.4" "$H/.minecraft/versions/fabric-loader-0.19.5-1.21.3"
touch -d '2 days ago' "$H/.minecraft/versions/1.20.4"
# Otro launcher, agregado a mano
mkdir -p "$T/otro launcher/juego/versions/neoforge-21.4.10"

echo "== vortex mods instancias"
mods instancias >"$T/inst.json"
probar "salen las 3 (2 de Prism y TLauncher)" "[[ \$(jq length '$T/inst.json') == 3 ]]"
probar "Prism con NeoForge: versión y loader del mmc-pack" \
  "jq -e '.[] | select(.nombre == \"Mi pack\" and .launcher == \"Prism\" and .version == \"1.21.1\" and .loader == \"neoforge\" and (.ruta | endswith(\"Mi pack/minecraft\")))' '$T/inst.json' >/dev/null"
probar "Prism con carpeta .minecraft y Fabric" \
  "jq -e '.[] | select(.nombre == \"Fabricosa\" and .loader == \"fabric\" and (.ruta | endswith(\"Fabricosa/.minecraft\")))' '$T/inst.json' >/dev/null"
probar "TLauncher: adivina 1.21.3 con Fabric de versions/" \
  "jq -e '.[] | select(.launcher == \"TLauncher\" and .version == \"1.21.3\" and .loader == \"fabric\")' '$T/inst.json' >/dev/null"

echo "== vortex mods agregar / quitar"
mods agregar "$T/otro launcher/juego" >/dev/null
mods agregar "$T/otro launcher/juego" >/dev/null
probar "se guarda una sola vez" "[[ \$(grep -c . '$H/.config/vortex/minecraft-carpetas') == 1 ]]"
mods instancias >"$T/inst.json"
probar "la tuya sale al final, con NeoForge 21.4 = 1.21.4" \
  "jq -e '.[-1] | select(.launcher == \"Tuya\" and .nombre == \"juego\" and .version == \"1.21.4\" and .loader == \"neoforge\")' '$T/inst.json' >/dev/null"
probar "una carpeta que no existe no se agrega" "! mods agregar '$T/no-existe' 2>/dev/null"
mods quitar "$T/otro launcher/juego"
probar "quitar la saca de la lista (sin borrar nada)" "[[ \$(mods instancias | jq length) == 3 && -d '$T/otro launcher/juego' ]]"

echo "== vortex mods descargas / mover (lo de CurseForge)"
echo jar >"$H/Descargas/jei-1.21.1.jar"
mkdir -p "$T/zip/shaders" "$T/zip2"
echo x >"$T/zip/shaders/final.fsh"
echo '{}' >"$T/zip2/pack.mcmeta"
(cd "$T/zip" && python3 -I -m zipfile -c "$H/Descargas/Complementary.zip" shaders)
(cd "$T/zip2" && python3 -I -m zipfile -c "$H/Descargas/Faithful.zip" pack.mcmeta)
echo viejo >"$H/Descargas/viejo.jar"
touch -d '10 days ago' "$H/Descargas/viejo.jar"
touch "$H/Descargas/nota.txt"
mods descargas >"$T/desc.json"
probar "salen los .jar y .zip recientes (no el viejo ni el .txt)" "[[ \$(jq -r '.[].nombre' '$T/desc.json' | sort | tr '\n' ' ') == 'Complementary.zip Faithful.zip jei-1.21.1.jar ' ]]"
DEST="$P/Mi pack/minecraft"
mods mover "$H/Descargas/jei-1.21.1.jar" "$DEST" >/dev/null
probar "el .jar va a mods/" "[[ -f '$DEST/mods/jei-1.21.1.jar' && ! -e '$H/Descargas/jei-1.21.1.jar' ]]"
mods mover "$H/Descargas/Complementary.zip" "$DEST" >/dev/null
probar "un .zip con shaders/ va a shaderpacks/" "[[ -f '$DEST/shaderpacks/Complementary.zip' ]]"
mods mover "$H/Descargas/Faithful.zip" "$DEST" >/dev/null
probar "un .zip con pack.mcmeta va a resourcepacks/" "[[ -f '$DEST/resourcepacks/Faithful.zip' ]]"
echo otro >"$H/Descargas/jei-1.21.1.jar"
probar "no pisa uno con el mismo nombre" "! mods mover '$H/Descargas/jei-1.21.1.jar' '$DEST' 2>/dev/null && [[ \$(cat '$DEST/mods/jei-1.21.1.jar') == jar ]]"

echo "== vortex mods con un Modrinth de mentira (en esta PC, sin internet)"
mkdir -p "$T/api"
cat >"$T/servidor.py" <<'PY'
# Un Modrinth de mentira: responde lo justo y anota lo que se le pide.
import hashlib, http.server, json, sys, urllib.parse
raiz = sys.argv[1]
def archivo(nombre, cuerpo=None, sha=None, primary=True):
    cuerpo = nombre if cuerpo is None else cuerpo
    return {"filename": nombre, "primary": primary, "url": f"http://127.0.0.1:{puerto}/baja/{urllib.parse.quote(cuerpo, safe='')}",
            "hashes": {"sha512": sha or hashlib.sha512(cuerpo.encode()).hexdigest()}}
def version(*archivos, deps=(), tipo="release"):
    return {"version_type": tipo, "files": list(archivos),
            "dependencies": [{"project_id": d, "dependency_type": t} for d, t in deps]}
def proyectos():
    return {
        "bueno": [version(archivo("beta.jar"), tipo="beta"),
                  version(archivo("extra.jar", primary=False), archivo("bueno 1.0+x.jar"), deps=[("dep", "required"), ("opcional", "optional"), (None, "required")])],
        "dep": [version(archivo("dep.jar"), tipo="beta", deps=[("bueno", "required")])],
        "opcional": [version(archivo("opcional.jar"))],
        "danado": [version(archivo("danado.jar", sha="0" * 128))],
        "sinhuella": [version({"filename": "sinhuella.jar", "primary": True, "url": f"http://127.0.0.1:{puerto}/baja/x", "hashes": {}})],
        "sube": [version(archivo("../sube.jar"))],
        "absoluta": [version(archivo(raiz + "/absoluta.jar"))],
        "puntos": [version(archivo(".."))],
        "vacio": [version()],
        "caido": [version(dict(archivo("caido.jar"), url=f"http://127.0.0.1:{puerto}/no-existe"))],
        "nada": [],
    }
class M(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def responde(self, cuerpo, codigo=200):
        self.send_response(codigo); self.send_header("Content-Length", str(len(cuerpo))); self.end_headers(); self.wfile.write(cuerpo)
    def do_POST(self):
        pedido = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        open(raiz + "/registro", "a").write("POST " + self.path + " " + json.dumps(pedido) + "\n")
        self.responde(json.dumps({h: {"project_id": "ZZ" if i % 2 else "AA"} for i, h in enumerate(sorted(pedido["hashes"]))}).encode())
    def do_GET(self):
        open(raiz + "/registro", "a").write("GET " + urllib.parse.unquote(self.path) + "\n")
        ruta = urllib.parse.urlparse(self.path).path
        if ruta.startswith("/baja/"): return self.responde(urllib.parse.unquote(ruta[6:]).encode())
        if ruta == "/search":
            return self.responde(json.dumps({"hits": [{"project_id": "A1", "slug": "a", "title": "Título «a»", "description": "x", "icon_url": None,
                                                       "downloads": 123456789, "author": "yo", "project_type": "mod"}]}).encode())
        if ruta == "/tag/category":
            c = lambda n, g, t="mod": {"name": n, "header": g, "project_type": t, "icon": "<svg/>"}
            return self.responde(json.dumps([c("z", "features"), c("b", "categories"), c("raro", "otro"), c("a", "categories"), c("s", "categories", "shader")]).encode())
        p = ruta.split("/")
        if len(p) == 4 and p[1] == "project" and p[2] in proyectos(): return self.responde(json.dumps(proyectos()[p[2]]).encode())
        self.responde(b"no", 404)
s = http.server.HTTPServer(("127.0.0.1", 0), M)
puerto = s.server_port
open(raiz + "/puerto", "w").write(str(puerto))
s.serve_forever()
PY
python3 -I "$T/servidor.py" "$T/api" &
SERVIDOR=$!
trap 'kill "$SERVIDOR" 2>/dev/null; rm -rf "$T"' EXIT
for _ in $(seq 1 50); do [[ -s "$T/api/puerto" ]] && break; sleep 0.1; done
export VORTEX_MODS_API no_proxy=127.0.0.1 NO_PROXY=127.0.0.1
VORTEX_MODS_API="http://127.0.0.1:$(cat "$T/api/puerto")"
I="$T/instancia"
mkdir -p "$I"
pedidos() { cat "$T/api/registro"; : >"$T/api/registro"; }
mods buscar --version 1.21.1 --loader fabric --categoria magic hola ñu >"$T/busca.json"
probar "buscar: el JSON que lee el panel" "[[ \"\$(jq -c . '$T/busca.json')\" == '[{\"id\":\"A1\",\"slug\":\"a\",\"titulo\":\"Título «a»\",\"descripcion\":\"x\",\"icono\":\"\",\"descargas\":123456789,\"autor\":\"yo\",\"tipo\":\"mod\"}]' ]]"
probar "y lo que pide a Modrinth" "[[ \"\$(pedidos)\" == 'GET /search?limit=30&index=relevance&query=hola ñu&facets=[[\"project_type:mod\"],[\"categories:magic\"],[\"versions:1.21.1\"],[\"categories:fabric\"]]' ]]"
mods buscar --tipo shader --loader fabric "" >/dev/null
probar "sin texto, los más bajados (y un shader no lleva loader)" "[[ \"\$(pedidos)\" == 'GET /search?limit=30&index=downloads&query=&facets=[[\"project_type:shader\"]]' ]]"
probar "categorías: por grupo y nombre" "[[ \"\$(mods categorias | jq -r '.[].nombre' | tr '\\n' ' ')\" == 'a b z raro ' ]]"
pedidos >/dev/null
mods instalar bueno "$I" --version 1.21.1 --loader fabric >"$T/salida" 2>"$T/err"; rc=$?
probar "instala la estable (su archivo principal) y lo que necesita, no lo opcional" \
  "((rc == 0)) && [[ \"\$(ls -A '$I/mods' | tr '\\n' '|')\" == 'bueno 1.0+x.jar|dep.jar|' && \"\$(cat '$T/salida')\" == 'instalado: bueno 1.0+x.jar
instalado: dep.jar
ya estaba: bueno 1.0+x.jar' ]]"
probar "pide la versión y el loader de la instancia" "pedidos | head -1 | grep -qxF 'GET /project/bueno/version?game_versions=[\"1.21.1\"]&loaders=[\"fabric\"]'"
probar "instalados: por la huella, sin repetir" "[[ \"\$(mods instalados '$I' | jq -c .)\" == '[\"AA\",\"ZZ\"]' && \"\$(mods instalados '$I' --tipo shader)\" == '[]' ]]"
todo() { (cd "$T" && find instancia api -type f ! -name registro ! -name puerto | sort); }
antes="$(todo)"
for caso in "danado:llegó dañado" "sinhuella:llegó dañado" "sube:nombre de archivo raro" "absoluta:nombre de archivo raro" \
  "puntos:nombre de archivo raro" "vacio:nombre de archivo raro" "caido:no se pudo bajar" "nada:no hay una versión de «nada» para esa versión" \
  "no-existe:no se pudo consultar Modrinth" "../tag:no se pudo consultar Modrinth"; do
  mods instalar "${caso%%:*}" "$I" >/dev/null 2>"$T/err"; rc=$?
  probar "«${caso%%:*}»: lo dice y no deja nada" "((rc == 1)) && grep -qF '${caso#*:}' '$T/err' && [[ \"\$(todo)\" == \"\$antes\" ]]"
done
unset VORTEX_MODS_API

echo "== vortex mods buscar / instalar (Modrinth)"
if curl -fsS --max-time 5 -o /dev/null https://api.modrinth.com/v2/tag/loader; then
  mods buscar --version 1.20.1 --loader fabric sodium >"$T/busca.json"
  probar "busca Sodium para 1.20.1 Fabric" "jq -e '.[] | select(.slug == \"sodium\" and .id == \"AANobbMI\")' '$T/busca.json' >/dev/null"
  probar "los filtros de mods traen Optimización con su ícono" "bash '$AQUI/bin/vortex-mods' categorias | jq -e '.[] | select(.nombre == \"optimization\" and .grupo == \"categories\" and (.icono | startswith(\"<svg\")))' >/dev/null"
  probar "los de shaders traen rendimiento (PC lenta)" "bash '$AQUI/bin/vortex-mods' categorias --tipo shader | jq -e '.[-1].grupo == \"performance impact\" and any(.[]; .nombre == \"potato\")' >/dev/null"
  probar "filtrar por categoría cambia lo que sale" "[[ \$(mods buscar --version 1.20.1 --loader fabric --categoria optimization | jq -r '.[0].id') != \$(mods buscar --version 1.20.1 --loader fabric --categoria magic | jq -r '.[0].id') ]]"
  F="$P/Fabricosa/.minecraft"
  mods instalar AANobbMI "$F" --version 1.20.1 --loader fabric >/dev/null
  probar "instala Sodium en la instancia elegida" "compgen -G '$F/mods/sodium-fabric-*.jar' >/dev/null"
  probar "la marca como instalada" "mods instalados '$F' | jq -e 'index(\"AANobbMI\")' >/dev/null"
  probar "si no hay versión, lo dice y no baja nada" "! mods instalar AANobbMI '$F' --version 1.2 --loader fabric 2>/dev/null"
else
  echo "  --  sin internet: no se prueba Modrinth"
fi

echo
if ((FALLOS)); then echo "$FALLOS fallaron"; exit 1; fi
echo "Todo bien"

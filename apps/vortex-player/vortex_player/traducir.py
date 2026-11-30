"""Letras traducidas y con pronunciación (romaji): «Original» · «Traducción» · «Pronunciación».

Usa el endpoint `gtx` de Google Translate por POST (`q=<líneas>`, sin llave), en tandas de hasta 4 000 caracteres,
y empareja el resultado línea por línea con la letra. Lo traducido se guarda junto a la caché de letras
(`<mismo nombre>.trad.json`, el mismo formato que la versión de Rust); sin internet solo sale lo que ya esté guardado.

`pedir(q) -> list` lanza `OSError` sin conexión y `ValueError` si la respuesta no se entiende.
"""
from __future__ import annotations

import hashlib
import json
import os
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Callable

from . import letras

URL = "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={destino}&dt=t&dt=rm"
MAX_TANDA = 4000    # caracteres máximos por petición
DESTINO = "es"      # el idioma al que se traduce de fábrica
MARCA = " ¶ "       # separador para volver a emparejar cuando Google junta las líneas
TOPE_UNA_POR_UNA = 60

# idiomas que se escriben con otro alfabeto y a los que Google les da pronunciación
_ROMANIZADOS = frozenset(
    "ja ko zh ru uk bg be sr mk el ar fa he iw hi bn th ka hy ta te ur ml kn mr gu pa ne si my km lo mn kk ky tg uz yi am".split())

Pedir = Callable[[str], list]


def tiene_romaji(idioma: str) -> bool:
    """Si el idioma tiene romanización (ja, ko, zh, ru…)."""
    return (idioma or "").replace("_", "-").split("-")[0] in _ROMANIZADOS


@dataclass
class Traduccion:
    """Una letra traducida: una entrada por línea de la letra original (las vacías, vacías)."""
    idioma: str = ""                                   # el idioma detectado («ja», «en», «es»…)
    destino: str = ""                                  # al que se tradujo («es»)
    traduccion: list[str] = field(default_factory=list)
    romaji: list[str] = field(default_factory=list)    # la pronunciación; vacía si el idioma no tiene
    huella: str = ""                                   # para saber si la letra cambió desde que se tradujo

    def hay_traduccion(self) -> bool:
        """Si sale el botón «Traducción»: la letra no estaba ya en español y hay algo traducido."""
        return self.idioma != (self.destino or DESTINO) and any(l.strip() for l in self.traduccion)

    def hay_romaji(self) -> bool:
        """Si sale el botón «Pronunciación»: el idioma tiene romanización y la hubo."""
        return tiene_romaji(self.idioma) and any(l.strip() for l in self.romaji)

    def a_dict(self) -> dict:
        return asdict(self)

    @staticmethod
    def de_dict(o: dict) -> "Traduccion | None":
        try:
            lista = lambda x: [s for s in x if isinstance(s, str)] if isinstance(x, list) else None
            t, r = lista(o["traduccion"]), lista(o["romaji"])
            if t is None or r is None or not isinstance(o["idioma"], str):
                return None
            return Traduccion(o["idioma"], str(o.get("destino") or ""), t, r, str(o.get("huella") or ""))
        except (KeyError, TypeError):
            return None


def leer_respuesta(v) -> dict | None:
    """De una respuesta de `gtx` a {traduccion, romaji, idioma}: `[0]` son segmentos `[traducido, original, …]`; el
    que lleva texto en `[3]` es la romanización (Google la manda sin saltos de línea); `[2]` es el idioma."""
    if not isinstance(v, list) or not v or not isinstance(v[0], list):
        return None
    traduccion, romajis = "", []
    for s in v[0]:
        if not isinstance(s, list):
            continue
        if s and isinstance(s[0], str):
            traduccion += s[0]
        if len(s) > 3 and isinstance(s[3], str) and s[3]:
            romajis.append(s[3])
    idioma = v[2] if len(v) > 2 and isinstance(v[2], str) else ""
    return {"traduccion": traduccion, "romaji": " ".join(romajis), "idioma": idioma}


def tandas(lineas: list[str], maximo: int = MAX_TANDA) -> list[list[int]]:
    """Reparte los índices de las líneas con texto en tandas de a lo más `maximo` caracteres (contando el salto
    de línea que las une). Una línea que sola pasa del máximo va en su propia tanda."""
    salida: list[list[int]] = []
    actual: list[int] = []
    largo = 0
    for i, l in enumerate(lineas):
        if not l.strip():
            continue
        n = len(l) + 1
        if actual and largo + n > maximo:
            salida.append(actual)
            actual, largo = [], 0
        actual.append(i)
        largo += n
    if actual:
        salida.append(actual)
    return salida


def pedir_gtx(destino: str = DESTINO) -> Pedir:
    """El `pedir` de verdad: POST con `q=` en el cuerpo, `application/x-www-form-urlencoded`."""
    url = URL.replace("{destino}", destino)

    def pedir(q: str) -> list:
        if os.environ.get("VORTEX_PLAYER_SIN_RED"):   # las pruebas no salen a internet
            raise OSError("sin red (pruebas)")
        req = urllib.request.Request(url, data=urllib.parse.urlencode({"q": q}).encode(), headers={
            "Content-Type": "application/x-www-form-urlencoded", "User-Agent": letras.AGENTE})
        with urllib.request.urlopen(req, timeout=20) as r:
            return json.loads(r.read().decode("utf-8", "replace"))
    return pedir


def _partir(texto: str, sep: str, n: int) -> list[str] | None:
    v = [x.strip() for x in texto.rstrip("\n").split(sep)]
    return v if len(v) == n else None


def _leer(pedir: Pedir, q: str) -> dict | None:
    """Para los reintentos: lo que sea que falle, no es un error (se prueba otra forma)."""
    try:
        return leer_respuesta(pedir(q))
    except (OSError, ValueError):
        return None


def _tanda(pedir: Pedir, textos: list[str]) -> tuple[list[str], list[str], str]:
    """Traduce una tanda de líneas (todas con texto): (traducción, romaji, idioma), una entrada por línea."""
    n = len(textos)
    r1 = leer_respuesta(pedir("\n".join(textos)))
    if r1 is None:
        raise ValueError("Respuesta rara de Google Translate")
    tr = _partir(r1["traduccion"], "\n", n)
    rm = _partir(r1["romaji"], "\n", n)
    quiere_romaji = bool(r1["romaji"].strip())
    if tr is None or (quiere_romaji and rm is None):
        # Google juntó o partió líneas: otra vez, con una marca entre ellas que sí se conserva
        r2 = _leer(pedir, MARCA.join(textos))
        if r2:
            tr = tr or _partir(r2["traduccion"], "¶", n)
            if quiere_romaji:
                rm = rm or _partir(r2["romaji"], "¶", n)
    if tr is None:
        # última salida: línea por línea (tope de 60 para no pasarse de peticiones)
        tr = []
        for k, t in enumerate(textos):
            r = _leer(pedir, t) if k < TOPE_UNA_POR_UNA else None
            tr.append(r["traduccion"].strip() if r else "")
    return tr, rm or [], r1["idioma"]


def huella(lineas: list[str]) -> str:
    """Para saber si la letra cambió."""
    return hashlib.sha1("\n".join(lineas).encode()).hexdigest()[:16]


def traducir_lineas(pedir: Pedir, lineas: list[str], destino: str = DESTINO) -> Traduccion:
    """Traduce una letra (una cadena por línea; las vacías se quedan vacías). El idioma detectado es el de la
    primera tanda. Si la letra ya está en el idioma de destino no se manda nada de traducción."""
    t = Traduccion(destino=destino, traduccion=[""] * len(lineas), romaji=[""] * len(lineas), huella=huella(lineas))
    for indices in tandas(lineas):
        tr, rm, idioma = _tanda(pedir, [lineas[i].strip() for i in indices])
        if not t.idioma:
            t.idioma = idioma
        for k, i in enumerate(indices):
            if k < len(tr):
                # si Google la dejó igual (ya estaba en español), no es una traducción
                t.traduccion[i] = "" if tr[k].strip() == lineas[i].strip() else tr[k]
            if k < len(rm):
                t.romaji[i] = rm[k]
        if t.idioma == destino:
            # ya está en el idioma de destino: no hay nada más que traducir
            t.traduccion, t.romaji = [""] * len(lineas), [""] * len(lineas)
            break
    return t


def archivo(carpeta: Path | str, titulo: str, artista: str, segundos: int) -> Path:
    """El archivo de la caché: el mismo nombre que la de la letra pero `.trad.json`."""
    letra = letras._archivo(Path(carpeta), titulo, artista, segundos)
    return letra.with_name(f"{letra.stem}.trad.json")


def guardada(carpeta: Path | str, titulo: str, artista: str, segundos: int, lineas: list[str]) -> Traduccion | None:
    """Lo que haya guardado de esa letra (solo si no cambió: misma huella). Sin internet es lo único que sale."""
    try:
        t = Traduccion.de_dict(json.loads(archivo(carpeta, titulo, artista, segundos).read_text(encoding="utf-8")))
    except (OSError, ValueError, TypeError):
        return None
    return t if t and t.huella == huella(lineas) and len(t.traduccion) == len(lineas) else None


def de_con(pedir: Pedir, carpeta: Path | str, titulo: str, artista: str, segundos: int, lineas: list[str],
           destino: str = DESTINO) -> Traduccion:
    """La traducción guardada, o la pide (`pedir`) y la guarda. Lanza `OSError` si no hay conexión y no estaba guardada."""
    t = guardada(carpeta, titulo, artista, segundos, lineas)
    if t:
        return t
    try:
        t = traducir_lineas(pedir, lineas, destino)
    except ValueError as e:
        raise OSError(str(e)) from None
    f = archivo(carpeta, titulo, artista, segundos)
    try:
        f.parent.mkdir(parents=True, exist_ok=True)
        tmp = f.with_name(f.name + ".tmp")
        tmp.write_text(json.dumps(t.a_dict(), ensure_ascii=False), encoding="utf-8")
        os.replace(tmp, f)
    except OSError:
        pass
    return t


def de(carpeta: Path | str, titulo: str, artista: str, segundos: int, lineas: list[str]) -> Traduccion:
    """`de_con` con internet de verdad, al español."""
    return de_con(pedir_gtx(DESTINO), carpeta, titulo, artista, segundos, lineas, DESTINO)

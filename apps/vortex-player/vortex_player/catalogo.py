"""El catálogo de YouTube Music: la página de un artista (foto, populares, álbumes, sencillos) y la de un álbum
(portada, año, canciones), con `browse`. Reutiliza `descargas` (`_pedir_json`, `YTM_CLIENTE`, `artista_id`…).

Todo se guarda un día en la caché (`<cache>/catalogo/<hash>.json`, el mismo formato que el de Rust): sin internet
se da lo que haya guardado, aunque sea viejo. Las pruebas pasan un `pedir` de mentira (respuestas JSON guardadas).

`pedir(url, cuerpo) -> dict` lanza `OSError` sin conexión y `ValueError` si la respuesta no se entiende.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import time
from pathlib import Path
from typing import Callable

from . import descargas
from .descargas import YTM_CLIENTE, _pedir_json, _segundos, _texto, _todos

VIGENCIA = 86_400.0   # lo guardado vale un día
URL_BROWSE = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false"

_RE_TAMANO = re.compile(r"=w\d+-h\d+")
_RE_ANIO = re.compile(r"\b(19|20)\d\d\b")
_RE_SINGLE = re.compile(r"Single|Sencillo|EP")
_RE_OLAK = re.compile(r'"playlistId":\s*"(OLAK[\w-]+)"')

Pedir = Callable[[str, dict], dict]


class ErrorCatalogo(Exception):
    """Base: sin conexión (y nada guardado) o YouTube contestó algo que no se entiende."""


class SinConexion(ErrorCatalogo):
    def __init__(self, mensaje: str):
        super().__init__(f"Sin conexión: {mensaje}")
        self.mensaje = mensaje


class NoExiste(ErrorCatalogo):
    def __init__(self):
        super().__init__("No se encontró en YouTube Music")


def _foto(fotos, tamano: str) -> str:
    if not isinstance(fotos, list) or not fotos or not isinstance(fotos[-1], dict):
        return ""
    return _RE_TAMANO.sub(tamano, str(fotos[-1].get("url") or ""), count=1)


def _anio(texto: str) -> int:
    m = _RE_ANIO.search(texto)
    return int(m.group(0)) if m else 0


def _tipo_de_subtitulo(sub: str) -> str:
    if not _RE_SINGLE.search(sub):
        return "Álbum"
    return "EP" if "EP" in sub else "Single"


def _en(o, *ruta):
    """El `pointer` de JSON: o[ruta[0]][ruta[1]]… (None si falta algo)."""
    for k in ruta:
        if isinstance(o, dict):
            o = o.get(k)
        elif isinstance(o, list) and isinstance(k, int) and 0 <= k < len(o):
            o = o[k]
        else:
            return None
    return o


def _id_navegacion(x) -> str:
    v = _en(x, "navigationEndpoint", "browseEndpoint", "browseId")
    return v if isinstance(v, str) else ""


def _hijos(estante: dict) -> list:
    c = estante.get("contents")
    return c if isinstance(c, list) else []


def _leer_populares(r: dict) -> list[dict]:
    estantes = list(_todos(r, "musicShelfRenderer"))
    if not estantes or not isinstance(estantes[0], dict):
        return []
    salida = []
    for x in _hijos(estantes[0]):
        it = x.get("musicResponsiveListItemRenderer") if isinstance(x, dict) else None
        if not isinstance(it, dict):
            continue
        vid = _en(it, "playlistItemData", "videoId") or ""
        cols = [t for c in (it.get("flexColumns") or []) if (t := _en(c, "musicResponsiveListItemFlexColumnRenderer", "text"))]
        titulo = _texto(cols[0]) if cols else ""
        if not vid or not titulo:
            continue
        album = cols[3] if len(cols) > 3 else None
        salida.append({
            "id": vid, "url": f"https://music.youtube.com/watch?v={vid}", "titulo": titulo,
            "artistas": _texto(cols[1]) if len(cols) > 1 else "", "album": _texto(album),
            "album_id": _id_navegacion(_en(album, "runs", 0)),
            "reproducciones": _texto(cols[2]) if len(cols) > 2 else "", "duracion": 0,
            "portada": _foto(_en(it, "thumbnail", "musicThumbnailRenderer", "thumbnail", "thumbnails"), "=w226-h226"),
        })
    return salida


def _leer_lanzamientos(r: dict, artista: str) -> tuple[list[dict], list[dict]]:
    albumes, sencillos = [], []
    for estante in _todos(r, "musicCarouselShelfRenderer"):
        if not isinstance(estante, dict):
            continue
        titulo = _texto(_en(estante, "header", "musicCarouselShelfBasicHeaderRenderer", "title")).lower()
        es_sencillos = "single" in titulo or "sencillo" in titulo or " ep" in titulo
        es_albumes = "álbum" in titulo or "album" in titulo
        if not es_sencillos and not es_albumes:
            continue
        for x in _hijos(estante):
            it = x.get("musicTwoRowItemRenderer") if isinstance(x, dict) else None
            if not isinstance(it, dict):
                continue
            bid = _id_navegacion(it)
            if not bid.startswith("MPREb"):
                continue
            sub = _texto(it.get("subtitle"))
            tipo = ("EP" if "EP" in sub else "Single") if es_sencillos else _tipo_de_subtitulo(sub)
            (sencillos if es_sencillos else albumes).append({
                "id": bid, "titulo": _texto(it.get("title")), "artista": artista, "tipo": tipo, "anio": _anio(sub),
                "portada": _foto(_en(it, "thumbnailRenderer", "musicThumbnailRenderer", "thumbnail", "thumbnails"),
                                 "=w320-h320")})
    # estable: los más nuevos primero
    albumes.sort(key=lambda c: -c["anio"])
    sencillos.sort(key=lambda c: -c["anio"])
    return albumes, sencillos


def leer_artista(canal: str, r: dict) -> dict:
    """De la respuesta de `browse` de un canal «UC…» a su página:
    {id, nombre, foto, descripcion, oyentes, populares, albumes, sencillos, radio_de}."""
    cab = (_en(r, "header", "musicImmersiveHeaderRenderer") or _en(r, "header", "musicVisualHeaderRenderer")
           or _en(r, "header", "musicHeaderRenderer"))
    nombre = _texto(_en(cab, "title"))
    populares = _leer_populares(r)
    albumes, sencillos = _leer_lanzamientos(r, nombre)
    return {"id": canal, "nombre": nombre,
            "foto": _foto(_en(cab, "thumbnail", "musicThumbnailRenderer", "thumbnail", "thumbnails"), "=w720-h720"),
            "descripcion": _texto(_en(cab, "description")), "oyentes": _texto(_en(cab, "monthlyListenerCount")),
            "populares": populares, "albumes": albumes, "sencillos": sencillos,
            "radio_de": populares[0]["id"] if populares else ""}


def leer_album(id_: str, r: dict) -> dict:
    """De la respuesta de `browse` de un álbum («MPREb_…») a su página:
    {id, titulo, artista, artista_id, tipo, anio, portada, lista, canciones}."""
    cab = next(iter(_todos(r, "musicResponsiveHeaderRenderer")), None) or next(
        iter(_todos(r, "musicDetailHeaderRenderer")), None)
    titulo = _texto(_en(cab, "title"))
    sub = _texto(_en(cab, "subtitle"))
    artista_run = _en(cab, "straplineTextOne", "runs", 0)
    artista = artista_run.get("text", "") if isinstance(artista_run, dict) and isinstance(artista_run.get("text"), str) else ""
    artista_id = _id_navegacion(artista_run)
    if not artista:
        # el diseño viejo: «Álbum • Artista • 2020» en el subtítulo, con el artista como enlace
        for x in _en(cab, "subtitle", "runs") or []:
            if _id_navegacion(x).startswith("UC"):
                artista, artista_id = x.get("text", "") or "", _id_navegacion(x)
                break
    portada = _foto(_en(cab, "thumbnail", "musicThumbnailRenderer", "thumbnail", "thumbnails"), "=w544-h544")
    canciones: list[dict] = []
    for it in _todos(r, "musicResponsiveListItemRenderer"):
        vid = _en(it, "playlistItemData", "videoId")
        if not isinstance(vid, str):
            continue
        titulo_c = _texto(_en(it, "flexColumns", 0, "musicResponsiveListItemFlexColumnRenderer", "text"))
        if not titulo_c:
            continue
        de_quien = _texto(_en(it, "flexColumns", 1, "musicResponsiveListItemFlexColumnRenderer", "text"))
        try:
            pista = int(_texto(_en(it, "index")).strip())
        except ValueError:
            pista = len(canciones) + 1
        canciones.append({
            "id": vid, "url": f"https://music.youtube.com/watch?v={vid}", "titulo": titulo_c,
            "artistas": de_quien or artista, "album": titulo, "pista": pista,
            "duracion": _segundos(_texto(_en(it, "fixedColumns", 0, "musicResponsiveListItemFixedColumnRenderer", "text"))),
            "portada": portada})
    lista = _RE_OLAK.search(json.dumps(r, ensure_ascii=False))
    return {"id": id_, "titulo": titulo, "artista": artista, "artista_id": artista_id,
            "tipo": _tipo_de_subtitulo(sub), "anio": _anio(sub), "portada": portada,
            "lista": lista.group(1) if lista else "", "canciones": canciones}


# --- caché de un día ------------------------------------------------------------------------------------------

def archivo_cache(carpeta: Path | str, clave: str) -> Path:
    h = hashlib.sha1(clave.encode()).hexdigest()
    return Path(carpeta) / "catalogo" / f"{h[:20]}.json"


def _leer_cache(f: Path, valido: Callable[[object], bool]):
    """(cuando, datos) o None si no hay o no se entiende."""
    try:
        o = json.loads(f.read_text(encoding="utf-8"))
        cuando, datos = o["cuando"], o["datos"]
    except (OSError, ValueError, KeyError, TypeError):
        return None
    if isinstance(cuando, bool) or not isinstance(cuando, (int, float)) or not valido(datos):
        return None
    return float(cuando), datos


def _escribir_cache(f: Path, cuando: float, datos) -> None:
    try:
        f.parent.mkdir(parents=True, exist_ok=True)
        tmp = f.with_name(f.name + ".tmp")
        tmp.write_text(json.dumps({"cuando": cuando, "datos": datos}, ensure_ascii=False), encoding="utf-8")
        os.replace(tmp, f)
    except OSError:
        pass


def _con_cache(carpeta, clave: str, ahora: float, valido, pedir_y_leer):
    """Lo guardado si es de hoy; si no, lo pide; y si no hay conexión, lo viejo (si hay)."""
    f = archivo_cache(carpeta, clave)
    guardada = _leer_cache(f, valido)
    if guardada and ahora - guardada[0] < VIGENCIA and guardada[0] <= ahora + 3600:
        return guardada[1]
    try:
        t = pedir_y_leer()
    except OSError as e:
        if guardada:
            return guardada[1]
        raise SinConexion(str(e)) from None
    except ValueError:
        t = None
    if t is not None:
        _escribir_cache(f, ahora, t)
        return t
    if guardada:
        return guardada[1]
    raise NoExiste()


def _es_artista(d) -> bool:
    return isinstance(d, dict) and all(k in d for k in ("id", "nombre", "populares", "albumes", "sencillos"))


def _es_album(d) -> bool:
    return isinstance(d, dict) and all(k in d for k in ("id", "titulo", "canciones", "anio"))


def artista(canal: str, carpeta: Path | str | None = None, ahora: float | None = None,
            pedir: Pedir = _pedir_json) -> dict:
    """La página de un artista (canal «UC…»), con la caché de un día. Lanza `ErrorCatalogo`."""
    from . import rutas
    carpeta = carpeta if carpeta is not None else rutas.cache()
    ahora = ahora if ahora is not None else time.time()

    def pedir_y_leer():
        r = pedir(URL_BROWSE, {"context": {"client": YTM_CLIENTE}, "browseId": canal})
        p = leer_artista(canal, r)
        return p if p["nombre"] else None
    return _con_cache(carpeta, f"artista|{canal}", ahora, _es_artista, pedir_y_leer)


def album(id_: str, carpeta: Path | str | None = None, ahora: float | None = None,
          pedir: Pedir = _pedir_json) -> dict:
    """La página de un álbum, single o EP («MPREb_…»), con la caché de un día. Lanza `ErrorCatalogo`."""
    from . import rutas
    carpeta = carpeta if carpeta is not None else rutas.cache()
    ahora = ahora if ahora is not None else time.time()

    def pedir_y_leer():
        r = pedir(URL_BROWSE, {"context": {"client": YTM_CLIENTE}, "browseId": id_})
        p = leer_album(id_, r)
        return p if (p["titulo"] or p["canciones"]) else None
    return _con_cache(carpeta, f"album|{id_}", ahora, _es_album, pedir_y_leer)


def id_de_artista(nombre: str, carpeta: Path | str | None = None, ahora: float | None = None,
                  pedir: Pedir = _pedir_json) -> str:
    """El canal «UC…» de un artista por su nombre (también guardado un día). "" si no lo encontró."""
    from . import rutas
    carpeta = carpeta if carpeta is not None else rutas.cache()
    ahora = ahora if ahora is not None else time.time()

    def pedir_y_leer():
        return descargas.artista_id(nombre.strip(), pedir) or None
    try:
        return _con_cache(carpeta, f"id|{nombre.strip().lower()}", ahora, lambda d: isinstance(d, str), pedir_y_leer)
    except NoExiste:
        return ""


def artista_por_nombre(nombre: str, carpeta: Path | str | None = None, ahora: float | None = None,
                       pedir: Pedir = _pedir_json) -> dict:
    """Atajo: busca el artista por nombre y trae su página."""
    id_ = id_de_artista(nombre, carpeta, ahora, pedir)
    if not id_:
        raise NoExiste()
    return artista(id_, carpeta, ahora, pedir)

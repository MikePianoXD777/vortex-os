"""«Tu biblioteca» tipo Spotify: tu música agrupada por artista y por álbum, con los 4 órdenes (Recientes ·
Agregadas recientemente · A-Z · Más escuchadas), el filtro «Bajadas» (las de YouTube) y la búsqueda.

La lógica es pura (recibe las canciones y las escuchas); `artistas`, `albumes` y `canciones_vista` la juntan
con la base de datos. Mismos nombres, campos y órdenes que `vista.rs` de la versión de Rust.
"""
from __future__ import annotations

from . import biblioteca, letras

RECIENTES, AGREGADAS, AZ, MAS_ESCUCHADAS = "recientes", "agregadas", "az", "escuchadas"
ORDENES = (RECIENTES, AGREGADAS, AZ, MAS_ESCUCHADAS)

_SEPARADORES = (",", ";", " & ", " y ", " and ", " x ", " feat.", " feat ", " ft.", " ft ", " featuring ", " con ",
                " with ", " (feat", " [feat", " (ft", " [ft")


def orden_desde_str(t: str) -> str:
    """«recientes», «agregadas», «az» o «escuchadas» (cualquier otra cosa: recientes)."""
    return {"agregadas": AGREGADAS, "az": AZ, "a-z": AZ, "escuchadas": MAS_ESCUCHADAS,
            "mas_escuchadas": MAS_ESCUCHADAS}.get(t, RECIENTES)


def artista_principal(artista: str) -> str:
    """El artista principal: sin «feat.», «ft.», «featuring», «&», «x», «;» ni «, » (y sin «- Topic» ni «VEVO»)."""
    fin = len(artista)
    bajo = artista.lower()
    if len(bajo) == len(artista):   # lower() puede cambiar el largo en casos raros: entonces no se busca
        for sep in _SEPARADORES:
            p = bajo.find(sep)
            if p >= 0:
                fin = min(fin, p)
    primero = artista[:fin].strip()
    return letras.limpiar_artista(primero) or primero


def _clave(t: str) -> str:
    """Para agrupar: sin mayúsculas ni espacios de más."""
    return " ".join((t or "").split()).lower()


def es_bajada(c: dict) -> bool:
    """Si la canción es de YouTube Music: la bajaste tú (tiene su id de 11 caracteres en el nombre)."""
    return c.get("origen") == "youtube" or bool(biblioteca.id_de(c.get("ruta") or ""))


def _num(c: dict, k: str) -> float:
    return c.get(k) or 0.0


def _veces(esc: dict, ruta: str) -> int:
    return (esc.get(ruta) or {}).get("veces", 0)


def _ultima(esc: dict, ruta: str) -> float:
    return (esc.get(ruta) or {}).get("ultima", 0.0)


def _actividad(c: dict, esc: dict) -> float:
    """Cuándo fue lo último que hiciste con ella (escucharla o agregarla), para «Recientes»."""
    return max(_ultima(esc, c.get("ruta") or ""), _num(c, "agregada"))


def ordenar_canciones(canciones: list[dict], orden: str, solo_bajadas: bool, esc: dict) -> list[dict]:
    """Filtra y ordena las canciones (para la lista plana de «Tu biblioteca»)."""
    v = [c for c in canciones if not solo_bajadas or es_bajada(c)]
    if orden == RECIENTES:
        v.sort(key=lambda c: -_actividad(c, esc))
    elif orden == AGREGADAS:
        v.sort(key=lambda c: -_num(c, "agregada"))
    elif orden == AZ:
        v.sort(key=lambda c: (_clave(c.get("titulo")), _clave(c.get("artista"))))
    else:
        v.sort(key=lambda c: (-_veces(esc, c.get("ruta") or ""), _clave(c.get("titulo"))))
    return v


def agrupar_artistas(canciones: list[dict], orden: str, solo_bajadas: bool, esc: dict) -> list[dict]:
    """Agrupa por artista principal: [{nombre, canciones, albumes, escuchas, ultima, agregada, portada_de}]."""
    mapa: dict[str, dict] = {}
    for c in canciones:
        if solo_bajadas and not es_bajada(c):
            continue
        nombre = artista_principal(c.get("artista") or "")
        e = mapa.setdefault(_clave(nombre), {"nombres": {}, "albumes": set(), "g": {
            "nombre": "", "canciones": 0, "albumes": 0, "escuchas": 0, "ultima": 0.0, "agregada": 0.0, "portada_de": ""}})
        e["nombres"][nombre] = e["nombres"].get(nombre, 0) + 1
        g = e["g"]
        g["canciones"] += 1
        if (c.get("album") or "").strip():
            e["albumes"].add(_clave(c["album"]))
        ruta = c.get("ruta") or ""
        if ruta in esc:
            g["escuchas"] += _veces(esc, ruta)
            g["ultima"] = max(g["ultima"], _ultima(esc, ruta))
        g["agregada"] = max(g["agregada"], _num(c, "agregada"))
        if not g["portada_de"] and c.get("portada"):
            g["portada_de"] = ruta
    v = []
    for e in mapa.values():
        g = e["g"]
        # el nombre que más se repite (y, si empatan, el primero por orden alfabético)
        g["nombre"] = min(e["nombres"].items(), key=lambda kv: (-kv[1], kv[0]))[0] or "Artista desconocido"
        g["albumes"] = len(e["albumes"])
        v.append(g)
    if orden == RECIENTES:
        v.sort(key=lambda a: -max(a["ultima"], a["agregada"]))
    elif orden == AGREGADAS:
        v.sort(key=lambda a: -a["agregada"])
    elif orden == AZ:
        v.sort(key=lambda a: _clave(a["nombre"]))
    else:
        v.sort(key=lambda a: (-a["escuchas"], _clave(a["nombre"])))
    return v


def agrupar_albumes(canciones: list[dict], orden: str, solo_bajadas: bool, esc: dict) -> list[dict]:
    """Agrupa por álbum (las sin álbum no entran): [{album, artista, canciones, duracion, escuchas, ultima,
    agregada, portada_de}]. El mismo nombre de álbum de dos artistas distintos son álbumes distintos."""
    mapa: dict[str, dict] = {}
    for c in canciones:
        if solo_bajadas and not es_bajada(c):
            continue
        album = " ".join((c.get("album") or "").split())
        if not album:
            continue
        principal = artista_principal(c.get("artista") or "")
        e = mapa.setdefault(f"{_clave(album)}\0{_clave(principal)}", {"artistas": {}, "g": {
            "album": album, "artista": "", "canciones": 0, "duracion": 0.0, "escuchas": 0, "ultima": 0.0,
            "agregada": 0.0, "portada_de": ""}})
        e["artistas"][principal] = e["artistas"].get(principal, 0) + 1
        g = e["g"]
        g["canciones"] += 1
        g["duracion"] += _num(c, "duracion")
        ruta = c.get("ruta") or ""
        if ruta in esc:
            g["escuchas"] += _veces(esc, ruta)
            g["ultima"] = max(g["ultima"], _ultima(esc, ruta))
        g["agregada"] = max(g["agregada"], _num(c, "agregada"))
        if not g["portada_de"] and c.get("portada"):
            g["portada_de"] = ruta
    v = []
    for e in mapa.values():
        g = e["g"]
        g["artista"] = min(e["artistas"].items(), key=lambda kv: (-kv[1], kv[0]))[0]
        v.append(g)
    if orden == RECIENTES:
        v.sort(key=lambda a: -max(a["ultima"], a["agregada"]))
    elif orden == AGREGADAS:
        v.sort(key=lambda a: -a["agregada"])
    elif orden == AZ:
        v.sort(key=lambda a: (_clave(a["album"]), _clave(a["artista"])))
    else:
        v.sort(key=lambda a: (-a["escuchas"], _clave(a["album"])))
    return v


def canciones_del_artista(canciones: list[dict], artista: str) -> list[dict]:
    """Las canciones de un artista principal (en el orden de álbum y pista), para su página."""
    k = _clave(artista_principal(artista))
    v = [c for c in canciones if _clave(artista_principal(c.get("artista") or "")) == k]
    v.sort(key=lambda c: (_clave(c.get("album")), c.get("pista") or 0, _clave(c.get("titulo"))))
    return v


def canciones_del_album(canciones: list[dict], album: str, artista: str = "") -> list[dict]:
    """Las canciones de un álbum (de ese artista principal; `artista` vacío = de cualquiera), por número de pista."""
    ka, kr = _clave(album), _clave(artista_principal(artista))
    v = [c for c in canciones if _clave(c.get("album")) == ka
         and (not artista or _clave(artista_principal(c.get("artista") or "")) == kr)]
    v.sort(key=lambda c: (c.get("pista") or 0, _clave(c.get("titulo"))))
    return v


def _coincide(texto: str, q: str) -> bool:
    return not q or q in _clave(texto)


# --- con la base de datos -----------------------------------------------------------------------------------

def artistas(bib: biblioteca.Biblioteca, orden: str = RECIENTES, solo_bajadas: bool = False,
             buscar: str = "") -> list[dict]:
    """Tus artistas, ordenados; `buscar` filtra por nombre."""
    q = _clave(buscar)
    return [a for a in agrupar_artistas(bib.canciones("", "agregada"), orden, solo_bajadas, bib.escuchas_por_ruta())
            if _coincide(a["nombre"], q)]


def albumes(bib: biblioteca.Biblioteca, orden: str = RECIENTES, solo_bajadas: bool = False,
            buscar: str = "") -> list[dict]:
    """Tus álbumes, ordenados; `buscar` filtra por álbum o artista."""
    q = _clave(buscar)
    return [a for a in agrupar_albumes(bib.canciones("", "agregada"), orden, solo_bajadas, bib.escuchas_por_ruta())
            if _coincide(a["album"], q) or _coincide(a["artista"], q)]


def canciones_vista(bib: biblioteca.Biblioteca, orden: str = RECIENTES, solo_bajadas: bool = False,
                    buscar: str = "") -> list[dict]:
    """Tus canciones con el orden y el filtro de «Tu biblioteca»."""
    return ordenar_canciones(bib.canciones(buscar, "agregada"), orden, solo_bajadas, bib.escuchas_por_ruta())


def canciones_de_artista(bib: biblioteca.Biblioteca, artista: str) -> list[dict]:
    """Lo tuyo de un artista (su página)."""
    return canciones_del_artista(bib.canciones("", "agregada"), artista)


def canciones_de_album(bib: biblioteca.Biblioteca, album: str, artista: str = "") -> list[dict]:
    """Lo tuyo de un álbum (su página)."""
    return canciones_del_album(bib.canciones("", "agregada"), album, artista)

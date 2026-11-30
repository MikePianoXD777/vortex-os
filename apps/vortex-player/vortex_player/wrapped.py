"""«Tu 2026» (Wrapped): lo que escuchaste en el año, de la tabla `escuchas` (las mismas de «Tu resumen»; solo
cuentan escuchas de verdad). Por aparato: no se suma la PC con el cel.

`calcular` es una función pura sobre las escuchas; `wrapped` la une con la biblioteca. `disponible` y `debe_salir`
dicen cuándo sale (del 1 de diciembre al 31 de enero, con 60 minutos o más). Mismas cuentas que `wrapped.rs`.
"""
from __future__ import annotations

import datetime as dt
import time

from . import biblioteca
from .vista import artista_principal

MINUTOS_MINIMOS = 60   # minutos mínimos escuchados en el año para que salga «Tu año»
TOP_CANCIONES = 50     # alcanza para «Tocar tu top»
TOP_ARTISTAS = 10


def marca_local(anio: int, mes: int, dia: int, hora: int = 0, minuto: int = 0) -> float:
    """Las `hora:minuto` de ese día, en la hora de aquí."""
    return dt.datetime(anio, mes, dia, hora, minuto).timestamp()


def limites(anio: int) -> tuple[float, float]:
    """Del 1 de enero del año al 1 de enero del siguiente (a la medianoche de aquí)."""
    return marca_local(anio, 1, 1), marca_local(anio + 1, 1, 1)


def _clave(t: str) -> str:
    return " ".join((t or "").split()).lower()


def vacio(anio: int) -> dict:
    return {"anio": anio, "minutos": 0, "dias": 0, "escuchas": 0, "distintas": 0, "top_canciones": [],
            "top_artistas": [], "mes_top": 0, "mes_top_minutos": 0, "minutos_por_mes": [0] * 12,
            "hora_top": -1, "nocturno": False}


def calcular(escuchas: list[dict], anio: int) -> dict:
    """Las cuentas de un año sobre estas escuchas (las de otros años se ignoran).

    {anio, minutos, dias, escuchas, distintas, top_canciones[{titulo, artista, ruta, veces, minutos}] (50),
    top_artistas[{artista, minutos, veces}] (10), mes_top (1–12; 0 si nada), mes_top_minutos, minutos_por_mes[12],
    hora_top (0–23; -1 si nada), nocturno}."""
    desde, hasta = limites(anio)
    canciones: dict[str, dict] = {}
    artistas: dict[str, dict] = {}
    dias = set()
    por_mes = [0.0] * 12
    por_hora = [0.0] * 24
    total, n = 0.0, 0
    for e in escuchas:
        if not desde <= e["cuando"] < hasta:
            continue
        seg = max(float(e.get("segundos") or 0.0), 0.0)
        local = dt.datetime.fromtimestamp(e["cuando"])
        n += 1
        total += seg
        dias.add((local.month, local.day))
        por_mes[local.month - 1] += seg
        por_hora[min(local.hour, 23)] += seg
        titulo, artista = e.get("titulo") or "", e.get("artista") or ""
        principal = artista_principal(artista)
        c = canciones.setdefault(f"{_clave(titulo)}\0{_clave(principal)}", {
            "titulo": titulo, "artista": principal or artista, "ruta": e.get("ruta") or "", "veces": 0, "segundos": 0.0})
        c["veces"] += 1
        c["segundos"] += seg
        if principal:
            a = artistas.setdefault(_clave(principal), {"artista": principal, "veces": 0, "segundos": 0.0})
            a["veces"] += 1
            a["segundos"] += seg
    # (veces, segundos) de más a menos; estable en orden de aparición
    top_c = sorted(canciones.values(), key=lambda c: (-c["veces"], -c["segundos"]))
    top_a = sorted(artistas.values(), key=lambda a: (-a["segundos"], -a["veces"]))
    mes_top, mejor = 0, 0.0
    for m, s in enumerate(por_mes):
        if s > mejor:
            mejor, mes_top = s, m + 1
    hora_top, mejor = -1, 0.0
    for h, s in enumerate(por_hora):
        if s > mejor:
            mejor, hora_top = s, h
    de_noche = sum(por_hora[h] for h in range(24) if h >= 20 or h < 5)
    minutos_por_mes = [round(s / 60) for s in por_mes]
    return {
        "anio": anio, "minutos": round(total / 60), "dias": len(dias), "escuchas": n, "distintas": len(top_c),
        "top_canciones": [{"titulo": c["titulo"], "artista": c["artista"], "ruta": c["ruta"], "veces": c["veces"],
                           "minutos": round(c["segundos"] / 60)} for c in top_c[:TOP_CANCIONES]],
        "top_artistas": [{"artista": a["artista"], "minutos": round(a["segundos"] / 60), "veces": a["veces"]}
                         for a in top_a[:TOP_ARTISTAS]],
        "mes_top": mes_top, "mes_top_minutos": minutos_por_mes[mes_top - 1] if mes_top else 0,
        "minutos_por_mes": minutos_por_mes, "hora_top": hora_top,
        "nocturno": total > 0 and de_noche * 2 > total,
    }


def wrapped(bib: biblioteca.Biblioteca, anio: int) -> dict:
    """«Tu año» de la biblioteca (la tabla `escuchas`)."""
    desde, hasta = limites(anio)
    return calcular(bib.escuchas_entre(desde, hasta), anio)


def disponible(ahora: float | None = None) -> int | None:
    """El año del que toca mostrar «Tu año»: en diciembre, el actual; en enero, el anterior; si no, None."""
    l = dt.datetime.fromtimestamp(time.time() if ahora is None else ahora)
    if l.month == 12:
        return l.year
    if l.month == 1:
        return l.year - 1
    return None


def debe_salir(bib: biblioteca.Biblioteca, ahora: float | None = None) -> int | None:
    """Si hay que mostrarlo ahora: es temporada y escuchaste 60 minutos o más ese año. Da el año."""
    anio = disponible(ahora)
    if anio is None:
        return None
    desde, hasta = limites(anio)
    segundos = sum(max(e["segundos"], 0.0) for e in bib.escuchas_entre(desde, hasta))
    return anio if segundos / 60 >= MINUTOS_MINIMOS else None


def crear_top(bib: biblioteca.Biblioteca, w: dict) -> int | None:
    """«Tu top 2026»: crea (o vacía y vuelve a llenar) la playlist con tus canciones más escuchadas del año que
    siguen en tu biblioteca (hasta 50). Devuelve su id; None si ninguna sigue en tu biblioteca."""
    nombre = f"Tu top {w['anio']}"
    rutas = [c["ruta"] for c in w["top_canciones"] if bib.cancion(c["ruta"])][:50]
    if not rutas:
        return None
    previa = next((p for p in bib.playlists()
                   if p["nombre"] == nombre and not p.get("nube") and not p.get("url")), None)
    if previa:
        pid = previa["id"]
        for c in bib.canciones_de_playlist(pid):
            bib.quitar_de_playlist(pid, c["ruta"])
    else:
        pid = bib.crear_playlist(nombre, "")
    for r in rutas:
        bib.agregar_a_playlist(pid, r)
    return pid

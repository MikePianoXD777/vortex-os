"""«Recientes» de Inicio: los últimos contextos que tocaste (una playlist, un artista, un álbum, tu mezcla…).

Hasta 20, el más nuevo primero y sin repetidos (la misma `tipo` + `id` sube arriba). Se guardan en
`ajustes.json` (clave `recientes`), el mismo almacén de ajustes de la app y el mismo formato que la versión de Rust.
"""
from __future__ import annotations

import time
from pathlib import Path

from . import rutas
from .biblioteca import Biblioteca

CLAVE = "recientes"
MAXIMO = 20
TIPOS = ("playlist", "artista", "album", "mezcla", "radio", "cancion", "megusta")


def _reciente(x) -> dict | None:
    """Un elemento guardado, normalizado; None si no se entiende (lo que no sirva se salta)."""
    if not isinstance(x, dict):
        return None
    tipo, id_, nombre = x.get("tipo"), x.get("id"), x.get("nombre")
    if not all(isinstance(v, str) for v in (tipo, id_, nombre)) or not tipo or not id_:
        return None
    portada, cuando = x.get("portada", ""), x.get("cuando", 0.0)
    return {"tipo": tipo, "id": id_, "nombre": nombre, "portada": portada if isinstance(portada, str) else "",
            "cuando": float(cuando) if isinstance(cuando, (int, float)) and not isinstance(cuando, bool) else 0.0}


def anotar_en_lista(lista: list[dict], nuevo: dict) -> None:
    """Pone `nuevo` arriba: quita el que tenga el mismo `tipo` + `id` y recorta a `MAXIMO`."""
    lista[:] = [r for r in lista if not (r["tipo"] == nuevo["tipo"] and r["id"] == nuevo["id"])]
    lista.insert(0, nuevo)
    del lista[MAXIMO:]


def de_ajustes(valor) -> list[dict]:
    if not isinstance(valor, list):
        return []
    return [r for x in valor if (r := _reciente(x))][:MAXIMO]


def leer_en(carpeta: Path | str) -> list[dict]:
    """Los recientes guardados en esa carpeta de configuración, el más nuevo primero."""
    return de_ajustes(Biblioteca.ajustes_en(carpeta).get(CLAVE))


def leer() -> list[dict]:
    return leer_en(rutas.config())


def anotar_en(carpeta: Path | str, tipo: str, id_: str, nombre: str, portada: str = "",
              cuando: float = 0.0) -> list[dict]:
    """Anota que tocaste este contexto (al empezar a tocar desde él). `cuando` = ahora si es 0."""
    lista = leer_en(carpeta)
    anotar_en_lista(lista, {"tipo": tipo, "id": id_, "nombre": nombre, "portada": portada,
                            "cuando": cuando if cuando > 0 else time.time()})
    Biblioteca.guardar_ajuste_en(carpeta, CLAVE, lista)
    return lista


def anotar(tipo: str, id_: str, nombre: str, portada: str = "") -> list[dict]:
    return anotar_en(rutas.config(), tipo, id_, nombre, portada)


def quitar_en(carpeta: Path | str, tipo: str, id_: str) -> None:
    """Quita uno (por ejemplo, la playlist ya no existe)."""
    lista = leer_en(carpeta)
    nueva = [r for r in lista if not (r["tipo"] == tipo and r["id"] == id_)]
    if len(nueva) != len(lista):
        Biblioteca.guardar_ajuste_en(carpeta, CLAVE, nueva)


def como_json(lista: list[dict], n: int) -> list[dict]:
    """Los primeros `n` para QML (`{tipo, id, nombre, portada, cuando}`)."""
    return [dict(r) for r in lista[:max(0, n)]]

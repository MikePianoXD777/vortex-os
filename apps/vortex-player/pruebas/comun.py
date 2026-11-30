"""Lo que comparten las pruebas del motor nuevo (recientes, catálogo, biblioteca, aleatorio, traducción, Tu 2026 y
control remoto): carpetas temporales y una biblioteca con canciones inventadas, sin ffmpeg y sin internet."""
from __future__ import annotations

import os
import shutil
import sqlite3
import sys
import tempfile
import unittest
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path.insert(0, str(AQUI.parent))
DATOS = AQUI / "datos"


class Temporal(unittest.TestCase):
    """Cada prueba, en sus propias carpetas de datos, config y caché."""

    def setUp(self) -> None:
        self.t = Path(tempfile.mkdtemp(prefix="vp-nuevo-"))
        self.entorno = dict(os.environ)
        os.environ.update({"VORTEX_PLAYER_MUSICA": str(self.t / "Música"), "VORTEX_PLAYER_DATOS": str(self.t / "datos"),
                           "VORTEX_PLAYER_CONFIG": str(self.t / "config"), "VORTEX_PLAYER_CACHE": str(self.t / "cache"),
                           "XDG_CONFIG_HOME": str(self.t / "xdg"),
                           "VORTEX_PLAYER_SIN_RED": "1"})   # ninguna prueba sale a internet

    def tearDown(self) -> None:
        os.environ.clear()
        os.environ.update(self.entorno)
        shutil.rmtree(self.t, ignore_errors=True)


# (ruta, titulo, artista, album, pista, agregada)
FILAS = [
    ("/m/a.mp3", "Idol", "YOASOBI", "The Book", 1, 100.0),
    ("/m/b.mp3", "Racing", "YOASOBI feat. Ado", "The Book", 2, 110.0),
    ("/m/c [abcdefghijk].opus", "Usseewa", "Ado", "Kyougen", 1, 300.0),
    ("/m/d.mp3", "Dueto", "Ado & YOASOBI", "", 0, 50.0),
    ("/m/e [bbbbbbbbbbb].opus", "Mil", "Kenshi Yonezu - Topic", "Bootleg", 3, 200.0),
    ("/m/f.mp3", "Otra", "Otro", "The Book", 1, 10.0),
]


def bib_con(ruta_db: Path, canciones=FILAS):
    """Una Biblioteca con esas canciones metidas directo en la base (sin leer archivos)."""
    from vortex_player import biblioteca
    biblioteca.Biblioteca(ruta_db).cerrar()   # crea el esquema
    c = sqlite3.connect(ruta_db)
    for ruta, titulo, artista, album, pista, agregada in canciones:
        c.execute("INSERT INTO canciones (ruta, mtime, titulo, artista, album, pista, duracion, codec, bits, hz, kbps, "
                  "portada, origen, agregada) VALUES (?, 0, ?, ?, ?, ?, 200, 'opus', 16, 48000, 128, 1, ?, ?)",
                  (ruta, titulo, artista, album, pista, "youtube" if "[" in ruta else "local", agregada))
    c.commit()
    c.close()
    return biblioteca.Biblioteca(ruta_db)


def escucha(b, ruta: str, titulo: str, artista: str, cuando: float, seg: float) -> None:
    c = dict(b.cancion(ruta) or b.cancion("/m/a.mp3"))
    c.update(ruta=ruta, titulo=titulo, artista=artista)
    b.anotar_escucha(c, seg, cuando)

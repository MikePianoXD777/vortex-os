"""El catálogo de YouTube Music con respuestas guardadas (`pruebas/datos/ytm_*.json`, recortadas de las reales):
sin internet. Lo mismo que `tests/catalogo.rs` de la versión de Rust."""
from __future__ import annotations

import json
import unittest

from comun import DATOS, Temporal

from vortex_player import catalogo
from vortex_player.catalogo import NoExiste, SinConexion, VIGENCIA


def datos(n: str) -> dict:
    return json.loads((DATOS / n).read_text(encoding="utf-8"))


class Catalogo(Temporal):
    def test_lee_la_pagina_del_artista(self) -> None:
        p = catalogo.leer_artista("UCI6B8NkZKqlFWoiC_xE-hzA", datos("ytm_artista.json"))
        self.assertEqual(p["nombre"], "YOASOBI")
        self.assertTrue(p["foto"].startswith("https://") and "=w720-h720" in p["foto"], p["foto"])
        self.assertTrue(p["descripcion"] == "" or len(p["descripcion"]) <= 200)
        self.assertEqual(len(p["populares"]), 3)
        primera = p["populares"][0]
        self.assertEqual((primera["id"], primera["titulo"], primera["artistas"]), ("m9SMT5ipbxk", "アイドル", "YOASOBI"))
        self.assertEqual(primera["album_id"], "MPREb_6h43ySO9duW")
        self.assertEqual(primera["url"], "https://music.youtube.com/watch?v=m9SMT5ipbxk")
        self.assertIn("reproducciones", primera["reproducciones"])
        self.assertEqual(p["radio_de"], "m9SMT5ipbxk")
        # álbumes y sencillos separados por la estantería, los más nuevos primero
        self.assertEqual((len(p["albumes"]), len(p["sencillos"])), (2, 2))
        self.assertTrue(all(a["id"].startswith("MPREb") and a["tipo"] == "Álbum" for a in p["albumes"]))
        self.assertEqual(p["albumes"][0]["anio"], 2026)
        self.assertEqual((p["sencillos"][0]["titulo"], p["sencillos"][0]["tipo"], p["sencillos"][0]["artista"]),
                         ("KILLA", "Single", "YOASOBI"))
        self.assertIn("=w320-h320", p["sencillos"][0]["portada"])
        # lo que no es álbum (videos, artistas parecidos) no se cuela
        self.assertTrue(all(a["titulo"] != "Kocchi no Kento" for a in p["albumes"] + p["sencillos"]))

    def test_lee_la_pagina_del_album(self) -> None:
        a = catalogo.leer_album("MPREb_JrinTzTkqO6", datos("ytm_album.json"))
        self.assertEqual((a["titulo"], a["artista"], a["artista_id"]), ("KILLA", "YOASOBI", "UCI6B8NkZKqlFWoiC_xE-hzA"))
        self.assertEqual((a["tipo"], a["anio"]), ("Single", 2026))
        self.assertEqual(a["lista"], "OLAK5uy_kZgDSn9BuJDnPQ48J449IkKqnfzf8Totc")
        self.assertIn("=w544-h544", a["portada"])
        self.assertEqual(len(a["canciones"]), 1)
        c = a["canciones"][0]
        self.assertEqual((c["id"], c["titulo"]), ("K52lKbQymHg", "KILLA"))
        self.assertEqual(c["artistas"], "YOASOBI")   # la columna vacía cae al artista del álbum
        self.assertEqual((c["pista"], c["duracion"], c["album"]), (1, 185, "KILLA"))

    def test_respuesta_vacia_no_es_una_pagina(self) -> None:
        a = catalogo.leer_album("MPREb_x", {})
        self.assertFalse(a["canciones"] or a["titulo"])
        p = catalogo.leer_artista("UCx", {"contents": {}})
        self.assertFalse(p["nombre"] or p["populares"])

    def test_la_cache_dura_un_dia_y_sirve_sin_internet(self) -> None:
        llamadas = []

        def falso(url, cuerpo):
            llamadas.append(1)
            self.assertEqual(cuerpo["browseId"], "UCI6B8NkZKqlFWoiC_xE-hzA")
            return datos("ytm_artista.json")
        canal, t0 = "UCI6B8NkZKqlFWoiC_xE-hzA", 1_000_000.0
        a = catalogo.artista(canal, self.t, t0, falso)
        self.assertEqual((a["nombre"], len(llamadas)), ("YOASOBI", 1))
        # dentro del día: de la caché
        self.assertEqual(catalogo.artista(canal, self.t, t0 + VIGENCIA - 10, falso), a)
        self.assertEqual(len(llamadas), 1)
        # al día siguiente se vuelve a pedir
        catalogo.artista(canal, self.t, t0 + VIGENCIA + 10, falso)
        self.assertEqual(len(llamadas), 2)

        def sin(url, cuerpo):
            raise OSError("sin red")

        def rara(url, cuerpo):
            raise ValueError("no es JSON")
        # sin internet: lo guardado, aunque sea viejo
        self.assertEqual(catalogo.artista(canal, self.t, t0 + 10 * VIGENCIA, sin)["nombre"], "YOASOBI")
        # y sin nada guardado, el error claro
        otra = self.t / "otra"
        with self.assertRaises(SinConexion) as e:
            catalogo.artista(canal, otra, t0, sin)
        self.assertEqual(str(e.exception), "Sin conexión: sin red")
        with self.assertRaises(NoExiste):
            catalogo.album("MPREb_x", otra, t0, rara)

    def test_el_album_tambien_se_guarda_y_el_formato_es_el_de_rust(self) -> None:
        n = []

        def falso(url, cuerpo):
            n.append(1)
            return datos("ytm_album.json")
        a = catalogo.album("MPREb_JrinTzTkqO6", self.t, 5.0, falso)
        b = catalogo.album("MPREb_JrinTzTkqO6", self.t, 6.0, falso)
        self.assertEqual((a, len(n)), (b, 1))
        # el archivo: <carpeta>/catalogo/<sha1(clave)[:20]>.json con {cuando, datos}
        f = catalogo.archivo_cache(self.t, "album|MPREb_JrinTzTkqO6")
        self.assertEqual(f.parent.name, "catalogo")
        self.assertEqual(len(f.stem), 20)
        o = json.loads(f.read_text(encoding="utf-8"))
        self.assertEqual(set(o), {"cuando", "datos"})
        self.assertEqual(o["datos"]["titulo"], "KILLA")

    def test_artista_por_nombre_busca_el_canal_primero(self) -> None:
        def falso(url, cuerpo):
            if "/search" in url:
                self.assertEqual(cuerpo["query"], "YOASOBI")
                return {"x": {"musicResponsiveListItemRenderer": {"navigationEndpoint": {"browseEndpoint": {
                    "browseId": "UCI6B8NkZKqlFWoiC_xE-hzA"}}}}}
            return datos("ytm_artista.json")
        p = catalogo.artista_por_nombre(" YOASOBI ", self.t, 1.0, falso)
        self.assertEqual((p["nombre"], p["id"]), ("YOASOBI", "UCI6B8NkZKqlFWoiC_xE-hzA"))
        with self.assertRaises(NoExiste):
            catalogo.artista_por_nombre("Nadie", self.t, 1.0, lambda u, c: {})


if __name__ == "__main__":
    unittest.main()

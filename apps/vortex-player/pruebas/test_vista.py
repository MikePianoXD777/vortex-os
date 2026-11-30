"""«Recientes», «Tu biblioteca» tipo Spotify (artistas, álbumes, órdenes, «Bajadas») y «Tu 2026» (Wrapped), con una
base de datos temporal y escuchas inventadas. Lo mismo que `recientes.rs` y `biblioteca_vista.rs` de la versión de Rust."""
from __future__ import annotations

import json
import unittest

from comun import FILAS, Temporal, bib_con, escucha

from vortex_player import biblioteca, recientes, vista, wrapped
from vortex_player.vista import artista_principal
from vortex_player.wrapped import marca_local


class Recientes(Temporal):
    def test_el_mas_nuevo_va_primero_y_sin_repetidos(self) -> None:
        d = self.t
        recientes.anotar_en(d, "playlist", "1", "Rock", "", 10.0)
        recientes.anotar_en(d, "artista", "UC1", "Ado", "http://f", 20.0)
        recientes.anotar_en(d, "playlist", "2", "Pop", "", 30.0)
        l = recientes.anotar_en(d, "playlist", "1", "Rock (nuevo nombre)", "", 40.0)
        self.assertEqual([(r["tipo"], r["id"]) for r in l], [("playlist", "1"), ("playlist", "2"), ("artista", "UC1")])
        self.assertEqual(l[0]["nombre"], "Rock (nuevo nombre)")
        # el mismo id con otro tipo no es repetido
        self.assertEqual(len(recientes.anotar_en(d, "album", "1", "Disco", "", 50.0)), 4)

    def test_guarda_hasta_veinte_y_sobrevive_a_reabrir(self) -> None:
        for n in range(30):
            recientes.anotar_en(self.t, "cancion", f"c{n}", "x", "", 1.0 + n)
        l = recientes.leer_en(self.t)
        self.assertEqual(len(l), recientes.MAXIMO)
        self.assertEqual((l[0]["id"], l[-1]["id"], l[0]["cuando"]), ("c29", "c10", 30.0))

    def test_convive_con_otros_ajustes_y_tolera_basura(self) -> None:
        biblioteca.Biblioteca.guardar_ajuste_en(self.t, "volumen", 55)
        biblioteca.Biblioteca.guardar_ajuste_en(self.t, "recientes", [
            {"tipo": "mezcla", "id": "dia", "nombre": "Tu mezcla"}, 5, {"tipo": "", "id": "x", "nombre": "?"}])
        l = recientes.leer_en(self.t)
        self.assertEqual((len(l), l[0]["portada"]), (1, ""))
        recientes.anotar_en(self.t, "radio", "v1", "Radio")
        self.assertEqual(biblioteca.Biblioteca.ajustes_en(self.t)["volumen"], 55)
        self.assertGreater(recientes.leer_en(self.t)[0]["cuando"], 1.0e9)
        recientes.quitar_en(self.t, "mezcla", "dia")
        self.assertEqual(len(recientes.leer_en(self.t)), 1)

    def test_usa_la_carpeta_de_config_de_siempre_y_para_qml(self) -> None:
        recientes.anotar("playlist", "7", "Rock", "http://p")
        self.assertEqual(recientes.leer()[0]["id"], "7")
        self.assertTrue((self.t / "config" / "ajustes.json").exists())
        # el mismo formato JSON que Rust: tipo, id, nombre, portada, cuando
        guardado = json.loads((self.t / "config" / "ajustes.json").read_text())["recientes"]
        self.assertEqual(set(guardado[0]), {"tipo", "id", "nombre", "portada", "cuando"})
        self.assertEqual(len(recientes.como_json(recientes.leer(), 5)), 1)


class Vista(Temporal):
    def test_el_artista_principal_no_lleva_colaboradores(self) -> None:
        for de, a in [("YOASOBI feat. Ado", "YOASOBI"), ("YOASOBI ft. Ado", "YOASOBI"), ("Ado & YOASOBI", "Ado"),
                      ("Ado, YOASOBI", "Ado"), ("Kenshi Yonezu - Topic", "Kenshi Yonezu"), ("AdoVEVO", "Ado"),
                      ("Daft Punk", "Daft Punk"), ("  Eve  ", "Eve"), ("Tyler x Frank", "Tyler"),
                      ("Alguien (feat. Otro)", "Alguien"), ("", "")]:
            self.assertEqual(artista_principal(de), a, de)

    def test_agrupa_por_artista_y_por_album(self) -> None:
        b = bib_con(self.t / "b.db")
        artistas = vista.artistas(b, vista.AZ)
        self.assertEqual([a["nombre"] for a in artistas], ["Ado", "Kenshi Yonezu", "Otro", "YOASOBI"])
        yoasobi = next(a for a in artistas if a["nombre"] == "YOASOBI")
        self.assertEqual((yoasobi["canciones"], yoasobi["albumes"]), (2, 1))
        self.assertIn(yoasobi["portada_de"], ("/m/a.mp3", "/m/b.mp3"))
        self.assertEqual(next(a for a in artistas if a["nombre"] == "Ado")["canciones"], 2)   # «Usseewa» y «Ado & YOASOBI»
        albumes = vista.albumes(b, vista.AZ)
        # «The Book» de dos artistas distintos son dos álbumes; sin álbum no entra
        self.assertEqual([(a["album"], a["artista"], a["canciones"]) for a in albumes],
                         [("Bootleg", "Kenshi Yonezu", 1), ("Kyougen", "Ado", 1), ("The Book", "Otro", 1),
                          ("The Book", "YOASOBI", 2)])
        self.assertEqual(albumes[3]["duracion"], 400.0)
        del_artista = vista.canciones_de_artista(b, "yoasobi")
        self.assertEqual((len(del_artista), del_artista[0]["titulo"]), (2, "Idol"))
        self.assertEqual([c["pista"] for c in vista.canciones_de_album(b, "The Book", "YOASOBI")], [1, 2])
        self.assertEqual(len(vista.canciones_de_album(b, "The Book", "")), 3)

    def test_filtro_bajadas_y_busqueda(self) -> None:
        b = bib_con(self.t / "b.db")
        self.assertEqual([c["titulo"] for c in vista.canciones_vista(b, vista.AZ, True)], ["Mil", "Usseewa"])
        self.assertEqual([a["nombre"] for a in vista.artistas(b, vista.AZ, True)], ["Ado", "Kenshi Yonezu"])
        self.assertEqual(len(vista.albumes(b, vista.AZ, True)), 2)
        self.assertEqual(len(vista.artistas(b, vista.AZ, False, "  yoa")), 1)
        self.assertEqual(len(vista.albumes(b, vista.AZ, False, "kyou")), 1)
        self.assertEqual(len(vista.albumes(b, vista.AZ, False, "ado")), 1, "también por artista")
        self.assertEqual(len(vista.canciones_vista(b, vista.AZ, False, "idol")), 1)

    def test_los_cuatro_ordenes(self) -> None:
        b = bib_con(self.t / "b.db")
        escucha(b, "/m/f.mp3", "Otra", "Otro", 1000.0, 120.0)   # la última que sonó
        for _ in range(3):
            escucha(b, "/m/c [abcdefghijk].opus", "Usseewa", "Ado", 500.0, 120.0)
        escucha(b, "/m/a.mp3", "Idol", "YOASOBI", 600.0, 120.0)

        def titulos(o):
            return [c["titulo"] for c in vista.canciones_vista(b, o)]
        self.assertEqual(titulos(vista.AZ), ["Dueto", "Idol", "Mil", "Otra", "Racing", "Usseewa"])
        self.assertEqual(titulos(vista.AGREGADAS), ["Usseewa", "Mil", "Racing", "Idol", "Dueto", "Otra"])
        # Más escuchadas: Usseewa (3), luego las de 1 por título, luego sin escuchas
        self.assertEqual(titulos(vista.MAS_ESCUCHADAS), ["Usseewa", "Idol", "Otra", "Dueto", "Mil", "Racing"])
        # Recientes: lo último que sonó o se agregó (lo que no sonó, por cuándo se agregó)
        self.assertEqual(titulos(vista.RECIENTES), ["Otra", "Idol", "Usseewa", "Mil", "Racing", "Dueto"])
        art = lambda o: [a["nombre"] for a in vista.artistas(b, o)]
        self.assertEqual(art(vista.MAS_ESCUCHADAS)[0], "Ado")
        self.assertEqual(art(vista.RECIENTES)[0], "Otro")
        self.assertEqual(art(vista.AGREGADAS)[0], "Ado")
        self.assertEqual(vista.albumes(b, vista.MAS_ESCUCHADAS)[0]["album"], "Kyougen")
        self.assertEqual(vista.orden_desde_str("az"), vista.AZ)
        self.assertEqual(vista.orden_desde_str("loquesea"), vista.RECIENTES)
        self.assertEqual(vista.MAS_ESCUCHADAS, "escuchadas")


def t(mes: int, dia: int, hora: int) -> float:
    return marca_local(2026, mes, dia, hora, 30)


class Wrapped(Temporal):
    def test_cuenta_el_anio(self) -> None:
        b = bib_con(self.t / "b.db")
        # Idol: 4 veces (3 en marzo de noche, 1 en julio); Usseewa: 2; Mil: 1; y una de 2025 que no cuenta
        for d in (1, 2, 3):
            escucha(b, "/m/a.mp3", "Idol", "YOASOBI feat. Ado", t(3, d, 23), 180.0)
        escucha(b, "/m/a.mp3", "Idol", "YOASOBI", t(7, 4, 21), 180.0)
        escucha(b, "/m/c [abcdefghijk].opus", "Usseewa", "Ado", t(7, 4, 22), 200.0)
        escucha(b, "/m/c [abcdefghijk].opus", "usseewa", "Ado ", t(7, 5, 2), 200.0)
        escucha(b, "/m/e [bbbbbbbbbbb].opus", "Mil", "Kenshi Yonezu - Topic", t(12, 1, 9), 600.0)
        b.anotar_escucha(b.cancion("/m/a.mp3"), 3600.0, marca_local(2025, 6, 1, 10, 0))

        w = wrapped.wrapped(b, 2026)
        self.assertEqual((w["anio"], w["escuchas"], w["minutos"], w["dias"], w["distintas"]), (2026, 7, 29, 6, 3))
        c = w["top_canciones"]
        self.assertEqual([(x["titulo"], x["artista"], x["veces"]) for x in c],
                         [("Idol", "YOASOBI", 4), ("Usseewa", "Ado", 2), ("Mil", "Kenshi Yonezu", 1)])
        self.assertEqual((c[0]["ruta"], c[0]["minutos"]), ("/m/a.mp3", 12))
        self.assertEqual([(a["artista"], a["minutos"]) for a in w["top_artistas"]],
                         [("YOASOBI", 12), ("Kenshi Yonezu", 10), ("Ado", 7)])
        # el mes con más música: diciembre fue de 10 min; marzo 9; julio 10 (3 + 3,3 + 3,3 = 9,7): gana diciembre
        self.assertEqual((w["minutos_por_mes"][2], w["mes_top"], w["mes_top_minutos"]), (9, 12, 10))
        self.assertTrue(w["nocturno"])      # las escuchas fueron de noche (23, 21, 22, 2) salvo la de las 9
        self.assertEqual(w["hora_top"], 9)  # en esa hora estuvo la más larga (600 s)
        v = wrapped.wrapped(b, 2024)   # otro año distinto: vacío
        self.assertEqual((v["minutos"], v["escuchas"], v["mes_top"], v["hora_top"], v["nocturno"]), (0, 0, 0, -1, False))
        self.assertEqual(v["top_canciones"], [])
        self.assertEqual(set(w), set(wrapped.vacio(2026)))

    def test_quien_escucha_de_dia_no_es_nocturno(self) -> None:
        b = bib_con(self.t / "b.db")
        escucha(b, "/m/a.mp3", "Idol", "YOASOBI", t(5, 5, 10), 600.0)
        escucha(b, "/m/a.mp3", "Idol", "YOASOBI", t(5, 6, 22), 100.0)
        w = wrapped.wrapped(b, 2026)
        self.assertEqual((w["nocturno"], w["hora_top"], w["mes_top"]), (False, 10, 5))

    def test_cuando_sale_tu_anio(self) -> None:
        # solo del 1 de diciembre al 31 de enero
        self.assertIsNone(wrapped.disponible(marca_local(2026, 11, 30, 23, 59)))
        self.assertEqual(wrapped.disponible(marca_local(2026, 12, 1, 0, 0)), 2026)
        self.assertEqual(wrapped.disponible(marca_local(2026, 12, 31, 23, 59)), 2026)
        self.assertEqual(wrapped.disponible(marca_local(2027, 1, 1, 0, 0)), 2026, "en enero cuenta el año anterior")
        self.assertEqual(wrapped.disponible(marca_local(2027, 1, 31, 23, 59)), 2026)
        self.assertIsNone(wrapped.disponible(marca_local(2027, 2, 1, 0, 0)))
        self.assertIsNone(wrapped.disponible(marca_local(2026, 7, 15, 12, 0)))
        b = bib_con(self.t / "b.db")
        dic = marca_local(2026, 12, 10, 12, 0)
        self.assertIsNone(wrapped.debe_salir(b, dic), "sin escuchas no sale")
        escucha(b, "/m/a.mp3", "Idol", "YOASOBI", t(3, 1, 10), 59.0 * 60)
        self.assertIsNone(wrapped.debe_salir(b, dic), "59 minutos no alcanzan")
        escucha(b, "/m/a.mp3", "Idol", "YOASOBI", t(3, 2, 10), 60.0)
        self.assertEqual(wrapped.debe_salir(b, dic), 2026, "60 minutos sí")
        self.assertEqual(wrapped.debe_salir(b, marca_local(2027, 1, 20, 12, 0)), 2026)
        self.assertIsNone(wrapped.debe_salir(b, marca_local(2026, 8, 20, 12, 0)))

    def test_tocar_tu_top_crea_y_actualiza_la_playlist(self) -> None:
        b = bib_con(self.t / "b.db")
        escucha(b, "/m/a.mp3", "Idol", "YOASOBI", t(3, 1, 10), 3000.0)
        escucha(b, "/m/a.mp3", "Idol", "YOASOBI", t(3, 2, 10), 3000.0)
        escucha(b, "/m/c [abcdefghijk].opus", "Usseewa", "Ado", t(3, 2, 11), 300.0)
        escucha(b, "/m/borrada.mp3", "Fantasma", "Nadie", t(3, 3, 11), 300.0)
        pid = wrapped.crear_top(b, wrapped.wrapped(b, 2026))
        self.assertEqual([c["titulo"] for c in b.canciones_de_playlist(pid)], ["Idol", "Usseewa"],
                         "la que ya no está en tu biblioteca no entra")
        # otra vez: la misma playlist, sin duplicados
        escucha(b, "/m/e [bbbbbbbbbbb].opus", "Mil", "Kenshi Yonezu", t(4, 1, 10), 5000.0)
        self.assertEqual(wrapped.crear_top(b, wrapped.wrapped(b, 2026)), pid)
        self.assertEqual(len(b.canciones_de_playlist(pid)), 3)
        self.assertEqual(sum(1 for p in b.playlists() if p["nombre"] == "Tu top 2026"), 1)
        self.assertIsNone(wrapped.crear_top(b, wrapped.wrapped(b, 2020)))   # sin nada que tocar


if __name__ == "__main__":
    unittest.main()

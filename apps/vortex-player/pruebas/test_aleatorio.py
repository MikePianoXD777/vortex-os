"""El aleatorio de 3 estados (no / sí / inteligente) y las recomendadas que se meten 1 por cada 3 tuyas.
Lo mismo que `tests/aleatorio_inteligente.rs` de la versión de Rust. El reproductor se crea sin mpv (uno que no
existe): solo se prueba la cola y el estado, sin sonido y sin tocar nada del sistema."""
from __future__ import annotations

import os
import unittest

from comun import Temporal

from PySide6.QtCore import QCoreApplication  # noqa: E402

from vortex_player import reproductor  # noqa: E402
from vortex_player.reproductor import Reproductor, es_recomendada, recomendada_de  # noqa: E402

_app = QCoreApplication.instance() or QCoreApplication([])


def cancion(n: int) -> dict:
    return {"ruta": f"/musica/{n}.mp3", "titulo": f"t{n}", "duracion": 200.0}


def tuyas(n: int) -> list[dict]:
    return [cancion(i) for i in range(n)]


def rec(n: int) -> dict:
    return recomendada_de({"id": f"vid{n:08}", "url": f"https://music.youtube.com/watch?v=vid{n:08}",
                           "titulo": f"r{n}", "artistas": "Alguien", "album": "", "duracion": 180, "portada": "http://p"})


def siguientes(r: Reproductor) -> list[dict]:
    return list(r.colaSiguientes)


def patron(r: Reproductor) -> str:
    """El tipo de lo que viene: `t` tuya, `r` recomendada."""
    return "".join("r" if es_recomendada(c) else "t" for c in siguientes(r))


class Aleatorio(Temporal):
    def setUp(self) -> None:
        super().setUp()   # (el entorno se restaura solo al terminar cada prueba)
        os.environ["VORTEX_PLAYER_MPV"] = "/no/existe/mpv"   # que el Reproductor no arranque ningún mpv
        os.environ["VORTEX_PLAYER_AO"] = "null"

    def nuevo(self) -> Reproductor:
        r = Reproductor()
        r.reloj = lambda: 1000.0
        self.addCleanup(self.cerrar, r)
        return r

    @staticmethod
    def cerrar(r: Reproductor) -> None:
        r._cerrando = True
        r._mpv.kill()
        r._reintento.stop()

    def test_el_boton_pasa_por_tres_estados(self) -> None:
        r = self.nuevo()
        self.assertEqual((r.modoAleatorio, r.aleatorio), ("no", False))
        r.ciclarAleatorio()
        self.assertEqual((r.modoAleatorio, r.aleatorio), ("si", True))
        r.ciclarAleatorio()
        self.assertEqual((r.modoAleatorio, r.aleatorio), ("inteligente", True))   # para quien solo mira el booleano
        r.ciclarAleatorio()
        self.assertEqual(r.modoAleatorio, "no")
        # el interruptor de siempre: desde inteligente, apaga
        r.poner_modo_aleatorio("inteligente")
        r.alternarAleatorio()
        self.assertEqual(r.modoAleatorio, "no")
        r.alternarAleatorio()
        self.assertEqual(r.modoAleatorio, "si")

    def test_el_estado_guardado_viejo_era_booleano(self) -> None:
        self.assertEqual(reproductor.modo_desde_valor(True), "si")
        self.assertEqual(reproductor.modo_desde_valor(False), "no")
        self.assertEqual(reproductor.modo_desde_valor("inteligente"), "inteligente")
        self.assertEqual(reproductor.modo_desde_valor("sí"), "si")
        self.assertEqual(reproductor.modo_desde_valor(None), "no")
        # restaurar con el formato viejo (solo `aleatorio: true`)
        r = self.nuevo()
        cola = tuyas(4)
        vieja = {"rutas": [c["ruta"] for c in cola], "orden": [0, 1, 2, 3], "i": 1, "posicion": 5.0,
                 "aleatorio": True, "repetir": "no", "origen": "x"}
        self.assertTrue(r.restaurar(cola, vieja))
        self.assertEqual(r.modoAleatorio, "si")
        # y la sesión nueva guarda las dos cosas
        r.poner_modo_aleatorio("inteligente")
        s = r.sesion()
        self.assertEqual((s["aleatorio"], s["aleatorio_modo"]), (True, "inteligente"))
        otro = self.nuevo()
        self.assertTrue(otro.restaurar(cola, s))
        self.assertEqual(otro.modoAleatorio, "inteligente")

    def test_mete_una_recomendada_por_cada_tres_tuyas(self) -> None:
        r = self.nuevo()
        r.poner_modo_aleatorio("inteligente")
        r.tocar(tuyas(11), 0)   # la actual + 10 que vienen
        self.assertEqual(patron(r), "tttttttttt")
        self.assertTrue(r.pedir_recomendadas())
        self.assertFalse(r.pedir_recomendadas(), "con una petición en vuelo no se pide otra")
        r.poner_recomendadas([rec(1), rec(2), rec(3), rec(4), rec(5)])
        # 10 tuyas → 3 recomendadas completas (después de cada 3) y las otras 2 siguen al final
        self.assertEqual(patron(r), "tttrtttrtttrtrr")
        self.assertEqual(r.recomendadas_pendientes(), 5)
        recs = [c for c in siguientes(r) if es_recomendada(c)]
        # las recomendadas suenan por URL (como la radio) y no están en tu biblioteca
        self.assertTrue(all(c["ruta"].startswith("https://") and c["radio"] is True for c in recs))

    def test_pide_mas_cuando_quedan_dos_por_sonar(self) -> None:
        r = self.nuevo()
        r.poner_modo_aleatorio("inteligente")
        r.tocar(tuyas(30), 0)
        self.assertTrue(r.pedir_recomendadas())
        r.poner_recomendadas([rec(n) for n in range(1, 5)])
        self.assertEqual(r.recomendadas_pendientes(), 4)
        self.assertFalse(r.pedir_recomendadas(), "con 4 por sonar todavía no")
        n = 0   # se van tocando hasta que quedan 2
        while r.recomendadas_pendientes() > 2:
            r.siguiente()
            n += 1
            self.assertLess(n, 40)
        self.assertEqual(r.recomendadas_pendientes(), 2)
        self.assertTrue(r.pedir_recomendadas())
        # llegan más: se mezclan con lo que falta, sin repetir las que ya había
        r.poner_recomendadas([rec(3), rec(4), rec(5), rec(6)])
        self.assertEqual(r.recomendadas_pendientes(), 4, "rec(3) y rec(4) ya estaban")
        rutas = [c["ruta"] for c in r.cola]
        self.assertEqual(len(set(rutas)), len(rutas))

    def test_sin_internet_es_aleatorio_normal_y_no_insiste(self) -> None:
        r = self.nuevo()
        r.poner_modo_aleatorio("inteligente")
        r.tocar(tuyas(6), 0)
        self.assertTrue(r.pedir_recomendadas())
        r.fallo_recomendadas()
        self.assertEqual(patron(r), "ttttt")
        self.assertFalse(r.pedir_recomendadas(), "tras un fallo espera un rato")
        r.reloj = lambda: 1000.0 + 61.0   # el reloj de mentira no avanza: otro reloj, ya pasó el rato
        self.assertTrue(r.pedir_recomendadas())
        r.poner_recomendadas([])   # una respuesta vacía tampoco mete nada y espera
        self.assertEqual(patron(r), "ttttt")
        self.assertFalse(r.pedir_recomendadas())

    def test_solo_en_inteligente_y_con_las_semillas_tuyas(self) -> None:
        r = self.nuevo()
        r.poner_modo_aleatorio("si")
        r.tocar(tuyas(5), 0)
        self.assertFalse(r.pedir_recomendadas(), "el aleatorio normal no pide nada")
        r.poner_recomendadas([rec(1)])
        self.assertEqual(patron(r), "tttt", "fuera del modo inteligente no se meten")
        r.poner_modo_aleatorio("inteligente")
        self.assertTrue(r.pedir_recomendadas())
        semillas = r.semillas_recomendadas(3)
        self.assertEqual(len(semillas), 3)
        self.assertFalse(any(es_recomendada(c) for c in semillas))
        self.assertEqual(semillas[0], r.cancion, "la primera semilla es la que suena")

    def test_al_apagar_el_inteligente_se_van_las_recomendadas_que_no_han_sonado(self) -> None:
        r = self.nuevo()
        r.poner_modo_aleatorio("inteligente")
        r.tocar(tuyas(10), 0)
        self.assertTrue(r.pedir_recomendadas())
        r.poner_recomendadas([rec(1), rec(2), rec(3)])
        self.assertEqual(r.recomendadas_pendientes(), 3)
        actual = r.cancion
        r.poner_modo_aleatorio("si")
        self.assertEqual((r.recomendadas_pendientes(), len(r.cola)), (0, 10))
        self.assertEqual(r.cancion, actual, "la que suena sigue sonando")
        r.ciclarAleatorio()   # sí → inteligente
        r.ciclarAleatorio()   # inteligente → no
        self.assertEqual(len(r.cola), 10)

    def test_tocar_una_recomendada_y_apagar_no_corta_la_que_suena(self) -> None:
        r = self.nuevo()
        r.poner_modo_aleatorio("inteligente")
        r.tocar(tuyas(8), 0)
        self.assertTrue(r.pedir_recomendadas())
        r.poner_recomendadas([rec(1), rec(2)])
        n = 0   # avanza hasta que suene una recomendada
        while not es_recomendada(r.cancion):
            r.siguiente()
            n += 1
            self.assertLess(n, 12)
        sonando = r.cancion
        r.poner_modo_aleatorio("no")
        self.assertEqual(r.cancion, sonando)
        self.assertEqual(r.recomendadas_pendientes(), 0)

    def test_las_recomendadas_salen_de_la_radio_sin_lo_que_ya_tienes(self) -> None:
        def item(vid, t, a):
            return {"playlistPanelVideoRenderer": {"videoId": vid, "title": {"runs": [{"text": t}]},
                    "longBylineText": {"runs": [{"text": a}, {"text": " • "}, {"text": "Disco"}]},
                    "lengthText": {"runs": [{"text": "3:00"}]}}}

        def radio(url, cuerpo):
            self.assertEqual(cuerpo["videoId"], "AAAAAAAAAAA")
            return {"x": [item("BBBBBBBBBBB", "Nueva", "Ella"), item("CCCCCCCCCCC", "Ya la tengo", "Ado")]}
        semillas = [{"ruta": "/m/Algo [AAAAAAAAAAA].opus", "titulo": "Algo", "artista": "Ado"}]
        tienes = [{"id": "", "titulo": "Ya la tengo", "artista": "Ado"}]
        v = reproductor.recomendadas_de_youtube(semillas, tienes, 5, radio)
        self.assertEqual(len(v), 1)
        self.assertEqual((v[0]["ruta"], v[0]["titulo"]), ("https://music.youtube.com/watch?v=BBBBBBBBBBB", "Nueva"))
        self.assertTrue(es_recomendada(v[0]))

        def sin(url, cuerpo):
            raise OSError("sin red")
        with self.assertRaises(OSError):   # sin internet: error (la interfaz llama a fallo_recomendadas)
            reproductor.recomendadas_de_youtube(semillas, tienes, 5, sin)

    def test_lo_de_antes_sigue_igual(self) -> None:
        # tocar sin aleatorio deja la cola en orden y con aleatorio (a secas) no mete nada raro
        r = self.nuevo()
        r.tocar(tuyas(5), 2)
        self.assertEqual([c["titulo"] for c in r.cola], ["t0", "t1", "t2", "t3", "t4"])
        self.assertEqual(r.indice, 2)
        r.alternarAleatorio()
        self.assertEqual((r.modoAleatorio, r.cancion["titulo"], r.indice, len(r.cola)), ("si", "t2", 0, 5))
        r.alternarAleatorio()
        self.assertEqual((r.modoAleatorio, r.indice), ("no", 2))


if __name__ == "__main__":
    unittest.main()

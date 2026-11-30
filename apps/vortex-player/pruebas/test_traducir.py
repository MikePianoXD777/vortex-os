"""Traducción y romaji de letras con respuestas de Google Translate guardadas (sin internet).
Lo mismo que `tests/traducir.rs` de la versión de Rust."""
from __future__ import annotations

import json
import unittest

from comun import Temporal

from vortex_player import letras, traducir
from vortex_player.traducir import MAX_TANDA, Traduccion, tandas, tiene_romaji


def real_japones():
    """Una respuesta real (recortada) de `gtx` para una letra en japonés."""
    return [[["Haz realidad tus sueños\nhola\n\nhola", "夢をかなえて\nこんにちは\n\nhello", None, None, 3],
             [None, None, None, "Yume o kanaete kon'nichiwa hello"]],
            None, "ja", None, None, None, 1, [], [["ja"], None, [1], ["ja"]]]


class Traducir(Temporal):
    def test_lee_una_respuesta_real(self) -> None:
        r = traducir.leer_respuesta(real_japones())
        self.assertEqual(r["traduccion"], "Haz realidad tus sueños\nhola\n\nhola")
        self.assertEqual((r["romaji"], r["idioma"]), ("Yume o kanaete kon'nichiwa hello", "ja"))
        # varios segmentos de traducción se pegan tal cual
        r = traducir.leer_respuesta([[["hola mi amigo\n", "Hello my friend\n", None, None],
                                      ["como estas", "How are you", None, None]], None, "en"])
        self.assertEqual((r["traduccion"], r["romaji"], r["idioma"]), ("hola mi amigo\ncomo estas", "", "en"))
        self.assertIsNone(traducir.leer_respuesta({"x": 1}))

    def test_reparte_en_tandas_de_a_lo_mas_4000(self) -> None:
        l = [f"{i}{'a' * 998}" for i in range(10)]   # 999 + salto
        self.assertEqual(tandas(l, MAX_TANDA), [[0, 1, 2, 3], [4, 5, 6, 7], [8, 9]])
        self.assertEqual(tandas(["a", "", "  ", "b"], MAX_TANDA), [[0, 3]])   # las vacías no cuentan ni van
        self.assertEqual(tandas(["", ""], 10), [])
        self.assertEqual(tandas(["corta", "x" * 5000, "otra"], MAX_TANDA), [[0], [1], [2]])   # una larguísima va sola

    def test_empareja_traduccion_y_romaji_por_linea(self) -> None:
        enviados = []

        def pedir(q):
            enviados.append(q)
            # las líneas con salto: traducción con saltos, romaji sin ellos (como Google)
            return [[["uno\ndos\ntres", "x", None, None], [None, None, None, "ichi ni san"]], None, "ja"]
        letra = ["一", "", "二", "三"]
        t = traducir.traducir_lineas(pedir, letra, "es")
        self.assertEqual(t.traduccion, ["uno", "", "dos", "tres"])
        self.assertEqual(t.idioma, "ja")
        self.assertEqual(enviados[0], "一\n二\n三")
        self.assertTrue(t.hay_traduccion())
        self.assertEqual(t.huella, traducir.huella(letra))

    def test_el_romaji_se_recupera_con_la_marca(self) -> None:
        def pedir(q):
            if "¶" in q:
                return [[["uno ¶ dos ¶ tres", "x", None, None], [None, None, None, "ichi¶ ni¶ san"]], None, "ja"]
            return [[["uno\ndos\ntres", "x", None, None], [None, None, None, "ichi ni san"]], None, "ja"]
        t = traducir.traducir_lineas(pedir, ["一", "二", "三"], "es")
        self.assertEqual(t.traduccion, ["uno", "dos", "tres"])
        self.assertEqual(t.romaji, ["ichi", "ni", "san"])
        self.assertTrue(t.hay_romaji() and t.hay_traduccion())

    def test_si_google_junta_las_lineas_cae_a_la_marca_y_luego_a_una_por_una(self) -> None:
        llamadas = []

        def pedir(q):
            llamadas.append(q)
            if "\n" in q or "¶" in q:   # siempre devuelve una sola línea (mala respuesta)
                return [[["todo junto", "x", None, None]], None, "en"]
            return [[[f"es:{q}", q, None, None]], None, "en"]
        t = traducir.traducir_lineas(pedir, ["a", "b"], "es")
        self.assertEqual(t.traduccion, ["es:a", "es:b"])
        self.assertEqual(len(llamadas), 4)   # \n, marca, y una por línea

    def test_una_letra_en_espanol_no_tiene_traduccion(self) -> None:
        t = traducir.traducir_lineas(lambda q: [[["hola\nadiós", "hola\nadiós", None, None]], None, "es"],
                                     ["hola", "adiós"], "es")
        self.assertEqual(t.idioma, "es")
        self.assertFalse(t.hay_traduccion() or t.hay_romaji())

    def test_letras_largas_van_en_varias_peticiones(self) -> None:
        n = []

        def pedir(q):
            n.append(1)
            self.assertLessEqual(len(q), MAX_TANDA)
            return [[["\n".join("T" + x[:1] for x in q.split("\n")), q, None, None]], None, "en"]
        letra = [f"{i}{'a' * 998}" for i in range(10)]
        t = traducir.traducir_lineas(pedir, letra, "es")
        self.assertEqual((len(n), t.traduccion[0], t.traduccion[9]), (3, "T0", "T9"))

    def test_la_cache_se_guarda_junto_a_la_letra(self) -> None:
        letra = ["Hello", "World"]
        n = []

        def pedir(q):
            n.append(1)
            return [[["Hola\nMundo", "x", None, None]], None, "en"]
        f = traducir.archivo(self.t, "Song", "Artist", 200)
        self.assertTrue(str(f).endswith(".trad.json"))
        self.assertEqual(f.parent, letras._archivo(self.t, "Song", "Artist", 200).parent)
        self.assertEqual(f.stem[:-5], letras._archivo(self.t, "Song", "Artist", 200).stem)   # mismo nombre
        t = traducir.de_con(pedir, self.t, "Song", "Artist", 200, letra, "es")
        self.assertEqual(t.traduccion, ["Hola", "Mundo"])
        self.assertTrue(f.exists())
        en_disco = json.loads(f.read_text(encoding="utf-8"))
        self.assertEqual((en_disco["idioma"], en_disco["traduccion"], en_disco["romaji"]),
                         ("en", ["Hola", "Mundo"], ["", ""]))
        self.assertEqual(set(en_disco), {"idioma", "destino", "traduccion", "romaji", "huella"})
        # de la caché, sin pedir
        self.assertEqual((traducir.de_con(pedir, self.t, "Song", "Artist", 200, letra), len(n)), (t, 1))

        def sin(q):
            raise OSError("sin red")
        # sin internet y letra ya traducida: sale; si la letra cambió y no hay internet: error
        self.assertIsNotNone(traducir.de_con(sin, self.t, "Song", "Artist", 200, letra))
        with self.assertRaises(OSError) as e:
            traducir.de_con(sin, self.t, "Song", "Artist", 200, ["Otra", "Letra"])
        self.assertEqual(str(e.exception), "sin red")
        self.assertIsNone(traducir.guardada(self.t, "Song", "Artist", 200, ["Otra", "Letra"]))
        self.assertIsNone(traducir.guardada(self.t, "Otra", "Artist", 200, letra))

    def test_lee_lo_que_guardo_la_version_de_rust(self) -> None:
        # el mismo archivo que escribe `traducir.rs` (la huella: sha1 de las líneas unidas por \n, 16 hex)
        letra = ["こんにちは"]
        f = traducir.archivo(self.t, "S", "A", 100)
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(json.dumps({"idioma": "ja", "destino": "es", "traduccion": ["hola"], "romaji": ["konnichiwa"],
                                 "huella": traducir.huella(letra)}, ensure_ascii=False))
        t = traducir.guardada(self.t, "S", "A", 100, letra)
        self.assertEqual((t.idioma, t.traduccion, t.romaji), ("ja", ["hola"], ["konnichiwa"]))
        self.assertTrue(t.hay_romaji())

    def test_idiomas_con_romanizacion(self) -> None:
        for i in ("ja", "ko", "zh-CN", "ru", "ar", "hi", "th", "el"):
            self.assertTrue(tiene_romaji(i), i)
        for i in ("en", "es", "fr", "pt", "de", "it", ""):
            self.assertFalse(tiene_romaji(i), i)
        t = Traduccion(idioma="en", traduccion=["x"], romaji=["y"])
        self.assertTrue(t.hay_traduccion() and not t.hay_romaji())   # el inglés no tiene pronunciación


if __name__ == "__main__":
    unittest.main()

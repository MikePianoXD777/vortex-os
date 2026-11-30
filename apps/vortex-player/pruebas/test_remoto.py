"""El control remoto con un cel falso en 127.0.0.1 (puertos 0 y tiempos cortos): enlazar, código malo, hola con
token, órdenes, pasar, traer, desconexión por silencio, límite de conexiones y descubrimiento UDP.
Lo mismo que `tests/remoto.rs` de la versión de Rust."""
from __future__ import annotations

import json
import os
import queue
import socket
import time
import unittest

from comun import Temporal

from PySide6.QtCore import QCoreApplication

from vortex_player import remoto
from vortex_player.remoto import (Cmd, Comando, Config, Conectado, Desconectado, EnlaceCancelado, Enlazado,
                                  Orden, Pasar, PedirEnlazar, Remoto, Traer, aplicar_comando, mensaje_traido,
                                  preparar_pasar)
from vortex_player.reproductor import Reproductor

_app = QCoreApplication.instance() or QCoreApplication([])
ESPERA = 3.0


class Cel:
    """Un cel falso: habla con la PC por un socket de verdad."""

    def __init__(self, puerto: int):
        self.s = socket.create_connection(("127.0.0.1", puerto), timeout=ESPERA)
        self.lector = self.s.makefile("rb")

    def mandar(self, v) -> None:
        try:
            self.s.sendall((json.dumps(v) + "\n").encode())
        except OSError:
            pass

    def leer(self):
        """La siguiente línea; None si se cerró (o no llegó nada a tiempo)."""
        try:
            l = self.lector.readline()
        except OSError:
            return None
        if not l:
            return None
        try:
            return json.loads(l)
        except ValueError:
            return None

    def esperar(self, t: str) -> dict:
        v = self.leer()
        assert v is not None, f"esperaba «{t}» y no llegó"
        assert v["t"] == t, v
        return v

    def enlazar(self, rx: queue.Queue, id_: str, nombre: str) -> str:
        """Enlazarse de cero: devuelve el token."""
        self.mandar({"t": "enlazar", "nombre": nombre, "id": id_})
        self.esperar("codigo")
        pedir = rx.get(timeout=ESPERA)
        assert isinstance(pedir, PedirEnlazar), pedir
        self.mandar({"t": "codigo", "codigo": pedir.codigo})
        ok = self.esperar("ok")
        assert isinstance(siguiente(rx), Enlazado)
        assert isinstance(siguiente(rx), Conectado)
        return ok["token"]

    def cerrar(self) -> None:
        try:
            self.lector.close()
            self.s.close()
        except OSError:
            pass


def siguiente(rx: queue.Queue) -> Orden:
    return rx.get(timeout=ESPERA)


def sin_orden(test: unittest.TestCase, rx: queue.Queue) -> None:
    with test.assertRaises(queue.Empty, msg="no debía llegar nada"):
        rx.get(timeout=0.25)


class Servidor(Temporal):
    def config(self, **cambios) -> Config:
        c = Config(direccion="127.0.0.1", puerto_tcp=0, puerto_udp=0, carpeta=self.t / "conf", nombre="PC de Mike")
        for k, v in cambios.items():
            setattr(c, k, v)
        return c

    def servidor(self, **cambios):
        r, rx = Remoto.nuevo(self.config(**cambios))
        r.prender()
        self.addCleanup(r.apagar)
        return r, rx

    def cel(self, r: Remoto) -> Cel:
        c = Cel(r.puerto_tcp())
        self.addCleanup(c.cerrar)
        return c

    def test_enlazar_con_codigo_y_guardar_el_token(self) -> None:
        r, rx = self.servidor()
        cel = self.cel(r)
        cel.mandar({"t": "enlazar", "nombre": "POCO M5s", "id": "cel-1"})
        cel.esperar("codigo")
        p = siguiente(rx)
        self.assertIsInstance(p, PedirEnlazar)
        self.assertEqual((p.id, p.nombre, p.vence_en), ("cel-1", "POCO M5s", 120))
        self.assertTrue(len(p.codigo) == 4 and p.codigo.isdigit())
        malo = "1111" if p.codigo == "0000" else "0000"
        cel.mandar({"t": "codigo", "codigo": malo})
        self.assertEqual(cel.esperar("error")["motivo"], "Código incorrecto")
        cel.mandar({"t": "codigo", "codigo": p.codigo})
        ok = cel.esperar("ok")
        self.assertEqual(ok["nombre"], "PC de Mike")
        token = ok["token"]
        self.assertTrue(len(token) == 32 and all(c in "0123456789abcdef" for c in token))
        self.assertTrue(ok["id"])
        o = siguiente(rx)
        self.assertTrue(isinstance(o, Enlazado) and o.id == "cel-1")
        o = siguiente(rx)
        self.assertTrue(isinstance(o, Conectado) and o.nombre == "POCO M5s")
        # guardado: el archivo es privado (0600 donde existe) y está en la lista de aparatos
        a = r.aparatos()
        self.assertEqual([(x["id"], x["token"]) for x in a], [("cel-1", token)])
        if os.name != "nt":
            self.assertEqual((self.t / "conf" / "remoto.json").stat().st_mode & 0o777, 0o600)
        # y el id de la PC es el mismo en la respuesta y en el archivo
        self.assertEqual(remoto.id_del_equipo(self.t / "conf"), ok["id"])
        # el formato del archivo es el de la versión de Rust
        guardado = json.loads((self.t / "conf" / "remoto.json").read_text())
        self.assertEqual(set(guardado), {"id", "aparatos"})
        self.assertEqual(set(guardado["aparatos"][0]), {"id", "nombre", "token", "desde"})

    def test_cinco_codigos_malos_cortan_la_conexion(self) -> None:
        r, rx = self.servidor()
        cel = self.cel(r)
        cel.mandar({"t": "enlazar", "nombre": "X", "id": "cel-x"})
        cel.esperar("codigo")
        p = siguiente(rx)
        malo = "1111" if p.codigo == "0000" else "0000"
        for n in range(1, 6):
            cel.mandar({"t": "codigo", "codigo": malo})
            e = cel.esperar("error")
            self.assertEqual(e["motivo"], "Código incorrecto" if n < 5 else "Demasiados intentos")
        self.assertIsNone(cel.leer(), "se corta tras el quinto intento")
        o = siguiente(rx)
        self.assertTrue(isinstance(o, EnlaceCancelado) and o.motivo == "Demasiados intentos")
        self.assertEqual(r.aparatos(), [])

    def test_el_codigo_vence(self) -> None:
        r, rx = self.servidor(vigencia_codigo=0.2)
        cel = self.cel(r)
        cel.mandar({"t": "enlazar", "nombre": "X", "id": "cel-x"})
        cel.esperar("codigo")
        p = siguiente(rx)
        time.sleep(0.35)
        cel.mandar({"t": "codigo", "codigo": p.codigo})
        self.assertEqual(cel.esperar("error")["motivo"], "El código venció")
        self.assertIsInstance(siguiente(rx), EnlaceCancelado)
        self.assertEqual(r.aparatos(), [])

    def test_hola_con_token_y_sin_token(self) -> None:
        r, rx = self.servidor()
        cel = self.cel(r)
        token = cel.enlazar(rx, "cel-1", "POCO")
        cel.cerrar()
        o = siguiente(rx)
        self.assertTrue(isinstance(o, Desconectado) and o.id == "cel-1")
        # la próxima vez: hola con el token
        cel = self.cel(r)
        cel.mandar({"t": "hola", "token": token, "id": "cel-1"})
        self.assertNotIn("token", cel.esperar("ok"), "el token no se repite")
        o = siguiente(rx)
        self.assertTrue(isinstance(o, Conectado) and o.nombre == "POCO")
        self.assertEqual(len(r.conectados()), 1)
        # token malo
        otro = self.cel(r)
        otro.mandar({"t": "hola", "token": "0" * 32, "id": "cel-1"})
        self.assertEqual(otro.esperar("error")["motivo"], "Ya no estás enlazado")
        self.assertIsNone(otro.leer())
        # token de otro aparato
        otro = self.cel(r)
        otro.mandar({"t": "hola", "token": token, "id": "cel-2"})
        self.assertEqual(otro.esperar("error")["motivo"], "Ya no estás enlazado")
        # desenlazar: corta al conectado y ya no entra más
        self.assertTrue(r.quitar_aparato("cel-1"))
        self.assertIsNone(cel.leer())
        de_nuevo = self.cel(r)
        de_nuevo.mandar({"t": "hola", "token": token, "id": "cel-1"})
        self.assertEqual(de_nuevo.esperar("error")["motivo"], "Ya no estás enlazado")

    def test_sin_ok_no_se_acepta_nada(self) -> None:
        r, rx = self.servidor()
        cel = self.cel(r)
        for m in ({"t": "cmd", "c": "siguiente"}, {"t": "ping"}, {"t": "traer"}):
            cel.mandar(m)
            cel.esperar("error")
        cel.mandar({"t": "codigo", "codigo": "1234"})
        self.assertEqual(cel.esperar("error")["motivo"], "Primero pide enlazarte")
        sin_orden(self, rx)

    def test_ping_ordenes_pasar_y_traer(self) -> None:
        r, rx = self.servidor()
        cel = self.cel(r)
        cel.enlazar(rx, "cel-1", "POCO")
        cel.mandar({"t": "ping"})
        cel.esperar("pong")
        for c, esperado in [({"c": "alternar"}, Comando("alternar")), ({"c": "tocar"}, Comando("tocar")),
                            ({"c": "pausa"}, Comando("pausa")), ({"c": "siguiente"}, Comando("siguiente")),
                            ({"c": "anterior"}, Comando("anterior")), ({"c": "aleatorio"}, Comando("aleatorio")),
                            ({"c": "repetir"}, Comando("repetir")),
                            ({"c": "posicion", "v": 12.5}, Comando("posicion", 12.5)),
                            ({"c": "volumen", "v": 140}, Comando("volumen", 100)),
                            ({"c": "volumen", "v": 35}, Comando("volumen", 35)),
                            ({"c": "saltar", "v": 3}, Comando("saltar", 3))]:
            cel.mandar({**c, "t": "cmd"})
            o = siguiente(rx)
            self.assertIsInstance(o, Cmd, c)
            self.assertEqual((o.comando, o.nombre), (esperado, "POCO"))
        # órdenes que no se entienden o a medias: se ignoran
        cel.mandar({"t": "cmd", "c": "bailar"})
        cel.mandar({"t": "cmd", "c": "volumen"})
        cel.mandar({"t": "loquesea"})
        cel.mandar("no es un objeto")
        sin_orden(self, rx)
        # pasar la música del cel a la PC
        cel.mandar({"t": "pasar", "cola": [{"titulo": "A", "artista": "X", "videoId": "aaaaaaaaaaa"},
                                           {"titulo": "B", "artista": "Y", "videoId": "bbbbbbbbbbb"}],
                    "indice": 1, "posicion": 42.5, "de": "Tu playlist"})
        o = siguiente(rx)
        self.assertIsInstance(o, Pasar)
        self.assertEqual((len(o.cola), o.indice, o.posicion, o.de), (2, 1, 42.5, "Tu playlist"))
        # traer la música de la PC al cel
        cel.mandar({"t": "traer"})
        o = siguiente(rx)
        self.assertIsInstance(o, Traer)
        rep = nuevo_reproductor(self)
        rep.tocar([{"ruta": "/m/uno [aaaaaaaaaaa].opus", "titulo": "Uno", "artista": "X"},
                   {"ruta": "/m/dos.mp3", "titulo": "Dos", "artista": "Y"}], 1)
        rep.ponerOrigen("Mi playlist")
        self.assertTrue(r.enviar_a(o.conexion, mensaje_traido(rep)))
        t = cel.esperar("traido")
        self.assertEqual((t["indice"], t["de"]), (1, "Mi playlist"))
        self.assertEqual(t["cola"][0]["videoId"], "aaaaaaaaaaa")
        self.assertEqual(t["cola"][0]["portada"], "https://i.ytimg.com/vi/aaaaaaaaaaa/mqdefault.jpg")
        self.assertEqual((t["cola"][1]["videoId"], t["cola"][1]["portada"]), ("", ""))

    def test_el_estado_llega_a_todos_y_al_que_entra_despues(self) -> None:
        r, rx = self.servidor()
        a, b = self.cel(r), self.cel(r)
        a.enlazar(rx, "cel-a", "A")
        b.enlazar(rx, "cel-b", "B")
        r.enviar_estado({"t": "estado", "titulo": "Idol", "sonando": True, "volumen": 70, "aleatorio": "inteligente",
                         "repetir": "todo"})
        for cel in (a, b):
            e = cel.esperar("estado")
            self.assertEqual((e["titulo"], e["volumen"], e["aleatorio"], e["sonando"]), ("Idol", 70, "inteligente", True))
        # uno que se conecta después recibe el último estado justo tras el ok
        token = next(x["token"] for x in r.aparatos() if x["id"] == "cel-a")
        c = self.cel(r)
        c.mandar({"t": "hola", "token": token, "id": "cel-a"})
        c.esperar("ok")
        self.assertEqual(c.esperar("estado")["titulo"], "Idol")
        self.assertEqual(len(r.conectados()), 3)

    def test_el_silencio_desconecta(self) -> None:
        r, rx = self.servidor(silencio=0.5)
        cel = self.cel(r)
        cel.enlazar(rx, "cel-1", "POCO")
        for _ in range(2):   # un ping a tiempo mantiene la conexión viva
            time.sleep(0.3)
            cel.mandar({"t": "ping"})
            cel.esperar("pong")
        self.assertIsNone(cel.leer())   # y callado se corta
        self.assertIsInstance(siguiente(rx), Desconectado)
        self.assertEqual(r.conectados(), [])

    def test_hasta_cuatro_conexiones(self) -> None:
        r, rx = self.servidor()
        vivos = [self.cel(r) for _ in range(4)]
        for n, c in enumerate(vivos):
            c.mandar({"t": "enlazar", "nombre": "X", "id": f"cel-{n}"})
            c.esperar("codigo")
            p = siguiente(rx)
            c.mandar({"t": "codigo", "codigo": p.codigo})
            c.esperar("ok")
            self.assertIsInstance(siguiente(rx), Enlazado)
            self.assertIsInstance(siguiente(rx), Conectado)
        quinto = self.cel(r)
        self.assertEqual(quinto.esperar("error")["motivo"], "Hay demasiados aparatos conectados")
        self.assertIsNone(quinto.leer())
        vivos.pop().cerrar()   # cuando uno se va, cabe otro
        time.sleep(0.3)
        otro = self.cel(r)
        otro.mandar({"t": "ping"})
        self.assertEqual(otro.esperar("error")["motivo"], "Primero hay que enlazarse")

    def test_el_cel_encuentra_a_la_pc_por_udp(self) -> None:
        r, _rx = self.servidor()
        u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.addCleanup(u.close)
        u.bind(("127.0.0.1", 0))
        u.settimeout(ESPERA)
        u.sendto(b"VORTEX-PLAYER?", ("127.0.0.1", r.puerto_udp()))
        datos, _ = u.recvfrom(1024)
        v = json.loads(datos)
        self.assertEqual((v["t"], v["nombre"], v["puerto"], v["v"]), ("aqui", "PC de Mike", r.puerto_tcp(), 1))
        self.assertEqual(v["id"], remoto.id_del_equipo(self.t / "conf"))
        # otra pregunta no recibe respuesta
        u.sendto(b"hola?", ("127.0.0.1", r.puerto_udp()))
        u.settimeout(0.3)
        with self.assertRaises(OSError):
            u.recvfrom(1024)

    def test_se_apaga_y_se_prende_en_vivo(self) -> None:
        r, rx = Remoto.nuevo(self.config())
        self.addCleanup(r.apagar)
        self.assertFalse(r.esta_prendido())
        self.assertEqual(r.puerto_tcp(), 0)
        r.prender()
        r.prender()   # otra vez: nada
        puerto = r.puerto_tcp()
        self.assertTrue(r.esta_prendido() and puerto != 0)
        cel = self.cel(r)
        token = cel.enlazar(rx, "cel-1", "POCO")
        r.apagar()   # corta al conectado y deja de escuchar
        self.assertFalse(r.esta_prendido())
        self.assertIsNone(cel.leer())
        with self.assertRaises(OSError):
            socket.create_connection(("127.0.0.1", puerto), timeout=0.5)
        # sigue enlazado: prender de nuevo y entrar con el mismo token; la cola de órdenes es la misma
        r.prender()
        cel = self.cel(r)
        cel.mandar({"t": "hola", "token": token, "id": "cel-1"})
        cel.esperar("ok")
        self.assertIsInstance(siguiente(rx), Desconectado, "el que se cortó al apagar")
        self.assertIsInstance(siguiente(rx), Conectado)
        r.apagar()
        # el interruptor guardado: prendido de fábrica
        self.assertTrue(remoto.interruptor_en(self.t / "conf"))
        remoto.guardar_interruptor_en(self.t / "conf", False)
        self.assertFalse(remoto.interruptor_en(self.t / "conf"))

    def test_puerto_ocupado_es_un_error_claro(self) -> None:
        a, _ = self.servidor()
        b, _ = Remoto.nuevo(self.config(puerto_tcp=a.puerto_tcp()))
        with self.assertRaises(OSError):
            b.prender()
        self.assertFalse(b.esta_prendido())


def nuevo_reproductor(test: unittest.TestCase) -> Reproductor:
    """Un Reproductor sin mpv (uno que no existe): solo la cola y el estado."""
    os.environ["VORTEX_PLAYER_MPV"] = "/no/existe/mpv"
    r = Reproductor()

    def cerrar():
        r._cerrando = True
        r._mpv.kill()
        r._reintento.stop()
    test.addCleanup(cerrar)
    return r


class SinRed(Temporal):
    def test_el_estado_sale_del_reproductor(self) -> None:
        rep = nuevo_reproductor(self)
        canciones = [{"ruta": f"/m/c{n} [{n:011}].opus", "titulo": f"T{n}", "artista": "Ado", "album": "Disco",
                      "duracion": 200.0} for n in range(30)]
        rep.poner_modo_aleatorio("no")
        rep.tocar(canciones, 0)
        rep.ponerOrigen("Tu biblioteca")
        rep.ponerVolumen(42)
        e = remoto.estado_desde_reproductor(rep)
        self.assertEqual((e["titulo"], e["artista"], e["album"]), ("T0", "Ado", "Disco"))
        self.assertEqual(e["videoId"], "00000000000")
        self.assertEqual(e["portada"], "https://i.ytimg.com/vi/00000000000/mqdefault.jpg")
        self.assertEqual((e["volumen"], e["duracion"]), (42, 200.0))
        self.assertEqual((e["aleatorio"], e["repetir"], e["de"]), ("no", "no", "Tu biblioteca"))
        self.assertEqual((len(e["cola"]), e["cola"][0]["titulo"]), (20, "T1"))
        self.assertEqual((e["t"], e["cola"][0]["videoId"]), ("estado", "00000000001"))
        self.assertIsInstance(e["sonando"], bool)
        for k in ("titulo", "artista", "album", "portada", "duracion", "posicion", "volumen", "aleatorio", "repetir",
                  "cola", "de"):
            self.assertIn(k, e)
        # una canción propia (sin videoId): sin portada
        rep.tocar([{"ruta": "/m/mio.mp3", "titulo": "Mío"}], 0)
        e = remoto.estado_desde_reproductor(rep)
        self.assertEqual((e["videoId"], e["portada"]), ("", ""))

    def test_las_ordenes_mueven_el_reproductor(self) -> None:
        rep = nuevo_reproductor(self)
        rep.tocar([{"ruta": f"/m/{n}.mp3", "titulo": f"T{n}"} for n in range(6)], 0)
        aplicar_comando(rep, Comando("siguiente"))
        self.assertEqual(rep.cancion["titulo"], "T1")
        aplicar_comando(rep, Comando("saltar", 2))   # la tercera de «cola» (T2, T3, T4…) = T4
        self.assertEqual(rep.cancion["titulo"], "T4")
        aplicar_comando(rep, Comando("anterior"))
        aplicar_comando(rep, Comando("volumen", 33))
        self.assertEqual(rep.volumen, 33)
        aplicar_comando(rep, Comando("repetir"))
        self.assertEqual(rep.repetir, "todo")
        aplicar_comando(rep, Comando("aleatorio"))
        self.assertEqual(rep.modoAleatorio, "si")
        aplicar_comando(rep, Comando("aleatorio"))
        self.assertEqual(rep.modoAleatorio, "inteligente")
        aplicar_comando(rep, Comando("posicion", 12.0))
        self.assertEqual(rep.posicion, 12.0)
        aplicar_comando(rep, Comando("saltar", -1))   # fuera de la cola: nada
        aplicar_comando(rep, Comando("saltar", 99))

    def test_pasar_usa_el_archivo_local_o_el_streaming(self) -> None:
        locales = {"aaaaaaaaaaa": "/m/A [aaaaaaaaaaa].opus"}
        cola = [{"titulo": "A", "artista": "X", "videoId": "aaaaaaaaaaa"},
                {"titulo": "propia", "artista": "Y", "videoId": ""},   # sin videoId: se salta
                {"titulo": "B", "artista": "Y", "videoId": "bbbbbbbbbbb"},
                {"titulo": "C", "artista": "Z", "videoId": "ccccccccccc"}]
        lista, i = preparar_pasar(cola, 2, locales)
        self.assertEqual(len(lista), 3)
        self.assertEqual((lista[0]["ruta"], lista[0]["radio"]), ("/m/A [aaaaaaaaaaa].opus", False))
        self.assertEqual((lista[1]["ruta"], lista[1]["radio"]), ("https://music.youtube.com/watch?v=bbbbbbbbbbb", True))
        self.assertEqual(i, 1, "B sigue siendo la que sonaba aunque se saltó una")
        self.assertEqual(preparar_pasar(cola, 1, locales)[1], 1)   # si la que sonaba se salta, sigue la siguiente
        self.assertEqual(preparar_pasar([{"titulo": "x"}], 0, locales), ([], -1))   # nada que tocar
        rep = nuevo_reproductor(self)   # y el reproductor la toca
        rep.tocar_desde(lista, i, 30.0)
        self.assertEqual(rep.cancion["titulo"], "B")

    def test_aplicar_pasar_con_la_biblioteca(self) -> None:
        from comun import bib_con
        from vortex_player.remoto import aplicar_pasar
        bib = bib_con(self.t / "b.db")   # «Usseewa» está en tu biblioteca con el id abcdefghijk
        rep = nuevo_reproductor(self)
        cola = [{"titulo": "Usseewa", "artista": "Ado", "videoId": "abcdefghijk"},
                {"titulo": "Otra", "artista": "Z", "videoId": "zzzzzzzzzzz"}]
        self.assertTrue(aplicar_pasar(rep, bib, cola, 1, 30.0, "Tu playlist"))
        self.assertEqual((rep.cancion["titulo"], rep.origen, rep.indice), ("Otra", "Tu playlist", 1))
        self.assertEqual(rep.cola[0]["ruta"], "/m/c [abcdefghijk].opus")
        self.assertTrue(rep.cola[1]["ruta"].startswith("https://music.youtube.com/watch?v="))
        self.assertFalse(aplicar_pasar(rep, bib, [{"titulo": "sin id"}], 0, 0.0, "x"))


if __name__ == "__main__":
    unittest.main()

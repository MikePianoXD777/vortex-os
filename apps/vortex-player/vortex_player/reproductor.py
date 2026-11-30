"""El reproductor: mpv sin ventana, manejado por su socket JSON (IPC).

mpv toca cada archivo a su frecuencia y bits originales por PipeWire (sin remuestrear, si PipeWire
deja cambiar de frecuencia: ver audio.config_hires) y sin normalizar el volumen. La cola, el aleatorio
y el repetir los lleva Vortex Player; mpv solo toca la canción de turno.

2.4: la cola «A continuación» (tocar después / agregar a la cola), el temporizador para dormir y el
crossfade: los últimos segundos de una canción suenan en otro mpv que se va apagando (afade) mientras la
siguiente entra subiendo, en el mpv principal.

1.4: la radio sin fin (al acabarse la cola avisa con `seAcaba` y el puente le agrega parecidas de YouTube
Music, que suenan sin bajarlas) y cuánto escuchaste de cada canción (`escuchada`) para «Tu resumen».

Para pruebas: VORTEX_PLAYER_AO=null no saca sonido y VORTEX_PLAYER_MPV cambia el mpv que se usa.
"""
from __future__ import annotations

import json
import os
import random
import shutil
import sys
import tempfile
import time
from pathlib import Path
from typing import Callable

from PySide6.QtCore import Property, QObject, QProcess, QTimer, Signal, Slot
from PySide6.QtNetwork import QLocalSocket

from . import biblioteca, descargas, plataforma

OBSERVAR = {1: "time-pos", 2: "duration", 3: "pause", 4: "idle-active"}
AVISO_POSICION = 0.2   # segundos entre avisos a la interfaz: mpv manda la posición mucho más seguido
CLIENTE = "extractor-args=youtube:player_client=visionos"   # el mismo que el avance (avance.CLIENTE)


def es_stream(ruta: str) -> bool:
    """1.4: una canción de la radio, que suena de YouTube sin estar en tu biblioteca."""
    return ruta.startswith(("http://", "https://"))


# --- el aleatorio de 3 estados: apagado → aleatorio → inteligente (con recomendadas) → apagado ---------------

MODOS_ALEATORIO = ("no", "si", "inteligente")
TUYAS_POR_RECOMENDADA = 3             # cada cuántas canciones tuyas se mete una recomendada
PEDIR_CON_RESTANTES = 2               # se piden más cuando quedan por sonar este número o menos
ESPERA_FALLO_RECOMENDADAS = 60.0      # segundos de espera antes de volver a pedir tras un fallo (sin internet)


def modo_desde_str(t: str) -> str | None:
    """«no», «si» (o «sí») o «inteligente»; None si no es ninguno."""
    t = "si" if t == "sí" else t
    return t if t in MODOS_ALEATORIO else None


def modo_desde_valor(v) -> str:
    """El estado guardado: un booleano viejo (`True` = aleatorio) o el texto nuevo."""
    if v is True:
        return "si"
    if isinstance(v, str):
        return modo_desde_str(v) or "no"
    return "no"


def modo_siguiente(modo: str) -> str:
    return MODOS_ALEATORIO[(MODOS_ALEATORIO.index(modo) + 1) % 3]


def es_recomendada(c: dict) -> bool:
    """Si la canción es una recomendada del aleatorio inteligente (suena por URL, sin bajarla)."""
    return c.get("recomendada") is True


def recomendada_de(c: dict) -> dict:
    """Una canción de `descargas.recomendar`/`radio` ({id, url, titulo, artistas, album, duracion, portada}) como la ve
    la cola: suena por su URL, marcada `recomendada`."""
    t = lambda k: c.get(k) if isinstance(c.get(k), str) else ""
    d = c.get("duracion")
    return {"ruta": t("url"), "id": t("id"), "titulo": t("titulo"), "artista": t("artistas"), "album": t("album"),
            "duracion": float(d) if isinstance(d, (int, float)) and not isinstance(d, bool) else 0.0,
            "portada": t("portada"), "radio": True, "recomendada": True}


def recomendadas_de_youtube(semillas: list[dict], tienes: list[dict], n: int = 10,
                            pedir: Callable[[str, dict], dict] = descargas._pedir_json) -> list[dict]:
    """Pide a YouTube Music las recomendadas para estas semillas (`semillas_recomendadas`), sin lo que ya tienes
    (`tienes`: {id?, titulo, artista} de tu biblioteca). Da las canciones ya listas para `poner_recomendadas`. Hay
    que llamarla en un hilo (usa internet); lanza `OSError` sin conexión."""
    ss = [{"id": c.get("id") or biblioteca.id_de(c.get("ruta") or ""), "titulo": c.get("titulo") or "",
           "artista": c.get("artista") or ""} for c in semillas]
    return [recomendada_de(c) for c in descargas.recomendar(ss, tienes, n, pedir)]


class Reproductor(QObject):
    cambioCancion = Signal()
    cambioEstado = Signal()
    cambioPosicion = Signal()
    cambioCola = Signal()
    quiereSonar = Signal()      # le diste play (o tocar, siguiente…): el avance de una canción se calla (2.1.1)
    cambioDormir = Signal()
    cambioPractica = Signal()               # 1.5: «Practicar una canción»: la velocidad y el tramo de A a B
    error = Signal(str)
    seAcaba = Signal()                      # 1.4: suena la última de la cola (o ya terminó): pide radio
    escuchada = Signal("QVariantMap", float)   # 1.4: (canción, segundos que de verdad sonó)

    def __init__(self, parent: QObject | None = None):
        super().__init__(parent)
        self._cola: list[dict] = []
        self._orden: list[int] = []     # el orden en que se tocan (cambia con aleatorio)
        self._i = -1                    # posición en _orden
        self._posicion = 0.0
        self._posicion_avisada = 0.0
        self._duracion = 0.0
        self._pausado = True
        self._volumen = 80
        self._modo = "no"               # el aleatorio: «no», «si» o «inteligente»
        self._pidiendo = False          # hay una petición de recomendadas en vuelo
        self._rec_espera = 0.0          # no volver a pedir antes de este momento (`reloj`)
        self.reloj: Callable[[], float] = time.monotonic   # las pruebas ponen uno de mentira
        self._repetir = "no"            # «no», «todo» o «una»
        self._origen = ""               # 2.4: de dónde suena («Tu biblioteca» o el nombre de la playlist)
        self._despues = 0               # 2.4: cuántas «tocar después» van detrás de la actual
        self._fundido = 0.0             # 2.4: segundos de crossfade (0 = sin)
        self._eq = ""                   # 2.5: el ecualizador dentro de mpv (Windows), como `af`
        self._velocidad = 1.0           # 1.5: para practicar, más lenta sin cambiar el tono
        self._ab = [-1.0, -1.0]         # 1.5: el tramo que se repite (-1 = sin marcar)
        self._cola_fundido: list[QProcess] = []
        self._final = False             # 1.4: la cola se acabó y quedó parada en la última
        self._sonando: dict = {}        # 1.4: la canción a la que se le cuentan los segundos
        self._escuchado = 0.0
        self._sin_cliente = False       # 1.4: la de YouTube ya falló con el cliente visionos
        self._cargada = 0.0             # cuándo se cargó la canción (time.monotonic)
        self._dormir_hasta = 0.0        # 2.4: temporizador (time.monotonic); 0 = apagado
        self._dormir_al_final = False
        self._apagando = False
        self._reloj_dormir = QTimer(self, interval=500)
        self._reloj_dormir.timeout.connect(self._revisar_dormir)
        self._pendientes: list[bytes] = []
        self._buffer = b""
        carpeta = os.environ.get("XDG_RUNTIME_DIR") or tempfile.gettempdir()
        self._ipc, self._socket_ruta = plataforma.canal_mpv(f"vortex-player-mpv-{os.getpid()}", carpeta)
        if len(self._socket_ruta.encode()) > 100:   # los sockets de Unix no aceptan rutas de más de 108 bytes
            self._ipc, self._socket_ruta = plataforma.canal_mpv(
                f"vortex-player-mpv-{plataforma.usuario()}-{os.getpid()}", tempfile.gettempdir())
        self._mpv = QProcess(self)
        self._mpv.setProcessChannelMode(QProcess.ProcessChannelMode.MergedChannels)
        self._mpv.finished.connect(self._mpv_termino)
        self._socket = QLocalSocket(self)
        self._socket.connected.connect(self._conectado)
        self._socket.readyRead.connect(self._leer)
        self._reintento = QTimer(self, singleShot=True, interval=150)
        self._reintento.timeout.connect(self._conectar)
        self._intentos = 0
        self._arrancar()

    # --- mpv ------------------------------------------------------------------------------------

    def _arrancar(self) -> None:
        mpv = os.environ.get("VORTEX_PLAYER_MPV", "mpv")
        ao = plataforma.salida_audio()
        # 4.0: si el Player muere de golpe, su mpv también (setpriv --pdeathsig, de util-linux); si no,
        # quedaba huérfano esperando (~20 MB cada uno). En Windows no hay setpriv: se arranca igual que antes.
        antes = []
        setpriv = shutil.which("setpriv") if sys.platform.startswith("linux") else None
        if setpriv:
            antes, mpv = ["--pdeathsig", "TERM", mpv], setpriv
        self._mpv.start(mpv, antes + ["--idle=yes", "--no-video", "--no-terminal", "--no-config", "--audio-display=no",
                              f"--ao={ao}", "--volume-max=100", f"--volume={self._volumen}",
                              "--replaygain=no", "--audio-pitch-correction=no", "--gapless-audio=weak",
                              "--audio-client-name=Vortex Player", "--pause=yes",
                              "--ytdl-format=bestaudio",   # 1.4: la radio suena de YouTube sin bajarla
                              f"--input-ipc-server={self._ipc}"])
        self._intentos = 0
        self._reintento.start()

    def _conectar(self) -> None:
        if self._socket.state() != QLocalSocket.LocalSocketState.UnconnectedState:
            return
        self._intentos += 1
        if not plataforma.WINDOWS and not Path(self._socket_ruta).exists():   # la tubería de Windows no es archivo
            if self._intentos < 60:
                self._reintento.start()
            else:
                self.error.emit("No pude arrancar mpv (¿está instalado?)")
            return
        self._socket.connectToServer(self._socket_ruta)
        if not self._socket.waitForConnected(500) and self._intentos < 60:
            self._reintento.start()

    def _conectado(self) -> None:
        for pid, nombre in OBSERVAR.items():
            self._enviar({"command": ["observe_property", pid, nombre]})
        if self._filtros():
            self._enviar({"command": ["set_property", "af", self._filtros()]})
        for linea in self._pendientes:
            self._socket.write(linea)
        self._pendientes.clear()

    def _mpv_termino(self) -> None:
        # mpv se cerró solo (se cayó): se vuelve a levantar sin perder la cola
        self._socket.abort()
        if not getattr(self, "_cerrando", False):
            self._pausado = True
            self.cambioEstado.emit()
            QTimer.singleShot(500, self._arrancar)

    def cerrar(self) -> None:
        self._cerrando = True
        self._cerrar_escucha()
        self._parar_fundido()
        self._enviar({"command": ["quit"]})
        self._socket.flush()
        if not self._mpv.waitForFinished(1500):
            self._mpv.kill()
        if not plataforma.WINDOWS:
            try:
                os.unlink(self._socket_ruta)
            except OSError:
                pass

    def _enviar(self, msg: dict) -> None:
        linea = (json.dumps(msg) + "\n").encode()
        if self._socket.state() == QLocalSocket.LocalSocketState.ConnectedState:
            self._socket.write(linea)
        else:
            self._pendientes.append(linea)

    def _leer(self) -> None:
        self._buffer += bytes(self._socket.readAll())
        *lineas, self._buffer = self._buffer.split(b"\n")
        for linea in lineas:
            try:
                ev = json.loads(linea)
            except ValueError:
                continue
            if ev.get("event") == "property-change":
                self._propiedad(ev.get("name"), ev.get("data"))
            elif ev.get("event") == "end-file":
                if ev.get("reason") == "eof":
                    self._termino_cancion()
                elif ev.get("reason") == "error":
                    c = self.cancion
                    if es_stream(c.get("ruta", "")) and not self._sin_cliente:   # como el avance: otra vez sin cliente
                        self._sin_cliente = True
                        self._cargar()
                        continue
                    self.error.emit("No se pudo tocar: " + (c.get("titulo") or Path(c.get("ruta", "")).name))
                    QTimer.singleShot(300, self._termino_cancion)

    def _propiedad(self, nombre: str, valor) -> None:
        if nombre == "time-pos":
            nueva = float(valor or 0)
            if not self._pausado and 0 < nueva - self._posicion < 3:   # lo que sí sonó (no los saltos)
                self._escuchado += nueva - self._posicion
            self._posicion = nueva
            if abs(nueva - self._posicion_avisada) >= AVISO_POSICION:
                self._posicion_avisada = nueva
                self.cambioPosicion.emit()
            self._revisar_fundido()
        elif nombre == "duration":
            self._duracion = float(valor or 0)
            self.cambioPosicion.emit()
        elif nombre == "pause":
            self._pausado = bool(valor)
            if self._pausado:
                self._parar_fundido()
            self.cambioEstado.emit()

    def _termino_cancion(self) -> None:
        if self._dormir_al_final:   # 2.4: «al terminar la canción»: queda la siguiente, en pausa
            self._dormir_al_final = False
            self._reloj_dormir.stop()
            self.cambioDormir.emit()
            if self._i + 1 < len(self._orden):
                self._i += 1
                self._despues = max(0, self._despues - 1)
            self._cargar(pausado=True)
            return
        if self._repetir == "una":
            self._cargar()
        elif self._i + 1 < len(self._orden):
            self._i += 1
            self._despues = max(0, self._despues - 1)
            self._cargar()
        elif self._repetir == "todo" and self._orden:
            self._quitar_recomendadas()
            if self._modo != "no":
                random.shuffle(self._orden)
            self._i = 0
            self._cargar()
        else:
            self._pausado = True
            self._posicion = 0.0
            self._final = True
            self._cerrar_escucha()
            self.cambioEstado.emit()
            self.seAcaba.emit()

    def _cerrar_escucha(self) -> None:
        """1.4: cuenta como escuchada si sonó 30 s (o la mitad, si es más corta)."""
        c, s = self._sonando, self._escuchado
        self._sonando, self._escuchado = {}, 0.0
        dur = float(c.get("duracion") or 0) or self._duracion
        if c and s >= min(30.0, dur * 0.5 if dur > 0 else 30.0):
            self.escuchada.emit(dict(c), round(s, 1))

    def _cargar(self, pausado: bool = False, desde: float = 0.0, entra: float = 0.0) -> None:
        """`entra`: segundos en que sube desde el silencio (la que entra con crossfade)."""
        c = self._cancion()
        if not c:
            return
        if c.get("ruta") != self._sonando.get("ruta"):
            self._sin_cliente = False
        self._cerrar_escucha()
        if any(x >= 0 for x in self._ab):   # el tramo de A a B es de la canción que se practicaba
            self.quitarAB()
        self._sonando = c
        self._final = False
        self._posicion = desde
        self._duracion = float(c.get("duracion") or 0)
        self._cargada = time.monotonic()
        opciones = {}   # mpv 0.38+: loadfile <url> <flags> <índice> <opciones> (solo para este archivo)
        if desde > 0:
            opciones["start"] = f"{desde:.2f}"
        if entra > 0:
            opciones["af"] = ",".join(x for x in (self._filtros(), f"lavfi=[afade=t=in:d={entra:.1f}]") if x)
        if es_stream(c["ruta"]) and not self._sin_cliente:
            opciones["ytdl-raw-options"] = CLIENTE
        if opciones:
            self._enviar({"command": ["loadfile", c["ruta"], "replace", -1, opciones]})
        else:
            self._enviar({"command": ["loadfile", c["ruta"], "replace"]})
        self._enviar({"command": ["set_property", "pause", pausado]})
        self._pausado = pausado
        if not pausado:
            self.quiereSonar.emit()
        self.cambioCancion.emit()
        self.cambioCola.emit()   # la cola «A continuación» empieza en otro lado
        self.cambioEstado.emit()
        self.cambioPosicion.emit()
        if self._repetir == "no" and self._i + 1 >= len(self._orden):
            self.seAcaba.emit()

    # --- para la interfaz y MPRIS ----------------------------------------------------------------

    def tocar_desde(self, canciones: list, inicio: int, segundo: float) -> None:
        """1.5: como `tocar`, pero desde ese segundo (para seguir lo que sonaba en el otro aparato)."""
        self._desde = max(0.0, float(segundo))
        self.tocar(canciones, inicio)

    @Slot("QVariantList", int)
    def tocar(self, canciones: list, inicio: int = 0) -> None:
        """Toca la lista desde la canción `inicio` (con aleatorio, esa primero y luego las demás revueltas)."""
        self._cola = [dict(c) for c in canciones if c and c.get("ruta")]
        if not self._cola:
            return
        inicio = max(0, min(inicio, len(self._cola) - 1))
        self._despues = 0
        self._orden = list(range(len(self._cola)))
        self._pidiendo = False
        if self._modo != "no":
            resto = [i for i in self._orden if i != inicio]
            random.shuffle(resto)
            self._orden = [inicio] + resto
            self._i = 0
        else:
            self._i = inicio
        self.cambioCola.emit()
        desde, self._desde = getattr(self, "_desde", 0.0), 0.0
        self._cargar(desde=desde)

    # --- 2.4: seguir donde te quedaste ----------------------------------------------------------------

    def sesion(self) -> dict:
        """Lo que hace falta para volver a abrir la app y seguir aquí."""
        return {"rutas": [c["ruta"] for c in self._cola], "orden": list(self._orden), "i": self._i,
                "posicion": round(self._posicion, 2), "aleatorio": self._modo != "no",
                "aleatorio_modo": self._modo, "repetir": self._repetir, "origen": self._origen}

    def restaurar(self, cola: list[dict], s: dict) -> bool:
        """Pone la cola guardada en pausa, en la canción y el segundo donde ibas. `cola`: las canciones de
        s["rutas"] que siguen en tu biblioteca (en el mismo orden; las que ya no están se brincan)."""
        if not cola:
            return False
        rutas = [c["ruta"] for c in cola]
        guardadas = s.get("rutas") or []
        orden_viejo = s.get("orden") or list(range(len(guardadas)))
        i = int(s.get("i", 0))
        actual = guardadas[orden_viejo[i]] if 0 <= i < len(orden_viejo) and orden_viejo[i] < len(guardadas) else None
        # el orden guardado (con aleatorio) traducido a la cola nueva
        orden = [rutas.index(guardadas[k]) for k in orden_viejo if k < len(guardadas) and guardadas[k] in rutas]
        if sorted(orden) != list(range(len(cola))):
            orden = list(range(len(cola)))
        self._cola, self._orden = [dict(c) for c in cola], orden
        self._i = next((k for k, j in enumerate(orden) if cola[j]["ruta"] == actual), 0)
        # `aleatorio_modo` (texto) manda; sin él, el booleano de antes
        self._modo = modo_desde_valor(s["aleatorio_modo"] if "aleatorio_modo" in s else s.get("aleatorio"))
        self._pidiendo = False
        self._repetir = s.get("repetir") if s.get("repetir") in ("no", "todo", "una") else "no"
        self._origen = str(s.get("origen") or "")
        self.cambioCola.emit()
        self._cargar(pausado=True, desde=float(s.get("posicion") or 0) if self.cancion.get("ruta") == actual else 0.0)
        return True

    @Slot(str)
    def ponerOrigen(self, origen: str) -> None:
        self._origen = origen
        self.cambioCola.emit()

    @Slot()
    def alternar(self) -> None:
        if not self.cancion:
            return
        if self._pausado:
            self.quiereSonar.emit()
        self._enviar({"command": ["cycle", "pause"]})

    @Slot()
    def pausar(self) -> None:
        self._enviar({"command": ["set_property", "pause", True]})

    @Slot()
    def seguir(self) -> None:
        if self.cancion:
            self.quiereSonar.emit()
            self._enviar({"command": ["set_property", "pause", False]})

    @Slot()
    def siguiente(self) -> None:
        if self._i + 1 < len(self._orden):
            self._i += 1
            self._despues = max(0, self._despues - 1)
            self._cargar()
        elif self._repetir != "no" and self._orden:
            self._i = 0
            self._cargar()

    @Slot()
    def anterior(self) -> None:
        # Como en todos lados: pasados 3 s vuelve al inicio de la misma
        if self._posicion > 3 or self._i <= 0:
            self.buscar(0)
        else:
            self._i -= 1
            self._despues = 0
            self._cargar()

    @Slot(float)
    def buscar(self, segundos: float) -> None:
        self._enviar({"command": ["seek", max(0.0, segundos), "absolute"]})
        self._posicion = max(0.0, segundos)
        self.cambioPosicion.emit()

    @Slot(int)
    def ponerVolumen(self, v: int) -> None:
        self._volumen = max(0, min(100, int(v)))
        self._enviar({"command": ["set_property", "volume", self._volumen]})
        self.cambioEstado.emit()

    @Slot()
    def alternarAleatorio(self) -> None:
        """El interruptor de siempre: apagado ↔ aleatorio (desde inteligente, apaga)."""
        self.poner_modo_aleatorio("si" if self._modo == "no" else "no")

    @Slot()
    def ciclarAleatorio(self) -> None:
        """El botón de 3 estados: apagado → aleatorio → inteligente → apagado."""
        self.poner_modo_aleatorio(modo_siguiente(self._modo))

    @Slot(str)
    def ponerModoAleatorio(self, modo: str) -> None:
        if (m := modo_desde_str(modo)):
            self.poner_modo_aleatorio(m)

    def alternar_aleatorio(self) -> None:
        self.alternarAleatorio()

    def ciclar_aleatorio(self) -> None:
        self.ciclarAleatorio()

    def poner_modo_aleatorio(self, nuevo: str) -> None:
        if nuevo == self._modo:
            return
        antes, self._modo = self._modo, nuevo
        if nuevo != "inteligente":
            self._quitar_recomendadas()
            self._pidiendo = False
        # de aleatorio a inteligente (y al revés) la cola ya está revuelta: no se vuelve a barajar
        if (antes != "no") != (nuevo != "no") and self._hay_cancion():
            actual = self._orden[self._i]
            if nuevo != "no":
                resto = [i for i in range(len(self._cola)) if i != actual]
                random.shuffle(resto)
                self._orden, self._i = [actual] + resto, 0
            else:
                self._orden, self._i = list(range(len(self._cola))), actual
        self.cambioEstado.emit()
        self.cambioCola.emit()

    def _hay_cancion(self) -> bool:
        return 0 <= self._i < len(self._orden)

    # --- el aleatorio inteligente: 1 recomendada (de YouTube Music, sin bajarla) por cada 3 tuyas ------------

    def recomendadas_pendientes(self) -> int:
        """Cuántas recomendadas faltan por sonar (las que vienen en la cola)."""
        desde = min(max(self._i + 1, 0), len(self._orden))
        return sum(1 for k in self._orden[desde:] if es_recomendada(self._cola[k]))

    def pedir_recomendadas(self) -> bool:
        """Si toca pedir recomendadas: inteligente, quedan 2 o menos por sonar, no hay una petición en vuelo ni se
        acaba de fallar. Si responde `True` queda marcada la petición en vuelo: hay que cerrarla con
        `poner_recomendadas` o `fallo_recomendadas`."""
        if (self._modo != "inteligente" or self._pidiendo or not self._hay_cancion()
                or self.recomendadas_pendientes() > PEDIR_CON_RESTANTES or self.reloj() < self._rec_espera):
            return False
        self._pidiendo = True
        return True

    def semillas_recomendadas(self, n: int = 3) -> list[dict]:
        """Las canciones tuyas que sirven de semilla (la que suena y las que vienen; sin las recomendadas): hasta `n`."""
        desde = max(self._i, 0)
        return [dict(self._cola[k]) for k in self._orden[desde:]
                if not es_recomendada(self._cola[k]) and not self._cola[k].get("radio")][:n]

    def fallo_recomendadas(self) -> None:
        """Sin internet (o sin respuesta): sigue como aleatorio normal y no insiste por un rato."""
        self._pidiendo = False
        self._rec_espera = self.reloj() + ESPERA_FALLO_RECOMENDADAS

    def poner_recomendadas(self, nuevas: list[dict]) -> None:
        """Llegaron recomendadas (ya con `recomendada_de`): se meten 1 por cada 3 tuyas de lo que falta por sonar.
        Fuera del modo inteligente no hacen nada."""
        self._pidiendo = False
        if self._modo != "inteligente" or not self._hay_cancion():
            return
        ya = {c["ruta"] for c in self._cola}
        nuevas = [{**c, "recomendada": True} for c in nuevas if c.get("ruta") and c["ruta"] not in ya]
        if not nuevas:
            self._rec_espera = self.reloj() + ESPERA_FALLO_RECOMENDADAS
            return
        # lo que falta por sonar, sin tocar las de «tocar después»
        desde = min(self._i + 1 + self._despues, len(self._orden))
        resto, self._orden = self._orden[desde:], self._orden[:desde]
        tuyas = [k for k in resto if not es_recomendada(self._cola[k])]
        recs = [k for k in resto if es_recomendada(self._cola[k])]
        for c in nuevas:
            self._cola.append(dict(c))
            recs.append(len(self._cola) - 1)
        seguido, t, r = 0, 0, 0
        while t < len(tuyas) or r < len(recs):
            if seguido >= TUYAS_POR_RECOMENDADA or t >= len(tuyas):
                if r < len(recs):
                    self._orden.append(recs[r])
                    r += 1
                seguido = 0
            else:
                self._orden.append(tuyas[t])
                t += 1
                seguido += 1
        self.cambioCola.emit()

    def _quitar_recomendadas(self) -> None:
        """Saca de la cola las recomendadas que todavía no suenan (y las ya tocadas, salvo la actual)."""
        if not any(es_recomendada(c) for c in self._cola):
            return
        actual = self._orden[self._i] if self._hay_cancion() else None
        nuevo_id: dict[int, int] = {}
        nueva = []
        for k, c in enumerate(self._cola):
            if not es_recomendada(c) or k == actual:
                nuevo_id[k] = len(nueva)
                nueva.append(c)
        antes_i, nuevo_i, orden = self._i, -1, []
        for pos, k in enumerate(self._orden):
            if k in nuevo_id:
                if pos == antes_i:
                    nuevo_i = len(orden)
                orden.append(nuevo_id[k])
        self._cola, self._orden = nueva, orden
        if actual is not None:
            self._i = nuevo_i
        self._despues = min(self._despues, len(self._orden))
        self.cambioCola.emit()

    @Slot()
    def alternarRepetir(self) -> None:
        self._repetir = {"no": "todo", "todo": "una", "una": "no"}[self._repetir]
        self.cambioEstado.emit()

    @Slot(str)
    def quitarDeCola(self, ruta: str) -> None:
        """Si se borra una canción que está en la cola (no la que suena)."""
        actual = self.cancion.get("ruta")
        if ruta == actual:
            return
        self._cola = [c for c in self._cola if c["ruta"] != ruta]
        self._orden = list(range(len(self._cola)))
        self._i = next((i for i, c in enumerate(self._cola) if c["ruta"] == actual), -1)
        self.cambioCola.emit()

    # --- 2.4: la cola «A continuación» --------------------------------------------------------------

    @Slot("QVariantMap")
    def tocarDespues(self, c: dict) -> None:
        """Suena justo después de la actual (y de las que ya pusiste con «tocar después»)."""
        if not c or not c.get("ruta"):
            return
        if not self._orden:
            self.tocar([c], 0)
            return
        self._cola.append(dict(c))
        self._orden.insert(self._i + 1 + self._despues, len(self._cola) - 1)
        self._despues += 1
        self.cambioCola.emit()

    @Slot("QVariantMap")
    def agregarACola(self, c: dict) -> None:
        """Al final de la cola."""
        if not c or not c.get("ruta"):
            return
        if not self._orden:
            self.tocar([c], 0)
            return
        self._cola.append(dict(c))
        self._orden.append(len(self._cola) - 1)
        self.cambioCola.emit()

    @Slot("QVariantList")
    def agregarRadio(self, canciones: list) -> None:
        """1.4: la radio sin fin: al final de la cola; si ya se había acabado, sigue sonando con la primera."""
        nuevas = [dict(c) for c in canciones if c and c.get("ruta")]
        if not nuevas or not self._orden:
            return
        for c in nuevas:
            self._cola.append(c)
            self._orden.append(len(self._cola) - 1)
        self.cambioCola.emit()
        if self._final:
            self._i += 1
            self._cargar()

    @Slot(int)
    def saltarA(self, k: int) -> None:
        """Toca la canción k de la cola (k: su lugar en `cola`)."""
        if 0 <= k < len(self._orden):
            self._i, self._despues = k, 0
            self._cargar()

    @Slot(int)
    def quitarDeColaEn(self, k: int) -> None:
        """Quita de la cola la k (una que viene, no la que suena)."""
        if self._i < k < len(self._orden):
            if k <= self._i + self._despues:
                self._despues -= 1
            del self._orden[k]
            self.cambioCola.emit()

    # --- 2.4: temporizador para dormir ------------------------------------------------------------

    @Slot(int)
    def dormir(self, minutos: int) -> None:
        """Pausa en `minutos` (bajando el volumen los últimos 10 s); -1: al terminar la canción; 0: apagado."""
        if self._apagando:
            self._enviar({"command": ["set_property", "volume", self._volumen]})
        self._apagando = False
        self._dormir_al_final = minutos < 0
        self._dormir_hasta = time.monotonic() + minutos * 60 if minutos > 0 else 0.0
        if minutos:
            self._reloj_dormir.start()
        else:
            self._reloj_dormir.stop()
        self.cambioDormir.emit()

    def _revisar_dormir(self) -> None:
        if not self._dormir_hasta:
            return
        falta = self._dormir_hasta - time.monotonic()
        if falta <= 0:
            self._dormir_hasta = 0.0
            self._reloj_dormir.stop()
            self.pausar()
            self._enviar({"command": ["set_property", "volume", self._volumen]})
            self._apagando = False
        elif falta <= 10 and not self._pausado:
            self._apagando = True
            self._enviar({"command": ["set_property", "volume", round(self._volumen * falta / 10)]})
        self.cambioDormir.emit()

    def _dormir_texto(self) -> str:
        if self._dormir_al_final:
            return "Al terminar la canción"
        if self._dormir_hasta:
            falta = max(0, self._dormir_hasta - time.monotonic())
            return f"{int(falta // 60)}:{int(falta % 60):02d}"
        return ""

    # --- 2.4: crossfade ---------------------------------------------------------------------------

    @Slot(float)
    def ponerEq(self, filtro: str) -> None:
        """2.5: el ecualizador dentro de mpv (`af`; «» = sin filtros)."""
        if filtro == self._eq:
            return
        self._eq = filtro
        self._enviar({"command": ["set_property", "af", self._filtros()]})

    # --- 1.5: practicar una canción -----------------------------------------------------------------

    def _filtros(self) -> str:
        """El ecualizador y, si va más lenta o más rápida, scaletempo2 (el tono no cambia)."""
        return ",".join(x for x in (self._eq, "scaletempo2" if self._velocidad != 1 else "") if x)

    @Slot(float)
    def ponerVelocidad(self, v: float) -> None:
        v = round(max(0.25, min(2.0, float(v))), 2)
        if v == self._velocidad:
            return
        self._velocidad = v
        self._enviar({"command": ["set_property", "af", self._filtros()]})
        self._enviar({"command": ["set_property", "speed", v]})
        self.cambioPractica.emit()

    @Slot()
    def marcarAB(self) -> None:
        """La 1.ª vez marca A, la 2.ª B (y se repite de A a B), la 3.ª lo quita."""
        a, b = self._ab
        if a < 0:
            self._ab = [round(self._posicion, 2), -1.0]
            self._enviar({"command": ["set_property", "ab-loop-a", self._ab[0]]})
        elif b < 0 and self._posicion > a + 0.5:
            self._ab = [a, round(self._posicion, 2)]
            self._enviar({"command": ["set_property", "ab-loop-b", self._ab[1]]})
            self.buscar(a)
        else:
            self.quitarAB()
            return
        self.cambioPractica.emit()

    @Slot()
    def quitarAB(self) -> None:
        self._ab = [-1.0, -1.0]
        self._enviar({"command": ["set_property", "ab-loop-a", "no"]})
        self._enviar({"command": ["set_property", "ab-loop-b", "no"]})
        self.cambioPractica.emit()

    def ponerFundido(self, segundos: float) -> None:
        self._fundido = max(0.0, min(12.0, float(segundos)))
        self.cambioEstado.emit()

    def _siguiente_indice(self) -> int:
        if self._i + 1 < len(self._orden):
            return self._i + 1
        return 0 if self._repetir == "todo" and len(self._orden) > 1 else -1

    def _revisar_fundido(self) -> None:
        """A `_fundido` segundos del final: la que se va sigue en otro mpv apagándose y la siguiente entra."""
        n = self._fundido
        if (n <= 0 or self._pausado or self._repetir == "una" or self._velocidad != 1 or self._ab[1] >= 0 or self._dormir_al_final or self._duracion < n * 3
                or time.monotonic() - self._cargada < 2 or self._duracion - self._posicion > n):
            return
        k = self._siguiente_indice()
        c = self.cancion
        if k < 0 or not c:
            return
        if es_stream(c["ruta"]) or es_stream(self._cola[self._orden[k]]["ruta"]):
            return   # 1.4: la de YouTube tarda en abrir: se pasa sin crossfade
        desde, resto = self._posicion, max(0.5, self._duracion - self._posicion)
        mpv = os.environ.get("VORTEX_PLAYER_MPV", "mpv")
        ao = plataforma.salida_audio()
        cola = QProcess(self)
        cola.finished.connect(lambda *_: cola in self._cola_fundido and self._cola_fundido.remove(cola))
        cola.start(mpv, ["--no-video", "--no-terminal", "--no-config", "--audio-display=no", f"--ao={ao}",
                         f"--volume={self._volumen}", "--volume-max=100", "--replaygain=no",
                         "--audio-client-name=Vortex Player", f"--start={desde:.2f}",
                         "--af=" + ",".join(x for x in (self._eq, f"lavfi=[afade=t=out:st={desde:.2f}:d={resto:.2f}]") if x),
                         c["ruta"]])
        self._cola_fundido.append(cola)
        if k == 0 and self._modo != "no":
            random.shuffle(self._orden)
        self._i = k
        self._despues = max(0, self._despues - 1)
        self._cargar(entra=min(n, resto))

    def _parar_fundido(self) -> None:
        for p in list(self._cola_fundido):
            p.kill()
        self._cola_fundido.clear()

    def _cancion(self) -> dict:
        if 0 <= self._i < len(self._orden):
            return self._cola[self._orden[self._i]]
        return {}

    cancion = Property("QVariantMap", _cancion, notify=cambioCancion)
    posicion = Property(float, lambda s: s._posicion, notify=cambioPosicion)
    duracion = Property(float, lambda s: s._duracion, notify=cambioPosicion)
    pausado = Property(bool, lambda s: s._pausado, notify=cambioEstado)
    volumen = Property(int, lambda s: s._volumen, notify=cambioEstado)
    aleatorio = Property(bool, lambda s: s._modo != "no", notify=cambioEstado)   # baraja (aleatorio e inteligente)
    modoAleatorio = Property(str, lambda s: s._modo, notify=cambioEstado)         # «no», «si» o «inteligente»
    aleatorioModo = Property(str, lambda s: s._modo, notify=cambioEstado)         # el nombre que usa la interfaz (QML)
    repetir = Property(str, lambda s: s._repetir, notify=cambioEstado)
    hayAnterior = Property(bool, lambda s: bool(s._orden), notify=cambioCola)
    haySiguiente = Property(bool, lambda s: s._i + 1 < len(s._orden) or (s._repetir != "no" and bool(s._orden)),
                            notify=cambioCola)
    cola = Property("QVariantList", lambda s: [s._cola[i] for i in s._orden], notify=cambioCola)
    colaSiguientes = Property("QVariantList", lambda s: [s._cola[i] for i in s._orden[s._i + 1:s._i + 301]], notify=cambioCola)
    colaRestantes = Property(int, lambda s: max(0, len(s._orden) - s._i - 1), notify=cambioCola)
    dormirTexto = Property(str, _dormir_texto, notify=cambioDormir)
    dormirActivo = Property(bool, lambda s: bool(s._dormir_hasta or s._dormir_al_final), notify=cambioDormir)
    fundido = Property(float, lambda s: s._fundido, notify=cambioEstado)
    velocidad = Property(float, lambda s: s._velocidad, notify=cambioPractica)
    abA = Property(float, lambda s: s._ab[0], notify=cambioPractica)
    abB = Property(float, lambda s: s._ab[1], notify=cambioPractica)
    indice = Property(int, lambda s: s._i, notify=cambioCola)
    origen = Property(str, lambda s: s._origen, notify=cambioCola)

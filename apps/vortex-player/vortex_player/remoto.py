"""Control remoto PC ↔ cel («Conectar»), todo por la red local y solo con la biblioteca estándar (`socket`,
`threading`): lo mismo que `remoto.rs` de la versión de Rust, y funciona también en Windows.

- **UDP 47821**: el cel manda por broadcast `VORTEX-PLAYER?` y la PC le contesta (a quien preguntó, por unicast)
  una línea JSON `{"t":"aqui","nombre","puerto","id","v":1}`.
- **TCP 47820**: una línea JSON por mensaje (UTF-8, `\\n`). Primera vez: `enlazar` → la PC saca un código de
  4 dígitos (2 min, 5 intentos) → `codigo` → `ok` con un `token`. Las siguientes: `hola` con el token.
  Sin `ok` no se acepta nada más. Hasta 4 conexiones. `ping`/`pong`; 40 s de silencio = desconectado.

El servidor corre en sus propios hilos y habla con la interfaz por una cola (`queue.Queue`): entrega `Orden`es
(la interfaz las saca con `get_nowait()` desde un temporizador, en su hilo) y recibe el estado (u otro JSON) para
mandárselo a todos los conectados. Se prende y se apaga en vivo (`prender` / `apagar`); los puertos se cambian en
`Config` (las pruebas usan el 0 y 127.0.0.1).

Los aparatos enlazados van en `<carpeta de config>/remoto.json` (0600 donde existe; en Windows, la carpeta de
configuración ya es del usuario) y el interruptor «Dejar que mi cel controle la música» en `ajustes.json`
(clave `remoto_activo`, prendido de fábrica): los mismos archivos que la versión de Rust.
"""
from __future__ import annotations

import json
import os
import queue
import secrets
import socket
import threading
import time
import uuid
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable

from . import biblioteca, rutas

PUERTO_TCP = 47820
PUERTO_UDP = 47821
PREGUNTA = "VORTEX-PLAYER?"        # lo que pregunta el cel por broadcast
VERSION_PROTOCOLO = 1               # `v` en la respuesta UDP
MAX_LINEA = 4 * 1024 * 1024         # una línea más larga corta la conexión
AJUSTE_INTERRUPTOR = "remoto_activo"
ARCHIVO_APARATOS = "remoto.json"


def nombre_del_equipo() -> str:
    """El nombre del equipo (`/etc/hostname`, `HOSTNAME`, `COMPUTERNAME`; «PC» si no hay)."""
    try:
        t = Path("/etc/hostname").read_text().strip()
        if t:
            return t
    except OSError:
        pass
    for v in ("HOSTNAME", "COMPUTERNAME"):
        if os.environ.get(v):
            return os.environ[v]
    try:
        return socket.gethostname() or "PC"
    except OSError:
        return "PC"


@dataclass
class Config:
    """Todo lo que se puede cambiar (en las pruebas: puertos 0, 127.0.0.1 y tiempos cortos)."""
    direccion: str = "0.0.0.0"          # de dónde se escucha (todas las interfaces)
    puerto_tcp: int = PUERTO_TCP
    puerto_udp: int = PUERTO_UDP
    carpeta: Path | None = None         # la carpeta de configuración del Player (None: la de siempre)
    nombre: str = field(default_factory=nombre_del_equipo)   # el nombre que ve el cel («PC de Mike»)
    vigencia_codigo: float = 120.0      # cuánto vale un código (segundos)
    intentos_codigo: int = 5
    silencio: float = 40.0              # sin recibir nada en este tiempo, se desconecta
    max_conexiones: int = 4

    def carpeta_real(self) -> Path:
        return Path(self.carpeta) if self.carpeta is not None else rutas.config()


# --- lo que entra y lo que sale ----------------------------------------------------------------------------

@dataclass(frozen=True)
class Comando:
    """Las órdenes simples del cel (`{"t":"cmd","c":…}`). `c`: alternar, tocar, pausa, siguiente, anterior,
    aleatorio (cicla los 3 estados), repetir (cicla no → todo → una), posicion (segundos), volumen (0–100) o
    saltar (el índice dentro de la `cola` del último estado enviado). `v`: el valor, si lleva."""
    c: str
    v: float | int | None = None

    @staticmethod
    def desde_json(m: dict) -> "Comando | None":
        """De `{"t":"cmd","c":"…","v":…}`; None si no se entiende."""
        c = m.get("c")
        v = m.get("v")
        v = float(v) if isinstance(v, (int, float)) and not isinstance(v, bool) else None
        if c in ("alternar", "tocar", "pausa", "siguiente", "anterior", "aleatorio", "repetir"):
            return Comando(c)
        if c == "posicion" and v is not None:
            return Comando(c, max(v, 0.0))
        if c == "volumen" and v is not None:
            return Comando(c, min(max(_redondear(v), 0), 100))
        if c == "saltar" and v is not None:
            return Comando(c, _redondear(v))
        return None


def _redondear(x: float) -> int:
    """El `round` de Rust (los .5 se van lejos del cero)."""
    return int(x + 0.5) if x >= 0 else -int(-x + 0.5)


@dataclass
class PedirEnlazar:
    """Un cel pide enlazarse: hay que mostrar `codigo` (vale `vence_en` segundos)."""
    conexion: int
    id: str
    nombre: str
    codigo: str
    vence_en: int


@dataclass
class EnlaceCancelado:
    """Se cerró la hoja del código: venció, falló 5 veces o el cel se fue."""
    conexion: int
    nombre: str
    motivo: str


@dataclass
class Enlazado:
    """Se enlazó (ya está guardado su token)."""
    conexion: int
    id: str
    nombre: str


@dataclass
class Conectado:
    """Un cel enlazado se conectó (tras `ok`): hay que mandarle el estado actual."""
    conexion: int
    id: str
    nombre: str


@dataclass
class Desconectado:
    conexion: int
    id: str
    nombre: str


@dataclass
class Cmd:
    conexion: int
    nombre: str
    comando: Comando


@dataclass
class Pasar:
    """«Escuchar en la PC»: la cola del cel (`{titulo, artista, videoId}`), el índice y el segundo."""
    conexion: int
    nombre: str
    cola: list
    indice: int
    posicion: float
    de: str


@dataclass
class Traer:
    """«Escuchar en este cel»: hay que contestar con `enviar_a` y `mensaje_traido`, y pausar la PC."""
    conexion: int
    nombre: str


Orden = PedirEnlazar | EnlaceCancelado | Enlazado | Conectado | Desconectado | Cmd | Pasar | Traer


def portada_de(video_id: str) -> str:
    """La portada de YouTube de un video (vacía si no hay `videoId`)."""
    return f"https://i.ytimg.com/vi/{video_id}/mqdefault.jpg" if video_id else ""


def _texto(c: dict, k: str) -> str:
    v = c.get(k)
    return v if isinstance(v, str) else ""


def video_id_de(c: dict) -> str:
    """El `videoId` de una canción de la cola: su `id` o el que lleva su ruta (`[id].ext`, `?v=id`)."""
    return _texto(c, "id") or biblioteca.id_de(_texto(c, "ruta"))


def _item_de(c: dict) -> dict:
    vid = video_id_de(c)
    return {"titulo": _texto(c, "titulo"), "artista": _texto(c, "artista"), "videoId": vid, "portada": portada_de(vid)}


def estado_desde_reproductor(r) -> dict:
    """El `estado` que la PC le manda al cel (ESPEC §8.3), con `"t":"estado"`. `r`: el `Reproductor`."""
    c = dict(r.cancion)
    vid = video_id_de(c)
    dur = c.get("duracion")
    return {
        "t": "estado", "titulo": _texto(c, "titulo"), "artista": _texto(c, "artista"), "album": _texto(c, "album"),
        "videoId": vid, "portada": portada_de(vid),
        "duracion": max(float(r.duracion), float(dur) if isinstance(dur, (int, float)) else 0.0),
        "posicion": float(r.posicion), "sonando": bool(c) and not r.pausado, "volumen": int(r.volumen),
        "aleatorio": r.modoAleatorio, "repetir": r.repetir,
        "cola": [_item_de(x) for x in list(r.colaSiguientes)[:20]], "de": r.origen,
    }


def mensaje_traido(r) -> dict:
    """La respuesta a `traer`: toda la cola, el índice y el segundo. Después hay que pausar la PC."""
    return {"t": "traido", "cola": [_item_de(x) for x in r.cola], "indice": max(int(r.indice), 0),
            "posicion": float(r.posicion), "de": r.origen}


def preparar_pasar(cola: list[dict], indice: int, rutas_por_id: dict[str, str]) -> tuple[list[dict], int]:
    """De la cola del cel (`pasar`) a canciones que la PC puede tocar: con su archivo si ya tiene ese `videoId`
    y, si no, por streaming de YouTube Music (como la radio). Las que no traen `videoId` se saltan. Da la cola y
    el índice ya corregido por lo que se saltó (-1 si no queda nada)."""
    salida: list[dict] = []
    nuevo = -1
    for k, c in enumerate(cola):
        if not isinstance(c, dict):
            continue
        vid = _texto(c, "videoId") or _texto(c, "id")
        if not vid:
            continue
        ruta = rutas_por_id.get(vid)
        radio = ruta is None
        if k >= indice and nuevo < 0:
            nuevo = len(salida)   # la primera que queda desde donde iba
        dur = c.get("duracion")
        salida.append({"ruta": ruta or f"https://music.youtube.com/watch?v={vid}", "id": vid,
                       "titulo": _texto(c, "titulo"), "artista": _texto(c, "artista"),
                       "duracion": float(dur) if isinstance(dur, (int, float)) and not isinstance(dur, bool) else 0.0,
                       "portada": _texto(c, "portada"), "radio": radio})
    return salida, nuevo


def aplicar_pasar(r, bib: biblioteca.Biblioteca, cola: list, indice: int, posicion: float, de: str) -> bool:
    """Pasa la cola del cel al reproductor (para `Pasar`): la toca desde `indice` y `posicion`. False si no
    había nada que tocar."""
    try:
        locales = bib.rutas_por_id()
    except Exception:   # noqa: BLE001 (la base de datos no debe tumbar el control remoto)
        locales = {}
    lista, i = preparar_pasar(cola, indice, locales)
    if not lista or i < 0:
        return False
    r.tocar_desde(lista, i, posicion)
    r.ponerOrigen(de)
    return True


def aplicar_comando(r, cmd: Comando) -> None:
    """Hace lo que pidió el cel con el reproductor."""
    c = cmd.c
    if c == "alternar":
        r.alternar()
    elif c == "tocar":
        r.seguir()
    elif c == "pausa":
        r.pausar()
    elif c == "siguiente":
        r.siguiente()
    elif c == "anterior":
        r.anterior()
    elif c == "aleatorio":
        r.ciclarAleatorio()
    elif c == "repetir":
        r.alternarRepetir()
    elif c == "posicion":
        r.buscar(float(cmd.v))
    elif c == "volumen":
        r.ponerVolumen(int(cmd.v))
    elif c == "saltar" and cmd.v is not None and cmd.v >= 0:
        r.saltarA(int(r.indice) + 1 + int(cmd.v))


# --- aparatos enlazados -----------------------------------------------------------------------------------

_candado_archivo = threading.Lock()


def _leer_archivo(carpeta: Path) -> dict:
    try:
        a = json.loads((carpeta / ARCHIVO_APARATOS).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {"id": "", "aparatos": []}
    if not isinstance(a, dict):
        return {"id": "", "aparatos": []}
    aparatos = [{"id": x["id"], "nombre": x["nombre"], "token": x["token"],
                 "desde": x["desde"] if isinstance(x.get("desde"), (int, float)) else 0.0}
                for x in a.get("aparatos") or []
                if isinstance(x, dict) and all(isinstance(x.get(k), str) for k in ("id", "nombre", "token"))]
    return {"id": a["id"] if isinstance(a.get("id"), str) else "", "aparatos": aparatos}


def _guardar_archivo(carpeta: Path, a: dict) -> None:
    """Escribe de golpe y en privado (0600 donde existe ese permiso)."""
    carpeta.mkdir(parents=True, exist_ok=True)
    f = carpeta / ARCHIVO_APARATOS
    tmp = carpeta / (ARCHIVO_APARATOS + ".tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as h:
        h.write(json.dumps(a, indent=2, ensure_ascii=False))
    os.replace(tmp, f)


def id_del_equipo(carpeta: Path | str) -> str:
    """El id de esta PC (un uuid que se crea la primera vez y se guarda)."""
    carpeta = Path(carpeta)
    with _candado_archivo:
        a = _leer_archivo(carpeta)
        if not a["id"]:
            a["id"] = str(uuid.uuid4())
            try:
                _guardar_archivo(carpeta, a)
            except OSError:
                pass
        return a["id"]


def aparatos_en(carpeta: Path | str) -> list[dict]:
    """Los celulares enlazados (para Ajustes → Conectar): [{id, nombre, token, desde}]."""
    return _leer_archivo(Path(carpeta))["aparatos"]


def _guardar_aparato(carpeta: Path, ap: dict) -> None:
    with _candado_archivo:
        a = _leer_archivo(carpeta)
        if not a["id"]:
            a["id"] = str(uuid.uuid4())
        a["aparatos"] = [x for x in a["aparatos"] if x["id"] != ap["id"]] + [ap]
        _guardar_archivo(carpeta, a)


def quitar_aparato_en(carpeta: Path | str, id_: str) -> bool:
    """Desenlaza un aparato (borra su token). True si estaba."""
    carpeta = Path(carpeta)
    with _candado_archivo:
        a = _leer_archivo(carpeta)
        nuevos = [x for x in a["aparatos"] if x["id"] != id_]
        if len(nuevos) == len(a["aparatos"]):
            return False
        a["aparatos"] = nuevos
        _guardar_archivo(carpeta, a)
        return True


def interruptor_en(carpeta: Path | str) -> bool:
    """El interruptor «Dejar que mi cel controle la música» (prendido de fábrica)."""
    v = biblioteca.Biblioteca.ajustes_en(carpeta).get(AJUSTE_INTERRUPTOR, True)
    return v if isinstance(v, bool) else True


def guardar_interruptor_en(carpeta: Path | str, activo: bool) -> None:
    biblioteca.Biblioteca.guardar_ajuste_en(carpeta, AJUSTE_INTERRUPTOR, bool(activo))


# --- el servidor ------------------------------------------------------------------------------------------

def _linea_de(v: dict) -> bytes:
    return json.dumps(v, ensure_ascii=False).encode("utf-8") + b"\n"


def _error(motivo: str) -> dict:
    return {"t": "error", "motivo": motivo}


class _Conexion:
    def __init__(self, id_conexion: int, sock: socket.socket):
        self.id_conexion = id_conexion
        self.sock = sock
        self.candado = threading.Lock()   # varios hilos escriben: el lector y quien manda estados
        self.id = ""                      # vacío hasta que se autentica
        self.nombre = ""
        self.autenticada = False

    def escribir(self, linea: bytes) -> bool:
        try:
            with self.candado:
                self.sock.sendall(linea)
            return True
        except OSError:
            return False

    def cortar(self) -> None:
        try:
            self.sock.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass


class _Corriendo:
    def __init__(self, config: Config, ordenes: "queue.Queue[Orden]", tcp: socket.socket, udp: socket.socket,
                 id_equipo: str):
        self.config = config
        self.carpeta = config.carpeta_real()
        self.ordenes = ordenes
        self.tcp, self.udp = tcp, udp
        self.id_equipo = id_equipo
        self.puerto_tcp = tcp.getsockname()[1]
        self.puerto_udp = udp.getsockname()[1]
        self.conexiones: list[_Conexion] = []
        self.candado = threading.Lock()
        self.ultimo_estado: dict | None = None
        self.siguiente_id = 1
        self.parar = threading.Event()
        self.hilos = [threading.Thread(target=self._bucle_tcp, name="remoto-tcp", daemon=True),
                      threading.Thread(target=self._bucle_udp, name="remoto-udp", daemon=True)]

    # -- hilos --------------------------------------------------------------------------------------------

    def _bucle_udp(self) -> None:
        self.udp.settimeout(0.1)
        while not self.parar.is_set():
            try:
                datos, quien = self.udp.recvfrom(512)
            except socket.timeout:
                continue
            except OSError:
                if self.parar.is_set():
                    return
                time.sleep(0.05)   # p. ej. el ICMP de «puerto cerrado» que Windows convierte en error de lectura
                continue
            if datos.decode("utf-8", "replace").strip() == PREGUNTA:
                r = {"t": "aqui", "nombre": self.config.nombre, "puerto": self.puerto_tcp, "id": self.id_equipo,
                     "v": VERSION_PROTOCOLO}
                try:
                    self.udp.sendto(_linea_de(r), quien)
                except OSError:
                    pass

    def _bucle_tcp(self) -> None:
        self.tcp.settimeout(0.1)
        while not self.parar.is_set():
            try:
                flujo, _ = self.tcp.accept()
            except socket.timeout:
                continue
            except OSError:
                if self.parar.is_set():
                    return
                time.sleep(0.1)
                continue
            threading.Thread(target=self._atender, args=(flujo,), name="remoto-conexion", daemon=True).start()

    def orden(self, o: Orden) -> None:
        self.ordenes.put(o)

    # -- una conexión, de principio a fin ----------------------------------------------------------------------

    def _atender(self, flujo: socket.socket) -> None:
        flujo.settimeout(self.config.silencio)
        try:
            flujo.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        except OSError:
            pass
        with self.candado:
            id_conexion = self.siguiente_id
            self.siguiente_id += 1
            lleno = len(self.conexiones) >= self.config.max_conexiones
            c = _Conexion(id_conexion, flujo)
            if not lleno:
                self.conexiones.append(c)
        if lleno:
            c.escribir(_linea_de(_error("Hay demasiados aparatos conectados")))
            c.cortar()
            flujo.close()
            return
        s = _Sesion(self, c)
        try:
            s.correr(flujo.makefile("rb"))
        except OSError:
            pass
        with self.candado:
            if c in self.conexiones:
                self.conexiones.remove(c)
        c.cortar()
        try:
            flujo.close()
        except OSError:
            pass
        if s.autenticada:
            self.orden(Desconectado(id_conexion, s.id, s.nombre))
        elif s.pendiente is not None:
            self.orden(EnlaceCancelado(id_conexion, s.nombre, "El cel se desconectó"))


@dataclass
class _Pendiente:
    codigo: str
    vence: float
    intentos: int = 0


class _Sesion:
    def __init__(self, srv: _Corriendo, c: _Conexion):
        self.srv, self.c = srv, c
        self.pendiente: _Pendiente | None = None
        self.id = ""
        self.nombre = ""
        self.autenticada = False

    def decir(self, v: dict) -> None:
        self.c.escribir(_linea_de(v))

    def orden(self, o: Orden) -> None:
        self.srv.orden(o)

    @staticmethod
    def _leer_linea(lector) -> str | None:
        """Lee una línea (sin pasarse de `MAX_LINEA`). None: se cerró, se calló o se pasó de largo."""
        buf = lector.readline(MAX_LINEA + 1)
        if not buf or (len(buf) > MAX_LINEA and not buf.endswith(b"\n")):
            return None
        return buf.decode("utf-8", "replace").strip()

    def correr(self, lector) -> None:
        while True:
            try:
                linea = self._leer_linea(lector)   # un TimeoutError (40 s callado) es un OSError: se corta
            except (OSError, ValueError):
                return
            if linea is None or self.srv.parar.is_set():
                return
            try:
                m = json.loads(linea)
            except ValueError:
                continue
            if not self.mensaje(m if isinstance(m, dict) else {}):
                return

    def mensaje(self, m: dict) -> bool:
        """False: hay que cortar la conexión."""
        tipo = m.get("t") if isinstance(m.get("t"), str) else ""
        if not self.autenticada:
            if tipo == "enlazar":
                return self.enlazar(m)
            if tipo == "codigo":
                return self.codigo(m)
            if tipo == "hola":
                return self.hola(m)
            self.decir(_error("Primero hay que enlazarse"))
            return True
        if tipo == "ping":
            self.decir({"t": "pong"})
        elif tipo == "cmd":
            cmd = Comando.desde_json(m)
            if cmd:
                self.orden(Cmd(self.c.id_conexion, self.nombre, cmd))
        elif tipo == "pasar":
            cola = m.get("cola") if isinstance(m.get("cola"), list) else []
            indice, pos = m.get("indice"), m.get("posicion")
            self.orden(Pasar(
                self.c.id_conexion, self.nombre, cola,
                indice if isinstance(indice, int) and not isinstance(indice, bool) else 0,
                max(float(pos), 0.0) if isinstance(pos, (int, float)) and not isinstance(pos, bool) else 0.0,
                _texto(m, "de")))
        elif tipo == "traer":
            self.orden(Traer(self.c.id_conexion, self.nombre))
        return True

    def enlazar(self, m: dict) -> bool:
        nombre, id_ = _texto(m, "nombre"), _texto(m, "id")
        if not id_:
            self.decir(_error("Falta el id del aparato"))
            return True
        codigo = f"{secrets.randbelow(10_000):04d}"
        self.nombre = nombre or "Celular"
        self.id = id_
        cfg = self.srv.config
        self.pendiente = _Pendiente(codigo, time.monotonic() + cfg.vigencia_codigo)
        self.orden(PedirEnlazar(self.c.id_conexion, id_, self.nombre, codigo, int(cfg.vigencia_codigo)))
        self.decir({"t": "codigo"})
        return True

    def codigo(self, m: dict) -> bool:
        p = self.pendiente
        if p is None:
            self.decir(_error("Primero pide enlazarte"))
            return True
        if time.monotonic() >= p.vence:
            self.pendiente = None
            self.orden(EnlaceCancelado(self.c.id_conexion, self.nombre, "El código venció"))
            self.decir(_error("El código venció"))
            return True
        if _texto(m, "codigo").strip() != p.codigo:
            p.intentos += 1
            if p.intentos >= self.srv.config.intentos_codigo:
                self.pendiente = None
                self.orden(EnlaceCancelado(self.c.id_conexion, self.nombre, "Demasiados intentos"))
                self.decir(_error("Demasiados intentos"))
                return False
            self.decir(_error("Código incorrecto"))
            return True
        self.pendiente = None
        token = secrets.token_hex(16)
        try:
            _guardar_aparato(self.srv.carpeta, {"id": self.id, "nombre": self.nombre, "token": token,
                                                "desde": time.time()})
        except OSError:
            self.decir(_error("No pude guardar el enlace"))
            return False
        self.orden(Enlazado(self.c.id_conexion, self.id, self.nombre))
        self.entrar(token)
        return True

    def hola(self, m: dict) -> bool:
        id_, token = _texto(m, "id"), _texto(m, "token")
        conocido = next((a for a in aparatos_en(self.srv.carpeta)
                         if a["id"] == id_ and token and secrets.compare_digest(a["token"], token)), None)
        if conocido is None:
            self.decir(_error("Ya no estás enlazado"))
            return False
        self.id, self.nombre = conocido["id"], conocido["nombre"]
        self.entrar(None)
        return True

    def entrar(self, token: str | None) -> None:
        """Ya pasó la prueba: `ok`, el estado de ahora y el aviso a la interfaz."""
        self.autenticada = True
        with self.srv.candado:
            self.c.autenticada, self.c.id, self.c.nombre = True, self.id, self.nombre
            ultimo = self.srv.ultimo_estado
        ok = {"t": "ok", "nombre": self.srv.config.nombre, "id": self.srv.id_equipo}
        if token:
            ok["token"] = token
        self.decir(ok)
        if ultimo is not None:
            self.decir(ultimo)
        self.orden(Conectado(self.c.id_conexion, self.id, self.nombre))


class Remoto:
    """El control remoto: se prende y se apaga en vivo; las órdenes salen por la cola que da `Remoto.nuevo`."""

    def __init__(self, config: Config, ordenes: "queue.Queue[Orden] | None" = None):
        self._config = config
        self.ordenes: "queue.Queue[Orden]" = ordenes if ordenes is not None else queue.Queue()
        self._corriendo: _Corriendo | None = None
        self._candado = threading.RLock()

    @classmethod
    def nuevo(cls, config: Config | None = None) -> "tuple[Remoto, queue.Queue[Orden]]":
        """Crea el control (apagado) y la cola por donde llegan las órdenes. La cola sigue siendo la misma aunque
        se apague y se prenda."""
        r = cls(config or Config())
        return r, r.ordenes

    def poner_config(self, config: Config) -> None:
        """Cambia la configuración (vale la próxima vez que se prenda)."""
        with self._candado:
            self._config = config

    def esta_prendido(self) -> bool:
        return self._corriendo is not None

    def puerto_tcp(self) -> int:
        """El puerto TCP en el que de verdad escucha (útil con el 0 de las pruebas); 0 si está apagado."""
        c = self._corriendo
        return c.puerto_tcp if c else 0

    def puerto_udp(self) -> int:
        c = self._corriendo
        return c.puerto_udp if c else 0

    def prender(self) -> None:
        """Prende el servidor (TCP y UDP). Lanza `OSError` si el puerto está ocupado. Si ya estaba prendido, no hace nada."""
        with self._candado:
            if self._corriendo is not None:
                return
            cfg = self._config
            tcp = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            try:
                if os.name != "nt":   # en Windows SO_REUSEADDR deja que otro se cuele en el mismo puerto: ahí no
                    tcp.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                tcp.bind((cfg.direccion, cfg.puerto_tcp))
                tcp.listen(16)
                udp.bind((cfg.direccion, cfg.puerto_udp))
                if hasattr(udp, "ioctl") and hasattr(socket, "SIO_UDP_CONNRESET"):
                    # Windows: que un cel que ya no está no haga fallar el siguiente `recvfrom` (ICMP «puerto cerrado»)
                    udp.ioctl(socket.SIO_UDP_CONNRESET, False)
            except OSError:
                tcp.close()
                udp.close()
                raise
            carpeta = cfg.carpeta_real()
            try:
                carpeta.mkdir(parents=True, exist_ok=True)
            except OSError:
                pass
            c = _Corriendo(cfg, self.ordenes, tcp, udp, id_del_equipo(carpeta))
            self._corriendo = c
            for h in c.hilos:
                h.start()

    def apagar(self) -> None:
        """Apaga: corta a todos los conectados y suelta los puertos. Los aparatos enlazados se quedan enlazados."""
        with self._candado:
            c, self._corriendo = self._corriendo, None
        if c is None:
            return
        c.parar.set()
        with c.candado:
            todas = list(c.conexiones)
        for x in todas:
            x.cortar()
        for h in c.hilos:
            h.join(timeout=2)
        for s in (c.tcp, c.udp):
            try:
                s.close()
            except OSError:
                pass

    def _comp(self) -> _Corriendo | None:
        return self._corriendo

    def enviar_estado(self, estado: dict) -> None:
        """Manda el estado (`estado_desde_reproductor` u otro `{"t":"estado",…}`) a todos los cel conectados, y lo
        guarda para el que se conecte después. Apagado no hace nada."""
        c = self._comp()
        if c is None:
            return
        with c.candado:
            c.ultimo_estado = dict(estado)
            destinos = [x for x in c.conexiones if x.autenticada]
        linea = _linea_de(estado)
        for d in destinos:
            d.escribir(linea)

    def enviar_a(self, conexion: int, mensaje: dict) -> bool:
        """Manda un mensaje a un cel (el `conexion` de la `Orden`): por ejemplo `mensaje_traido`."""
        c = self._comp()
        if c is None:
            return False
        with c.candado:
            destino = next((x for x in c.conexiones if x.id_conexion == conexion), None)
        return bool(destino and destino.escribir(_linea_de(mensaje)))

    def conectados(self) -> list[tuple[int, str, str]]:
        """Los cel conectados ahora: (conexion, id, nombre)."""
        c = self._comp()
        if c is None:
            return []
        with c.candado:
            return [(x.id_conexion, x.id, x.nombre) for x in c.conexiones if x.autenticada]

    def quitar_aparato(self, id_: str) -> bool:
        """Desenlaza un cel: borra su token y, si está conectado, lo desconecta."""
        estaba = quitar_aparato_en(self._config.carpeta_real(), id_)
        c = self._comp()
        if c is not None:
            with c.candado:
                for x in [x for x in c.conexiones if x.id == id_]:
                    x.cortar()
        return estaba

    def aparatos(self) -> list[dict]:
        """Los celulares enlazados."""
        return aparatos_en(self._config.carpeta_real())


def puerto_de_entorno(variable: str, defecto: int) -> int:
    """Lee un puerto de la variable de entorno (para probar a mano con otros puertos); el de fábrica si no hay."""
    try:
        return int(os.environ[variable])
    except (KeyError, ValueError):
        return defecto

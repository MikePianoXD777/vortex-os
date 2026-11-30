"""Lo nuevo del puente (lo mismo que `vp_extra.rs`, `vp_catalogo.rs` y `vp_remoto.rs` del Player de Rust, con los
mismos nombres): Inicio con los «recientes», «Tu biblioteca» tipo Spotify, las páginas de artista y de álbum, el
aleatorio inteligente con su «+», la letra traducida, Tu 2026 (Wrapped) y el control remoto desde el cel.

`Puente` hereda de esta clase (una sola cadena de QObject: PySide6 no acepta dos). Todo lo que usa internet va en
hilos y vuelve al hilo de Qt por señales, con una «vuelta»: si abres otra página mientras carga, la respuesta
vieja se descarta.

Variables de entorno de las pruebas (las mismas que en Rust): `VORTEX_PLAYER_CATALOGO_FALSO=<carpeta con
ytm_artista.json y ytm_album.json>`, `VORTEX_PLAYER_RECOMENDADAS_FALSAS`, `VORTEX_PLAYER_WRAPPED=<año>`,
`VORTEX_PLAYER_NOMBRE`, y con `VORTEX_PLAYER_PRUEBA`: `VORTEX_PLAYER_LETRA_FALSA`, `VORTEX_PLAYER_REMOTO_PRUEBA`
(127.0.0.1 con puertos al azar), `VORTEX_PLAYER_REMOTO_TCP/_UDP` y `probarSembrar`.
"""
from __future__ import annotations

import datetime as dt
import getpass
import json
import os
import subprocess
import threading
import time
from pathlib import Path

from PySide6.QtCore import Property, QObject, QTimer, Signal, Slot

from . import catalogo, descargas, plataforma, recientes, remoto, rutas, traducir, vista, wrapped
from .biblioteca import Biblioteca, id_de
from .reproductor import es_recomendada, recomendada_de, recomendadas_de_youtube

SIN_CONEXION = "Sin conexión: solo se ve lo que tienes en tu biblioteca"
NO_ESTA = "No lo encontré en YouTube Music"
SEGUNDOS_CONTROLADO = 25.0     # cuánto sigue diciendo «Controlado desde…» después de la última orden
MESES = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre",
         "noviembre", "diciembre"]


def _env(nombre: str) -> bool:
    return bool(os.environ.get(nombre))


def _texto(d: dict, k: str) -> str:
    v = d.get(k)
    return v if isinstance(v, str) else ""


def _num(d: dict, k: str) -> float:
    v = d.get(k)
    return float(v) if isinstance(v, (int, float)) and not isinstance(v, bool) else 0.0


def _titulo_y(titulo: str, artista: str) -> str:
    return f"{titulo} · {artista}" if artista else titulo


def _canciones_plural(n: int) -> str:
    return f"{n} {'canción' if n == 1 else 'canciones'}"


def _es_http(t: str) -> bool:
    return t.startswith(("http://", "https://"))


def wrapped_forzado() -> int | None:
    """`VORTEX_PLAYER_WRAPPED`: fuerza que «Tu 2026» salga aunque no sea diciembre (pruebas y capturas). Un año
    («2026») o cualquier otra cosa (el año de hoy)."""
    v = os.environ.get("VORTEX_PLAYER_WRAPPED", "").strip()
    if not v:
        return None
    try:
        return int(v)
    except ValueError:
        return dt.date.today().year


def hora_texto(h: int) -> str:
    """«11 p. m.» de una hora de 0 a 23."""
    if h < 0:
        return ""
    h12 = 12 if h % 12 == 0 else h % 12
    return f"{h12} {'a. m.' if h < 12 else 'p. m.'}"


def letra_falsa() -> tuple[list[dict], traducir.Traduccion] | None:
    """Solo en las pruebas: una letra en japonés con su traducción y su romaji, sin internet."""
    if not (_env("VORTEX_PLAYER_PRUEBA") and _env("VORTEX_PLAYER_LETRA_FALSA")):
        return None
    original = ["夜に駆ける", "沈むように溶けてゆくように", "二人だけの空が広がる夜に", "さよならだけだった"]
    trad = ["Corriendo hacia la noche", "Como hundiéndome, como disolviéndome",
            "En la noche donde se abre un cielo solo para los dos", "Todo era solo un adiós"]
    romaji = ["Yoru ni kakeru", "Shizumu you ni tokete yuku you ni", "Futari dake no sora ga hirogaru yoru ni",
              "Sayonara dake datta"]
    lineas = [{"ms": i * 6000, "texto": t} for i, t in enumerate(original)]
    return lineas, traducir.Traduccion("ja", "es", trad, romaji, "")


# --- quién es la persona (el saludo de Inicio y el nombre del equipo en «Conectar») ------------------------------

def primera_palabra(texto: str) -> str:
    p = texto.split()
    return p[0] if p else ""


def nombre_real() -> str:
    """El nombre real de la cuenta. Linux: el campo de nombre (GECOS); Windows: el usuario de la cuenta
    (`os.getlogin()` / `USERNAME`), con la primera letra en mayúscula si está todo en minúsculas."""
    if plataforma.WINDOWS:
        n = os.environ.get("USERNAME", "")
        if not n:
            try:
                n = os.getlogin()
            except OSError:
                try:
                    n = getpass.getuser()
                except Exception:   # noqa: BLE001
                    n = ""
        n = n.strip()
        return n[:1].upper() + n[1:] if n and n.islower() else n
    try:
        import pwd
        return pwd.getpwuid(os.getuid()).pw_gecos.split(",")[0].strip()
    except (ImportError, KeyError, OSError):
        return ""


def nombre_de_pila() -> str:
    """La primera palabra del nombre real («Mike»); vacío si no hay. `VORTEX_PLAYER_NOMBRE` la cambia (pruebas)."""
    if "VORTEX_PLAYER_NOMBRE" in os.environ:
        return primera_palabra(os.environ["VORTEX_PLAYER_NOMBRE"])
    return primera_palabra(nombre_real())


def nombre_del_equipo(nombre: str) -> str:
    """El nombre del equipo para el cel: el «bonito» de la máquina (`PRETTY_HOSTNAME` de /etc/machine-info); si no
    hay, «PC de <nombre>»; y si tampoco hay nombre, el nombre del equipo."""
    try:
        for l in Path("/etc/machine-info").read_text(encoding="utf-8").splitlines():
            if l.startswith("PRETTY_HOSTNAME="):
                v = l.split("=", 1)[1].strip().strip('"').strip("'").strip()
                if v:
                    return v
    except OSError:
        pass
    if nombre:
        return f"PC de {nombre}"
    return remoto.nombre_del_equipo()


# --- YouTube Music (o el de mentira de las pruebas) --------------------------------------------------------------

def radio_falsa() -> dict:
    """Seis canciones «recomendadas» de mentira (las pruebas del aleatorio inteligente)."""
    items = [{"playlistPanelVideoRenderer": {
        "videoId": f"rec{n:08d}",
        "title": {"runs": [{"text": f"Recomendada {n}"}]},
        "longBylineText": {"runs": [{"text": "Artista Nuevo • Disco Nuevo • 2024"}]},
        "lengthText": {"runs": [{"text": "3:10"}]},
        "thumbnail": {"thumbnails": [{"url": f"https://i.ytimg.com/vi/rec{n:08d}/mqdefault.jpg"}]}}}
        for n in range(1, 7)]
    return {"contents": items}


def pedir_ytm(url: str, cuerpo: dict) -> dict:
    """El `pedir` de YouTube Music: el de verdad o, en pruebas, las respuestas guardadas."""
    carpeta = os.environ.get("VORTEX_PLAYER_CATALOGO_FALSO")
    if not carpeta:
        return descargas._pedir_json(url, cuerpo)
    if "/next" in url:
        return radio_falsa()
    id_ = cuerpo.get("browseId") or ""
    archivo = "ytm_artista.json" if id_.startswith("UC") else "ytm_album.json" if id_.startswith("MPREb") else ""
    if not archivo:
        raise ValueError("respuesta rara")
    try:
        return json.loads((Path(carpeta) / archivo).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        raise ValueError("respuesta rara") from None


def recomendadas_falsas() -> list[dict]:
    return [recomendada_de(c) for c in descargas.leer_radio(radio_falsa())]


class PuenteExtra(QObject):
    cambioInicio = Signal()
    cambioBiblioteca = Signal()
    cambioArtista = Signal()
    cambioAlbum = Signal()
    cambioLetraTrad = Signal()
    cambioWrapped = Signal()
    cambioRemoto = Signal()
    _catalogo_listo = Signal(str, int, "QVariantMap", str)     # (artista|album, vuelta, página, error)
    _trad_lista = Signal(int, "QVariantMap", str)              # (vuelta, traducción, error)
    _recomendadas_listas = Signal("QVariantList", bool)        # (canciones, bien)
    _orden_remota = Signal(object)                             # del hilo del control remoto al hilo de Qt

    def _iniciar_extra(self) -> None:
        """Se llama desde `Puente.__init__` (ya con la biblioteca y el reproductor)."""
        self._prueba = _env("VORTEX_PLAYER_PRUEBA")
        self._nombre_usuario = nombre_de_pila()
        self._esperas: dict[str, QTimer] = {}
        # Inicio
        self._inicio: dict = {}
        # Tu biblioteca (el lateral)
        orden = Biblioteca.ajustes().get("biblioteca_orden")
        self._bib_chip = "playlists"
        self._bib_orden = vista.orden_desde_str(orden) if isinstance(orden, str) and orden else vista.RECIENTES
        self._bib_buscar = ""
        self._biblioteca_vista: dict = {}
        # artista y álbum
        self._art_base: dict = {}
        self._art_populares: list[dict] = []
        self._art_tuyas: list[dict] = []
        self._art_vuelta = 0
        self._alb_base: dict = {}
        self._alb_canciones: list[dict] = []
        self._alb_tuyas: list[dict] = []
        self._alb_vuelta = 0
        self._catalogo_listo.connect(self._fin_catalogo)
        self.cambioDescargas.connect(self._poner_catalogo)
        # letra traducida
        self._letra_meta: tuple[str, str, int] = ("", "", 0)
        self._trad: traducir.Traduccion | None = None
        self._trad_estado = "nada"
        self._trad_vuelta = 0
        self._letra_trad: dict = {}
        self._trad_lista.connect(self._fin_traduccion)
        self._poner_letra_trad()
        # Tu 2026
        self._wrapped: dict | None = None
        self._wrapped_datos: dict = {}
        # aleatorio inteligente
        self._recomendadas_listas.connect(self._fin_recomendadas)
        for senal in (self.r.cambioCancion, self.r.cambioCola):
            senal.connect(self._revisar_recomendadas)
            senal.connect(self._estado_remoto_pronto)
        self.r.cambioEstado.connect(self._estado_remoto_pronto)
        # control remoto
        self._remoto_error = ""
        self._remoto_pide: dict | None = None
        self._remoto_controlador: tuple[str, float] = ("", 0.0)
        self._remoto_json: dict = {}
        self._remoto, self._remoto_cola = remoto.Remoto.nuevo(self._config_remoto())
        self._orden_remota.connect(self._al_remoto)
        self._reloj_remoto = QTimer(self, interval=5000)   # mientras suena, el cel recibe la posición cada 5 s
        self._reloj_remoto.timeout.connect(self._latido_remoto)
        self._poner_remoto()
        QTimer.singleShot(0, self._arrancar_remoto)
        QTimer.singleShot(600, self.refrescarInicio)

    # --- ayudas -------------------------------------------------------------------------------------------------

    def _esperar(self, clave: str, ms: int, f) -> None:
        """`f` dentro de `ms`; si se vuelve a pedir antes, se cuenta desde cero (varios cambios juntos van en uno).
        Cada clave va siempre con la misma `f`."""
        t = self._esperas.get(clave)
        if t is None:
            t = self._esperas[clave] = QTimer(self)
            t.setSingleShot(True)
            t.timeout.connect(f)
        t.start(ms)

    @staticmethod
    def _sin_red() -> bool:
        return _env("VORTEX_PLAYER_SIN_RED")

    def _hay_red_catalogo(self) -> bool:
        return _env("VORTEX_PLAYER_CATALOGO_FALSO") or not self._sin_red()

    def _valor(self, c: dict) -> dict:
        """Una canción de tu biblioteca como la ve la cola (con su portada de la caché, si ya se sacó)."""
        return {**c, "portada": self._portadas.get(c["ruta"], "")}

    def _valores(self, lista: list[dict]) -> list[dict]:
        return [self._valor(c) for c in lista]

    def _claves_biblioteca(self) -> set[str]:
        with self.candado:
            todas = self.bib.canciones("", "agregada")
        return {descargas._clave(c["titulo"], c["artista"]) for c in todas}

    def _estado_catalogo(self, lista: list[dict], artista: str) -> list[dict]:
        """De YouTube Music, con su estado: «biblioteca» si ya la tienes (por id o por título limpio), «bajando»."""
        claves = self._claves_biblioteca()
        salida = []
        for c in self._con_estado(lista):
            if c["estado"] != "biblioteca":
                a = _texto(c, "artistas") or artista
                if descargas._clave(_texto(c, "titulo"), a) in claves:
                    c["estado"] = "biblioteca"
            salida.append(c)
        return salida

    def _cola_catalogo(self, lista: list[dict], artista_def: str) -> list[dict]:
        """Una cola con lo de YouTube Music: la copia que ya tienes si la hay (suena tu archivo) y, si no, por
        streaming (como la radio)."""
        with self.candado:
            todas = self.bib.canciones("", "agregada")
        por_clave = {descargas._clave(c["titulo"], c["artista"]): c for c in todas}
        por_id = {i: c for c in todas if (i := id_de(c["ruta"]))}
        salida = []
        for it in lista:
            a = _texto(it, "artistas") or artista_def
            tuya = por_id.get(_texto(it, "id")) or por_clave.get(descargas._clave(_texto(it, "titulo"), a))
            if tuya:
                salida.append(self._valor(tuya))
            else:
                salida.append(self._de_la_radio({**it, "artistas": a}))
        return salida

    # --- Recientes ----------------------------------------------------------------------------------------------

    def anotar_ctx(self, tipo: str, id_: str, nombre: str, portada: str = "") -> None:
        """Anota lo que empezaste a tocar (una playlist, un artista, un álbum, la mezcla, una radio, una canción)."""
        try:
            recientes.anotar(tipo, id_, nombre, portada)
        except OSError:
            pass
        self._esperar("inicio", 400, self.refrescarInicio)

    def _contexto_de_vista(self) -> tuple[str, str, str, str] | None:
        """Lo que se está viendo en la lista de canciones, como «reciente» (playlist, Tus me gusta o nada)."""
        p = next((p for p in self._playlists if p["id"] == self._vista_playlist), None)
        if p is None:
            return None
        portada = (p.get("portadas") or [""])[0]
        return ("megusta" if p.get("meGusta") else "playlist", str(p["id"]), p["nombre"], portada)

    def _tocar_lista(self, lista: list[dict], origen: str, desde: int = 0) -> None:
        self.r.ponerOrigen(origen)
        self.r.tocar(lista, desde)

    @Slot(str, str)
    def tocarReciente(self, tipo: str, id_: str) -> None:
        """Toca uno de los «recientes» (el botón de tocar de la tarjeta)."""
        if tipo in ("playlist", "megusta"):
            p = next((p for p in self._playlists
                      if (p.get("meGusta") if tipo == "megusta" else str(p["id"]) == id_)), None)
            if p is None:
                return
            with self.candado:
                lista = self.bib.canciones_de_playlist(p["id"])
            valores = self._valores(lista)
            if not valores:
                self.aviso.emit("Esta playlist está vacía")
                return
            self.anotar_ctx(tipo, str(p["id"]), p["nombre"], (p.get("portadas") or [""])[0])
            self._tocar_lista(valores, p["nombre"])
        elif tipo == "mezcla":
            self.tocarMezcla()
        elif tipo in ("artista", "radio"):
            with self.candado:
                lista = vista.canciones_de_artista(self.bib, id_)
            if not lista:
                self.aviso.emit("Sin canciones tuyas de este artista todavía")
                return
            self.anotar_ctx("artista", id_, id_, lista[0]["ruta"])
            self._tocar_lista(self._valores(lista), id_)
        elif tipo == "album":
            if id_.startswith("MPREb"):
                self.lanzamiento(id_, "tocar")
                return
            album, _, artista = id_.partition("|")
            with self.candado:
                lista = vista.canciones_de_album(self.bib, album, artista)
            if not lista:
                return
            self.anotar_ctx("album", id_, album, lista[0]["ruta"])
            self._tocar_lista(self._valores(lista), album)
        elif tipo == "cancion":
            with self.candado:
                c = self.bib.cancion(id_)
            if c is None:
                return
            self.anotar_ctx("cancion", id_, c["titulo"], c["ruta"])
            self._tocar_lista([self._valor(c)], "Tu biblioteca")

    # --- Inicio -------------------------------------------------------------------------------------------------

    def _reciente_a_json(self, r: dict) -> dict | None:
        """Una tarjeta de la cuadrícula de recientes (con las portadas que dibuja `Mosaico`)."""
        tipo = r["tipo"]
        if tipo in ("playlist", "megusta"):
            p = next((p for p in self._playlists
                      if (p.get("meGusta") if tipo == "megusta" else str(p["id"]) == r["id"])), None)
            if p is None:
                return None
            return {"tipo": tipo, "id": str(p["id"]), "nombre": p["nombre"], "rutas": p.get("portadas") or [],
                    "url": "", "meGusta": bool(p.get("meGusta"))}
        if tipo == "mezcla":
            m = self._estado_mezcla()
            if m["cuantas"] > 0:
                return {"tipo": "mezcla", "id": "", "nombre": "Tu mezcla del día", "rutas": m["portadas"],
                        "url": "", "meGusta": False}
            return None
        portada = r["portada"]
        return {"tipo": tipo, "id": r["id"], "nombre": r["nombre"],
                "rutas": [] if not portada or _es_http(portada) else [portada],
                "url": portada if _es_http(portada) else "", "meGusta": False}

    def _recientes_de_inicio(self) -> list[dict]:
        """Los 8 de la cuadrícula: primero lo último que tocaste; si faltan, tus playlists (como antes)."""
        salida: list[dict] = []

        def visto(v: dict) -> bool:
            return any(x["tipo"] == v["tipo"] and x["id"] == v["id"] for x in salida)

        for r in recientes.leer():
            v = self._reciente_a_json(r)
            if v and not visto(v):
                salida.append(v)
            if len(salida) >= 8:
                return salida
        ordenadas = [p for p in self._playlists if p.get("meGusta")] + [p for p in self._playlists if not p.get("meGusta")]
        for p in ordenadas:
            v = {"tipo": "megusta" if p.get("meGusta") else "playlist", "id": str(p["id"]), "nombre": p["nombre"],
                 "rutas": p.get("portadas") or [], "url": "", "meGusta": bool(p.get("meGusta"))}
            if not visto(v):
                salida.append(v)
            if len(salida) >= 8:
                return salida
        m = self._estado_mezcla()
        if m["cuantas"] > 0:
            v = {"tipo": "mezcla", "id": "", "nombre": "Tu mezcla del día", "rutas": m["portadas"], "url": "",
                 "meGusta": False}
            if not visto(v) and len(salida) < 8:
                salida.append(v)
        return salida

    def _wrapped_del_ano(self) -> int | None:
        """¿Sale «Tu 2026»? Da el año."""
        forzado = wrapped_forzado()
        if forzado is not None:
            return forzado
        with self.candado:
            return wrapped.debe_salir(self.bib)

    @Slot()
    def refrescarInicio(self) -> None:
        recientes_ = self._recientes_de_inicio()
        with self.candado:
            artistas = [{"nombre": a["nombre"], "canciones": a["canciones"], "escuchas": a["escuchas"],
                         "portada": a["portada_de"], "detalle": "Artista"}
                        for a in vista.artistas(self.bib, vista.MAS_ESCUCHADAS) if a["nombre"]][:12]
            esc = self.bib.escuchas_por_ruta()
            mas = []
            for ruta, _ in sorted(esc.items(), key=lambda kv: (-kv[1]["veces"], kv[0])):
                c = self.bib.cancion(ruta)
                if c:
                    mas.append(self._valor(c))
                if len(mas) >= 12:
                    break
        anio = self._wrapped_del_ano()
        self._inicio = {"nombre": self._nombre_usuario, "recientes": recientes_, "artistas": artistas,
                        "masEscuchadas": mas,
                        "wrapped": {"disponible": anio is not None, "anio": anio or 0,
                                    "forzado": wrapped_forzado() is not None}}
        self.cambioInicio.emit()

    # --- Tu biblioteca tipo Spotify -----------------------------------------------------------------------------

    def _ordenar_playlists(self, lista: list[dict], orden: str) -> list[dict]:
        """Las playlists en el orden pedido (las no tocadas, por lo último que agregaste)."""
        if orden == vista.AZ:
            return sorted(lista, key=lambda p: p["nombre"].lower())
        if orden == vista.AGREGADAS:
            return sorted(lista, key=lambda p: -p["id"])
        if orden == vista.MAS_ESCUCHADAS:
            with self.candado:
                esc = self.bib.escuchas_por_ruta()
                veces = {p["id"]: sum(esc.get(c["ruta"], {}).get("veces", 0)
                                      for c in self.bib.canciones_de_playlist(p["id"])) for p in lista}
            return sorted(lista, key=lambda p: (-veces[p["id"]], -p["id"]))
        pos = {f"{r['tipo']}:{r['id']}": i for i, r in enumerate(recientes.leer())
               if r["tipo"] in ("playlist", "megusta")}

        def clave(p: dict) -> tuple[int, int]:
            t = "megusta" if p.get("meGusta") else "playlist"
            i = pos.get(f"{t}:{p['id']}", pos.get(f"{t}:", 1 << 30))
            return i, -p["id"]
        return sorted(lista, key=clave)

    def _poner_biblioteca(self) -> None:
        """Arma lo que muestra «Tu biblioteca» del lateral: el filtro, el orden, la búsqueda y la vista."""
        chip, orden, buscar = self._bib_chip, self._bib_orden, self._bib_buscar
        q = buscar.strip().lower()
        items: list[dict] = []
        if chip in ("playlists", "bajadas", ""):
            pl = [p for p in self._playlists if (chip != "bajadas" or p.get("url"))
                  and (not q or q in p["nombre"].lower())]
            for p in self._ordenar_playlists(pl, orden):
                importada = bool(p.get("url"))
                items.append({"tipo": "playlist", "id": p["id"], "nombre": p["nombre"],
                              "detalle": f"{'Importada' if importada else 'Playlist'} · {_canciones_plural(p['canciones'])}",
                              "portadas": p.get("portadas") or [], "portada": "", "meGusta": bool(p.get("meGusta")),
                              "url": p.get("url") or ""})
        if chip in ("artistas", ""):
            with self.candado:
                artistas = vista.artistas(self.bib, orden, False, buscar)
            for a in artistas:
                items.append({"tipo": "artista", "id": a["nombre"], "nombre": a["nombre"],
                              "detalle": f"Artista · {_canciones_plural(a['canciones'])}",
                              "portada": a["portada_de"], "portadas": [], "meGusta": False, "url": ""})
        if chip in ("albumes", "bajadas", ""):
            with self.candado:
                albumes = vista.albumes(self.bib, orden, chip == "bajadas", buscar)
            for a in albumes:
                items.append({"tipo": "album", "id": f"{a['album']}|{a['artista']}", "nombre": a["album"],
                              "artista": a["artista"], "detalle": f"Álbum · {a['artista']}",
                              "portada": a["portada_de"], "portadas": [], "meGusta": False, "url": ""})
        v = Biblioteca.ajustes().get("biblioteca_vista")
        self._biblioteca_vista = {"chip": chip, "orden": orden, "buscar": buscar,
                                  "vista": "cuadricula" if v == "cuadricula" else "lista", "items": items}
        self.cambioBiblioteca.emit()

    @Slot(str, str, str)
    def verBiblioteca(self, chip: str, orden: str, buscar: str) -> None:
        orden = vista.orden_desde_str(orden)
        if orden != self._bib_orden:
            Biblioteca.guardar_ajuste("biblioteca_orden", orden)
        self._bib_chip, self._bib_orden, self._bib_buscar = chip, orden, buscar
        self._poner_biblioteca()

    @Slot(str)
    def ponerVistaBiblioteca(self, v: str) -> None:
        Biblioteca.guardar_ajuste("biblioteca_vista", "cuadricula" if v == "cuadricula" else "lista")
        self.cambioAjustes.emit()
        self._poner_biblioteca()

    # --- letras traducidas y romaji -----------------------------------------------------------------------------

    def _poner_letra_trad(self) -> None:
        t = self._trad or traducir.Traduccion()
        self._letra_trad = {"estado": self._trad_estado, "ruta": self._letra.get("ruta", ""), "idioma": t.idioma,
                            "hayTraduccion": t.hay_traduccion(), "hayRomaji": t.hay_romaji(),
                            "traduccion": list(t.traduccion), "romaji": list(t.romaji)}
        self.cambioLetraTrad.emit()

    def _olvidar_traduccion(self) -> None:
        """Reinicia lo traducido (cambió la canción o su letra)."""
        self._trad_vuelta += 1
        self._trad, self._trad_estado = None, "nada"
        self._poner_letra_trad()

    @Slot()
    def traducirLetra(self) -> None:
        """Pide la traducción y la pronunciación de la letra que se ve (de la caché si ya está; si no, en un hilo)."""
        lineas = [l.get("texto", "") for l in self._letra.get("lineas", [])]
        titulo, artista, dur = self._letra_meta
        ya = self._trad is not None and self._trad_estado == "lista"
        if all(not l.strip() for l in lineas):
            self._trad_estado = "nada"
            self._poner_letra_trad()
            return
        if ya or self._trad_estado == "cargando":
            return
        falsa = letra_falsa()
        if falsa:
            self._trad, self._trad_estado = falsa[1], "lista"
            self._poner_letra_trad()
            return
        carpeta = rutas.cache() / "letras"
        t = traducir.guardada(carpeta, titulo, artista, dur, lineas)
        if t:
            self._trad, self._trad_estado = t, "lista"
            self._poner_letra_trad()
            return
        if self._sin_red():
            self._trad_estado = "sin_conexion"
            self._poner_letra_trad()
            return
        self._trad_vuelta += 1
        vuelta = self._trad_vuelta
        self._trad_estado = "cargando"
        self._poner_letra_trad()

        def hilo() -> None:
            try:
                self._trad_lista.emit(vuelta, traducir.de(carpeta, titulo, artista, dur, lineas).a_dict(), "")
            except Exception as e:   # noqa: BLE001 (sin conexión o respuesta rara: se ve «sin conexión»)
                self._trad_lista.emit(vuelta, {}, str(e) or "error")

        threading.Thread(target=hilo, daemon=True).start()

    def _fin_traduccion(self, vuelta: int, t: dict, error: str) -> None:
        if vuelta != self._trad_vuelta:
            return
        tr = None if error else traducir.Traduccion.de_dict(t)
        if tr is None:
            self._trad, self._trad_estado = None, "sin_conexion"
        else:
            self._trad, self._trad_estado = tr, "lista"
        self._poner_letra_trad()

    @Slot(str)
    def ponerModoLetra(self, modo: str) -> None:
        m = modo if modo in ("traduccion", "pronunciacion") else "original"
        Biblioteca.guardar_ajuste("letra_modo", m)
        self.cambioAjustes.emit()
        if m != "original":
            self.traducirLetra()

    # --- Tu 2026 ------------------------------------------------------------------------------------------------

    def _wrapped_a_json(self, w: dict) -> dict:
        with self.candado:
            artistas = []
            for a in w["top_artistas"]:
                ruta = next((c["ruta"] for c in w["top_canciones"]
                             if vista.artista_principal(c["artista"]) == a["artista"] or c["artista"] == a["artista"]), "")
                if not ruta:
                    propias = vista.canciones_de_artista(self.bib, a["artista"])
                    ruta = propias[0]["ruta"] if propias else ""
                artistas.append({"artista": a["artista"], "minutos": a["minutos"], "veces": a["veces"], "ruta": ruta})
        canciones = [{"titulo": c["titulo"], "artista": c["artista"], "ruta": c["ruta"], "veces": c["veces"],
                      "minutos": c["minutos"]} for c in w["top_canciones"][:10]]
        mes = w["mes_top"] if 1 <= w["mes_top"] <= 12 else 0
        return {"anio": w["anio"], "minutos": w["minutos"], "dias": w["dias"], "escuchas": w["escuchas"],
                "distintas": w["distintas"], "topCanciones": canciones, "topArtistas": artistas,
                "mesTop": w["mes_top"], "mesNombre": MESES[mes - 1] if mes else "", "mesTopMinutos": w["mes_top_minutos"],
                "minutosPorMes": w["minutos_por_mes"], "horaTop": w["hora_top"], "horaTexto": hora_texto(w["hora_top"]),
                "nocturno": w["nocturno"]}

    @Slot()
    def cargarWrapped(self) -> None:
        anio = wrapped_forzado()
        if anio is None:
            anio = wrapped.disponible()
        if anio is None:
            self._wrapped, self._wrapped_datos = None, {}
            self.cambioWrapped.emit()
            return
        with self.candado:
            w = wrapped.wrapped(self.bib, anio)
        self._wrapped, self._wrapped_datos = w, self._wrapped_a_json(w)
        self.cambioWrapped.emit()

    @Slot()
    def tocarTop(self) -> None:
        """«Tocar tu top 2026»: crea (o actualiza) la playlist y la toca."""
        if self._wrapped is None:
            self.cargarWrapped()
        w = self._wrapped
        if w is None:
            return
        with self.candado:
            pid = wrapped.crear_top(self.bib, w)
        if pid is None:
            self.aviso.emit("Ninguna de tus más escuchadas sigue en tu biblioteca")
            return
        self._recargar()
        self._cambio_local()
        with self.candado:
            lista = self.bib.canciones_de_playlist(pid)
        nombre = f"Tu top {w['anio']}"
        self.anotar_ctx("playlist", str(pid), nombre, lista[0]["ruta"] if lista else "")
        self.r.ponerOrigen(nombre)
        if self.r.modoAleatorio != "no":
            self.r.poner_modo_aleatorio("no")
        self.r.tocar(self._valores(lista), 0)
        self.aviso.emit(f"Suena tu top {w['anio']}")

    @Slot()
    def probarSembrar(self) -> None:
        """Solo en las pruebas: llena la tabla de escuchas del año con las canciones que haya (más a la primera)."""
        if not self._prueba:
            return
        anio = wrapped_forzado() or dt.date.today().year
        with self.candado:
            for i, c in enumerate(self.bib.canciones("", "agregada")):
                for k in range(max(24 - i * 9, 3)):
                    mes = 11 if i == 0 else 1 + (k + i * 4) % 12
                    cuando = wrapped.marca_local(anio, mes, 1 + k % 27, 22 + k % 2, 5)
                    self.bib.anotar_escucha(c, 200.0, cuando)

    # --- la página del artista ----------------------------------------------------------------------------------

    def _poner_artista(self) -> None:
        if not self._art_base:
            self._artista = {}
        else:
            nombre = _texto(self._art_base, "nombre")
            self._artista = {**self._art_base, "tuyas": list(self._art_tuyas),
                             "populares": self._estado_catalogo(self._art_populares, nombre)}
        self.cambioArtista.emit()

    @Slot(str, str)
    def abrirArtista(self, nombre: str, canal: str) -> None:
        nombre = vista.artista_principal(nombre)   # «A feat. B» abre la página de A
        with self.candado:
            lista = vista.canciones_de_artista(self.bib, nombre) if nombre else []
        con_portada = next((c for c in lista if c.get("portada")), lista[0] if lista else None)
        foto_ruta = con_portada["ruta"] if con_portada else ""
        red = self._hay_red_catalogo()
        self._art_vuelta += 1
        vuelta = self._art_vuelta
        self._art_tuyas, self._art_populares = self._valores(lista), []
        self._art_base = {"cargando": red, "error": "" if red else SIN_CONEXION, "sinConexion": not red,
                          "id": canal, "nombre": nombre, "foto": "", "fotoRuta": foto_ruta, "descripcion": "",
                          "oyentes": "", "albumes": [], "sencillos": [], "radioDe": ""}
        self._poner_artista()
        if not red:
            return

        def hilo() -> None:
            try:
                carpeta, ahora = rutas.cache(), time.time()
                id_ = canal or catalogo.id_de_artista(nombre, carpeta, ahora, pedir_ytm)
                if not id_:
                    raise catalogo.NoExiste()
                self._catalogo_listo.emit("artista", vuelta, catalogo.artista(id_, carpeta, ahora, pedir_ytm), "")
            except catalogo.NoExiste:
                self._catalogo_listo.emit("artista", vuelta, {}, "no_existe")
            except Exception:   # noqa: BLE001 (sin conexión, o una respuesta que no se entiende)
                self._catalogo_listo.emit("artista", vuelta, {}, "sin_conexion")

        threading.Thread(target=hilo, daemon=True).start()

    def _fin_artista(self, vuelta: int, p: dict, error: str) -> None:
        if vuelta != self._art_vuelta:
            return
        b = self._art_base
        if not error:
            self._art_populares = p["populares"]
            b.update({"cargando": False, "error": "", "sinConexion": False, "id": p["id"],
                      "nombre": p["nombre"] or _texto(b, "nombre"), "foto": p["foto"], "descripcion": p["descripcion"],
                      "oyentes": p["oyentes"], "albumes": p["albumes"], "sencillos": p["sencillos"],
                      "radioDe": p["radio_de"]})
        else:
            b["cargando"] = False
            b["sinConexion"] = error == "sin_conexion"
            # sin ser de YouTube Music pero con canciones tuyas, la página sirve igual: sin mensaje de error
            b["error"] = "" if (self._art_tuyas and error == "no_existe") else (
                SIN_CONEXION if error == "sin_conexion" else NO_ESTA)
        self._poner_artista()

    @Slot(bool)
    def tocarArtista(self, aleatorio: bool) -> None:
        """Anota el artista en «Recientes» y lo toca: lo tuyo y, si no hay nada tuyo, sus populares."""
        base, nombre = self._art_base, _texto(self._art_base, "nombre")
        lista = self._art_tuyas or self._cola_catalogo(self._art_populares, nombre)
        if not lista:
            self.aviso.emit("Todavía no hay nada para tocar de este artista")
            return
        self.anotar_ctx("artista", nombre, nombre, _texto(base, "fotoRuta") or _texto(base, "foto"))
        self.r.ponerOrigen(nombre)
        if aleatorio and self.r.modoAleatorio == "no":
            self.r.poner_modo_aleatorio("si")
        self.r.tocar(lista, 0)

    @Slot(str, int)
    def tocarDeArtista(self, de: str, i: int) -> None:
        """Toca una de la página: de «tuyas» o de «populares» (suena tu copia si la tienes)."""
        nombre = _texto(self._art_base, "nombre")
        lista = self._art_tuyas if de == "tuyas" else self._cola_catalogo(self._art_populares, nombre)
        if not lista:
            return
        self.anotar_ctx("artista", nombre, nombre, _texto(self._art_base, "fotoRuta"))
        self._tocar_lista(lista, nombre, i)

    @Slot()
    def radioArtista(self) -> None:
        """«Iniciar radio»: toca uno de sus populares y detrás, sin fin, parecidas."""
        base, pop = self._art_base, self._art_populares
        nombre, radio_de = _texto(base, "nombre"), _texto(base, "radioDe")
        semilla = next((c for c in pop if _texto(c, "id") == radio_de), pop[0] if pop else None)
        if semilla:
            c = self._de_la_radio(semilla)
        elif self._art_tuyas:
            c = self._art_tuyas[0]
        else:
            self.aviso.emit("Sin conexión: la radio necesita internet")
            return
        self.iniciarRadio(c)
        self.r.ponerOrigen(f"Radio de {nombre}")
        self.anotar_ctx("radio", nombre, f"Radio de {nombre}", _texto(base, "fotoRuta"))

    @Slot(int)
    def escucharPopular(self, i: int) -> None:
        if 0 <= i < len(self._art_populares):
            self._escuchar(self._art_populares[i])

    @Slot(int, int)
    def bajarPopular(self, i: int, playlist: int) -> None:
        if 0 <= i < len(self._art_populares):
            c = self._art_populares[i]
            self.bajar(_texto(c, "url"), playlist, _texto(c, "id"), _titulo_y(_texto(c, "titulo"), _texto(c, "artistas")))

    # --- la página del álbum ------------------------------------------------------------------------------------

    def _poner_album(self) -> None:
        if not self._alb_base:
            self._album = {}
        else:
            artista = _texto(self._alb_base, "artista")
            if self._alb_canciones:
                canciones = self._estado_catalogo(self._alb_canciones, artista)
            else:
                canciones = [{"id": "", "titulo": _texto(c, "titulo"), "artistas": _texto(c, "artista"),
                              "duracion": _num(c, "duracion"), "pista": _num(c, "pista"), "ruta": _texto(c, "ruta"),
                              "estado": "biblioteca", "tuya": True} for c in self._alb_tuyas]
            self._album = {**self._alb_base, "canciones": canciones, "tuyas": list(self._alb_tuyas)}
        self.cambioAlbum.emit()

    @Slot(str, str, str)
    def abrirAlbum(self, id_: str, titulo: str, artista: str) -> None:
        """Abre un álbum: con `id` («MPREb…») de YouTube Music; sin él, el de tu biblioteca (por título y artista)."""
        with self.candado:
            lista = vista.canciones_de_album(self.bib, titulo, artista) if titulo else []
        con_portada = next((c for c in lista if c.get("portada")), lista[0] if lista else None)
        portada_ruta = con_portada["ruta"] if con_portada else ""
        de_ytm = id_.startswith("MPREb")
        en_linea = de_ytm and self._hay_red_catalogo()
        self._alb_vuelta += 1
        vuelta = self._alb_vuelta
        self._alb_tuyas, self._alb_canciones = self._valores(lista), []
        self._alb_base = {"cargando": en_linea, "error": SIN_CONEXION if de_ytm and not en_linea else "",
                          "local": not de_ytm, "id": id_, "titulo": titulo, "artista": artista, "artistaId": "",
                          "tipo": "Álbum", "anio": 0, "portada": "", "portadaRuta": portada_ruta, "lista": ""}
        self._poner_album()
        if not en_linea:
            return

        def hilo() -> None:
            try:
                self._catalogo_listo.emit("album", vuelta, catalogo.album(id_, rutas.cache(), time.time(), pedir_ytm), "")
            except catalogo.NoExiste:
                self._catalogo_listo.emit("album", vuelta, {}, "no_existe")
            except Exception:   # noqa: BLE001
                self._catalogo_listo.emit("album", vuelta, {}, "sin_conexion")

        threading.Thread(target=hilo, daemon=True).start()

    def _fin_album(self, vuelta: int, p: dict, error: str) -> None:
        if vuelta != self._alb_vuelta:
            return
        b = self._alb_base
        if not error:
            self._alb_canciones = p["canciones"]
            b.update({"cargando": False, "error": "", "artistaId": p["artista_id"], "tipo": p["tipo"],
                      "anio": p["anio"], "portada": p["portada"], "lista": p["lista"]})
            if p["titulo"]:
                b["titulo"] = p["titulo"]
            if p["artista"]:
                b["artista"] = p["artista"]
        else:
            b["cargando"] = False
            b["error"] = SIN_CONEXION if error == "sin_conexion" else NO_ESTA
        self._poner_album()

    def _fin_catalogo(self, tipo: str, vuelta: int, pagina: dict, error: str) -> None:
        (self._fin_artista if tipo == "artista" else self._fin_album)(vuelta, pagina, error)

    @Slot(bool, int)
    def tocarAlbum(self, aleatorio: bool, desde: int) -> None:
        """Toca el álbum (desde la canción `desde`); en aleatorio, revuelto."""
        base = self._alb_base
        titulo, artista = _texto(base, "titulo"), _texto(base, "artista")
        lista = self._cola_catalogo(self._alb_canciones, artista) if self._alb_canciones else self._alb_tuyas
        if not lista:
            self.aviso.emit("Todavía no hay nada para tocar de este álbum")
            return
        self.anotar_ctx("album", _texto(base, "id") or f"{titulo}|{artista}", titulo,
                        _texto(base, "portadaRuta") or _texto(base, "portada"))
        self.r.ponerOrigen(titulo)
        if aleatorio and self.r.modoAleatorio == "no":
            self.r.poner_modo_aleatorio("si")
        self.r.tocar(lista, desde)

    @Slot(int)
    def escucharDeAlbum(self, i: int) -> None:
        if 0 <= i < len(self._alb_canciones):
            c = dict(self._alb_canciones[i])
            if not _texto(c, "artistas"):
                c["artistas"] = _texto(self._alb_base, "artista")
            self._escuchar(c)

    @Slot(int, int)
    def bajarDeAlbum(self, i: int, playlist: int) -> None:
        if 0 <= i < len(self._alb_canciones):
            c = self._alb_canciones[i]
            a = _texto(c, "artistas") or _texto(self._alb_base, "artista")
            self.bajar(_texto(c, "url"), playlist, _texto(c, "id"), _titulo_y(_texto(c, "titulo"), a))

    @Slot(str)
    def bajarAlbum(self, como: str) -> None:
        """«Bajar todo» (cada canción suelta, las que falten) o «Bajar como playlist» (queda una playlist con el
        nombre del álbum)."""
        base = self._alb_base
        titulo, artista, lista = _texto(base, "titulo"), _texto(base, "artista"), _texto(base, "lista")
        if not self._alb_canciones:
            self.aviso.emit("Este álbum es solo de tu biblioteca")
            return
        if como == "playlist" and lista:
            self.bajar(f"https://music.youtube.com/playlist?list={lista}", -1, "", _titulo_y(titulo, artista))
            return
        faltan = [c for c in self._estado_catalogo(self._alb_canciones, artista) if c["estado"] == ""]
        if not faltan:
            self.aviso.emit("Ya tienes todo el álbum")
            return
        for c in faltan:
            a = _texto(c, "artistas") or artista
            self.bajar(_texto(c, "url"), -1, _texto(c, "id"), _titulo_y(_texto(c, "titulo"), a))

    def _poner_catalogo(self) -> None:
        """Cada cambio de las descargas (o de tu biblioteca): las páginas abiertas ponen al día «En tu biblioteca»."""
        if self._art_base:
            self._poner_artista()
        if self._alb_base:
            self._poner_album()

    def _releer_tuyas(self) -> None:
        """Cuando cambia tu biblioteca (se bajó algo, se quitó algo) lo «tuyo» de las páginas se vuelve a leer."""
        nombre = _texto(self._art_base, "nombre")
        if nombre:
            with self.candado:
                self._art_tuyas = self._valores(vista.canciones_de_artista(self.bib, nombre))
        titulo, artista = _texto(self._alb_base, "titulo"), _texto(self._alb_base, "artista")
        if titulo:
            with self.candado:
                self._alb_tuyas = self._valores(vista.canciones_de_album(self.bib, titulo, artista))
        self._poner_catalogo()

    # --- aleatorio inteligente ----------------------------------------------------------------------------------

    def _revisar_recomendadas(self) -> None:
        """Si toca pedir recomendadas (modo inteligente, quedan 2 o menos), las pide en un hilo y las mete en la cola.
        Sin internet sigue como aleatorio normal."""
        if self.r.modoAleatorio != "inteligente" or not self.r.pedir_recomendadas():
            return
        falsas = _env("VORTEX_PLAYER_RECOMENDADAS_FALSAS")
        if self._sin_red() and not falsas:
            self.r.fallo_recomendadas()
            return
        semillas = self.r.semillas_recomendadas(3)
        with self.candado:
            tienes = [{"id": id_de(c["ruta"]), "titulo": c["titulo"], "artista": c["artista"]}
                      for c in self.bib.canciones("", "agregada")]

        def hilo() -> None:
            try:
                lista = recomendadas_falsas() if falsas else recomendadas_de_youtube(semillas, tienes, 10)
                self._recomendadas_listas.emit(lista, True)
            except Exception:   # noqa: BLE001
                self._recomendadas_listas.emit([], False)

        threading.Thread(target=hilo, daemon=True).start()

    def _fin_recomendadas(self, lista: list, bien: bool) -> None:
        if bien:
            self.r.poner_recomendadas(lista)
        else:
            self.r.fallo_recomendadas()

    @Slot(str)
    def bajarRecomendada(self, ruta: str) -> None:
        """El «+» de una recomendada: la baja y la agrega a la playlist de donde viene (o a la biblioteca)."""
        c = next((x for x in self.r.cola if x.get("ruta") == ruta and (es_recomendada(x) or x.get("radio") is True)), None)
        if c is None or ruta in self._bajando_radio:
            return
        origen = self.r.origen
        playlist = next((p["id"] for p in self._playlists if p["nombre"] == origen and not p.get("url")), -1)
        self._bajando_radio.append(ruta)
        self.bajar(ruta, playlist, _texto(c, "id"), _titulo_y(_texto(c, "titulo"), _texto(c, "artista")))
        self.aviso.emit("Bajando y agregando a la playlist" if playlist >= 0 else "Bajando a tu biblioteca")

    # --- el control remoto desde el cel («Conectar») ------------------------------------------------------------

    def _config_remoto(self) -> remoto.Config:
        c = remoto.Config(nombre=nombre_del_equipo(self._nombre_usuario),
                          puerto_tcp=remoto.puerto_de_entorno("VORTEX_PLAYER_REMOTO_TCP", remoto.PUERTO_TCP),
                          puerto_udp=remoto.puerto_de_entorno("VORTEX_PLAYER_REMOTO_UDP", remoto.PUERTO_UDP))
        if self._prueba and _env("VORTEX_PLAYER_REMOTO_PRUEBA"):
            c.direccion, c.puerto_tcp, c.puerto_udp = "127.0.0.1", 0, 0
        return c

    def _poner_remoto(self) -> None:
        ahora = time.time()
        r = self._remoto
        conectados = r.conectados()
        aparatos = [{"id": a["id"], "nombre": a["nombre"], "desde": a.get("desde", 0),
                     "conectado": any(i == a["id"] for _, i, _ in conectados)} for a in r.aparatos()]
        pide = self._remoto_pide if self._remoto_pide and self._remoto_pide["hasta"] > ahora else None
        quien, hasta = self._remoto_controlador
        self._remoto_json = {
            "prendido": r.esta_prendido(), "nombre": nombre_del_equipo(self._nombre_usuario),
            "puerto": r.puerto_tcp(), "puertoUdp": r.puerto_udp(), "aparatos": aparatos,
            "conectados": [{"id": i, "nombre": n} for _, i, n in conectados], "pide": pide,
            "controlador": quien if hasta > ahora else "", "error": self._remoto_error}
        self.cambioRemoto.emit()

    def _arrancar_remoto(self) -> None:
        """Prende el servidor (si el interruptor está prendido) y empieza a leer sus órdenes."""
        if self._prueba and not _env("VORTEX_PLAYER_REMOTO_PRUEBA"):
            self._poner_remoto()
            return

        def leer() -> None:
            while True:
                orden = self._remoto_cola.get()
                if orden is None:
                    break
                self._orden_remota.emit(orden)

        threading.Thread(target=leer, daemon=True).start()
        if remoto.interruptor_en(rutas.config()):
            self._prender_remoto()
        self._reloj_remoto.start()
        self._poner_remoto()

    def _prender_remoto(self) -> None:
        try:
            self._remoto.prender()
            self._remoto_error = ""
        except OSError as e:
            print("Vortex Player: no pude abrir el control remoto:", e)
            self._remoto_error = "No pude abrir el puerto del control remoto (¿hay otro Vortex Player abierto?)"

    def _apagar_remoto(self) -> None:
        self._remoto.apagar()
        self._remoto_cola.put(None)

    def _latido_remoto(self) -> None:
        """Mientras suena, el cel recibe la posición cada 5 s; y «Controlado desde…» se apaga solo."""
        if not self.r.pausado:
            self._enviar_estado_remoto()
        self._poner_remoto()

    @Slot(bool)
    def remotoPrender(self, activar: bool) -> None:
        remoto.guardar_interruptor_en(rutas.config(), activar)
        if activar:
            self._prender_remoto()
        else:
            self._remoto.apagar()
            self._remoto_pide, self._remoto_error = None, ""
        self.cambioAjustes.emit()
        self._poner_remoto()

    @Slot(str)
    def remotoQuitar(self, id_: str) -> None:
        self._remoto.quitar_aparato(id_)
        self._poner_remoto()

    @Slot()
    def remotoOcultarCodigo(self) -> None:
        self._remoto_pide = None
        self._poner_remoto()

    def _enviar_estado_remoto(self) -> None:
        """El estado de lo que suena, a todos los cels conectados."""
        if self._remoto.esta_prendido():
            self._remoto.enviar_estado(remoto.estado_desde_reproductor(self.r))

    def _estado_remoto_pronto(self) -> None:
        """Cambió algo (canción, pausa, cola, volumen…): manda el estado dentro de un momento."""
        if self._remoto.esta_prendido():
            self._esperar("remoto_estado", 120, self._enviar_estado_remoto)

    def _al_remoto(self, orden) -> None:
        """Lo que llegó del cel."""
        if isinstance(orden, remoto.PedirEnlazar):
            self._remoto_pide = {"nombre": orden.nombre, "codigo": orden.codigo, "hasta": time.time() + orden.vence_en}
            self.aviso.emit(f"{orden.nombre} quiere enlazarse: el código está en pantalla")
            if not self._prueba and not plataforma.WINDOWS:
                try:
                    subprocess.Popen(["notify-send", "-a", "Vortex Player", "-i", "vortex-player", "Enlazar un cel",
                                      f"{orden.nombre} quiere controlar tu música. Código: {orden.codigo}"],
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                except OSError:
                    pass
        elif isinstance(orden, remoto.EnlaceCancelado):
            self._remoto_pide = None
        elif isinstance(orden, remoto.Enlazado):
            self._remoto_pide = None
            self.aviso.emit(f"{orden.nombre} quedó enlazado")
        elif isinstance(orden, remoto.Conectado):
            self._enviar_estado_remoto()
        elif isinstance(orden, remoto.Cmd):
            remoto.aplicar_comando(self.r, orden.comando)
            self._remoto_controlador = (orden.nombre, time.time() + SEGUNDOS_CONTROLADO)
            self._estado_remoto_pronto()
        elif isinstance(orden, remoto.Pasar):
            with self.candado:
                bien = remoto.aplicar_pasar(self.r, self.bib, orden.cola, orden.indice, orden.posicion, orden.de)
            if bien:
                self._remoto_controlador = (orden.nombre, time.time() + SEGUNDOS_CONTROLADO)
                self.aviso.emit(f"Suena lo que tenías en {orden.nombre}")
            else:
                self.aviso.emit("No pude tocar eso aquí: no tiene enlace de YouTube Music")
            self._estado_remoto_pronto()
        elif isinstance(orden, remoto.Traer):
            self._remoto.enviar_a(orden.conexion, remoto.mensaje_traido(self.r))
            self.r.pausar()
            self._estado_remoto_pronto()
        self._poner_remoto()

    # --- propiedades para QML -----------------------------------------------------------------------------------

    _artista: dict = {}
    _album: dict = {}

    inicio = Property("QVariantMap", lambda s: s._inicio, notify=cambioInicio)
    bibliotecaVista = Property("QVariantMap", lambda s: s._biblioteca_vista, notify=cambioBiblioteca)
    artista = Property("QVariantMap", lambda s: s._artista, notify=cambioArtista)
    album = Property("QVariantMap", lambda s: s._album, notify=cambioAlbum)
    letraTrad = Property("QVariantMap", lambda s: s._letra_trad, notify=cambioLetraTrad)
    wrappedDatos = Property("QVariantMap", lambda s: s._wrapped_datos, notify=cambioWrapped)
    remoto = Property("QVariantMap", lambda s: s._remoto_json, notify=cambioRemoto)

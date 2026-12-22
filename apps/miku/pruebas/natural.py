#!/usr/bin/env python3
"""Pruebas de la voz natural: el proceso que habla y cómo elige el modo la instalación. Sin GPU, sin PyTorch y sin Qt.

1. El proceso (voz_natural.py) con un modelo de mentira en lugar de Qwen3-TTS: habla el protocolo que espera la
   ventana (listo, WAV con su boca, error), en modo CPU repite la frase que sale cortada y, si el modelo no
   carga, lo dice.
2. «vortex-miku natural instalar» con la GPU, el procesador, pip y la descarga de mentira: con una GPU que
   sirva instala lo de siempre; sin ella, con un procesador de 10.ª generación o más nuevo (o con --cpu), el
   modo CPU (PyTorch de CPU, la rueda de CPU de qwentts.cpp y el GGUF Q4_K_M); sin ninguno no instala; al
   cambiar de modo rehace el entorno; «natural estado» dice el modo. Qué procesadores cuentan. El modo
   --auto (el que lanza la ventana de Miku).
3. Con una instalación CPU de verdad (VORTEX_MIKU_NATURAL_CPU, o si existe
   ~/.cache/vortex-miku-cpu-prueba/natural del usuario real): el proceso carga en la CPU y habla. Si no hay,
   se salta.

Que la ventana cambie a la F1 si la natural no carga, y que la instale sola, se prueba en Rust
(rust/apps/miku/tests/asistente.rs). HOME y todo lo demás son temporales.

  python3 -I apps/miku/pruebas/natural.py
"""

import contextlib
import importlib
import importlib.machinery
import importlib.util
import io
import json
import os
import pwd
import shutil
import subprocess
import sys
import tempfile
import time
import types
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(RAIZ))
FALLOS = 0

CASA = Path(tempfile.mkdtemp(prefix="vortex-miku-natural-casa."))
for v in [v for v in os.environ if v.startswith(("XDG_", "VORTEX_MIKU_")) and v != "VORTEX_MIKU_NATURAL_CPU"]:
    del os.environ[v]
(CASA / "rt").mkdir(mode=0o700)
os.environ.update(HOME=str(CASA), XDG_RUNTIME_DIR=str(CASA / "rt"))

# El «python» del entorno de la voz natural: el de aquí, con un faster_qwen3_tts de mentira (medio segundo de tono; en
# modo CPU, la primera vez que dice cada frase sale cortada, como pasa con el modelo cuantizado).
PYTHON_FALSO = """#!{python}
import sys, types, runpy
import numpy as np
class Falso:
    dichas = set()
    @classmethod
    def from_pretrained(cls, modelo, **op):
        if {rompe}:
            raise RuntimeError("no hay una GPU NVIDIA disponible")
        print("un aviso de la librería por stdout")
        return cls()
    def generate_voice_clone(self, text, language, ref_audio, ref_text, **op):
        assert language == "Spanish" and ref_audio.endswith("voces/miku-natural.wav")
        corta = text not in self.dichas and "max_new_tokens" in op
        self.dichas.add(text)
        n = 240 if corta else 24000
        return [np.sin(np.arange(n) * 0.05).astype(np.float32) * 0.3], 24000
m = types.ModuleType("faster_qwen3_tts")
m.FasterQwen3TTS = Falso
sys.modules["faster_qwen3_tts"] = m
sys.argv = [a for a in sys.argv[1:] if a != "-I"]
runpy.run_path(sys.argv[0], run_name="__main__")
"""


def probar(nombre: str, ok: bool) -> None:
    global FALLOS
    print(f"  {'ok ' if ok else 'MAL'} {nombre}")
    FALLOS += 0 if ok else 1


def recargar(carpeta: Path):
    """Apunta la voz natural a otra carpeta (VORTEX_MIKU_NATURAL) y recarga lo que la lee al importarse."""
    os.environ["VORTEX_MIKU_NATURAL"] = str(carpeta)
    from miku import rutas, voces
    importlib.reload(rutas)
    importlib.reload(voces)
    return rutas, voces


def hablar(carpeta: Path, frases: list[str], limite: float = 30) -> list[dict]:
    """El proceso de la voz natural, como lo lanza la ventana: le pide las frases y devuelve lo que contestó."""
    env = dict(os.environ, VORTEX_MIKU_NATURAL=str(carpeta), HF_HUB_OFFLINE="1")
    pedidos = "".join(json.dumps({"id": n, "texto": t}) + "\n" for n, t in enumerate(frases, 1))
    r = subprocess.run([str(carpeta / "venv/bin/python"), "-I", str(RAIZ / "miku/voz_natural.py"), "--voz", "miku-natural"],
                       input=pedidos + '{"cmd": "salir"}\n', capture_output=True, text=True, env=env, timeout=limite, check=False)
    if r.returncode not in (0, 1):
        print(r.stderr[-800:])
    return [json.loads(l) for l in r.stdout.splitlines()]


def proceso() -> None:
    for rompe in (False, True):
        carpeta = Path(tempfile.mkdtemp(prefix="vortex-miku-natural-proceso."))
        try:
            py = carpeta / "venv/bin/python"
            py.parent.mkdir(parents=True)
            py.write_text(PYTHON_FALSO.replace("{python}", sys.executable).replace("{rompe}", str(rompe)))
            py.chmod(0o755)
            (carpeta / "modo").write_text("cpu\n")
            r = hablar(carpeta, ["Hola, ¿cómo estás?", "[sighs]"])
            if rompe:
                print("== El modelo no carga")
                probar("lo dice y se va", len(r) == 1 and "no hay una GPU NVIDIA" in r[0].get("error", ""))
                continue
            print("== El proceso de la voz natural")
            probar("avisa que está lista y en qué modo (los avisos de la librería no estorban)",
                   r[0] == {"listo": True, "voz": "miku-natural", "modo": "cpu"})
            probar("la frase sale entera (la que salió cortada se repite)", r[1]["id"] == 1 and r[1]["seg"] == 1.0
                   and Path(r[1]["wav"]).read_bytes()[:4] == b"RIFF")
            probar("con el movimiento de la boca, 30 por segundo", 28 <= len(r[1]["visemas"]) <= 31
                   and max(max(c) for c in r[1]["visemas"]) > 0)
            probar("una frase sin nada que decir da error y no tumba la voz", r[2]["id"] == 2 and "error" in r[2])
        finally:
            shutil.rmtree(carpeta, ignore_errors=True)


# ---- Instalación: cómo elige el modo ----------------------------------------------------------------

def cargar_comando():
    """El comando vortex-miku (un script sin .py) como módulo, para cambiarle la GPU, pip y la descarga."""
    cargador = importlib.machinery.SourceFileLoader("vortex_miku_prueba", str(RAIZ / "vortex-miku-python"))
    m = importlib.util.module_from_spec(importlib.util.spec_from_loader(cargador.name, cargador))
    cargador.exec_module(m)
    return m


class SubprocesoFalso:
    """Anota lo que se correría. Crear el venv deja un python; la prueba de la voz deja su WAV."""

    def __init__(self):
        self.ordenes: list[list[str]] = []

    def run(self, cmd, **_kw):
        cmd = [str(c) for c in cmd]
        self.ordenes.append(cmd)
        if cmd[1:3] == ["-m", "venv"]:
            py = Path(cmd[3]) / "bin" / "python"
            py.parent.mkdir(parents=True, exist_ok=True)
            py.write_text("#!/bin/sh\n")
        if "--salida" in cmd:
            Path(cmd[cmd.index("--salida") + 1]).write_bytes(b"RIFF")
        return types.SimpleNamespace(returncode=0)

    def pip(self) -> list[str]:
        return [" ".join(c) for c in self.ordenes if "pip" in c]


def instalar(carpeta: Path, args: list[str], gpu_sirve: bool, cpu_sirve: bool = True, vieja: str = "",
             orden: str = "instalar", ram: float = 16.0):
    """Corre «vortex-miku natural instalar ARGS» de mentira. Devuelve (código, texto, subproceso, módulo)."""
    recargar(carpeta)
    m = cargar_comando()
    falso = SubprocesoFalso()
    m.subprocess = falso
    m.gpu_para_natural = lambda: ((True, "NVIDIA GeForce RTX 3080 (10 GB)") if gpu_sirve else
                                  (False, "tu NVIDIA GeForce GTX 1060 6GB es muy vieja para la voz natural "
                                          "(hace falta una serie 20 o más nueva)."))
    m.cpu_para_natural = lambda: ((True, "Intel(R) Core(TM) i9-11900K (Intel Core de 11.ª generación)") if cpu_sirve else
                                  (False, "tu Intel(R) Core(TM) i7-4790K no llega: en la CPU hace falta un Intel Core "
                                          "de 10.ª generación o más nuevo, o un Ryzen 3000 o más nuevo."))
    # vieja: la cuantización si la NVIDIA sirve en modo cuda («» = no hay); la descarga de qwentts.cpp, de mentira.
    m.gpu_vieja_para_natural = lambda: ((True, "NVIDIA GeForce GTX 1060 6GB (6 GB)", vieja) if vieja else
                                        (False, "no hay una GPU NVIDIA con su driver.", ""))
    m.libs_bajadas = []
    m.ram_gib = lambda: ram

    def bajar_libs(modo):
        m.libs_bajadas.append((modo, str(m.rutas.NATURAL)))
        (m.rutas.NATURAL / "qwentts").mkdir(parents=True, exist_ok=True)
        (m.rutas.NATURAL / "qwentts" / "libqwen.so").write_text("")
        return 0
    m.bajar_libs = bajar_libs
    m.reabrir_si_esta_abierta = lambda: False
    m.reabrio = False

    def reabrir():
        m.reabrio = True
        return True
    m.reabrir_si_esta_abierta = reabrir
    texto = io.StringIO()
    with contextlib.redirect_stdout(texto), contextlib.redirect_stderr(texto):
        rc = m.orden_natural([orden, *args])
    return rc, texto.getvalue(), falso, m


def estado(m) -> str:
    texto = io.StringIO()
    with contextlib.redirect_stdout(texto):
        m.orden_natural(["estado"])
    return texto.getvalue()


def eleccion() -> None:
    from miku import rutas
    copia = rutas.CONFIG.read_bytes() if rutas.CONFIG.is_file() else None     # instalar cambia la voz elegida
    base = Path(tempfile.mkdtemp(prefix="vortex-miku-natural-modo."))
    try:
        print("== Instalar con una GPU que sirva: lo de siempre (GPU)")
        rc, texto, falso, m = instalar(base / "gpu", [], gpu_sirve=True)
        pip = " | ".join(falso.pip())
        probar("termina bien", rc == 0)
        probar("guarda el modo gpu", (base / "gpu/modo").read_text().strip() == "gpu" and (base / "gpu/listo").is_file())
        probar("instala faster-qwen3-tts con su PyTorch de CUDA (sin el de CPU ni qwentts.cpp)",
               "faster-qwen3-tts==0.5.4" in pip and "download.pytorch.org" not in pip and "qwentts" not in pip)
        probar("baja el modelo 1.7B", any("Qwen/Qwen3-TTS-12Hz-1.7B-Base" in c for c in falso.ordenes))
        probar("«natural estado» dice GPU", "Modo: GPU" in estado(m))

        print("== Instalar sin una GPU que sirva (GTX 1060): modo CPU, avisando que es lento")
        rc, texto, falso, m = instalar(base / "cpu", [], gpu_sirve=False)
        pip = falso.pip()
        probar("termina bien", rc == 0)
        probar("explica por qué y que será lenta", "GTX 1060" in texto and "lenta" in texto)
        probar("guarda el modo cpu", (base / "cpu/modo").read_text().strip() == "cpu" and (base / "cpu/listo").is_file())
        probar("primero el PyTorch de CPU, de su índice",
               len(pip) == 2 and "--index-url https://download.pytorch.org/whl/cpu" in pip[0] and "torch==" in pip[0])
        probar("luego faster-qwen3-tts y la rueda de CPU de qwentts.cpp, fijada con sha256 (nada de CUDA)",
               len(pip) == 2 and "faster-qwen3-tts==0.5.4" in pip[1] and "qwentts_cpp_python-0.5.0%2Bcpu" in pip[1]
               and "#sha256=" in pip[1] and "nvidia" not in pip[1] and "download.pytorch.org" not in pip[1])
        probar("baja la compilación de qwentts.cpp de CPU (la del arreglo de las frases cortas)",
               m.libs_bajadas == [("cpu", str(base / "cpu"))])
        probar("con 16 GB de RAM baja el GGUF del 1.7B (la misma voz que en la GPU) en Q4_K_M",
               any("resolve_gguf_paths" in " ".join(c) and "Qwen/Qwen3-TTS-12Hz-1.7B-Base" in c and "Q4_K_M" in c
                   for c in falso.ordenes) and (base / "cpu/modelo").read_text().strip() == "Qwen/Qwen3-TTS-12Hz-1.7B-Base")
        rc, texto, falso, m = instalar(base / "cpu8", [], gpu_sirve=False, ram=7.6)
        probar("con 8 GB, el 0.6B (y lo dice)", rc == 0 and "modelo ligero" in texto
               and any("Qwen/Qwen3-TTS-12Hz-0.6B-Base" in c for c in falso.ordenes)
               and (base / "cpu8/modelo").read_text().strip() == "Qwen/Qwen3-TTS-12Hz-0.6B-Base")
        probar("«natural estado» lo dice", "modelo ligero 0.6B" in estado(m))
        e = estado(m)
        probar("«natural estado» dice CPU (lento) y que la GPU no sirve", "Modo: CPU (lento" in e and "no sirve" in e)

        print("== Instalar con --cpu aunque la GPU sirva")
        rc, texto, falso, m = instalar(base / "forzada", ["--cpu"], gpu_sirve=True)
        probar("usa el modo CPU", rc == 0 and (base / "forzada/modo").read_text().strip() == "cpu"
               and "Pediste el modo CPU" in texto)

        print("== Cambiar de modo (GPU → CPU) rehace el entorno")
        (base / "gpu/venv/viejo").write_text("PyTorch de CUDA\n")
        (base / "gpu/hf").mkdir(exist_ok=True)
        rc, texto, falso, m = instalar(base / "gpu", ["--cpu"], gpu_sirve=True)
        probar("borra el entorno y el modelo de la GPU y crea uno nuevo", rc == 0 and not (base / "gpu/venv/viejo").exists()
               and not (base / "gpu/hf").exists() and any(c[1:3] == ["-m", "venv"] for c in falso.ordenes))
        probar("queda en modo cpu", (base / "gpu/modo").read_text().strip() == "cpu")
        print("== Una instalación de antes (sin archivo «modo») cuenta como GPU")
        (base / "gpu/modo").unlink()
        probar("estado: Modo GPU", "Modo: GPU" in estado(m))

        print("== Opciones que no existen")
        rc, texto, falso, m = instalar(base / "mala", ["--rapido"], gpu_sirve=True)
        probar("se rechazan (código 2) sin instalar nada", rc == 2 and not falso.ordenes)

        print("== Sin GPU que sirva y con un procesador viejo (i7-4790K): no instala")
        rc, texto, falso, m = instalar(base / "vieja", [], gpu_sirve=False, cpu_sirve=False)
        probar("sale con error, explica por qué y no baja nada",
               rc == 1 and "4790K" in texto and "voz de siempre" in texto and "--cpu" in texto and not falso.ordenes)
        e = estado(m)
        probar("«natural estado» dice que el procesador no sirve y que se queda con la de siempre",
               "Procesador: no sirve" in e and "con la de siempre" in e)
        rc, texto, falso, m = instalar(base / "vieja", ["--cpu"], gpu_sirve=False, cpu_sirve=False)
        probar("con --cpu igual la instala en la CPU", rc == 0 and (base / "vieja/modo").read_text().strip() == "cpu")

        print("== --auto (lo lanza la ventana de Miku)")
        from miku import config, voces as v
        config.guardar({"voz": v.VOZ_DEFECTO, "voz_natural_auto": True})
        rc, texto, falso, m = instalar(base / "auto", ["--auto"], gpu_sirve=False, cpu_sirve=True)
        avisos = [c for c in falso.ordenes if c[0] == "notify-send"]
        probar("instala en la CPU y deja la voz natural elegida",
               rc == 0 and (base / "auto/listo").is_file() and config.cargar()["voz"] == "miku-natural")
        probar("avisa al empezar y al terminar con notificaciones", len(avisos) == 2
               and "preparando" in " ".join(avisos[0]) and "lenta" in " ".join(avisos[0])
               and "ya tiene su voz natural" in " ".join(avisos[1]))
        probar("no reabre a Miku", not m.reabrio)
        rc, texto, falso, m = instalar(base / "auto", ["--auto"], gpu_sirve=True)
        probar("ya instalada: no hace nada", rc == 0 and not falso.ordenes)
        config.guardar({"voz": "supertonic-f3"})
        rc, texto, falso, m = instalar(base / "auto2", ["--auto"], gpu_sirve=True)
        probar("si elegiste otra voz, no la instala", rc == 0 and not falso.ordenes)
        config.guardar({"voz": v.VOZ_DEFECTO})
        rc, texto, falso, m = instalar(base / "auto3", ["--auto"], gpu_sirve=False, cpu_sirve=False)
        probar("sin PC que aguante: sale bien, sin bajar nada", rc == 0 and not falso.ordenes and "de siempre" in texto)
        texto = io.StringIO()
        with contextlib.redirect_stdout(texto):
            m.orden_natural(["quitar"])
        rc, texto, falso, m = instalar(base / "auto4", ["--auto"], gpu_sirve=True)
        probar("después de «natural quitar» no la vuelve a instalar sola",
               config.cargar()["voz_natural_auto"] is False and rc == 0 and not falso.ordenes)

        print("== Instalar con una GTX 1060 (sin GPU para PyTorch): modo CUDA, la misma voz 1.7B")
        rc, texto, falso, m = instalar(base / "cuda", [], gpu_sirve=False, vieja="Q4_K_M")
        pip = falso.pip()
        probar("termina bien", rc == 0)
        probar("guarda el modo cuda y la cuantización", (base / "cuda/modo").read_text().strip() == "cuda"
               and (base / "cuda/cuantizacion").read_text().strip() == "Q4_K_M" and (base / "cuda/listo").is_file())
        probar("PyTorch de CPU y luego qwentts.cpp con el CUDA 12 de pip (sin el PyTorch de CUDA)",
               len(pip) == 2 and "download.pytorch.org/whl/cpu" in pip[0] and "nvidia-cublas-cu12==" in pip[1]
               and "nvidia-cuda-runtime-cu12==" in pip[1] and "qwentts_cpp_python-0.5.0%2Bcpu" in pip[1])
        probar("baja la compilación de qwentts.cpp para CUDA", m.libs_bajadas == [("cuda", str(base / "cuda"))])
        probar("baja el GGUF del 1.7B (la voz de las GPU) en Q4_K_M",
               any("resolve_gguf_paths" in " ".join(c) and "Qwen/Qwen3-TTS-12Hz-1.7B-Base" in c and "Q4_K_M" in c
                   for c in falso.ordenes))
        probar("no avisa que será lenta", "lenta" not in texto)
        probar("«natural estado» dice GPU con qwentts.cpp", "Modo: GPU con qwentts.cpp (Q4_K_M)" in estado(m))
        rc, texto, falso, m = instalar(base / "cuda8", [], gpu_sirve=False, vieja="Q8_0")
        probar("con 8 GB o más, Q8_0", rc == 0 and (base / "cuda8/cuantizacion").read_text().strip() == "Q8_0"
               and any("Q8_0" in c for c in falso.ordenes))
        print("== Cambiar de CUDA a CPU cambia también qwentts.cpp")
        (base / "cuda8/qwentts/libggml-cuda.so.0").write_text("")
        rc, texto, falso, m = instalar(base / "cuda8", ["--cpu"], gpu_sirve=False, vieja="Q8_0")
        probar("CUDA → CPU baja la de CPU y no deja la de CUDA", rc == 0 and m.libs_bajadas == [("cpu", str(base / "cuda8"))]
               and not (base / "cuda8/qwentts/libggml-cuda.so.0").exists())

        print("== «natural mejorar»: una voz que quedó en la CPU pasa a la GPU si ahora sirve")
        config.guardar({"voz": "miku-natural", "voz_natural_auto": True})
        real = Path(tempfile.mkdtemp(prefix="vortex-miku-mejorar."))
        try:
            instalar(real / "natural", ["--cpu"], gpu_sirve=False, vieja="")
            (real / "natural/venv/marca-cpu").write_text("")
            rc, texto, falso, m = instalar(real / "natural", [], gpu_sirve=False, vieja="Q4_K_M", orden="mejorar")
            probar("la rehace en modo cuda", rc == 0 and (real / "natural/modo").read_text().strip() == "cuda"
                   and (real / "natural/listo").is_file())
            probar("la arma en otra carpeta y la cambia al final (sin carpetas sobrantes)",
                   m.libs_bajadas == [("cuda", str(real / "natural-nueva"))] and not (real / "natural/venv/marca-cpu").exists()
                   and not (real / "natural-nueva").exists() and not (real / "natural-vieja").exists())
            probar("deja la voz natural elegida y avisa con una notificación", config.cargar()["voz"] == "miku-natural"
                   and any("mejoró" in " ".join(c) for c in falso.ordenes if c[0] == "notify-send"))
            probar("rutas vuelve a apuntar a la carpeta de siempre", str(m.rutas.NATURAL) == str(real / "natural"))
            rc, texto, falso, m = instalar(real / "natural", [], gpu_sirve=False, vieja="Q4_K_M", orden="mejorar")
            probar("ya en modo cuda: no hace nada", rc == 0 and not falso.ordenes and "No hace falta" in texto)
            instalar(real / "otra", ["--cpu"], gpu_sirve=False, vieja="", ram=7.6)
            rc, texto, falso, m = instalar(real / "otra", [], gpu_sirve=False, vieja="", orden="mejorar", ram=7.6)
            probar("en la CPU con el 0.6B, sin GPU que sirva y con 8 GB: no hace nada",
                   rc == 0 and not falso.ordenes and (real / "otra/modo").read_text().strip() == "cpu")
            shutil.rmtree(real / "otra/qwentts")      # en la CPU, sin la compilación de Vortex (antes de la 1.7)
            rc, texto, falso, m = instalar(real / "otra", [], gpu_sirve=False, vieja="", orden="mejorar", ram=7.6)
            probar("en la CPU sin la compilación de Vortex: la rehace (aun con 8 GB)",
                   rc == 0 and m.libs_bajadas == [("cpu", str(real / "otra-nueva"))]
                   and (real / "otra/qwentts/libqwen.so").is_file())
            (real / "otra/modelo").unlink()          # como las instalaciones de antes de la 1.7 (0.6B, sin archivo)
            rc, texto, falso, m = instalar(real / "otra", [], gpu_sirve=False, vieja="", orden="mejorar", ram=16.0)
            probar("con 16 GB: la rehace en la CPU con el 1.7B",
                   rc == 0 and (real / "otra/modo").read_text().strip() == "cpu"
                   and (real / "otra/modelo").read_text().strip() == "Qwen/Qwen3-TTS-12Hz-1.7B-Base"
                   and not (real / "otra-nueva").exists())
            rc, texto, falso, m = instalar(real / "otra", [], gpu_sirve=False, vieja="", orden="mejorar", ram=16.0)
            probar("ya con el 1.7B: no hace nada", rc == 0 and not falso.ordenes)
            instalar(real / "gpu", [], gpu_sirve=True)
            rc, texto, falso, m = instalar(real / "gpu", [], gpu_sirve=True, orden="mejorar")
            probar("una voz en modo GPU (como la de Mike) no se toca", rc == 0 and not falso.ordenes
                   and (real / "gpu/modo").read_text().strip() == "gpu")
        finally:
            shutil.rmtree(real, ignore_errors=True)

        print("== Qué procesadores aguantan la voz natural en la CPU")
        for nombre, sirve in (("Intel(R) Core(TM) i7-10700F CPU @ 2.90GHz", True),
                              ("11th Gen Intel(R) Core(TM) i9-11900K @ 3.50GHz", True),
                              ("11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz", True),
                              ("Intel(R) Core(TM) i7-1065G7 CPU @ 1.30GHz", True),
                              ("13th Gen Intel(R) Core(TM) i9-13900HX", True),
                              ("Intel(R) Core(TM) Ultra 7 155H", True),
                              ("AMD Ryzen 5 5600H with Radeon Graphics", True),
                              ("AMD Ryzen 7 3700X 8-Core Processor", True),
                              ("AMD Ryzen 5 PRO 4650G with Radeon Graphics", True),
                              ("AMD Ryzen AI 9 HX 370 w/ Radeon 890M", True),
                              ("Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz", False),
                              ("Intel(R) Core(TM) i7-8565U CPU @ 1.80GHz", False),
                              ("AMD Ryzen 5 3500U with Radeon Vega Mobile Gfx", False),
                              ("AMD Ryzen 5 2600 Six-Core Processor", False),
                              ("Intel(R) Celeron(R) N4020 CPU @ 1.10GHz", False),
                              ("Intel(R) Xeon(R) CPU E5-2680 v4 @ 2.40GHz", False)):
            g = m.generacion_cpu(nombre)
            probar(f"{'sí' if sirve else 'no'}: {nombre}", (g is not None and g[0]) == sirve)
    finally:
        shutil.rmtree(base, ignore_errors=True)
        if copia is None:
            rutas.CONFIG.unlink(missing_ok=True)
        else:
            rutas.CONFIG.write_bytes(copia)


# ---- Con una instalación CPU de verdad -----------------------------------------------------------------

def instalacion_cpu() -> Path | None:
    d = os.environ.get("VORTEX_MIKU_NATURAL_CPU")
    carpeta = Path(d) if d else Path(pwd.getpwuid(os.getuid()).pw_dir) / ".cache/vortex-miku-cpu-prueba/natural"
    try:
        listo = (carpeta / "listo").is_file() and (carpeta / "modo").read_text().strip() == "cpu"
    except OSError:
        listo = False
    return carpeta if listo else None


def cpu_de_verdad() -> None:
    print("== La voz natural de verdad en la CPU")
    carpeta = instalacion_cpu()
    if carpeta is None:
        print("  --  no hay una instalación CPU de prueba (VORTEX_MIKU_NATURAL_CPU): se salta")
        return
    t0 = time.monotonic()
    r = hablar(carpeta, ["Hola, ¿cómo estás?"], 180)
    probar("carga en la CPU y queda lista", bool(r) and r[0].get("listo") is True and r[0].get("modo") == "cpu")
    probar("la frase sale", len(r) == 2 and Path(r[1].get("wav", "")).is_file() and r[1]["seg"] > 0.5)
    print(f"      en {time.monotonic() - t0:.1f} s")


def main() -> int:
    try:
        proceso()
        eleccion()
        cpu_de_verdad()
    finally:
        shutil.rmtree(CASA, ignore_errors=True)
    print("\nTodo bien" if not FALLOS else f"\nFALLARON {FALLOS} pruebas")
    return 1 if FALLOS else 0


if __name__ == "__main__":
    sys.exit(main())

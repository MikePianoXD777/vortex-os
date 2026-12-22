"""Dónde vive cada cosa de Miku para la voz natural y ElevenLabs (lo demás, en rutas.rs).

Instalado por el paquete vortex-miku, esto está en /usr/share/vortex-miku (con la página web, la persona y el
modelo 3D, que usa la ventana de Rust) y /usr/lib/vortex-miku/python (onnxruntime, para la voz). Los modelos de voz y de oído NO
vienen en el paquete (pesan ~560 MB): se bajan la primera vez que se abre a Miku a
~/.local/share/vortex/miku/{voz,oido}/. Desde el repo, apps/miku/ tiene la misma forma, y las
variables VORTEX_MIKU_* mueven lo demás (pruebas).
"""

import os
import tempfile
from pathlib import Path

RAIZ = Path(os.environ.get("VORTEX_MIKU_RAIZ") or Path(__file__).resolve().parent.parent)
# Bibliotecas de Python vendorizadas (onnxruntime): fuera de site-packages.
LIBS_PY = Path(os.environ.get("VORTEX_MIKU_LIBS", "/usr/lib/vortex-miku/python"))
CATALOGO_VOCES = Path(os.environ.get("VORTEX_MIKU_CATALOGO") or RAIZ / "voces.json")


def _xdg(variable: str, defecto: str) -> Path:
    valor = os.environ.get(variable)
    return Path(valor) if valor else Path.home() / defecto


CONFIG_DIR = _xdg("XDG_CONFIG_HOME", ".config") / "vortex"
CONFIG = CONFIG_DIR / "miku.json"
DATOS = _xdg("XDG_DATA_HOME", ".local/share") / "vortex" / "miku"
VOZ = DATOS / "voz"                    # Supertonic 3 (ONNX) y los estilos de voz; se baja la primera vez
OIDO = DATOS / "oido"                  # el modelo de Whisper para reconocer lo que dices; se baja la primera vez
# Marca del instalador («Miku con internet», paquete vortex-miku-internet): internet encendido de fábrica.
MARCA_INTERNET = Path(os.environ.get("VORTEX_MIKU_MARCA_INTERNET", "/etc/vortex/miku-internet"))
# Voz natural (opcional, en la GPU o, lenta, en la CPU): PyTorch y Qwen3-TTS en su propio entorno, que pone
# «vortex-miku natural instalar».
NATURAL = Path(os.environ.get("VORTEX_MIKU_NATURAL") or DATOS / "natural")
NATURAL_PYTHON = NATURAL / "venv" / "bin" / "python"
NATURAL_LISTO = NATURAL / "listo"      # lo escribe la instalación al terminar bien (con las versiones)
NATURAL_MODO = NATURAL / "modo"        # «gpu», «cuda» o «cpu»: lo elige la instalación (sin el archivo, gpu: las de la 1.3)
NATURAL_CUANT = NATURAL / "cuantizacion"   # modo cuda: Q8_0 o Q4_K_M (según la VRAM)
NATURAL_MODELO = NATURAL / "modelo"    # modo cpu: el 1.7B (la voz de las GPU) o, con poca RAM, el 0.6B


def runtime() -> Path:
    """Carpeta del usuario en memoria (tmpfs): aquí van los audios temporales."""
    base = os.environ.get("XDG_RUNTIME_DIR")
    if not base or not os.path.isdir(base):
        base = os.path.join(tempfile.gettempdir(), f"vortex-miku-{os.getuid()}")
        os.makedirs(base, mode=0o700, exist_ok=True)
    return Path(base)


def hilos() -> int:
    """Hilos para la voz y el oído: los núcleos físicos (máximo 8). Con los lógicos (SMT) los dos hilos de un
    núcleo se pelean por la misma unidad de cálculo, no va más rápido y el resto del sistema se traba."""
    if os.environ.get("VORTEX_MIKU_HILOS", "").isdigit():
        return max(1, int(os.environ["VORTEX_MIKU_HILOS"]))
    nucleos = set()
    for cpu in Path("/sys/devices/system/cpu").glob("cpu[0-9]*/topology"):
        try:
            nucleos.add(((cpu / "physical_package_id").read_text().strip(), (cpu / "core_id").read_text().strip()))
        except OSError:
            pass
    return max(1, min(8, len(nucleos) or os.cpu_count() or 4))


def temporales() -> Path:
    """Audios de la voz mientras se reproducen; se borran en cuanto suenan."""
    d = runtime() / "vortex-miku"
    d.mkdir(mode=0o700, exist_ok=True)
    return d

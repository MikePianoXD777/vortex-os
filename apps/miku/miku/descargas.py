"""Los modelos de la voz y del oído de Miku: qué archivos son y si ya están en su sitio.

  voz   Supertonic 3 (Supertone, ONNX) y la voz F1: ~380 MB  → ~/.local/share/vortex/miku/voz/
  oido  Whisper small cuantizado (ggml, para whisper.cpp): ~181 MB → ~/.local/share/vortex/miku/oido/

Los baja (y los comprueba con su sha256) la parte de Rust, con la misma lista: rust/apps/miku/manifiesto.json. Aquí
solo se mira si están, para que ElevenLabs sepa si tiene voz local de respaldo.

Para pruebas: VORTEX_MIKU_MANIFIESTO=ruta.json cambia la lista de archivos (mismo formato que PAQUETES).
"""

import json
import os
from pathlib import Path

from . import rutas

_HF_VOZ = "https://huggingface.co/Supertone/supertonic-3/resolve/3cadd1ee6394adea1bd021217a0e650ede09a323"
_HF_OIDO = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1"

# Orden de descarga: primero el oído (más chico) y luego la voz.
PAQUETES: dict[str, dict] = {
    "oido": {
        "nombre": "el oído",
        "archivos": [
            {"ruta": "ggml-small-q5_1.bin", "url": f"{_HF_OIDO}/ggml-small-q5_1.bin", "bytes": 190085487,
             "sha256": "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb"},
        ],
    },
    "voz": {
        "nombre": "la voz",
        "archivos": [
            {"ruta": "onnx/duration_predictor.onnx", "url": f"{_HF_VOZ}/onnx/duration_predictor.onnx", "bytes": 3700147,
             "sha256": "c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db"},
            {"ruta": "onnx/text_encoder.onnx", "url": f"{_HF_VOZ}/onnx/text_encoder.onnx", "bytes": 36416150,
             "sha256": "c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff"},
            {"ruta": "onnx/vector_estimator.onnx", "url": f"{_HF_VOZ}/onnx/vector_estimator.onnx", "bytes": 256534781,
             "sha256": "883ac868ea0275ef0e991524dc64f16b3c0376efd7c320af6b53f5b780d7c61c"},
            {"ruta": "onnx/vocoder.onnx", "url": f"{_HF_VOZ}/onnx/vocoder.onnx", "bytes": 101424195,
             "sha256": "085de76dd8e8d5836d6ca66826601f615939218f90e519f70ee8a36ed2a4c4ba"},
            {"ruta": "onnx/tts.json", "url": f"{_HF_VOZ}/onnx/tts.json", "bytes": 8253,
             "sha256": "42078d3aef1cd43ab43021f3c54f47d2d75ceb4e75f627f118890128b06a0d09"},
            {"ruta": "onnx/unicode_indexer.json", "url": f"{_HF_VOZ}/onnx/unicode_indexer.json", "bytes": 277676,
             "sha256": "9bf7346e43883a81f8645c81224f786d43c5b57f3641f6e7671a7d6c493cb24f"},
            {"ruta": "voice_styles/F1.json", "url": f"{_HF_VOZ}/voice_styles/F1.json", "bytes": 292046,
             "sha256": "bbdec6ee00231c2c742ad05483df5334cab3b52fda3ba38e6a07059c4563dbc2"},
            # La licencia viaja con los pesos (BigScience OpenRAIL-M lo exige a quien los reciba).
            {"ruta": "LICENSE", "url": f"{_HF_VOZ}/LICENSE", "bytes": 15007,
             "sha256": "0d944a9110fed9a9602d60e0423a272903e7bd21ab060490774efc77c2275e9f"},
        ],
    },
}


def paquetes() -> dict[str, dict]:
    ruta = os.environ.get("VORTEX_MIKU_MANIFIESTO")
    if ruta:
        try:
            datos = json.loads(Path(ruta).read_text(encoding="utf-8"))
            if isinstance(datos, dict) and datos:
                return datos
        except (OSError, ValueError):
            pass
    return PAQUETES


def carpeta(paquete: str) -> Path:
    return rutas.DATOS / paquete


def archivos_faltantes(paquete: str) -> list[dict]:
    """Los archivos del paquete que aún no están en su sitio (o están a medias)."""
    base = carpeta(paquete)
    faltan = []
    for a in paquetes()[paquete]["archivos"]:
        destino = base / a["ruta"]
        try:
            if destino.is_file() and destino.stat().st_size == a["bytes"]:
                continue
        except OSError:
            pass
        faltan.append(a)
    return faltan


def paquete_listo(paquete: str) -> bool:
    return not archivos_faltantes(paquete)

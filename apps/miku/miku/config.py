"""~/.config/vortex/miku.json: {"avatar": true, "voz": "<id>", "modelo": "<ruta opcional>", "elevenlabs_voz": "<Voice ID>", "ia": "local"…}.

Lo que falte toma su valor por defecto y un JSON inválido no truena: se usan los valores por defecto
(y al guardar no se pierden las claves que no conocemos).

La misma tabla que config.rs: aquí la leen y la escriben «natural» y «elevenlabs».
"""

import json
import os
from pathlib import Path

from . import rutas

DEFECTOS = {
    "avatar": True,                 # Miku en 3D; apagado queda solo el asistente de voz
    "voz": "supertonic-f1",          # id de voces.json
    "modelo": "",                   # ruta a otro .vrm (vacío = el de siempre)
    "seguir_escuchando": True,      # tras contestar, vuelve a escuchar unos segundos
    "silencio": 1.5,                # segundos callada que cierran tu turno
    "internet": False,              # buscar en la web y leer páginas (cada vez con tu permiso)
    "elevenlabs_voz": "",           # Voice ID de ElevenLabs (con la voz «elevenlabs»); la clave va en el llavero
    "elevenlabs_modelo": "",        # vacío = eleven_v4_turbo
    "ia": "claude",                 # con qué piensa: claude, local, gemini, openai u otra (ia.rs)
    "ia_url": "",                   # con «otra»: la dirección compatible con OpenAI (…/v1)
    "ia_modelo": "",                # vacío = el modelo por defecto de esa IA; la clave va en el llavero
    "voz_natural_auto": True,       # Miku instala sola la voz natural si la PC aguanta («natural quitar» lo apaga)
    "sentimientos": True,           # ánimo, cariño, recuerdos y sonrojo (corazon.rs, en Documentos/Miku)
    "habla_sola": True,             # a veces te dice algo sola (tras una partida, si te desvelas); nunca mientras juegas
    "camara": False,                # 2.2: Miku puede tomar UNA foto con la webcam cuando se lo pides (apagada de fábrica)
    "camara_aviso": False,          # ya vio el aviso de qué pasa con la foto (se dice la primera vez)
    "companera": False,             # 2.2: modo compañera, se asoma sola con cuenta atrás (companera.rs); apagado de fábrica
    "companera_tono": "carinosa",   # carinosa (contenta de verte, juguetona) o suave; nunca celos (companera.rs)
    "companera_consentimiento": False,
    "companera_sin_cuenta": False,  # la casilla «asomarse sin avisarme antes» (solo quita la cuenta atrás)
    "companera_mayor": False,       # confirmó «Soy mayor de 18 años» al marcar esa casilla  # aceptó la pantalla de bienvenida del modo compañera
    "platicadora": True,            # mientras juegas se asoma a hablarte (sin micrófono) y al terminar te pregunta
                                    # cómo te fue; entre más cariño, más seguido (Ajustes → General → Asistente)
}
IAS = ("claude", "local", "gemini", "openai", "otra")


def _como_bool(v, defecto: bool) -> bool:
    return v if isinstance(v, bool) else defecto


def _como_numero(v, defecto: float, minimo: float, maximo: float) -> float:
    if isinstance(v, bool) or not isinstance(v, (int, float)):
        return defecto
    return min(max(float(v), minimo), maximo)


def cargar_crudo(ruta: Path | None = None) -> dict:
    """El JSON tal cual está en disco ({} si falta, no se puede leer o no es un objeto)."""
    try:
        datos = json.loads((ruta or rutas.CONFIG).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return datos if isinstance(datos, dict) else {}


def cargar(ruta: Path | None = None) -> dict:
    """La configuración efectiva: cada clave con su valor por defecto si falta o viene mal."""
    crudo = cargar_crudo(ruta)
    cfg = dict(DEFECTOS)
    cfg["avatar"] = _como_bool(crudo.get("avatar"), DEFECTOS["avatar"])
    cfg["seguir_escuchando"] = _como_bool(crudo.get("seguir_escuchando"), DEFECTOS["seguir_escuchando"])
    cfg["voz_natural_auto"] = _como_bool(crudo.get("voz_natural_auto"), DEFECTOS["voz_natural_auto"])
    cfg["sentimientos"] = _como_bool(crudo.get("sentimientos"), DEFECTOS["sentimientos"])
    cfg["habla_sola"] = _como_bool(crudo.get("habla_sola"), DEFECTOS["habla_sola"])
    cfg["platicadora"] = _como_bool(crudo.get("platicadora"), DEFECTOS["platicadora"])
    cfg["camara"] = _como_bool(crudo.get("camara"), DEFECTOS["camara"])
    cfg["camara_aviso"] = _como_bool(crudo.get("camara_aviso"), DEFECTOS["camara_aviso"])
    cfg["companera"] = _como_bool(crudo.get("companera"), DEFECTOS["companera"])
    cfg["companera_sin_cuenta"] = _como_bool(crudo.get("companera_sin_cuenta"), False)
    cfg["companera_mayor"] = _como_bool(crudo.get("companera_mayor"), False)
    cfg["companera_consentimiento"] = _como_bool(crudo.get("companera_consentimiento"),
                                                 DEFECTOS["companera_consentimiento"])
    # Sin «internet» en miku.json manda la casilla del instalador (la marca de vortex-miku-internet).
    cfg["internet"] = _como_bool(crudo.get("internet"), rutas.MARCA_INTERNET.is_file())
    if crudo.get("companera_tono") in ("carinosa", "suave"):
        cfg["companera_tono"] = crudo["companera_tono"]
    if crudo.get("ia") in IAS:
        cfg["ia"] = crudo["ia"]
    for clave in ("voz", "modelo", "elevenlabs_voz", "elevenlabs_modelo", "ia_url", "ia_modelo"):
        v = crudo.get(clave)
        if isinstance(v, str) and v.strip():
            cfg[clave] = v.strip()
    cfg["silencio"] = _como_numero(crudo.get("silencio"), DEFECTOS["silencio"], 0.6, 5.0)
    return cfg


def guardar(cambios: dict, ruta: Path | None = None) -> None:
    """Pone las claves de `cambios` en miku.json sin tocar las demás (crea la carpeta y el archivo).

    Si el archivo existente no es un JSON válido se reescribe solo con `cambios`.
    """
    destino = ruta or rutas.CONFIG
    datos = cargar_crudo(destino)
    datos.update(cambios)
    destino.parent.mkdir(parents=True, exist_ok=True)
    tmp = destino.with_name(destino.name + f".{os.getpid()}.tmp")
    tmp.write_text(json.dumps(datos, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    os.replace(tmp, destino)

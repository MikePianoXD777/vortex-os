//! Qué aviso se acepta y cómo se arma el resumen. Sin nada de Cloudflare.

use serde::{Deserialize, Serialize};

use crate::semana::semana_iso;

/// Lo único que manda una PC.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aviso {
    pub semana: String,
    pub version: String,
    pub edicion: String,
}

/// Una fila de la tabla `conteo`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fila {
    pub semana: String,
    pub version: String,
    pub edicion: String,
    pub n: u64,
}

/// El aviso, si es válido: la semana es la de hoy (o la de junto, por si el reloj de la PC anda chueco), la
/// versión son números y puntos, y la edición es `gratis` o `reimagined`. Cualquier otra cosa se tira.
pub fn validar(cuerpo: &str, hoy_dias: i64) -> Option<Aviso> {
    if cuerpo.len() > 256 {
        return None;
    }
    let a: Aviso = serde_json::from_str(cuerpo).ok()?;
    let semana_ok = [-7, 0, 7]
        .iter()
        .any(|d| semana_iso(hoy_dias + d) == a.semana);
    let version_ok = a.version == "desconocida"
        || (!a.version.is_empty()
            && a.version.len() <= 16
            && a.version.chars().all(|c| c.is_ascii_digit() || c == '.'));
    let edicion_ok = matches!(a.edicion.as_str(), "gratis" | "reimagined");
    (semana_ok && version_ok && edicion_ok).then_some(a)
}

/// Compara sin dar pistas por el tiempo que tarda (para el token de admin).
pub fn iguales_tiempo_constante(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Si la cabecera `authorization` trae el token de admin (de 32 caracteres o más).
pub fn es_admin(cabecera: Option<&str>, esperado: &str) -> bool {
    let Some(dado) = cabecera.and_then(|c| c.trim().strip_prefix("Bearer ")) else {
        return false;
    };
    esperado.len() >= 32 && iguales_tiempo_constante(dado.trim(), esperado)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::semana::dias_desde_epoca;

    fn hoy() -> i64 {
        dias_desde_epoca(2026, 12, 19)
    }

    #[test]
    fn acepta_lo_de_la_pc() {
        let a = validar(
            r#"{"semana":"2026-W51","version":"5.1.7","edicion":"gratis"}"#,
            hoy(),
        )
        .unwrap();
        assert_eq!(a.edicion, "gratis");
        assert!(
            validar(
                r#"{"semana":"2026-W50","version":"desconocida","edicion":"reimagined"}"#,
                hoy()
            )
            .is_some()
        );
        assert!(
            validar(
                r#"{"semana":"2026-W52","version":"5.2","edicion":"gratis"}"#,
                hoy()
            )
            .is_some()
        );
    }

    #[test]
    fn tira_lo_raro() {
        let mal = [
            r#"{"semana":"2026-W40","version":"5.1.7","edicion":"gratis"}"#, // semana vieja
            r#"{"semana":"2026-W51","version":"5.1 x","edicion":"gratis"}"#, // versión rara
            r#"{"semana":"2026-W51","version":"5.1.7","edicion":"pro"}"#, // edición que no existe
            r#"{"semana":"2026-W51","version":"5.1.7","edicion":"gratis","id":"abc"}"#, // datos de más
            r#"{"semana":"2026-W51","version":"5.1.7"}"#,
            "no es json",
        ];
        for m in mal {
            assert!(validar(m, hoy()).is_none(), "{m}");
        }
        assert!(validar(&"x".repeat(300), hoy()).is_none());
    }

    #[test]
    fn token_de_admin() {
        let t = "a".repeat(64);
        assert!(es_admin(Some(&format!("Bearer {t}")), &t));
        assert!(!es_admin(Some("Bearer otro"), &t));
        assert!(!es_admin(None, &t));
        assert!(
            !es_admin(Some("Bearer corto"), "corto"),
            "un token corto nunca vale"
        );
    }
}

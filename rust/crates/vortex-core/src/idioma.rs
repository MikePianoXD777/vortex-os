//! Los textos del escritorio (`shell/src/assets/languages/*.json`) para los programas en Rust: el mismo idioma que
//! elegiste en Ajustes y la misma clave que usaría el QML. Lo que falte sale en inglés y, si no, con el respaldo.

use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct Textos {
    propio: Value,
    ingles: Value,
}

impl Textos {
    pub fn cargar() -> Self {
        Self::de(&carpeta(), &idioma())
    }

    /// Los de `carpeta` en `idioma` (las pruebas usan los del repo).
    pub fn de(carpeta: &Path, idioma: &str) -> Self {
        let leer = |n: &str| {
            std::fs::read_to_string(carpeta.join(format!("{n}.json")))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or(Value::Null)
        };
        Textos {
            propio: leer(idioma),
            ingles: leer("en"),
        }
    }

    /// El texto de `clave` («seccion.nombre»).
    pub fn t(&self, clave: &str, respaldo: &str) -> String {
        let en = |v: &Value| {
            clave
                .split('.')
                .try_fold(v, |v, p| v.get(p))
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        en(&self.propio)
            .or_else(|| en(&self.ingles))
            .unwrap_or_else(|| respaldo.to_owned())
    }
}

fn carpeta() -> PathBuf {
    std::env::var_os("SERPANTINUM_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/share/serpantinum/src"))
        .join("assets/languages")
}

/// El idioma del escritorio («es», «en», «ua», «zh_tw»…): el de Ajustes y, sin él, el del sistema.
pub fn idioma() -> String {
    let ajustes = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| crate::rutas::home().join(".config"))
        .join("serpantinum/settings.json");
    let elegido = crate::config::cargar_crudo(&ajustes)
        .get("general")
        .and_then(|g| g.get("language"))
        .and_then(Value::as_str)
        .filter(|l| !l.is_empty())
        .map(str::to_owned);
    elegido.unwrap_or_else(|| {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .find(|v| !v.is_empty())
            .unwrap_or_default();
        del_sistema(&locale)
    })
}

/// «es_MX.UTF-8» → «es»; como `I18n.systemLanguage` del shell.
fn del_sistema(locale: &str) -> String {
    let nombre = locale.split(['.', '@']).next().unwrap_or("");
    let lengua = nombre.split('_').next().unwrap_or("").to_ascii_lowercase();
    match lengua.as_str() {
        "zh" if ["zh_TW", "zh_HK", "zh_MO"].iter().any(|p| nombre.starts_with(p)) => "zh_tw".into(),
        "uk" => "ua".into(),
        "" | "c" | "posix" => "en".into(),
        _ => lengua,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn idioma_del_sistema() {
        assert_eq!(del_sistema("es_MX.UTF-8"), "es");
        assert_eq!(del_sistema("zh_TW.UTF-8"), "zh_tw");
        assert_eq!(del_sistema("uk_UA"), "ua");
        assert_eq!(del_sistema("C.UTF-8"), "en");
        assert_eq!(del_sistema(""), "en");
    }

    #[test]
    fn clave_propia_luego_ingles_luego_respaldo() {
        let c = crate::carpeta_de_prueba("idioma");
        std::fs::write(c.join("es.json"), r#"{"a": {"b": "hola"}}"#).unwrap();
        std::fs::write(c.join("en.json"), r#"{"a": {"b": "hi", "c": "bye"}}"#).unwrap();
        let t = Textos::de(&c, "es");
        assert_eq!(t.t("a.b", "x"), "hola");
        assert_eq!(t.t("a.c", "x"), "bye");
        assert_eq!(t.t("a.d", "x"), "x");
        assert_eq!(Textos::de(&c.join("no"), "es").t("a.b", "x"), "x");
    }
}

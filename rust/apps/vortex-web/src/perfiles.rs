//! Las cuentas («Personal», «Escuela»…): cada una con sus cookies, sesiones, historial y marcadores
//! aparte, como los perfiles de Firefox y Brave. Se guardan en `perfiles.json` dentro de la carpeta de datos.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Perfil {
    /// Nombre de carpeta: solo letras ASCII minúsculas, números y guiones.
    pub id: String,
    pub nombre: String,
}

impl Perfil {
    /// La letra del círculo de la cuenta.
    pub fn inicial(&self) -> String {
        self.nombre
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_else(|| "?".into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Perfiles {
    pub perfiles: Vec<Perfil>,
    /// La cuenta con la que se abre la ventana.
    pub ultimo: String,
    #[serde(skip)]
    base: PathBuf,
}

/// «Escuela de Música» → «escuela-de-musica».
pub fn slug(nombre: &str) -> String {
    let mut s = String::new();
    for c in nombre.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.is_empty() && !s.ends_with('-') {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-').to_string();
    if s.is_empty() { "cuenta".into() } else { s }
}

impl Perfiles {
    /// Lee `perfiles.json` de `base`; si no existe o está roto, una sola cuenta «Personal».
    pub fn cargar(base: &Path) -> Self {
        let leido = std::fs::read_to_string(base.join("perfiles.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Perfiles>(&t).ok())
            .filter(|p| !p.perfiles.is_empty());
        let mut p = leido.unwrap_or_else(|| Perfiles {
            perfiles: vec![Perfil {
                id: "personal".into(),
                nombre: "Personal".into(),
            }],
            ultimo: "personal".into(),
            base: PathBuf::new(),
        });
        p.base = base.to_path_buf();
        if p.buscar(&p.ultimo).is_none() {
            p.ultimo = p.perfiles[0].id.clone();
        }
        p
    }

    pub fn guardar(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.base)?;
        let tmp = self.base.join("perfiles.json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default())?;
        std::fs::rename(tmp, self.base.join("perfiles.json"))
    }

    pub fn buscar(&self, id: &str) -> Option<&Perfil> {
        self.perfiles.iter().find(|p| p.id == id)
    }

    /// Crea una cuenta nueva y devuelve su id (único aunque el nombre se repita).
    pub fn crear(&mut self, nombre: &str) -> String {
        let nombre = nombre.trim();
        let nombre = if nombre.is_empty() { "Cuenta" } else { nombre };
        let base = slug(nombre);
        let mut id = base.clone();
        let mut n = 2;
        while self.buscar(&id).is_some() {
            id = format!("{base}-{n}");
            n += 1;
        }
        self.perfiles.push(Perfil {
            id: id.clone(),
            nombre: nombre.to_string(),
        });
        id
    }

    pub fn renombrar(&mut self, id: &str, nombre: &str) -> bool {
        let nombre = nombre.trim();
        match self.perfiles.iter_mut().find(|p| p.id == id) {
            Some(p) if !nombre.is_empty() => {
                p.nombre = nombre.to_string();
                true
            }
            _ => false,
        }
    }

    /// Quita una cuenta de la lista (la última no se puede quitar). Sus datos se borran aparte con
    /// [`Perfiles::borrar_datos`], cuando ya no hay pestañas suyas abiertas.
    pub fn quitar(&mut self, id: &str) -> bool {
        if self.perfiles.len() <= 1 {
            return false;
        }
        let antes = self.perfiles.len();
        self.perfiles.retain(|p| p.id != id);
        if self.ultimo == id {
            self.ultimo = self.perfiles[0].id.clone();
        }
        self.perfiles.len() != antes
    }

    /// Cookies, almacenamiento de las páginas, historial y marcadores de la cuenta.
    pub fn datos(&self, id: &str) -> PathBuf {
        self.base.join("perfiles").join(id)
    }

    /// La caché de la cuenta (se puede borrar sin perder nada).
    pub fn cache(&self, id: &str) -> PathBuf {
        crate::carpeta_cache().join("perfiles").join(id)
    }

    pub fn borrar_datos(&self, id: &str) {
        if !id.is_empty() && !id.contains('/') && !id.contains("..") {
            let _ = std::fs::remove_dir_all(self.datos(id));
            let _ = std::fs::remove_dir_all(self.cache(id));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuentas() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Perfiles::cargar(dir.path());
        assert_eq!(p.perfiles.len(), 1);
        assert_eq!(p.perfiles[0].inicial(), "P");
        assert_eq!(p.crear("Escuela de Música"), "escuela-de-musica");
        assert_eq!(p.crear("Escuela de Música"), "escuela-de-musica-2");
        assert_eq!(p.crear("  "), "cuenta");
        assert_eq!(slug("¡Ñoño!"), "nono");
        assert!(p.renombrar("cuenta", "Trabajo"));
        p.ultimo = "cuenta".into();
        p.guardar().unwrap();
        let mut q = Perfiles::cargar(dir.path());
        assert_eq!(q.perfiles.len(), 4);
        assert_eq!(q.buscar("cuenta").unwrap().nombre, "Trabajo");
        assert!(q.quitar("cuenta"));
        assert_eq!(q.ultimo, "personal");
        assert!(q.datos("personal").ends_with("perfiles/personal"));
        let mut solo = Perfiles::cargar(tempfile::tempdir().unwrap().path());
        assert!(!solo.quitar("personal"));
    }
}

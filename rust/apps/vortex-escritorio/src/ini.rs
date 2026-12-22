//! Lo justo de los archivos de configuración de KDE (KConfig): grupos `[Grupo]` (o anidados,
//! `[Colors:Header][Inactive]`) con líneas `clave=valor`. Se cambia una clave sin tocar lo demás del
//! archivo (comentarios, orden y lo que la persona haya puesto).

use std::fs;
use std::io;
use std::path::Path;

/// Pone `clave=valor` en `grupo` (el encabezado completo, con corchetes: `[General]`). Si el grupo no
/// existe se agrega al final; si la clave no está, va al final de su grupo.
pub fn poner(texto: &str, grupo: &str, clave: &str, valor: &str) -> String {
    let lineas: Vec<&str> = texto.lines().collect();
    let mut salida: Vec<String> = Vec::with_capacity(lineas.len() + 3);
    let mut en_grupo = false;
    let mut hecho = false;
    // Dónde termina el grupo (para meter la clave si no estaba): después de su última línea con algo.
    let mut fin_grupo: Option<usize> = None;
    for l in &lineas {
        let t = l.trim();
        if t.starts_with('[') {
            en_grupo = t == grupo;
            salida.push((*l).to_string());
            if en_grupo {
                fin_grupo = Some(salida.len());
            }
            continue;
        }
        if en_grupo && !hecho {
            if let Some((k, _)) = t.split_once('=')
                && k.trim() == clave
            {
                salida.push(format!("{clave}={valor}"));
                hecho = true;
                continue;
            }
            if !t.is_empty() {
                fin_grupo = Some(salida.len() + 1);
            }
        }
        salida.push((*l).to_string());
    }
    if !hecho {
        match fin_grupo {
            Some(i) => salida.insert(i, format!("{clave}={valor}")),
            None => {
                if salida.last().is_some_and(|l| !l.trim().is_empty()) {
                    salida.push(String::new());
                }
                salida.push(grupo.to_string());
                salida.push(format!("{clave}={valor}"));
            }
        }
    }
    let mut s = salida.join("\n");
    s.push('\n');
    s
}

/// Lee el valor de una clave (o `None`).
pub fn leer(texto: &str, grupo: &str, clave: &str) -> Option<String> {
    let mut en_grupo = false;
    for l in texto.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            en_grupo = t == grupo;
            continue;
        }
        if en_grupo
            && let Some((k, v)) = t.split_once('=')
            && k.trim() == clave
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

/// Un cambio de los `defaults` de un paquete de aspecto: `[archivo][grupo…]` y `clave=valor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cambio {
    pub archivo: String,
    pub grupo: String,
    pub clave: String,
    pub valor: String,
}

/// Lee `contents/defaults` de un paquete de aspecto de Plasma: el primer corchete es el archivo de
/// `~/.config` y el resto, el grupo (`[kwinrc][org.kde.kdecoration2]` → kwinrc, `[org.kde.kdecoration2]`).
pub fn leer_defaults(texto: &str) -> Vec<Cambio> {
    let mut cambios = Vec::new();
    let mut actual: Option<(String, String)> = None;
    for l in texto.lines() {
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(resto) = t.strip_prefix('[') {
            actual = resto.split_once(']').and_then(|(archivo, grupo)| {
                let grupo = grupo.trim();
                (!archivo.is_empty() && grupo.starts_with('['))
                    .then(|| (archivo.to_string(), grupo.to_string()))
            });
            continue;
        }
        if let (Some((archivo, grupo)), Some((k, v))) = (&actual, t.split_once('=')) {
            cambios.push(Cambio {
                archivo: archivo.clone(),
                grupo: grupo.clone(),
                clave: k.trim().to_string(),
                valor: v.trim().to_string(),
            });
        }
    }
    cambios
}

/// Aplica los cambios en los archivos de `config` (cada archivo se lee y se escribe una vez).
pub fn aplicar(config: &Path, cambios: &[Cambio]) -> io::Result<()> {
    let mut archivos: Vec<&str> = cambios.iter().map(|c| c.archivo.as_str()).collect();
    archivos.sort_unstable();
    archivos.dedup();
    fs::create_dir_all(config)?;
    for a in archivos {
        // Solo nombres de archivo de ~/.config: nada de rutas.
        if a.contains('/') || a.starts_with('.') {
            continue;
        }
        let ruta = config.join(a);
        let mut texto = vortex_core::config::leer_para_editar(&ruta)?;
        for c in cambios.iter().filter(|c| c.archivo == a) {
            texto = poner(&texto, &c.grupo, &c.clave, &c.valor);
        }
        vortex_core::config::escribir_seguro(&ruta, texto)?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cambia_agrega_y_respeta_lo_demas() {
        let t = "# mío\n[General]\nColorScheme=BreezeDark\nfont=Noto\n\n[KDE]\nwidgetStyle=Fusion\n";
        let t = poner(t, "[General]", "ColorScheme", "Vortex");
        assert!(t.contains("ColorScheme=Vortex\nfont=Noto"));
        assert!(t.starts_with("# mío\n"));
        let t = poner(&t, "[KDE]", "LookAndFeelPackage", "org.vortex.mac");
        assert!(t.contains("[KDE]\nwidgetStyle=Fusion\nLookAndFeelPackage=org.vortex.mac\n"));
        let t = poner(&t, "[Icons]", "Theme", "Papirus-Dark");
        assert!(t.ends_with("\n[Icons]\nTheme=Papirus-Dark\n"));
        // La clave nueva queda pegada a su grupo, no después de la línea en blanco.
        let t = poner(&t, "[General]", "menuFont", "Inter");
        assert!(t.contains("font=Noto\nmenuFont=Inter\n\n[KDE]"));
        assert_eq!(leer(&t, "[KDE]", "widgetStyle").as_deref(), Some("Fusion"));
        assert_eq!(leer(&t, "[KDE]", "nada"), None);
    }

    #[test]
    fn grupos_anidados() {
        let t = poner("", "[Colors:Header][Inactive]", "BackgroundNormal", "0,0,0");
        assert_eq!(t, "[Colors:Header][Inactive]\nBackgroundNormal=0,0,0\n");
        // Un grupo con el mismo comienzo no es el mismo grupo.
        let t = poner("[Colors:Header]\nA=1\n", "[Colors:Header][Inactive]", "A", "2");
        assert!(t.contains("[Colors:Header]\nA=1\n"));
        assert!(t.contains("[Colors:Header][Inactive]\nA=2\n"));
    }

    #[test]
    fn defaults_de_un_paquete_de_aspecto() {
        let d = "[kdeglobals][General]\nColorScheme=Vortex\n\n# x\n[kwinrc][org.kde.kdecoration2]\nlibrary=org.kde.breeze\n[malo]\nx=1\n";
        let c = leer_defaults(d);
        assert_eq!(c.len(), 2);
        assert_eq!(c[1].archivo, "kwinrc");
        assert_eq!(c[1].grupo, "[org.kde.kdecoration2]");
        assert_eq!(c[1].valor, "org.kde.breeze");

        let dir = tempfile::tempdir().unwrap();
        aplicar(dir.path(), &c).unwrap();
        let kwin = fs::read_to_string(dir.path().join("kwinrc")).unwrap();
        assert_eq!(
            leer(&kwin, "[org.kde.kdecoration2]", "library").as_deref(),
            Some("org.kde.breeze")
        );
    }
}

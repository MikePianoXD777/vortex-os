//! Descargas: a qué carpeta van, un nombre que no pise lo que ya está y los textos del panel
//! («62 % · 4,1 MB/s · 12 s»).

use std::path::{Path, PathBuf};

/// La carpeta de Descargas de la persona (la de `user-dirs.dirs`; si no, ~/Descargas o ~/Downloads).
pub fn carpeta(home: &Path, config: &Path) -> PathBuf {
    if let Ok(t) = std::fs::read_to_string(config.join("user-dirs.dirs")) {
        for l in t.lines() {
            if let Some(v) = l.trim().strip_prefix("XDG_DOWNLOAD_DIR=") {
                let v = v.trim().trim_matches('"');
                let ruta = match v.strip_prefix("$HOME") {
                    Some(r) => home.join(r.trim_start_matches('/')),
                    None => PathBuf::from(v),
                };
                if ruta.is_absolute() && ruta != home {
                    return ruta;
                }
            }
        }
    }
    for n in ["Descargas", "Downloads"] {
        if home.join(n).is_dir() {
            return home.join(n);
        }
    }
    home.join("Descargas")
}

/// Limpia el nombre que propone la página (sin rutas, sin empezar con punto, sin caracteres raros).
pub fn limpiar_nombre(nombre: &str) -> String {
    let base = nombre.rsplit(['/', '\\']).next().unwrap_or("");
    let limpio: String = base
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let limpio = limpio.trim().trim_start_matches('.').trim();
    let limpio: String = limpio.chars().take(200).collect();
    if limpio.is_empty() {
        "descarga".into()
    } else {
        limpio
    }
}

/// Una ruta en `carpeta` para `nombre` que no exista todavía: «foto.jpg», «foto (1).jpg», «foto (2).jpg»…
pub fn destino_libre(carpeta: &Path, nombre: &str) -> PathBuf {
    let nombre = limpiar_nombre(nombre);
    let primera = carpeta.join(&nombre);
    if !primera.exists() {
        return primera;
    }
    // «archivo.tar.gz» → base «archivo», extensión «.tar.gz».
    let (base, ext) = match nombre.find('.') {
        Some(i) if i > 0 => {
            let (b, e) = nombre.split_at(i);
            let e = if e.ends_with(".gz")
                || e.ends_with(".xz")
                || e.ends_with(".zst")
                || e.split('.').count() <= 2
            {
                e.to_string()
            } else {
                // «mi.foto.de.ayer.jpg»: solo la última.
                let j = nombre.rfind('.').unwrap_or(i);
                return siguiente_libre(carpeta, &nombre[..j], &nombre[j..]);
            };
            (b.to_string(), e)
        }
        _ => (nombre.clone(), String::new()),
    };
    siguiente_libre(carpeta, &base, &ext)
}

fn siguiente_libre(carpeta: &Path, base: &str, ext: &str) -> PathBuf {
    for n in 1.. {
        let r = carpeta.join(format!("{base} ({n}){ext}"));
        if !r.exists() {
            return r;
        }
    }
    unreachable!()
}

/// «2,3 MB», «840 KB», «1,2 GB» (con coma decimal, como se lee en México).
pub fn tamano(bytes: u64) -> String {
    const K: f64 = 1024.0;
    let b = bytes as f64;
    let (v, u) = if b < K {
        return format!("{bytes} B");
    } else if b < K * K {
        (b / K, "KB")
    } else if b < K * K * K {
        (b / (K * K), "MB")
    } else {
        (b / (K * K * K), "GB")
    };
    let txt = if v < 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    };
    format!("{} {u}", txt.replace('.', ","))
}

/// «12 s», «3 min», «1 h 5 min».
pub fn tiempo(seg: u64) -> String {
    match seg {
        0..=59 => format!("{seg} s"),
        60..=3599 => format!("{} min", seg.div_ceil(60)),
        _ => {
            let m = (seg % 3600) / 60;
            if m == 0 {
                format!("{} h", seg / 3600)
            } else {
                format!("{} h {m} min", seg / 3600)
            }
        }
    }
}

/// La línea de estado de una descarga en curso. `total` = 0 si no se sabe.
pub fn estado(recibido: u64, total: u64, bytes_por_seg: f64) -> String {
    let vel = if bytes_por_seg > 0.0 {
        format!("{}/s", tamano(bytes_por_seg as u64))
    } else {
        String::new()
    };
    if total == 0 {
        return [tamano(recibido), vel]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
    }
    let pct = (recibido.min(total) * 100 / total.max(1)).min(100);
    let mut partes = vec![format!("{pct} %")];
    if !vel.is_empty() {
        partes.push(vel);
        let falta = total.saturating_sub(recibido) as f64 / bytes_por_seg;
        partes.push(tiempo(falta.ceil() as u64));
    }
    partes.join(" · ")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(limpiar_nombre("../../.bashrc"), "bashrc");
        assert_eq!(limpiar_nombre("a:b?.pdf"), "a_b_.pdf");
        assert_eq!(limpiar_nombre(""), "descarga");
        std::fs::write(d.path().join("tarea.pdf"), "").unwrap();
        std::fs::write(d.path().join("tarea (1).pdf"), "").unwrap();
        assert_eq!(
            destino_libre(d.path(), "tarea.pdf"),
            d.path().join("tarea (2).pdf")
        );
        std::fs::write(d.path().join("x.tar.gz"), "").unwrap();
        assert_eq!(destino_libre(d.path(), "x.tar.gz"), d.path().join("x (1).tar.gz"));
        std::fs::write(d.path().join("mi.foto.de.ayer.jpg"), "").unwrap();
        assert_eq!(
            destino_libre(d.path(), "mi.foto.de.ayer.jpg"),
            d.path().join("mi.foto.de.ayer (1).jpg")
        );
        std::fs::write(d.path().join("LEEME"), "").unwrap();
        assert_eq!(destino_libre(d.path(), "LEEME"), d.path().join("LEEME (1)"));
        assert_eq!(destino_libre(d.path(), "nuevo.zip"), d.path().join("nuevo.zip"));
    }

    #[test]
    fn carpeta_de_descargas() {
        let home = tempfile::tempdir().unwrap();
        let cfg = home.path().join(".config");
        std::fs::create_dir_all(&cfg).unwrap();
        assert_eq!(carpeta(home.path(), &cfg), home.path().join("Descargas"));
        std::fs::write(cfg.join("user-dirs.dirs"), "XDG_DOWNLOAD_DIR=\"$HOME/Bajado\"\n").unwrap();
        assert_eq!(carpeta(home.path(), &cfg), home.path().join("Bajado"));
    }

    #[test]
    fn textos() {
        assert_eq!(tamano(512), "512 B");
        assert_eq!(tamano(2_411_725), "2,3 MB");
        assert_eq!(tamano(860_000), "840 KB");
        assert_eq!(tiempo(12), "12 s");
        assert_eq!(tiempo(125), "3 min");
        assert_eq!(tiempo(3900), "1 h 5 min");
        assert_eq!(estado(620, 1000, 0.0), "62 %");
        assert_eq!(
            estado(62 * 1024 * 1024, 100 * 1024 * 1024, 4.0 * 1024.0 * 1024.0),
            "62 % · 4,0 MB/s · 10 s"
        );
        assert_eq!(estado(2048, 0, 0.0), "2,0 KB");
    }
}

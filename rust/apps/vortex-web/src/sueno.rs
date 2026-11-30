//! Las pestañas que se duermen: una pestaña dormida cierra su página (y su memoria) y guarda solo la
//! dirección, el título y el historial de atrás/adelante; al tocarla, vuelve a cargar donde estaba.
//!
//! Cuándo se duerme depende de la RAM de la PC y de la presión de memoria del sistema (`/proc/pressure/memory`).
//! Nunca se duermen la pestaña que estás viendo, las que suenan ni las apps fijadas (WhatsApp, Discord:
//! tienen que seguir recibiendo mensajes).

/// Lo que importa de una pestaña para decidir si se duerme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EstadoPestana {
    pub activa: bool,
    pub fijada: bool,
    pub suena: bool,
    pub dormida: bool,
    /// Segundos desde la última vez que la viste.
    pub inactiva_seg: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Politica {
    /// A partir de cuántos segundos sin verla se duerme.
    pub dormir_seg: u64,
    /// Cuántas pestañas despiertas (sin contar fijadas ni la activa) se dejan como máximo.
    pub max_despiertas: usize,
    /// Cuántos procesos web se usan para las pestañas (las del mismo sitio van juntas).
    pub procesos: usize,
    /// Límite de memoria de cada proceso web para WebKit (MB): pasando de ahí libera cachés.
    pub limite_proceso_mb: u32,
}

/// La política según la RAM total (MB).
pub fn politica_para(ram_mb: u64) -> Politica {
    match ram_mb {
        0..=4_500 => Politica {
            dormir_seg: 5 * 60,
            max_despiertas: 2,
            procesos: 1,
            limite_proceso_mb: 450,
        },
        // Las de 8 GB ven entre 7 y 8 GB (la gráfica integrada se queda con una parte).
        4_501..=8_600 => Politica {
            dormir_seg: 10 * 60,
            max_despiertas: 4,
            procesos: 2,
            limite_proceso_mb: 700,
        },
        8_601..=17_000 => Politica {
            dormir_seg: 20 * 60,
            max_despiertas: 8,
            procesos: 4,
            limite_proceso_mb: 1500,
        },
        _ => Politica {
            dormir_seg: 45 * 60,
            max_despiertas: 16,
            procesos: 6,
            limite_proceso_mb: 2500,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Presion {
    Normal,
    Media,
    Alta,
}

/// `/proc/pressure/memory` → presión. «some» = algún proceso esperó memoria; «full» = todos.
pub fn leer_presion(texto: &str) -> Presion {
    let avg10 = |tipo: &str| -> f64 {
        texto
            .lines()
            .find(|l| l.starts_with(tipo))
            .and_then(|l| l.split_whitespace().find_map(|c| c.strip_prefix("avg10=")))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0)
    };
    let (some, full) = (avg10("some"), avg10("full"));
    if some >= 20.0 || full >= 5.0 {
        Presion::Alta
    } else if some >= 5.0 {
        Presion::Media
    } else {
        Presion::Normal
    }
}

pub fn presion_actual() -> Presion {
    std::fs::read_to_string("/proc/pressure/memory")
        .map(|t| leer_presion(&t))
        .unwrap_or(Presion::Normal)
}

/// MemTotal de `/proc/meminfo`, en MB.
pub fn leer_ram_mb(meminfo: &str) -> u64 {
    meminfo
        .lines()
        .find(|l| l.starts_with("MemTotal:"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse::<u64>().ok())
        .map(|kb| kb / 1024)
        .unwrap_or(8_000)
}

pub fn ram_mb() -> u64 {
    std::fs::read_to_string("/proc/meminfo")
        .map(|t| leer_ram_mb(&t))
        .unwrap_or(8_000)
}

/// Qué pestañas dormir ahora (índices), de la más olvidada a la más reciente.
pub fn a_dormir(pestanas: &[EstadoPestana], pol: &Politica, presion: Presion) -> Vec<usize> {
    let umbral = match presion {
        Presion::Normal => pol.dormir_seg,
        Presion::Media => pol.dormir_seg / 3,
        Presion::Alta => 30,
    };
    let mut candidatas: Vec<usize> = (0..pestanas.len())
        .filter(|&i| {
            let p = pestanas[i];
            !p.activa && !p.fijada && !p.suena && !p.dormida
        })
        .collect();
    // La más olvidada primero.
    candidatas.sort_by(|&a, &b| pestanas[b].inactiva_seg.cmp(&pestanas[a].inactiva_seg));
    let mut fuera: Vec<usize> = candidatas
        .iter()
        .copied()
        .filter(|&i| pestanas[i].inactiva_seg >= umbral)
        .collect();
    // Demasiadas despiertas: se duermen las más olvidadas aunque no hayan llegado al tiempo
    // (pero no una que acabas de dejar hace menos de un minuto).
    let despiertas = candidatas.len() - fuera.len();
    let tope = match presion {
        Presion::Alta => 0,
        Presion::Media => pol.max_despiertas / 2,
        Presion::Normal => pol.max_despiertas,
    };
    if despiertas > tope {
        let sobran = despiertas - tope;
        let extra: Vec<usize> = candidatas
            .iter()
            .copied()
            .filter(|i| !fuera.contains(i) && pestanas[*i].inactiva_seg >= 60)
            .take(sobran)
            .collect();
        fuera.extend(extra);
    }
    fuera
}

/// A qué grupo de proceso va una pestaña nueva: con las del mismo sitio si hay; si no, al grupo con
/// menos pestañas. `ocupados` = (grupo, dominio) de las pestañas despiertas.
pub fn elegir_grupo(dominio: &str, ocupados: &[(usize, String)], grupos: usize) -> usize {
    let grupos = grupos.max(1);
    if let Some((g, _)) = ocupados.iter().find(|(g, d)| d == dominio && *g < grupos) {
        return *g;
    }
    let mut cuenta = vec![0usize; grupos];
    for (g, _) in ocupados {
        if *g < grupos {
            cuenta[*g] += 1;
        }
    }
    (0..grupos).min_by_key(|&g| (cuenta[g], g)).unwrap_or(0)
}

/// La memoria (PSS, en KB) de todos los procesos que cuelgan de `padre`, a cualquier profundidad: los
/// procesos web de WebKit van dentro de bwrap, así que no son hijos directos.
pub fn memoria_procesos_web(padre: u32) -> u64 {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return 0;
    };
    let mut pares = Vec::new();
    for e in dir.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        if let Some(ppid) = std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .ok()
            .and_then(|t| leer_ppid(&t))
        {
            pares.push((pid, ppid));
        }
    }
    descendientes(padre, &pares).into_iter().map(pss_kb).sum()
}

/// El padre en el texto de `/proc/PID/stat` (el nombre puede tener espacios y paréntesis).
fn leer_ppid(stat: &str) -> Option<u32> {
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

/// Los descendientes de `raiz` (sin ella) en una lista de (pid, padre).
pub fn descendientes(raiz: u32, pares: &[(u32, u32)]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut pendientes = vec![raiz];
    while let Some(p) = pendientes.pop() {
        for &(pid, ppid) in pares {
            if ppid == p && pid != raiz && !out.contains(&pid) {
                out.push(pid);
                pendientes.push(pid);
            }
        }
    }
    out
}

pub fn pss_kb(pid: u32) -> u64 {
    std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup"))
        .ok()
        .and_then(|t| {
            t.lines()
                .find(|l| l.starts_with("Pss:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(inactiva: u64) -> EstadoPestana {
        EstadoPestana {
            inactiva_seg: inactiva,
            ..Default::default()
        }
    }

    #[test]
    fn politica_por_ram() {
        assert_eq!(politica_para(3_800).procesos, 1);
        assert_eq!(politica_para(7_149).max_despiertas, 4);
        assert_eq!(politica_para(31_000).procesos, 6);
        assert_eq!(leer_ram_mb("MemTotal:        7320576 kB\nMemFree: 1 kB"), 7149);
    }

    #[test]
    fn quien_se_duerme() {
        let pol = politica_para(7_149);
        let mut ps = vec![p(3600), p(30), p(700), p(5000), p(900)];
        ps[3].fijada = true;
        ps[4].suena = true;
        ps.push(EstadoPestana {
            activa: true,
            inactiva_seg: 9999,
            ..Default::default()
        });
        ps.push(EstadoPestana {
            dormida: true,
            inactiva_seg: 9999,
            ..Default::default()
        });
        assert_eq!(a_dormir(&ps, &pol, Presion::Normal), vec![0, 2]);
        // Con presión alta se duerme todo lo que lleve 30 s o más sin verse.
        assert_eq!(a_dormir(&ps, &pol, Presion::Alta), vec![0, 2, 1]);
    }

    #[test]
    fn tope_de_despiertas() {
        let pol = politica_para(7_149); // 4 despiertas
        let ps: Vec<_> = [100, 200, 300, 400, 500, 600, 20].into_iter().map(p).collect();
        // 7 candidatas, ninguna llegó a 10 min: se duermen las 3 más olvidadas.
        assert_eq!(a_dormir(&ps, &pol, Presion::Normal), vec![5, 4, 3]);
    }

    #[test]
    fn presion() {
        let normal =
            "some avg10=0.00 avg60=0.00 avg300=0.00 total=1\nfull avg10=0.00 avg60=0.00 avg300=0.00 total=1";
        let media =
            "some avg10=7.50 avg60=0.00 avg300=0.00 total=1\nfull avg10=1.00 avg60=0.00 avg300=0.00 total=1";
        let alta =
            "some avg10=40.0 avg60=0.00 avg300=0.00 total=1\nfull avg10=32.0 avg60=0.00 avg300=0.00 total=1";
        assert_eq!(leer_presion(normal), Presion::Normal);
        assert_eq!(leer_presion(media), Presion::Media);
        assert_eq!(leer_presion(alta), Presion::Alta);
        assert_eq!(leer_presion(""), Presion::Normal);
    }

    #[test]
    fn grupos() {
        let ocupados = vec![
            (0, "youtube.com".to_string()),
            (0, "google.com".into()),
            (1, "discord.com".into()),
        ];
        assert_eq!(elegir_grupo("youtube.com", &ocupados, 2), 0);
        assert_eq!(elegir_grupo("wikipedia.org", &ocupados, 2), 1);
        assert_eq!(elegir_grupo("x.com", &[], 2), 0);
        assert_eq!(elegir_grupo("x.com", &ocupados, 1), 0);
    }

    #[test]
    fn descendientes_a_cualquier_profundidad() {
        // 10 → bwrap 20 → WebKitWebProcess 30; 10 → 40 (red); 50 es de otro.
        let pares = [(20, 10), (30, 20), (40, 10), (50, 1), (60, 30)];
        let mut d = descendientes(10, &pares);
        d.sort();
        assert_eq!(d, vec![20, 30, 40, 60]);
        assert_eq!(leer_ppid("123 (Web Content (x)) S 77 1 1"), Some(77));
    }
}

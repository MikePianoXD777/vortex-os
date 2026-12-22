//! Cuánta RAM usa el escritorio (Mike: «que ahí aparezca cuánto consume cada escritorio»): la suma del
//! PSS (la parte de la memoria que le toca a cada proceso, sin contar dos veces lo compartido) de todos tus
//! procesos. Así se midieron los de `estilos::ESTILOS` en la VM, recién entrado y sin apps abiertas.

use std::fs;
use std::path::Path;

/// Tu usuario (el número), de `/proc/self/status`.
pub fn mi_uid(proc_: &Path) -> Option<u32> {
    uid_de(&fs::read_to_string(proc_.join("self/status")).ok()?)
}

fn uid_de(status: &str) -> Option<u32> {
    status
        .lines()
        .find_map(|l| l.strip_prefix("Uid:"))
        .and_then(|r| r.split_whitespace().next())
        .and_then(|u| u.parse().ok())
}

pub(crate) fn pss_kb(smaps_rollup: &str) -> u64 {
    smaps_rollup
        .lines()
        .find_map(|l| l.strip_prefix("Pss:"))
        .and_then(|r| r.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// El PSS (en KB) de todos los procesos de `uid`.
pub fn pss_de_usuario(proc_: &Path, uid: u32) -> u64 {
    let Ok(es) = fs::read_dir(proc_) else { return 0 };
    let mut total = 0;
    for e in es.flatten() {
        let n = e.file_name();
        if !n.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let p = e.path();
        if fs::read_to_string(p.join("status")).ok().and_then(|s| uid_de(&s)) != Some(uid) {
            continue;
        }
        total += fs::read_to_string(p.join("smaps_rollup"))
            .map(|t| pss_kb(&t))
            .unwrap_or(0);
    }
    total
}

/// Lo que usas ahora, en MB.
pub fn ahora_mb() -> u64 {
    let p = Path::new("/proc");
    mi_uid(p).map(|u| pss_de_usuario(p, u) / 1024).unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn suma_solo_lo_tuyo() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let proceso = |pid: &str, uid: u32, pss: u64| {
            let dir = p.join(pid);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("status"),
                format!("Name:\tx\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\n"),
            )
            .unwrap();
            fs::write(
                dir.join("smaps_rollup"),
                format!("Rss:  999 kB\nPss:  {pss} kB\n"),
            )
            .unwrap();
        };
        proceso("10", 1000, 2048);
        proceso("11", 1000, 1024);
        proceso("12", 0, 50_000);
        fs::create_dir_all(p.join("self")).unwrap();
        fs::write(p.join("self/status"), "Uid:\t1000\t1000\t1000\t1000\n").unwrap();
        assert_eq!(mi_uid(p), Some(1000));
        assert_eq!(pss_de_usuario(p, 1000), 3072);
    }
}

//! vortex-bench-rs por fuera, como lo corre la persona: comparar dos mediciones (la salida esperada la dio el
//! vortex-bench de Python con los mismos archivos) y medir con un /proc falso (VORTEX_BENCH_PROC).

use std::path::Path;
use std::process::Command;

fn bench(args: &[&str], proc: Option<&Path>) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_vortex-bench-rs"));
    c.args(args)
        .env("XDG_CURRENT_DESKTOP", "Hyprland")
        .env("PATH", "/nada");
    if let Some(p) = proc {
        c.env("VORTEX_BENCH_PROC", p);
    }
    let o = c.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into(),
        String::from_utf8_lossy(&o.stderr).into(),
    )
}

#[test]
fn comparar_como_el_de_python() {
    let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let a = d.join("a.json");
    let b = d.join("b.json");
    let (c, salida, _) = bench(&["--comparar", a.to_str().unwrap(), b.to_str().unwrap()], None);
    assert_eq!(c, 0);
    assert_eq!(
        salida,
        std::fs::read_to_string(d.join("comparar-esperado.txt")).unwrap()
    );
    let (c, _, err) = bench(&["--comparar", a.to_str().unwrap()], None);
    assert_eq!(
        (c, err.trim()),
        (1, "uso: vortex-bench --comparar ANTES.json DESPUES.json")
    );
}

fn proceso(proc: &Path, pid: u32, nombre: &str, pss_kb: Option<u64>, rss_kb: u64) {
    let d = proc.join(pid.to_string());
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("comm"), format!("{nombre}\n")).unwrap();
    std::fs::write(d.join("cmdline"), format!("/usr/bin/{nombre}\0--x\0")).unwrap();
    std::fs::write(d.join("stat"), format!("{pid} ({nombre}) S 1 {pid} {pid} 0")).unwrap();
    std::fs::write(
        d.join("status"),
        format!("Name:\t{nombre}\nVmRSS:\t{rss_kb} kB\n"),
    )
    .unwrap();
    if let Some(p) = pss_kb {
        std::fs::write(
            d.join("smaps_rollup"),
            format!("Rss: {rss_kb} kB\nPss:       {p} kB\n"),
        )
        .unwrap();
    }
}

#[test]
fn medir_con_un_proc_falso() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    std::fs::write(p.join("meminfo"), "MemTotal: 8192000 kB\nMemFree: 4096000 kB\nMemAvailable: 6144000 kB\nBuffers: 102400 kB\nCached: 1024000 kB\nShmem: 51200 kB\nSReclaimable: 102400 kB\n").unwrap();
    proceso(p, 100, "Hyprland", Some(102400), 200000);
    proceso(p, 200, "qs", None, 51200); // sin smaps_rollup: su RSS
    proceso(p, 300, "pipewire", Some(10240), 20000);
    proceso(p, 301, "pipewire", Some(5120), 20000);
    proceso(p, 400, "firefox", Some(512000), 600000); // no es del escritorio
    // comm cortado a 15: se usa el nombre de cmdline
    proceso(p, 500, "xdg-desktop-portal-hyprland", Some(2048), 4000);
    std::fs::write(p.join("500/comm"), "xdg-desktop-por\n").unwrap();
    let (c, s, _) = bench(&[], Some(p));
    assert_eq!(c, 0);
    assert!(
        s.contains("  RAM usada en reposo (total − disponible)   2000 MB\n"),
        "{s}"
    );
    assert!(
        s.contains("  RAM ocupada en reposo (como htop)          2850 MB\n"),
        "{s}"
    );
    assert!(
        s.contains("  RAM del escritorio                         167.0 MB\n"),
        "{s}"
    );
    assert!(
        s.contains("  Procesos                                   6\n"),
        "{s}"
    );
    assert!(
        s.contains("  Arranque (kernel+initrd+usuario)           ?\n"),
        "{s}"
    );
    assert!(s.contains("\n  RAM del escritorio por proceso:\n    Hyprland                       100.0 MB\n    qs                             50.0 MB\n    pipewire                       15.0 MB\n    xdg-desktop-portal-hyprland    2.0 MB\n"), "{s}");
    let (_, j, _) = bench(&["--json"], Some(p));
    let claves: Vec<&str> = j
        .lines()
        .filter(|l| l.starts_with("  \""))
        .map(|l| l.trim().split('"').nth(1).unwrap())
        .collect();
    assert_eq!(
        claves,
        [
            "fecha",
            "distro",
            "kernel",
            "planificador",
            "escritorio",
            "ram_total_mb",
            "ram_usada_mb",
            "ram_ocupada_mb",
            "ram_escritorio_mb",
            "ram_sesion_mb",
            "ram_sesion_detalle",
            "ram_escritorio_detalle",
            "procesos",
            "servicios_sistema",
            "servicios_usuario",
            "paquetes",
            "arranque_s",
            "firmware_loader_s",
            "disco_usado_gb"
        ]
    );
    assert!(
        j.contains("\"ram_escritorio_detalle\": {\n    \"Hyprland\": 100.0,\n    \"qs\": 50.0,"),
        "{j}"
    );
    assert!(j.contains("\"escritorio\": \"Hyprland\",") && j.contains("\"arranque_s\": null,"));
    let v: serde_json::Value = serde_json::from_str(&j).unwrap();
    assert_eq!(v["ram_total_mb"], 8000);
    let casa = t.path().join("estado");
    let o = Command::new(env!("CARGO_BIN_EXE_vortex-bench-rs"))
        .args(["--guardar"])
        .env("VORTEX_BENCH_PROC", p)
        .env("XDG_STATE_HOME", &casa)
        .output()
        .unwrap();
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(s.contains("\nGuardado en "), "{s}");
    let guardados: Vec<_> = std::fs::read_dir(casa.join("vortex/bench"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(guardados.len(), 1);
    assert!(guardados[0].file_name().to_string_lossy().ends_with(".json"));
}

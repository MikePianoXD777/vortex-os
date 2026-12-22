//! vortex-ia-rs por fuera, con programas, /proc y /sys/class/drm falsos (la prueba larga es pruebas/ia.sh, que pasó
//! igual con el de Python y con este).

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Pc(tempfile::TempDir);

impl Pc {
    /// Una PC con 16 GB de RAM y una RTX 3080 de 10 GB (8.6 de CUDA).
    fn nueva() -> Self {
        let p = Self(tempfile::tempdir().unwrap());
        p.poner(
            "proc/meminfo",
            "MemTotal: 16777216 kB\nMemAvailable: 12000000 kB\n",
        );
        p.programa("nvidia-smi", "case \"$*\" in *compute_cap*) echo 8.6 ;; *) echo 'NVIDIA GeForce RTX 3080, 10240, 8000' ;; esac");
        p.programa("lspci", "echo '01:00.0 VGA compatible controller [0300]: NVIDIA Corporation GA102 [GeForce RTX 3080] [10de:2216]'");
        p.programa("ollama", "exit 1");
        p.programa("df", "printf 'h\\n/dev/x 900000 1 50000 50%% /\\n'");
        p.programa(
            "pacman",
            "case \"$1$2\" in -Qollama) ;; -Sp*) printf 'cuda 2600000000\\nollama-cuda 402502933\\n' ;; \
             -Si*) printf 'Installed Size  : 5.20 GiB\\n' ;; *) exit 1 ;; esac",
        );
        p
    }

    fn ruta(&self, r: &str) -> PathBuf {
        self.0.path().join(r)
    }

    fn poner(&self, r: &str, t: &str) {
        std::fs::create_dir_all(self.ruta(r).parent().unwrap()).unwrap();
        std::fs::write(self.ruta(r), t).unwrap();
    }

    fn programa(&self, nombre: &str, t: &str) {
        let r = format!("bin/{nombre}");
        self.poner(&r, &format!("#!/bin/sh\n{t}\n"));
        std::fs::set_permissions(self.ruta(&r), std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn orden(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_vortex-ia-rs"));
        c.args(args)
            .env("PATH", format!("{}:/usr/bin:/bin", self.ruta("bin").display()))
            .env("VORTEX_IA_PROC", self.ruta("proc"))
            .env("VORTEX_IA_DRM", self.ruta("drm"))
            .env("XDG_STATE_HOME", self.ruta("estado"))
            .env("XDG_RUNTIME_DIR", self.ruta("run"))
            .env("VORTEX_IA_INTERVALO", "0.05")
            .env("VORTEX_IA_GRACIA", "0.1")
            .stdin(Stdio::null());
        c
    }

    fn ia(&self, args: &[&str]) -> (i32, String, String) {
        let o = self.orden(args).output().unwrap();
        let t = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        (o.status.code().unwrap_or(-1), t(&o.stdout), t(&o.stderr))
    }

    fn marca(&self) -> Option<String> {
        std::fs::read_to_string(self.ruta("estado/vortex/ia-motor")).ok()
    }
}

#[test]
fn modelos_y_su_json() {
    let p = Pc::nueva();
    let (c, s, _) = p.ia(&["modelos"]);
    assert_eq!(c, 0);
    assert!(
        s.starts_with(
            "Tu gráfica: RTX 3080 con 10 GB (7.8 GB libres ahora). Tienes 16 GB de RAM.\nTe recomiendo: Qwen 3.5 9B \
             (qwen3.5:9b, 6.6 GB): cabe entero en la gráfica. Para bajarlo: ollama pull qwen3.5:9b\n"
        ),
        "{s}"
    );
    assert!(
        s.contains("\n  - Llama 3.2 3B     llama3.2:3b         2 GB   chico y rápido\n"),
        "{s}"
    );
    let (_, s, _) = p.ia(&["modelos", "--json"]);
    assert!(
        s.starts_with(
            "{\n  \"maquina\": {\n    \"gpu\": {\n      \"tipo\": \"nvidia\",\n      \"nombre\": \"RTX 3080\",\n      \
             \"vram_gb\": 10.0,\n      \"libre_gb\": 7.8125,\n      \"cc\": 8.6,\n"
        ),
        "{s}"
    );
    assert!(s.ends_with("  \"otros\": [],\n  \"recomendado\": \"qwen3.5:9b\",\n  \"ollama\": false\n}\n"));
}

#[test]
fn motor_pregunta_una_vez_e_instala_con_pkexec() {
    let p = Pc::nueva();
    let (c, s, _) = p.ia(&["motor", "--pendiente"]);
    assert_eq!(c, 0);
    assert_eq!(
        s,
        "{\"preguntar\": true, \"texto\": \"Tu RTX 3080 corre tus modelos más rápido con CUDA, el motor de NVIDIA. Hay \
         que bajar 2.8 GB (ocupa 5.2 GB). ¿Lo cambio?\"}\n"
    );
    p.programa("pkexec", "exit 126");
    assert_eq!((p.ia(&["motor", "--si"]).0, p.marca()), (2, None));
    p.programa("pkexec", "exit 1");
    assert_eq!(
        (p.ia(&["motor", "--si"]).0, p.marca().as_deref()),
        (1, Some("fallo\n"))
    );
    p.programa("pkexec", &format!("echo \"$*\" >'{}'", p.ruta("orden").display()));
    let (c, s, _) = p.ia(&["motor", "--si"]);
    assert_eq!((c, p.marca().as_deref()), (0, Some("cuda\n")));
    assert!(s.ends_with("Listo: Ollama usa CUDA.\n"), "{s}");
    assert_eq!(
        std::fs::read_to_string(p.ruta("orden")).unwrap(),
        "pacman -S --needed --noconfirm ollama-cuda\n"
    );
    assert_eq!(p.ia(&["motor", "--pendiente"]).1, "{\"preguntar\": false}\n");
}

#[test]
fn vigilar_avisa_una_vez_por_modelo_y_termina() {
    let p = Pc::nueva();
    let cuenta = p.ruta("cuenta");
    p.programa(
        "ollama",
        &format!(
            "echo x >>'{0}'; echo NAME; [ $(wc -l <'{0}') -gt 4 ] || echo 'llama3.1:8b 46 6.9 GB 45%/55% CPU/GPU 8192'",
            cuenta.display()
        ),
    );
    p.programa(
        "notify-send",
        &format!("for a; do echo \"$a\"; done >>'{}'", p.ruta("aviso").display()),
    );
    assert_eq!(p.ia(&["vigilar"]).0, 0);
    let a = std::fs::read_to_string(p.ruta("aviso")).unwrap();
    assert_eq!(a.matches("La IA va lenta").count(), 1, "{a}");
    assert!(a.contains("va lento (45 % en el procesador). Cierra lo que use la gráfica o prueba uno más chico: qwen2.5:7b.\n"), "{a}");
    assert!(p.ruta("run/vortex-ia-vigilar.lock").exists());
}

#[test]
fn sin_orden_dice_como_se_usa() {
    let (c, s, e) = Pc::nueva().ia(&[]);
    assert_eq!((c, &*s), (2, ""));
    assert!(e.starts_with("uso: vortex-ia motor"), "{e}");
}

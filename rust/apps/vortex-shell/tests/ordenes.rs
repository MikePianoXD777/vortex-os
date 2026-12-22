//! Las órdenes de `vortex-shell-rs` como las llama el shell, en carpetas temporales. Las de la música están en
//! `pruebas/musica.sh` y las de los colores en las apps en `shell/install/tests/apptheme_test.py`.

use std::path::Path;
use std::process::{Command, Output};
use vortex_core::json::{J, cargar};

fn correr(args: &[&str], dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vortex-shell-rs"))
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .output()
        .unwrap()
}

fn json(o: &Output) -> J {
    cargar(std::str::from_utf8(&o.stdout).unwrap()).unwrap()
}

#[test]
fn instalado_por_paquete_no_busca_version_nueva() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::create_dir_all(d.join("shell/src")).unwrap();
    std::fs::create_dir_all(d.join("estado")).unwrap();
    std::fs::write(d.join("shell/package-managed"), "pacman\n").unwrap();
    std::fs::write(d.join("estado/version"), "SERPANTINUM_VERSION=\"2.4.0\"\n").unwrap();
    let base = ["--src", "shell/src", "updater", "--state-dir", "estado"];
    let con = |mas: &[&str]| correr(&[&base[..], mas].concat(), d);

    assert!(con(&["--save-notified", "2.5.0"]).stdout.is_empty());
    assert_eq!(con(&["--delay"]).stdout, b"0\n"); // nunca ha consultado
    assert_eq!(
        con(&[]).stdout,
        b"{\"local\": \"2.4.0\", \"remote\": \"2.4.0\", \"has_update\": false, \"last_notified\": \"2.5.0\"}\n"
    );
    let falta: i64 = String::from_utf8(con(&["--delay"]).stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!((3_500_000..=3_600_000).contains(&falta), "{falta}");
}

#[test]
fn temas_en_orden_con_separadores() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    for c in ["sistema", "tuyos"] {
        std::fs::create_dir(d.join(c)).unwrap();
    }
    let tema = |donde: &str, nombre: &str, base: &str| {
        let j = format!(r##"{{"name": "{nombre}", "colors": {{"base": "{base}", "blue": "#3366ff"}}}}"##);
        std::fs::write(d.join(donde).join(format!("{nombre}.json")), j).unwrap();
    };
    tema("sistema", "Claro", "#eeeeee");
    tema("sistema", "Negro", "#000000");
    tema("sistema", "Azul", "#1a2f6b");
    tema("sistema", "Matugen", "#101010");
    tema("tuyos", "Mío", "#ff0000");
    std::fs::write(d.join("sistema/roto.json"), "{").unwrap();
    let orden = || -> Vec<String> {
        let j = json(&correr(&["temas", "sistema", "tuyos", "cache/temas.json"], d));
        let nombre = |x: &J| x.get("name").and_then(J::texto).unwrap_or("-").to_string();
        j.lista().unwrap().iter().map(nombre).collect()
    };
    let esperado = ["Mío", "-", "Matugen", "-", "Negro", "-", "Claro", "-", "Azul"];
    assert_eq!(orden(), esperado);
    let cache = std::fs::read(d.join("cache/temas.json")).unwrap();
    assert_eq!(orden(), esperado); // ahora con lo guardado
    assert_eq!(std::fs::read(d.join("cache/temas.json")).unwrap(), cache);
}

#[test]
fn sin_orden_dice_como_se_usa() {
    let t = tempfile::tempdir().unwrap();
    let o = correr(&[], t.path());
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).starts_with("uso: vortex-shell-rs"));
}

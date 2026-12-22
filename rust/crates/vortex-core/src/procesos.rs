//! Correr otros programas con límite de tiempo (el `subprocess.run(..., timeout=…)` de Python) y buscarlos en el
//! PATH (`shutil.which`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Dónde está un programa en el PATH, o nada.
pub fn cual(programa: &str) -> Option<PathBuf> {
    cual_en(programa, &std::env::var_os("PATH")?)
}

/// Lo mismo, en otra lista de carpetas (separadas como el PATH).
pub fn cual_en(programa: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    if programa.is_empty() {
        return None;
    }
    if programa.contains('/') {
        let p = PathBuf::from(programa);
        return es_ejecutable(&p).then_some(p);
    }
    std::env::split_paths(path)
        .map(|d| d.join(programa))
        .find(|p| es_ejecutable(p))
}

#[cfg(unix)]
fn es_ejecutable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn es_ejecutable(p: &Path) -> bool {
    p.is_file()
}

fn leer_aparte(tubo: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(mut t) = tubo {
            let _ = t.read_to_end(&mut b);
        }
        let _ = tx.send(b);
    });
    rx
}

/// Corre la orden y junta lo que escribe. Nada si no arranca o si se pasa del tiempo (entonces la mata). La entrada
/// es la de este proceso, salvo que la orden diga otra.
pub fn correr(orden: &mut Command, limite: Duration) -> Option<Output> {
    let mut hijo = orden.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
    let fin = Instant::now() + limite;
    let (so, se) = (leer_aparte(hijo.stdout.take()), leer_aparte(hijo.stderr.take()));
    let queda = || fin.saturating_duration_since(Instant::now());
    // Primero las salidas (se cierran cuando termina) y luego el código, todo dentro del mismo límite.
    if let (Ok(stdout), Ok(stderr)) = (so.recv_timeout(queda()), se.recv_timeout(queda())) {
        loop {
            match hijo.try_wait() {
                Ok(Some(status)) => {
                    return Some(Output {
                        status,
                        stdout,
                        stderr,
                    });
                }
                Ok(None) if !queda().is_zero() => std::thread::sleep(Duration::from_millis(2)),
                _ => break,
            }
        }
    }
    let _ = hijo.kill();
    let _ = hijo.wait();
    None
}

#[cfg(all(test, unix))]
mod pruebas {
    use super::*;

    #[test]
    fn corre_y_junta_la_salida() {
        let o = correr(
            Command::new("sh").args(["-c", "echo hola; echo mal >&2; exit 3"]),
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(
            (o.status.code(), &o.stdout[..], &o.stderr[..]),
            (Some(3), &b"hola\n"[..], &b"mal\n"[..])
        );
        assert!(correr(&mut Command::new("/no/existe"), Duration::from_secs(1)).is_none());
    }

    #[test]
    fn se_pasa_del_tiempo() {
        let antes = Instant::now();
        assert!(correr(Command::new("sleep").arg("20"), Duration::from_millis(100)).is_none());
        assert!(antes.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn busca_en_el_path() {
        assert!(cual("sh").is_some());
        assert!(cual("no-existe-este-programa").is_none() && cual("").is_none());
    }
}

//! Lo que comparten las pruebas: compilar un programa de Vex y correrlo.
#![allow(dead_code)]

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static CONTADOR: AtomicUsize = AtomicUsize::new(0);

pub fn carpeta() -> PathBuf {
    let d = std::env::temp_dir().join(format!("vex-pruebas-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub struct Salida {
    pub stdout: String,
    pub stderr: String,
    pub codigo: i32,
}

/// Compila y corre `fuente`, pasándole `entrada` por el teclado.
pub fn correr(fuente: &str, entrada: &str) -> Salida {
    let n = CONTADOR.fetch_add(1, Ordering::SeqCst);
    let exe = carpeta().join(format!("prog{n}"));
    match vex::compilador::compilar("prueba.vx", fuente, &exe) {
        Ok(()) => {}
        Err(vex::compilador::Fallo::Programa(d)) => {
            panic!(
                "no compiló:\n{}",
                vex::diag::mostrar(&d, "prueba.vx", fuente, false)
            )
        }
        Err(vex::compilador::Fallo::Sistema(m)) => panic!("{m}"),
    }
    let mut hijo = Command::new(&exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    hijo.stdin.take().unwrap().write_all(entrada.as_bytes()).unwrap();
    // Se lee en hilos aparte y con un límite de tiempo: un programa que se cuelga no traba las pruebas.
    let mut so = hijo.stdout.take().unwrap();
    let mut se = hijo.stderr.take().unwrap();
    let h1 = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = so.read_to_end(&mut v);
        v
    });
    let h2 = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = se.read_to_end(&mut v);
        v
    });
    let limite = Instant::now() + Duration::from_secs(60);
    let estado = loop {
        if let Some(st) = hijo.try_wait().unwrap() {
            break st;
        }
        if Instant::now() > limite {
            let _ = hijo.kill();
            panic!("el programa tardó más de 60 s:\n{fuente}");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let out_stdout = h1.join().unwrap();
    let out_stderr = h2.join().unwrap();
    let _ = std::fs::remove_file(&exe);
    Salida {
        stdout: String::from_utf8_lossy(&out_stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out_stderr).into_owned(),
        codigo: estado.code().unwrap_or(-1),
    }
}

/// Compila y corre, y devuelve lo que escribió (falla si el programa falla).
pub fn salida(fuente: &str) -> String {
    let s = correr(fuente, "");
    assert_eq!(s.codigo, 0, "el programa falló:\n{}", s.stderr);
    s.stdout
}

/// El error de compilación de `fuente` (falla si compila).
pub fn error(fuente: &str) -> vex::Diag {
    match vex::compilar_a_c("prueba.vx", fuente) {
        Ok(_) => panic!("debía dar un error y compiló:\n{fuente}"),
        Err(d) => d,
    }
}

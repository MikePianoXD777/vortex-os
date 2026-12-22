//! Correr programas y comandos con la salida en vivo.
//!
//! Todo pasa en hilos aparte: la ventana recibe [`Evento`]s por una función que le da quien llama. Cada
//! proceso va en su propio grupo, así «Detener» también termina lo que él haya abierto (un `go run`
//! compila y luego corre otro programa). La salida se pide con búfer por línea (`stdbuf -oL`), para que
//! un programa de C o de Vex no se guarde lo que escribe hasta terminar.

use crate::lenguajes::{self, ComoCorrer};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Lo que va pasando mientras corre un programa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evento {
    /// Lo que se va a correr (para mostrarlo arriba de la salida).
    Inicio(String),
    /// Un pedazo de salida (`error` = salió por stderr).
    Salida { texto: String, error: bool },
    /// Terminó. `codigo` = `None` si lo detuvieron.
    Termino { codigo: Option<i32>, ms: u128 },
}

pub type Enviar = Arc<dyn Fn(Evento) + Send + Sync>;

/// Lo más que se guarda de la salida que todavía no pinta la ventana (es lo que enseña el panel).
pub const MAX_EN_ESPERA: usize = 200_000;

/// Mete un evento en el buzón de la ventana. Un programa que escribe sin parar (`while True: print`) no puede
/// llenar la memoria: los pedazos seguidos se juntan y de cada tramo solo quedan los últimos
/// [`MAX_EN_ESPERA`] bytes.
pub fn juntar<C: PartialEq>(buzon: &mut Vec<(C, Evento)>, canal: C, ev: Evento) {
    if let Some((c, Evento::Salida { texto, error })) = buzon.last_mut()
        && let Evento::Salida {
            texto: nuevo,
            error: e2,
        } = &ev
        && *c == canal
        && error == e2
    {
        texto.push_str(nuevo);
        if texto.len() > MAX_EN_ESPERA * 2 {
            let mut corte = texto.len() - MAX_EN_ESPERA;
            while !texto.is_char_boundary(corte) {
                corte += 1;
            }
            texto.drain(..corte);
        }
        return;
    }
    buzon.push((canal, ev));
    // Salida y errores alternados hacen muchos tramos: se tiran los más viejos.
    let mut peso: usize = buzon.iter().map(|(_, e)| peso_de(e)).sum();
    while peso > MAX_EN_ESPERA * 2 {
        let Some(i) = buzon.iter().position(|(_, e)| peso_de(e) > 0) else {
            break;
        };
        peso -= peso_de(&buzon.remove(i).1);
    }
}

fn peso_de(e: &Evento) -> usize {
    match e {
        Evento::Salida { texto, .. } => texto.len(),
        _ => 0,
    }
}

#[derive(Default)]
struct Estado {
    pid: Option<u32>,
    entrada: Option<ChildStdin>,
    detenido: bool,
    termino: bool,
}

/// Un programa corriendo (o compilándose).
#[derive(Clone, Default)]
pub struct Proceso {
    estado: Arc<Mutex<Estado>>,
}

impl Proceso {
    /// Le manda una línea a lo que el programa lee del teclado.
    pub fn escribir(&self, linea: &str) -> bool {
        let mut e = self.estado.lock().unwrap_or_else(|p| p.into_inner());
        match e.entrada.as_mut() {
            Some(entrada) => entrada
                .write_all(format!("{linea}\n").as_bytes())
                .and_then(|_| entrada.flush())
                .is_ok(),
            None => false,
        }
    }

    /// Termina el programa (y todo lo que haya abierto): primero con TERM y, si no hace caso, con KILL.
    pub fn detener(&self) {
        let pid = {
            let mut e = self.estado.lock().unwrap_or_else(|p| p.into_inner());
            e.detenido = true;
            e.entrada = None;
            e.pid
        };
        if let Some(pid) = pid {
            matar_grupo(pid, "TERM");
            let estado = self.estado.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                if !estado.lock().unwrap_or_else(|p| p.into_inner()).termino {
                    matar_grupo(pid, "KILL");
                }
            });
        }
    }

    /// Lo termina ya, sin pedírselo por las buenas (al cerrar la app no hay quién espere).
    pub fn matar(&self) {
        let e = self.estado.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(pid) = e.pid.filter(|_| !e.termino) {
            matar_grupo(pid, "KILL");
        }
    }

    pub fn corriendo(&self) -> bool {
        !self.estado.lock().unwrap_or_else(|p| p.into_inner()).termino
    }
}

fn matar_grupo(pid: u32, senal: &str) {
    let _ = Command::new("kill")
        .args([format!("-{senal}"), "--".into(), format!("-{pid}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// `stdbuf -oL -eL` si existe (para que la salida llegue línea por línea).
fn con_bufer_por_linea(programa: &str) -> Command {
    if lenguajes::en_path("stdbuf") {
        let mut c = Command::new("stdbuf");
        c.args(["-oL", "-eL", programa]);
        c
    } else {
        Command::new(programa)
    }
}

/// Corre un archivo según su lenguaje. `fuente` es el texto del editor (para Vex, que se compila sin
/// guardar; los demás se corren desde el disco, así que la ventana guarda antes).
pub fn correr_archivo(ruta: &Path, fuente: &str, enviar: Enviar) -> Result<Proceso, String> {
    let Some(lenguaje) = lenguajes::de_ruta(ruta) else {
        return Err("Codify todavía no sabe correr este tipo de archivo.".into());
    };
    let carpeta = ruta
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let proceso = Proceso::default();
    match lenguaje.como_correr() {
        ComoCorrer::No => Err(format!(
            "Los archivos de {} no se corren: solo se editan.",
            lenguaje.nombre
        )),
        ComoCorrer::Falta(p) => Err(format!(
            "Para correr {} hace falta «{p}», y no está instalado. Instálalo con: sudo pacman -S {}",
            lenguaje.nombre,
            paquete_de(p)
        )),
        ComoCorrer::Vex => {
            let nombre = ruta
                .file_name()
                .map_or_else(|| "programa.vx".into(), |n| n.to_string_lossy().into_owned());
            let fuente = fuente.to_string();
            let p = proceso.clone();
            std::thread::spawn(move || {
                let inicio = Instant::now();
                enviar(Evento::Inicio(format!("vex corre {nombre}")));
                match vex::compilador::compilar_con_cache(&nombre, &fuente) {
                    Ok(exe) => {
                        let mut c = con_bufer_por_linea(&exe.to_string_lossy());
                        c.current_dir(&carpeta);
                        lanzar(c, &p, &enviar, inicio);
                    }
                    Err(f) => {
                        let texto = match f {
                            vex::compilador::Fallo::Programa(d) => {
                                vex::diag::mostrar(&d, &nombre, &fuente, false)
                            }
                            vex::compilador::Fallo::Sistema(m) => format!("{m}\n"),
                        };
                        enviar(Evento::Salida { texto, error: true });
                        terminar(&p, &enviar, Some(1), inicio);
                    }
                }
            });
            Ok(proceso)
        }
        ComoCorrer::Receta(receta) => {
            let temporal = std::env::temp_dir().join(format!(
                "vortex-codify-{}-{}",
                std::process::id(),
                CONTADOR.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&temporal)
                .map_err(|e| format!("No pude crear la carpeta temporal: {e}"))?;
            let mut c = con_bufer_por_linea("sh");
            c.arg("-c")
                .arg(receta)
                .arg("codify")
                .arg(ruta)
                .arg(&temporal)
                .current_dir(&carpeta);
            let p = proceso.clone();
            let mostrar = format!(
                "{} {}",
                lenguaje.necesita,
                ruta.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            );
            std::thread::spawn(move || {
                let inicio = Instant::now();
                enviar(Evento::Inicio(mostrar));
                lanzar(c, &p, &enviar, inicio);
                let _ = std::fs::remove_dir_all(&temporal);
            });
            Ok(proceso)
        }
    }
}

static CONTADOR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// El paquete de Arch que trae ese programa (para el mensaje de «falta»).
pub fn paquete_de(programa: &str) -> &str {
    match programa {
        "python3" => "python",
        "node" => "nodejs",
        "rustc" => "rust",
        "cc" | "c++" => "gcc",
        "java" => "jdk-openjdk",
        "kotlinc" => "kotlin",
        "dotnet" => "dotnet-sdk",
        "runghc" => "ghc",
        "Rscript" => "r",
        "qml6" => "qt6-declarative",
        "xdg-open" => "xdg-utils",
        otro => otro,
    }
}

/// Lo que hace `cd` en la terminal de Codify: cada comando corre en un `sh` nuevo, así que la carpeta
/// la recuerda Codify. Devuelve `None` si la línea no es un `cd`.
pub fn interpretar_cd(linea: &str, actual: &Path) -> Option<Result<PathBuf, String>> {
    let linea = linea.trim();
    let resto = if linea == "cd" {
        ""
    } else {
        linea.strip_prefix("cd ")?.trim()
    };
    let destino = if resto.is_empty() || resto == "~" {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
    } else if let Some(r) = resto.strip_prefix("~/") {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(r)
    } else {
        actual.join(resto.trim_matches(['"', '\'']))
    };
    Some(match std::fs::canonicalize(&destino) {
        Ok(d) if d.is_dir() => Ok(d),
        _ => Err(format!("cd: no existe la carpeta «{resto}»\n")),
    })
}

/// Corre una línea de la terminal (con `sh -c`) en `carpeta`.
pub fn correr_comando(linea: &str, carpeta: &Path, enviar: Enviar) -> Proceso {
    let proceso = Proceso::default();
    let mut c = con_bufer_por_linea("sh");
    c.arg("-c").arg(linea).current_dir(carpeta);
    let p = proceso.clone();
    std::thread::spawn(move || lanzar(c, &p, &enviar, Instant::now()));
    proceso
}

fn terminar(p: &Proceso, enviar: &Enviar, codigo: Option<i32>, inicio: Instant) {
    let detenido = {
        let mut e = p.estado.lock().unwrap_or_else(|x| x.into_inner());
        e.termino = true;
        e.entrada = None;
        e.detenido
    };
    enviar(Evento::Termino {
        codigo: if detenido { None } else { codigo },
        ms: inicio.elapsed().as_millis(),
    });
}

fn lanzar(mut c: Command, p: &Proceso, enviar: &Enviar, inicio: Instant) {
    use std::os::unix::process::CommandExt;
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        // Para que los programas sepan que no hay una terminal de verdad pero sí quieran colores simples.
        .env("CODIFY", "1");
    if p.estado.lock().unwrap_or_else(|x| x.into_inner()).detenido {
        terminar(p, enviar, None, inicio);
        return;
    }
    let mut hijo = match c.spawn() {
        Ok(h) => h,
        Err(e) => {
            enviar(Evento::Salida {
                texto: format!("No pude correrlo: {e}\n"),
                error: true,
            });
            terminar(p, enviar, Some(127), inicio);
            return;
        }
    };
    {
        let mut e = p.estado.lock().unwrap_or_else(|x| x.into_inner());
        e.pid = Some(hijo.id());
        e.entrada = hijo.stdin.take();
    }
    let lectores: Vec<_> = [
        hijo.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>),
        hijo.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .enumerate()
    .filter_map(|(i, s)| s.map(|s| (i == 1, s)))
    .map(|(error, s)| {
        let enviar = enviar.clone();
        std::thread::spawn(move || leer_en_pedazos(s, error, &enviar))
    })
    .collect();
    for l in lectores {
        let _ = l.join();
    }
    let codigo = hijo.wait().ok().and_then(|s| {
        use std::os::unix::process::ExitStatusExt;
        s.code().or_else(|| s.signal().map(|n| 128 + n))
    });
    terminar(p, enviar, codigo, inicio);
}

/// Manda la salida conforme llega, sin partir una letra de UTF-8 entre dos pedazos.
fn leer_en_pedazos(mut s: Box<dyn Read + Send>, error: bool, enviar: &Enviar) {
    let mut buf = [0u8; 8192];
    let mut pendiente: Vec<u8> = Vec::new();
    loop {
        let n = match s.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        pendiente.extend_from_slice(&buf[..n]);
        let corte = match std::str::from_utf8(&pendiente) {
            Ok(_) => pendiente.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => pendiente.len(), // bytes inválidos de verdad: van con «�»
        };
        if corte > 0 {
            let texto = String::from_utf8_lossy(&pendiente[..corte]).into_owned();
            pendiente.drain(..corte);
            enviar(Evento::Salida { texto, error });
        }
    }
    if !pendiente.is_empty() {
        enviar(Evento::Salida {
            texto: String::from_utf8_lossy(&pendiente).into_owned(),
            error,
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn canal() -> (Enviar, mpsc::Receiver<Evento>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        (
            Arc::new(move |e| {
                let _ = tx.lock().unwrap().send(e);
            }),
            rx,
        )
    }

    /// Junta los eventos hasta que termina.
    fn esperar(rx: &mpsc::Receiver<Evento>) -> (String, String, Option<i32>) {
        let (mut out, mut err) = (String::new(), String::new());
        loop {
            match rx.recv_timeout(Duration::from_secs(60)).expect("no terminó") {
                Evento::Salida { texto, error: false } => out.push_str(&texto),
                Evento::Salida { texto, error: true } => err.push_str(&texto),
                Evento::Termino { codigo, .. } => return (out, err, codigo),
                Evento::Inicio(_) => {}
            }
        }
    }

    fn carpeta(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("codify-correr-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn corre_vex_con_entrada() {
        let d = carpeta("vex");
        let f = d.join("hola.vx");
        let fuente = "n = lee_linea(\"¿Nombre? \")\nmuestra(\"Hola, {n}\")\n";
        let (enviar, rx) = canal();
        let p = correr_archivo(&f, fuente, enviar).unwrap();
        // Espera a que pregunte (así se prueba que la pregunta llega antes de la respuesta).
        let mut visto = String::new();
        while !visto.contains("¿Nombre?") {
            if let Evento::Salida { texto, .. } = rx.recv_timeout(Duration::from_secs(60)).unwrap() {
                visto.push_str(&texto);
            }
        }
        assert!(p.escribir("Mike"));
        let (out, _, codigo) = esperar(&rx);
        assert_eq!(out, "Hola, Mike\n");
        assert_eq!(codigo, Some(0));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn vex_con_error_lo_explica() {
        let d = carpeta("vexerror");
        let (enviar, rx) = canal();
        correr_archivo(&d.join("mal.vx"), "muestra(nombr)\n", enviar).unwrap();
        let (_, err, codigo) = esperar(&rx);
        assert!(err.contains("NOMBRE QUE NO CONOZCO"), "{err}");
        assert_eq!(codigo, Some(1));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn corre_un_script_y_separa_errores() {
        let d = carpeta("sh");
        let f = d.join("prueba.sh");
        std::fs::write(&f, "echo hola\necho ay >&2\nexit 3\n").unwrap();
        let (enviar, rx) = canal();
        correr_archivo(&f, "", enviar).unwrap();
        let (out, err, codigo) = esperar(&rx);
        assert_eq!((out.as_str(), err.as_str(), codigo), ("hola\n", "ay\n", Some(3)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn detener_termina_todo_el_grupo() {
        let d = carpeta("detener");
        let (enviar, rx) = canal();
        let p = correr_comando("sleep 30 & sleep 30; echo nunca", &d, enviar);
        std::thread::sleep(Duration::from_millis(300));
        assert!(p.corriendo());
        let inicio = Instant::now();
        p.detener();
        let (out, _, codigo) = esperar(&rx);
        assert_eq!(codigo, None);
        assert!(!out.contains("nunca"));
        assert!(inicio.elapsed() < Duration::from_secs(10));
        assert!(!p.corriendo());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn css_no_se_corre_y_cd_se_recuerda() {
        let (enviar, _rx) = canal();
        assert!(
            correr_archivo(Path::new("/tmp/a.css"), "", enviar)
                .err()
                .unwrap()
                .contains("solo se editan")
        );
        let d = carpeta("cd");
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let d = std::fs::canonicalize(&d).unwrap();
        assert_eq!(interpretar_cd("cd sub", &d).unwrap().unwrap(), d.join("sub"));
        assert_eq!(interpretar_cd("cd ..", &d.join("sub")).unwrap().unwrap(), d);
        assert!(interpretar_cd("cd nada", &d).unwrap().is_err());
        assert!(interpretar_cd("ls", &d).is_none());
        assert!(interpretar_cd("cdx", &d).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_salida_sin_fin_no_llena_la_memoria() {
        let mut b = Vec::new();
        for i in 0..100_000 {
            let texto = "ñandú sin parar\n".to_string();
            juntar(
                &mut b,
                1,
                Evento::Salida {
                    texto,
                    error: i % 1000 == 0,
                },
            );
        }
        juntar(
            &mut b,
            1,
            Evento::Termino {
                codigo: Some(0),
                ms: 1,
            },
        );
        let total: usize = b.iter().map(|(_, e)| peso_de(e)).sum();
        assert!(total <= MAX_EN_ESPERA * 2 && total > 0, "{total}");
        assert!(matches!(b.last(), Some((_, Evento::Termino { .. }))));
    }
}

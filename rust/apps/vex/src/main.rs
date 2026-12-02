//! El comando `vex`: corre, compila, crea y revisa programas de Vex.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use vex::compilador::{self, Fallo};

const AYUDA: &str = "\
Vex — el lenguaje de programación de Vortexine's

Uso:
  vex corre  [archivo.vx] [argumentos…]   compila y corre (también: vex run, o solo: vex archivo.vx)
  vex compila [archivo.vx] [-o nombre]    crea el programa para usarlo cuando quieras (también: build)
  vex nuevo  nombre                       crea una carpeta con un programa para empezar (también: new)
  vex revisa [archivo.vx]                 busca errores sin compilar (también: check)
  vex tutorial                            aprende Vex desde cero (en 20 minutos)
  vex funciones                           todas las funciones que trae Vex
  vex c      archivo.vx                   muestra el C que genera Vex (para curiosos)
  vex version

Sin archivo, usa principal.vx (o main.vx) de la carpeta donde estás.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        print!("{AYUDA}");
        return ExitCode::SUCCESS;
    };
    let resto = &args[1..];
    match cmd.as_str() {
        "corre" | "run" => corre(resto),
        "compila" | "build" => compila(resto),
        "nuevo" | "new" => nuevo(resto),
        "revisa" | "check" => revisa(resto),
        "c" => ver_c(resto),
        "tutorial" => {
            use std::io::Write;
            let _ = std::io::stdout().write_all(include_str!("../TUTORIAL.md").as_bytes());
            ExitCode::SUCCESS
        }
        "funciones" | "functions" => {
            funciones();
            ExitCode::SUCCESS
        }
        "version" | "versión" | "--version" | "-V" => {
            println!("vex {}", vex::VERSION);
            ExitCode::SUCCESS
        }
        "ayuda" | "help" | "--help" | "-h" => {
            print!("{AYUDA}");
            ExitCode::SUCCESS
        }
        archivo if archivo.ends_with(".vx") => corre(&args),
        otro => {
            eprintln!("No conozco el comando «{otro}».\n");
            eprint!("{AYUDA}");
            ExitCode::from(2)
        }
    }
}

fn color() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none()
}

/// El archivo a usar: el que se dio, o principal.vx / main.vx de la carpeta actual.
fn elegir_archivo(dado: Option<&String>) -> Result<PathBuf, ExitCode> {
    if let Some(a) = dado {
        return Ok(PathBuf::from(a));
    }
    for n in ["principal.vx", "main.vx"] {
        if Path::new(n).is_file() {
            return Ok(PathBuf::from(n));
        }
    }
    eprintln!(
        "¿Qué programa? No hay principal.vx ni main.vx en esta carpeta.\n\nUsa: vex corre archivo.vx   (o crea uno con: vex nuevo mi_programa)"
    );
    Err(ExitCode::from(2))
}

fn leer(ruta: &Path) -> Result<String, ExitCode> {
    std::fs::read_to_string(ruta).map_err(|e| {
        eprintln!("No pude leer {}: {e}", ruta.display());
        ExitCode::from(2)
    })
}

fn nombre_para_errores(ruta: &Path) -> String {
    ruta.file_name().map_or_else(
        || ruta.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn reportar(f: Fallo, archivo: &str, fuente: &str) -> ExitCode {
    match f {
        Fallo::Programa(d) => eprint!("{}", vex::diag::mostrar(&d, archivo, fuente, color())),
        Fallo::Sistema(m) => eprintln!("{m}"),
    }
    ExitCode::from(1)
}

fn corre(args: &[String]) -> ExitCode {
    let (archivo, resto) = match args.first().filter(|a| a.ends_with(".vx")) {
        Some(a) => (Some(a), &args[1..]),
        None => (None, args),
    };
    let ruta = match elegir_archivo(archivo) {
        Ok(r) => r,
        Err(c) => return c,
    };
    let fuente = match leer(&ruta) {
        Ok(f) => f,
        Err(c) => return c,
    };
    let nombre = nombre_para_errores(&ruta);
    let exe = match compilador::compilar_con_cache(&nombre, &fuente) {
        Ok(e) => e,
        Err(f) => return reportar(f, &nombre, &fuente),
    };
    use std::os::unix::process::CommandExt;
    let err = std::process::Command::new(&exe)
        .arg0(ruta.file_stem().unwrap_or_default())
        .args(resto)
        .exec();
    eprintln!("No pude correr el programa: {err}");
    ExitCode::from(1)
}

fn compila(args: &[String]) -> ExitCode {
    let mut archivo = None;
    let mut salida = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "-o" {
            salida = args.get(i + 1).map(PathBuf::from);
            i += 2;
        } else {
            archivo = Some(&args[i]);
            i += 1;
        }
    }
    let ruta = match elegir_archivo(archivo) {
        Ok(r) => r,
        Err(c) => return c,
    };
    let fuente = match leer(&ruta) {
        Ok(f) => f,
        Err(c) => return c,
    };
    // `principal.vx` dentro de la carpeta `mi_juego` da el programa `mi_juego`.
    let salida = salida.unwrap_or_else(|| {
        let tallo = ruta.file_stem().unwrap_or_default();
        if tallo == "principal" || tallo == "main" {
            let carpeta = std::fs::canonicalize(&ruta)
                .ok()
                .and_then(|r| r.parent().and_then(|p| p.file_name()).map(|n| n.to_owned()));
            if let Some(c) = carpeta {
                return PathBuf::from(c);
            }
        }
        PathBuf::from(tallo)
    });
    let nombre = nombre_para_errores(&ruta);
    let inicio = Instant::now();
    if let Err(f) = compilador::compilar(&nombre, &fuente, &salida) {
        return reportar(f, &nombre, &fuente);
    }
    let kb = std::fs::metadata(&salida).map(|m| m.len() / 1024).unwrap_or(0);
    let mostrar = if salida.is_relative() && salida.components().count() == 1 {
        format!("./{}", salida.display())
    } else {
        salida.display().to_string()
    };
    println!(
        "✓ Listo: {mostrar} ({kb} KB, en {:.1} s). Córrelo con: {mostrar}",
        inicio.elapsed().as_secs_f64()
    );
    ExitCode::SUCCESS
}

fn revisa(args: &[String]) -> ExitCode {
    let ruta = match elegir_archivo(args.first()) {
        Ok(r) => r,
        Err(c) => return c,
    };
    let fuente = match leer(&ruta) {
        Ok(f) => f,
        Err(c) => return c,
    };
    let nombre = nombre_para_errores(&ruta);
    match vex::revisar(&fuente) {
        Ok(_) => {
            println!("✓ {nombre} no tiene errores.");
            ExitCode::SUCCESS
        }
        Err(d) => reportar(Fallo::Programa(d), &nombre, &fuente),
    }
}

fn ver_c(args: &[String]) -> ExitCode {
    let ruta = match elegir_archivo(args.first()) {
        Ok(r) => r,
        Err(c) => return c,
    };
    let fuente = match leer(&ruta) {
        Ok(f) => f,
        Err(c) => return c,
    };
    let nombre = nombre_para_errores(&ruta);
    match vex::compilar_a_c(&nombre, &fuente) {
        Ok(c) => {
            print!("{c}");
            ExitCode::SUCCESS
        }
        Err(d) => reportar(Fallo::Programa(d), &nombre, &fuente),
    }
}

fn funciones() {
    use std::io::Write;
    // Si la salida se corta (por ejemplo con `| head`), se termina sin escándalo.
    let mut o = std::io::stdout().lock();
    let _ = writeln!(
        o,
        "Las funciones de Vex (español / inglés). Se usan así: largo(lista) o lista.largo()\n"
    );
    for (es, en, _, uso) in vex::builtins::TABLA {
        let nombres = if es == en {
            es.to_string()
        } else {
            format!("{es} / {en}")
        };
        if writeln!(o, "  {nombres:<32} {uso}").is_err() {
            return;
        }
    }
}

const PLANTILLA: &str = r#"// Tu primer programa en Vex.
// Córrelo con:  vex corre

nombre = "mundo"
muestra("¡Hola, {nombre}!")

para i en 1..=3 {
    muestra("Vuelta número {i}")
}
"#;

fn nuevo(args: &[String]) -> ExitCode {
    let Some(nombre) = args.first() else {
        eprintln!("Dime cómo se llama: vex nuevo mi_programa");
        return ExitCode::from(2);
    };
    let dir = Path::new(nombre);
    if dir.exists() {
        eprintln!("Ya existe «{nombre}»: elige otro nombre.");
        return ExitCode::from(1);
    }
    if let Err(e) =
        std::fs::create_dir_all(dir).and_then(|_| std::fs::write(dir.join("principal.vx"), PLANTILLA))
    {
        eprintln!("No pude crear «{nombre}»: {e}");
        return ExitCode::from(1);
    }
    println!("✓ Creé {nombre}/principal.vx\n\nAhora:\n  cd {nombre}\n  vex corre");
    ExitCode::SUCCESS
}

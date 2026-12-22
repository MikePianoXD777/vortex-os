//! vortex-guardados-rs por fuera. Lo de siempre lo prueba pruebas/guardados.sh (pasó igual con el de bash); aquí,
//! sobre todo, que nunca se pierda una partida.

mod comun;
use comun::Pc;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const PARTIDA: &str = "home/.factorio/saves/Partida ñ 1.zip";

fn guardados(p: &Pc, args: &[&str]) -> Command {
    let mut c = p.orden(env!("CARGO_BIN_EXE_vortex-guardados-rs"), args);
    c.env("VORTEX_GUARDADOS_MINUTOS", "0");
    c
}

/// Una partida con ese contenido, y su copia.
fn copiar(p: &Pc, contenido: &str) {
    p.poner(PARTIDA, contenido);
    assert_eq!(
        p.correr(&mut guardados(p, &["antes", "factorio"])),
        (0, String::new(), String::new())
    );
}

fn restaurar(p: &Pc, n: &str) -> (i32, String, String) {
    p.correr(&mut guardados(p, &["restaurar", "FACTORIO", n]))
}

fn actual(p: &Pc) -> String {
    fs::read_to_string(p.ruta(PARTIDA)).unwrap()
}

fn carpeta(p: &Pc) -> PathBuf {
    p.ruta("home/.local/share/vortex/partidas-guardadas/factorio")
}

fn archivos(p: &Pc, fin: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(carpeta(p))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|r| r.to_string_lossy().ends_with(fin))
        .collect();
    v.sort();
    v
}

/// Lo que guarda cada copia de la partida.
fn copias(p: &Pc) -> Vec<String> {
    let mut v: Vec<String> = archivos(p, ".tar.gz")
        .iter()
        .map(|c| {
            let o = Command::new("tar")
                .args(["--wildcards", "-xzOf"])
                .arg(c)
                .arg("*.zip")
                .output()
                .unwrap();
            String::from_utf8(o.stdout).unwrap()
        })
        .collect();
    v.sort();
    v
}

/// Un tar que se queda sin disco a la mitad al crear, como GNU tar: deja el archivo cortado y sale con 2.
fn disco_lleno(p: &Pc) {
    p.programa(
        "tar",
        "case \"$*\" in *-czf*) /usr/bin/tar \"$@\"; truncate -s 60 \"$4\"; exit 2 ;; esac\nexec /usr/bin/tar \"$@\"",
    );
}

#[test]
fn restaurar_encima_de_algo_mas_nuevo_lo_guarda_antes() {
    let p = Pc::nueva();
    for i in 1..=5 {
        copiar(&p, &format!("v{i}"));
    }
    p.poner(PARTIDA, "ahora");
    // La más vieja: la rotación la saca, pero hasta después de devolverla.
    let (codigo, salida, errores) = restaurar(&p, "5");
    assert_eq!((codigo, errores.as_str()), (0, ""));
    assert!(salida.starts_with("Listo: devolví tus partidas de «factorio» a como estaban el 20"));
    assert_eq!(actual(&p), "v1");
    assert_eq!(copias(&p), ["ahora", "v2", "v3", "v4", "v5"]);
    assert_eq!(archivos(&p, ".carpetas").len(), 5);
}

#[test]
fn con_el_disco_lleno_no_se_pierde_nada() {
    let p = Pc::nueva();
    copiar(&p, "v1");
    copiar(&p, "v2");
    disco_lleno(&p);
    for i in 0..6 {
        copiar(&p, &format!("sin sitio {i}"));
    }
    assert_eq!(copias(&p), ["v1", "v2"]);
    let (codigo, _, errores) = restaurar(&p, "2");
    assert_eq!(codigo, 1);
    assert!(
        errores.starts_with("No pude guardar antes lo que tienes ahora"),
        "{errores}"
    );
    assert_eq!((actual(&p).as_str(), copias(&p).len()), ("sin sitio 5", 2));
    assert!(
        archivos(&p, "")
            .iter()
            .all(|a| !a.to_string_lossy().contains(".nueva"))
    );
}

#[test]
fn una_copia_danada_no_pisa_nada() {
    let p = Pc::nueva();
    copiar(&p, &"viejo ".repeat(50));
    let c = &archivos(&p, ".tar.gz")[0];
    let b = fs::read(c).unwrap();
    fs::write(c, &b[..b.len() - 12]).unwrap();
    p.poner(PARTIDA, "nuevo");
    let (codigo, _, errores) = restaurar(&p, "1");
    assert!(
        codigo == 1 && errores.starts_with("No pude abrir la copia."),
        "{errores}"
    );
    assert_eq!(actual(&p), "nuevo");
}

#[test]
fn sin_la_lista_de_carpetas_o_con_el_juego_muy_grande_tambien_protege() {
    let p = Pc::nueva();
    copiar(&p, "viejo");
    fs::remove_file(&archivos(&p, ".carpetas")[0]).unwrap();
    p.poner(PARTIDA, "nuevo");
    assert_eq!(restaurar(&p, "1").0, 0);
    assert_eq!(
        (actual(&p).as_str(), copias(&p)),
        ("viejo", vec!["nuevo".into(), "viejo".into()])
    );

    let p = Pc::nueva();
    copiar(&p, "viejo");
    p.poner(PARTIDA, "nuevo");
    p.correr(guardados(&p, &["antes", "factorio"]).env("VORTEX_GUARDADOS_LIMITE_MB", "0"));
    assert!(carpeta(&p).join(".grande").exists());
    assert_eq!(restaurar(&p, "1").0, 0);
    assert_eq!(
        (actual(&p).as_str(), copias(&p)),
        ("viejo", vec!["nuevo".into(), "viejo".into()])
    );
}

#[test]
fn si_la_ultima_copia_no_sirve_guarda_lo_de_ahora_otra_vez() {
    let p = Pc::nueva();
    copiar(&p, "v1");
    copiar(&p, "v2");
    // La huella dice que «v2» ya está copiado, pero esa copia quedó cortada (las hacía el de bash con el disco lleno).
    let ultima = archivos(&p, ".tar.gz")
        .into_iter()
        .max_by_key(|a| a.metadata().unwrap().modified().unwrap())
        .unwrap();
    fs::write(&ultima, "roto").unwrap();
    let (codigo, _, errores) = restaurar(&p, "2");
    assert_eq!((codigo, errores.as_str()), (0, ""));
    assert_eq!(actual(&p), "v1");
    assert!(copias(&p).contains(&"v2".to_string()), "{:?}", copias(&p));
}

#[test]
fn la_carpeta_que_desaparecio_vuelve() {
    let p = Pc::nueva();
    copiar(&p, "v1");
    fs::remove_dir_all(p.ruta("home/.factorio")).unwrap();
    assert_eq!(p.correr(&mut guardados(&p, &["antes", "factorio"])).0, 0);
    assert_eq!(restaurar(&p, "1").0, 0);
    assert_eq!((actual(&p).as_str(), copias(&p).len()), ("v1", 1));
}

#[test]
fn la_huella_es_la_de_find_y_sha256sum() {
    let p = Pc::nueva();
    p.poner("home/.factorio/saves/con\nsalto.zip", "x");
    p.poner("home/.factorio/saves/á/[b]*.dat", "yy");
    copiar(&p, "v1");
    let o = Command::new("sh")
        .args([
            "-c",
            "find \"$1\" -type f -printf '%p %s %T@\\n' | LC_ALL=C sort | sha256sum | cut -c1-32",
            "sh",
        ])
        .arg(p.ruta("home/.factorio/saves"))
        .output()
        .unwrap();
    let h = fs::read_to_string(carpeta(&p).join(".huella")).unwrap();
    assert_eq!(h, String::from_utf8(o.stdout).unwrap().trim());
}

#[test]
fn errores_y_codigos() {
    let p = Pc::nueva();
    let g = |args: &[&str]| p.correr(&mut guardados(&p, args));
    assert_eq!(
        g(&[]).1,
        "Todavía no hay copias: se hacen solas cuando abres un juego.\n"
    );
    assert_eq!(
        (g(&["otra"]).0, g(&["restaurar"]).0, g(&["restaurar", "x"]).0),
        (2, 2, 1)
    );
    copiar(&p, "v1");
    assert!(restaurar(&p, "7").2.starts_with("No hay una copia número 7"));
    p.programa("vortex", "exit 0");
    let (codigo, _, errores) = restaurar(&p, "1");
    assert!(codigo == 1 && errores.starts_with("Estás jugando"));
}

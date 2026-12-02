//! Cada ejemplo de `ejemplos/` se compila, se corre y su salida se compara con su `.salida`.

mod comun;

use std::path::Path;

#[test]
fn todos_los_ejemplos() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("ejemplos");
    let mut vistos = 0;
    let mut archivos: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    archivos.sort();
    for ruta in archivos {
        if ruta.extension().is_none_or(|e| e != "vx") {
            continue;
        }
        let fuente = std::fs::read_to_string(&ruta).unwrap();
        // Todos deben revisarse sin errores (también los que no se corren aquí).
        if let Err(d) = vex::revisar(&fuente) {
            panic!(
                "{}:\n{}",
                ruta.display(),
                vex::diag::mostrar(&d, "ejemplo", &fuente, false)
            );
        }
        let esperado = ruta.with_extension("salida");
        if !esperado.exists() {
            continue; // 08_vortex manda avisos al escritorio: solo se revisa.
        }
        let entrada = std::fs::read_to_string(ruta.with_extension("entrada")).unwrap_or_default();
        let s = comun::correr(&fuente, &entrada);
        assert_eq!(s.codigo, 0, "{} falló:\n{}", ruta.display(), s.stderr);
        assert_eq!(
            s.stdout,
            std::fs::read_to_string(&esperado).unwrap(),
            "salida distinta en {}",
            ruta.display()
        );
        vistos += 1;
    }
    assert!(vistos >= 9, "solo corrieron {vistos} ejemplos");
}

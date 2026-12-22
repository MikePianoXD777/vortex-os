//! El .zip y la acción de Thunar, en carpetas temporales. El servidor y la ventana los prueba `pruebas/qr.sh`.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use vortex_qr::{thunar, zip::empaquetar};

fn dentro(zip: &Path) -> BTreeMap<String, String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            assert_eq!(f.compression(), zip::CompressionMethod::Stored);
            let mut t = String::new();
            f.read_to_string(&mut t).unwrap();
            (f.name().to_string(), t)
        })
        .collect()
}

#[test]
fn zip_de_varios_y_de_una_carpeta() {
    let t = tempfile::tempdir().unwrap();
    let p = |x: &str| t.path().join(x);
    std::fs::create_dir_all(p("carpeta/dentro/vacía")).unwrap();
    std::fs::create_dir_all(p("otra")).unwrap();
    for (f, x) in [
        ("carpeta/uno.txt", "uno"),
        ("carpeta/dentro/dos.txt", "dos"),
        ("mañana.txt", "ñ"),
        ("otra/mañana.txt", "otro"),
    ] {
        std::fs::write(p(f), x).unwrap();
    }
    std::os::unix::fs::symlink(".", p("carpeta/vuelta")).unwrap(); // no da vueltas
    let z = empaquetar(&[p("carpeta"), p("mañana.txt"), p("otra/mañana.txt")], &p("otra")).unwrap();
    assert_eq!(z.file_name().unwrap(), "Archivos de Vortexine.zip");
    let esperado = [
        ("carpeta/uno.txt", "uno"),
        ("carpeta/dentro/dos.txt", "dos"),
        ("mañana.txt", "ñ"),
        ("2 mañana.txt", "otro"),
    ];
    assert_eq!(
        dentro(&z),
        esperado.map(|(a, b)| (a.to_string(), b.to_string())).into()
    );
    let una = empaquetar(&[p("carpeta")], &p("otra")).unwrap();
    assert_eq!(una.file_name().unwrap(), "carpeta.zip");
}

#[test]
fn accion_de_thunar() {
    let t = tempfile::tempdir().unwrap();
    let uca = t.path().join("Thunar/uca.xml");
    thunar::accion(&uca).unwrap();
    let primero = std::fs::read_to_string(&uca).unwrap();
    assert!(primero.contains("<name>Pasar al cel</name>") && primero.ends_with("</action>\n</actions>\n"));
    thunar::accion(&uca).unwrap();
    assert_eq!(std::fs::read_to_string(&uca).unwrap(), primero);
    std::fs::write(&uca, "otra cosa").unwrap();
    thunar::accion(&uca).unwrap();
    assert_eq!(std::fs::read_to_string(&uca).unwrap(), "otra cosa");
}

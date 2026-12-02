//! El resaltado de Vex (datos/…/vex.xml) tiene que conocer cada palabra clave y cada función de Vex: si
//! el lenguaje crece y el resaltado no, las palabras nuevas se verían sin color.

use std::collections::BTreeSet;

fn palabras_del_resaltado() -> BTreeSet<String> {
    let xml = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/datos/org.kde.syntax-highlighting/syntax/vex.xml"
    ))
    .expect("falta vex.xml");
    xml.split("<item>")
        .skip(1)
        .filter_map(|t| t.split("</item>").next())
        .map(|t| t.trim().to_string())
        .collect()
}

#[test]
fn conoce_todas_las_palabras_clave() {
    let hay = palabras_del_resaltado();
    let faltan: Vec<_> = vex::lexer::PALABRAS
        .iter()
        .map(|(p, _)| *p)
        .filter(|p| !hay.contains(*p))
        .collect();
    assert!(
        faltan.is_empty(),
        "vex.xml no colorea estas palabras clave: {faltan:?}"
    );
}

#[test]
fn conoce_todas_las_funciones() {
    let hay = palabras_del_resaltado();
    let faltan: Vec<_> = vex::builtins::TABLA
        .iter()
        .flat_map(|(es, en, _, _)| [*es, *en])
        .filter(|p| !hay.contains(*p))
        .collect();
    assert!(
        faltan.is_empty(),
        "vex.xml no colorea estas funciones: {faltan:?}"
    );
}

#[test]
fn el_tema_es_json_valido() {
    let tema = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/datos/org.kde.syntax-highlighting/themes/vortex-codify.theme"
    ))
    .expect("falta el tema");
    let v: serde_json::Value = serde_json::from_str(&tema).expect("el tema no es JSON válido");
    assert_eq!(v["metadata"]["name"], "Vortex Codify");
    assert_eq!(v["editor-colors"]["BackgroundColor"], "#000000");
}

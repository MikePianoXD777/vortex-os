//! Cada bloque de código `vex` del tutorial tiene que compilar: el tutorial nunca enseña algo roto.

#[test]
fn los_ejemplos_del_tutorial_compilan() {
    let tutorial = include_str!("../TUTORIAL.md");
    let mut bloques = 0;
    let mut dentro = false;
    let mut codigo = String::new();
    for linea in tutorial.lines() {
        if linea.trim() == "```vex" {
            dentro = true;
            codigo.clear();
        } else if linea.trim() == "```" && dentro {
            dentro = false;
            bloques += 1;
            if let Err(d) = vex::compilar_a_c("tutorial.vx", &codigo) {
                panic!(
                    "este ejemplo del tutorial no compila:\n{codigo}\n{}",
                    vex::diag::mostrar(&d, "tutorial.vx", &codigo, false)
                );
            }
        } else if dentro {
            codigo.push_str(linea);
            codigo.push('\n');
        }
    }
    assert!(bloques >= 15, "solo encontré {bloques} ejemplos");
}

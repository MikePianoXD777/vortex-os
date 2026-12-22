//! vortex-disco-rs por fuera (la prueba larga es pruebas/disco.sh, que pasó igual con el de bash).

mod comun;
use comun::Pc;
use std::process::Command;

fn disco(p: &Pc, args: &[&str]) -> Command {
    p.orden(env!("CARGO_BIN_EXE_vortex-disco-rs"), args)
}

#[test]
fn avisa_una_vez_y_libera_solo_si_lo_pides() {
    let p = Pc::nueva();
    p.programa("df", "printf 'S B U D U M\\n/dev/x 1 1 3000 97%% /\\n'");
    p.programa("notify-send", "case \"$*\" in *liberar=*) echo liberar ;; esac");
    p.programa("vortex-arreglar", "echo 'Se liberaron 2.0 GB.'");
    assert!(
        p.correr(&mut disco(&p, &["--ver"]))
            .1
            .starts_with("Quedan 2.9 GB. Con el disco lleno fallan")
    );
    assert!(!p.log().contains("notify-send"));
    assert_eq!(
        p.correr(&mut disco(&p, &["revisar"])),
        (0, String::new(), String::new())
    );
    let log = p.log();
    assert!(
        log.contains(
            "-u critical -t 30000 -A liberar=Liberar espacio -A no=Ahora no El disco está casi lleno"
        )
    );
    assert!(log.contains("vortex-arreglar arreglar disco\n"));
    assert!(log.contains("Se liberaron 2.0 GB. Ahora quedan 2.9 GB. Lo que ocupa el resto es tuyo"));
    p.correr(&mut disco(&p, &["revisar"]));
    assert_eq!(p.log().matches("casi lleno").count(), 1);
    assert_eq!(
        p.correr(&mut disco(&p, &[])),
        (
            2,
            String::new(),
            "uso: vortex-disco revisar | --ver | salud [--ver]\n".into()
        )
    );
}

#[test]
fn salud_con_udisks_y_nunca_jugando() {
    let p = Pc::nueva();
    p.programa(
        "lsblk",
        r#"echo 'NAME="sda" TYPE="disk" TRAN="sata" MODEL="Ñandú 1"'"#,
    );
    p.programa("smartctl", "exit 2");
    p.programa("udisksctl", "echo \"  Drive:   '/org/x/drives/D'\"");
    p.programa(
        "busctl",
        "case \"$*\" in *Failing) echo 'b false' ;; *) echo 'x 7' ;; esac",
    );
    p.programa("notify-send", "");
    p.programa("vortex", "exit 0");
    let ver = p.correr(&mut disco(&p, &["salud", "--ver"])).1;
    assert_eq!(ver, "Ñandú 1: tiene 7 sectores dañados (atencion).\n");
    p.correr(&mut disco(&p, &["salud"]));
    assert!(!p.log().contains("notify-send"));
    p.programa("vortex", "exit 1");
    for _ in 0..2 {
        p.correr(&mut disco(&p, &["salud"]));
    }
    assert_eq!(
        p.log().matches("Tiene 7 sectores dañados. No es urgente").count(),
        1
    );
    let marca = p.ruta("home/.local/state/vortex/salud-disco-_and__1");
    assert_eq!(
        std::fs::read_to_string(marca).unwrap(),
        "atencion|tiene 7 sectores dañados"
    );
}

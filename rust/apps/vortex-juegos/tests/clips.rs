//! vortex-clips-rs por fuera (la prueba larga es pruebas/clips.sh, que pasó igual con el de bash).

mod comun;
use comun::{Pc, hasta};
use std::process::{Child, Command};

fn clips(p: &Pc, args: &[&str]) -> Command {
    let mut c = p.orden(env!("CARGO_BIN_EXE_vortex-clips-rs"), args);
    c.env("VORTEX_CLIPS_PASO_MS", "100")
        .env("VORTEX_CLIPS_ESPERA_MS", "60000");
    c
}

fn pc() -> Pc {
    let p = Pc::nueva();
    p.poner("monitores", r#"[{"name":"DP-1","focused":true}]"#);
    p.poner("ventana", r#"{"initialTitle":"Mine/craft*","fullscreen":0}"#);
    let (m, v) = (p.ruta("monitores"), p.ruta("ventana"));
    p.programa(
        "hyprctl",
        &format!(
            "case $1 in monitors) cat {} ;; activewindow) cat {} ;; esac",
            m.display(),
            v.display()
        ),
    );
    p.programa("gpu-screen-recorder", "exec sleep 60");
    p.programa("xdg-user-dir", "echo \"$HOME/Vídeos\"");
    p.programa("notify-send", "echo carpeta");
    p.programa("xdg-open", "");
    p
}

fn grabaciones(p: &Pc) -> usize {
    p.log().matches("gpu-screen-recorder -w").count()
}

fn servicio(p: &Pc) -> Child {
    let antes = grabaciones(p);
    let h = clips(p, &["servicio"]).spawn().unwrap();
    assert!(hasta(|| grabaciones(p) > antes), "{}", p.log());
    h
}

#[test]
fn el_servicio_graba_uno_solo_y_se_detiene() {
    let p = pc();
    let mut s = servicio(&p);
    assert!(p.log().contains(
        "gpu-screen-recorder -w DP-1 -f 60 -k h264 -c mp4 -q high -a default_output -ac aac \
                              -r 30 -replay-storage ram -sc "
    ));
    assert_eq!(p.correr(&mut clips(&p, &["servicio"])).0, 0);
    let (_, estado, _) = p.correr(&mut clips(&p, &["estado"]));
    assert!(
        estado.starts_with("grabando los últimos 30 s de DP-1 (Alt+F10 guarda) → "),
        "{estado}"
    );
    // Detener y volver a empezar enseguida (salir de un juego y abrir otro) sigue grabando.
    assert_eq!(p.correr(&mut clips(&p, &["detener"])).0, 0);
    assert!(hasta(|| !p.ruta("run/vortex-clips/servicio.pid").exists()));
    assert_eq!(s.wait().unwrap().code(), Some(0));
    let mut s = servicio(&p);
    assert_eq!(grabaciones(&p), 2);
    assert_eq!(p.correr(&mut clips(&p, &["apagar"])).1, "Clips apagados\n");
    s.wait().unwrap();
    assert_eq!(
        p.correr(&mut clips(&p, &["estado"])).1,
        "apagado (vortex clips encender)\n"
    );
    assert_eq!(p.correr(&mut clips(&p, &["guardar"])).0, 1);
    assert_eq!(p.correr(&mut clips(&p, &["servicio"])).0, 0);
    assert_eq!(grabaciones(&p), 2);
}

#[test]
fn se_rinde_si_el_grabador_se_cae_y_se_va_sin_hyprland() {
    let p = pc();
    p.programa("gpu-screen-recorder", "echo uno; echo dos; echo tres >&2");
    let (codigo, _, errores) = p.correr(&mut clips(&p, &["servicio"]));
    assert_eq!(
        (codigo, errores.as_str()),
        (1, "vortex clips: gpu-screen-recorder se cae solo: dos tres\n")
    );
    p.programa("hyprctl", "exit 1");
    assert_eq!(p.correr(&mut clips(&p, &["servicio"])).0, 0);
}

#[test]
fn el_clip_lleva_el_nombre_del_juego() {
    let p = pc();
    let r = p.poner("Clips/Replay 1.mp4", "clip");
    assert_eq!(p.correr(&mut clips(&p, &[r.to_str().unwrap(), "replay"])).0, 0);
    let hay: Vec<String> = std::fs::read_dir(p.ruta("Clips"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(hay.len() == 1 && hay[0].starts_with("Minecraft 20"), "{hay:?}");
    assert!(p.log().contains("Clip guardado Los últimos 30 s de Minecraft\n"));
    assert!(hasta(|| p
        .log()
        .contains(&format!("xdg-open {}\n", p.ruta("Clips").display()))));
    assert_eq!(p.correr(&mut clips(&p, &[r.to_str().unwrap()])).0, 1);
}

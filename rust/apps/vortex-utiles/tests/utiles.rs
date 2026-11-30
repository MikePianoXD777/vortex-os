use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use vortex_utiles::{cierres, convertir, descargas, firmware, instantanea, pegar, sin_choque, wifi};

fn archivo(p: &Path, bytes: usize, hace_s: u64) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![b'x'; bytes]).unwrap();
    let f = fs::File::options().write(true).open(p).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(hace_s))
        .unwrap();
}

#[test]
fn categorias_de_descargas() {
    assert_eq!(descargas::categoria(Path::new("foto.JPG")), Some("Imágenes"));
    assert_eq!(descargas::categoria(Path::new("clase.mp4")), Some("Videos"));
    assert_eq!(descargas::categoria(Path::new("rola.flac")), Some("Música"));
    assert_eq!(descargas::categoria(Path::new("tarea.docx")), Some("Documentos"));
    assert_eq!(descargas::categoria(Path::new("setup.exe")), Some("Instaladores"));
    assert_eq!(descargas::categoria(Path::new("mods.7z")), Some("Comprimidos"));
    assert_eq!(descargas::categoria(Path::new("video.mp4.part")), None);
    assert_eq!(descargas::categoria(Path::new("sin-extension")), None);
}

/// Se mueve lo que ya lleva la espera sin cambiar; lo nuevo, lo vacío, lo que baja (Firefox: «x.mp4» vacío +
/// «x.mp4.part»), lo oculto, las carpetas y el reporte se quedan.
#[test]
fn ordenar_descargas() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    archivo(&d.join("foto.png"), 10, 600);
    archivo(&d.join("tarea.pdf"), 10, 600);
    archivo(&d.join("Imágenes/foto.png"), 10, 600); // ya hay una con ese nombre
    archivo(&d.join("nuevo.zip"), 10, 5);
    archivo(&d.join("bajando.mp4"), 0, 600);
    archivo(&d.join("bajando.mp4.part"), 10, 1);
    archivo(&d.join(".oculto.png"), 10, 600);
    archivo(&d.join("Reporte Vortexine 2026-11-28.txt"), 10, 600);
    archivo(&d.join("raro.xyz"), 10, 600);
    fs::create_dir_all(d.join("carpeta.zip")).unwrap();

    // Lo que ya estaba antes de encender «Descargas ordenadas» se queda.
    let nada = descargas::ordenar(
        d,
        SystemTime::now(),
        Duration::from_secs(120),
        SystemTime::now() + Duration::from_secs(60),
    );
    assert!(nada.movidos.is_empty() && nada.falta.is_none());
    let v = descargas::ordenar(
        d,
        SystemTime::now(),
        Duration::from_secs(120),
        SystemTime::UNIX_EPOCH,
    );
    let mut a: Vec<_> = v
        .movidos
        .iter()
        .map(|(_, a)| a.strip_prefix(d).unwrap().to_path_buf())
        .collect();
    a.sort();
    assert_eq!(
        a,
        vec![
            Path::new("Documentos/tarea.pdf"),
            Path::new("Imágenes/foto (2).png")
        ]
    );
    assert!(d.join("nuevo.zip").exists() && d.join("bajando.mp4").exists());
    assert!(d.join(".oculto.png").exists() && d.join("raro.xyz").exists());
    assert!(d.join("Reporte Vortexine 2026-11-28.txt").exists());
    // Lo que falta: el zip nuevo (unos 115 s) es lo primero que estará listo.
    let falta = v.falta.unwrap();
    assert!(
        falta > Duration::from_secs(100) && falta <= Duration::from_secs(120),
        "{falta:?}"
    );
}

#[test]
fn nombres_sin_choque() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("a.png");
    assert_eq!(sin_choque(p.clone()), p);
    fs::write(&p, "").unwrap();
    fs::write(t.path().join("a (2).png"), "").unwrap();
    assert_eq!(sin_choque(p), t.path().join("a (3).png"));
}

#[test]
fn acciones_de_thunar() {
    let vacio = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<actions>\n<action><unique-id>mia</unique-id></action>\n</actions>\n";
    let con = convertir::con_acciones(vacio).unwrap();
    assert!(con.contains("<unique-id>mia</unique-id>"));
    assert!(con.contains("<command>vortex-utiles convertir webp %F</command>"));
    assert!(con.contains("<submenu>Convertir</submenu>"));
    assert_eq!(con.matches("<action>").count(), 6);
    assert!(con.trim_end().ends_with("</actions>"));
    // Ya están todas: no cambia nada. Y un archivo que no entendemos no se toca.
    assert_eq!(convertir::con_acciones(&con), None);
    assert_eq!(convertir::con_acciones("basura"), None);
}

#[test]
fn snapshot_fstab_y_opciones() {
    let fstab = "# /etc/fstab\nUUID=abc / btrfs subvol=/@,noatime,compress=zstd,subvolid=256 0 0\n\
                 UUID=abc /home btrfs subvol=/@home,noatime 0 0\nUUID=EF /boot vfat defaults 0 2\n";
    let n = instantanea::fstab_con_subvol(fstab, "@vortex-antes");
    assert!(n.contains("UUID=abc / btrfs subvol=/@vortex-antes,noatime,compress=zstd 0 0"));
    assert!(n.contains("UUID=abc /home btrfs subvol=/@home,noatime 0 0"));
    assert!(n.starts_with("# /etc/fstab\n"));

    assert_eq!(
        instantanea::opciones_con_subvol("root=UUID=abc rw rootflags=subvol=@ quiet", "@vortex-antes"),
        "root=UUID=abc rw rootflags=subvol=/@vortex-antes quiet"
    );
    assert_eq!(
        instantanea::opciones_con_subvol("root=UUID=abc rw quiet", "@vortex-antes"),
        "root=UUID=abc rw quiet rootflags=subvol=/@vortex-antes"
    );
    assert_eq!(
        instantanea::subvol_de("rw,relatime,ssd,subvolid=256,subvol=/@"),
        Some("@".into())
    );
}

#[test]
fn snapshot_entrada_de_arranque() {
    let original = instantanea::leer_entrada(
        "# hecha por kernel-install\ntitle Vortexine's OS\nversion 6.18.1-cachyos\nsort-key vortex\n\
         machine-id 0123\nlinux /0123/6.18.1/linux\ninitrd /intel-ucode.img\ninitrd /0123/6.18.1/initrd\n\
         options root=UUID=abc rw rootflags=subvol=/@ quiet\n",
    );
    let e = instantanea::entrada_snapshot(&original, "Antes");
    assert_eq!(
        e,
        "title Antes\nlinux /vortex-antes/linux\ninitrd /vortex-antes/intel-ucode.img\n\
         initrd /vortex-antes/initrd\noptions root=UUID=abc rw rootflags=subvol=/@vortex-antes quiet\n"
    );
}

#[test]
fn cierres_lista_y_nombres() {
    let json = r#"[{"time":1795650484411872,"pid":12625,"uid":1000,"gid":1000,"sig":11,"corefile":"present","exe":"/usr/lib/firefox/gfxtest","size":2817087},
                   {"time":1795650503466926,"pid":12885,"uid":1000,"gid":1000,"sig":6,"corefile":"none","exe":"/usr/bin/python3.14","size":0}]"#;
    let l = cierres::leer_lista(json);
    assert_eq!(l.len(), 2);
    assert_eq!(l[1].pid, 12885);

    assert_eq!(
        cierres::leer_desktop(
            "[Desktop Entry]\nName=Files\nName[es]=Archivos\nExec=env GTK=1 /usr/bin/thunar %U\n[Desktop Action x]\nExec=otro\n"
        ),
        Some(("thunar".into(), "Archivos".into()))
    );
    let apps: HashMap<String, String> = [
        ("firefox".into(), "Firefox".into()),
        ("vortex-studio".into(), "Vortex Studio".into()),
    ]
    .into();
    // gfxtest es un proceso interno de Firefox: no es la app.
    assert_eq!(cierres::nombre_app("/usr/lib/firefox/gfxtest", None, &apps), None);
    assert_eq!(
        cierres::nombre_app("/usr/lib/firefox/firefox", None, &apps),
        Some("Firefox".into())
    );
    assert_eq!(
        cierres::nombre_app(
            "/usr/bin/python3.14",
            Some("/usr/bin/python3 /usr/bin/vortex-studio --abrir x"),
            &apps
        ),
        Some("Vortex Studio".into())
    );
    assert_eq!(
        cierres::nombre_app("/usr/bin/python3.14", Some("python -m pytest -q"), &apps),
        None
    );

    // Los .desktop de intérpretes o de flatpak no cuentan como «esta app».
    let t = tempfile::tempdir().unwrap();
    fs::write(
        t.path().join("a.desktop"),
        "[Desktop Entry]\nName=App de Python\nExec=python3 /opt/app.py\n",
    )
    .unwrap();
    fs::write(
        t.path().join("b.desktop"),
        "[Desktop Entry]\nName=Kitty\nExec=kitty\n",
    )
    .unwrap();
    fs::write(
        t.path().join("com.vscodium.codium.desktop"),
        "[Desktop Entry]\nName=VSCodium\nExec=/usr/bin/flatpak run --branch=stable com.vscodium.codium\n",
    )
    .unwrap();
    let m = cierres::apps_del_lanzador(&[t.path().to_path_buf()]);
    assert_eq!(
        cierres::nombre_app("/app/share/codium/com.vscodium.codium", None, &m),
        Some("VSCodium".into())
    );
    assert!(!m.contains_key("flatpak"));
    assert_eq!(m.get("kitty").map(String::as_str), Some("Kitty"));
    assert!(!m.contains_key("python3"));
}

#[test]
fn firmware_con_actualizacion() {
    let j = r#"{"Devices":[{"Name":"UEFI dbx","Releases":[{"Version":"2"}]},{"Name":"SSD","Releases":[]},{"Name":"Ratón"}]}"#;
    assert_eq!(firmware::con_actualizacion(j), vec!["UEFI dbx".to_string()]);
    assert!(firmware::con_actualizacion("No updatable devices").is_empty());
}

#[test]
fn qr_del_wifi() {
    assert_eq!(
        wifi::texto_qr("Casa", "wpa-psk", "a;b:c"),
        "WIFI:T:WPA;S:Casa;P:a\\;b\\:c;;"
    );
    assert_eq!(
        wifi::texto_qr("Café, libre", "", ""),
        "WIFI:T:nopass;S:Café\\, libre;;"
    );
    assert_eq!(
        wifi::texto_qr("Vieja", "none", "12345"),
        "WIFI:T:nopass;S:Vieja;;"
    );
    assert_eq!(wifi::texto_qr("X", "sae", "k"), "WIFI:T:WPA;S:X;P:k;;");
}

#[test]
fn pegar_limpio() {
    assert_eq!(
        pegar::limpiar(
            "Hola\u{00A0}mundo\u{200B}  \r\nmira https://www.youtube.com/watch?v=abc&si=XYZ&t=10 ya\n\n"
        ),
        "Hola mundo\nmira https://www.youtube.com/watch?v=abc&t=10 ya"
    );
    assert_eq!(
        pegar::limpiar_enlace("https://ejemplo.mx/nota?utm_source=fb&utm_medium=x&id=3&fbclid=Q#parte"),
        "https://ejemplo.mx/nota?id=3#parte"
    );
    assert_eq!(
        pegar::limpiar_enlace("https://ejemplo.mx/?utm_source=fb"),
        "https://ejemplo.mx/"
    );
    // «si» solo es rastreo en YouTube y Spotify.
    assert_eq!(
        pegar::limpiar_enlace("https://otra.com/buscar?si=1"),
        "https://otra.com/buscar?si=1"
    );
    assert_eq!(
        pegar::limpiar_enlace("https://x.com/a/status/1?s=20&t=abc"),
        "https://x.com/a/status/1"
    );
    assert_eq!(pegar::limpiar("sin enlaces"), "sin enlaces");
}

#[test]
fn snapshot_deja_lugar_al_kernel_nuevo() {
    let mb = 1024 * 1024;
    // Kernel + initramfs de 60 MB: hacen falta 60 de la copia, 60 del nuevo y 64 de margen.
    assert!(instantanea::cabe_copia(184 * mb, 60 * mb));
    assert!(!instantanea::cabe_copia(183 * mb, 60 * mb));
    // Antes bastaba con 76 MB libres: así se podía quedar /boot lleno a media actualización.
    assert!(!instantanea::cabe_copia(76 * mb, 60 * mb));
    assert!(!instantanea::cabe_copia(0, u64::MAX));
}

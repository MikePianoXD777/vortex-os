//! Los estilos de escritorio (Mike, 30/11/2026): además de Vortex Shell (el de fábrica, sobre Hyprland),
//! Mac y KDE Plasma sobre el KDE Plasma de verdad, «modificado con nuestra estética y colores», y
//! Windows 11 sobre GNOME con el escritorio de Zorin OS («vamos a usar zorin os, su shell para el de
//! windows»). Los de Plasma son paquetes de aspecto (`plasma/look-and-feel/org.vortex.*`) con su panel,
//! sus colores y su barra de título; aquí se elige, se prepara Plasma antes de arrancarlo y se guarda el
//! panel de cada uno aparte (lo que muevas en el de KDE no se pierde al pasar al de Mac). El de GNOME
//! (`gnome/`) se prepara con `dconf` la primera vez.
//!
//! - La elección: `~/.config/vortex/escritorio` (una palabra: vortex, mac, windows o kde).
//! - El panel de cada estilo: `~/.local/share/vortex/escritorios/<estilo>/`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::ini;

/// Sobre qué escritorio va cada estilo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// Vortex Shell (Hyprland).
    Hyprland,
    /// KDE Plasma, con este paquete de aspecto.
    Plasma(&'static str),
    /// GNOME, con la barra y el menú de Zorin OS.
    Gnome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Estilo {
    pub clave: &'static str,
    pub nombre: &'static str,
    pub base: Base,
    pub descripcion: &'static str,
    /// A quién se le copió (sale al elegirlo y al cambiar).
    pub credito: &'static str,
    /// La RAM que usa recién entrado, sin apps abiertas (medida el 30/11/2026 en la VM de pruebas, 5 GB, con
    /// `vortex escritorio consumo`; 0 = sin medir).
    pub mb: u32,
}

/// En el orden en que los pidió Mike para Ajustes: Vortex Shell, Mac, Windows 11 y KDE Plasma.
pub const ESTILOS: &[Estilo] = &[
    Estilo {
        clave: "vortex",
        nombre: "Vortex Shell",
        base: Base::Hyprland,
        descripcion: "El de fábrica: mosaico, islas, Miku y todo lo de Vortexine's OS",
        credito: "Vortexine's OS: Hyprland y Vortex Shell sobre Serpantinum (Quickshell)",
        mb: 390,
    },
    Estilo {
        clave: "mac",
        nombre: "Mac",
        base: Base::Plasma("org.vortex.mac"),
        descripcion: "De vidrio (liquid glass): barra de menú arriba, dock abajo, botones redondos y fondo de bosque con niebla",
        credito: "Diseño de macOS (Apple), a la manera de WhiteSur de vinceliuice · sobre KDE Plasma (comunidad KDE) · fondo: foto de Michal Klajban (CC BY-SA 4.0)",
        mb: 485,
    },
    Estilo {
        clave: "windows",
        nombre: "Windows 11",
        base: Base::Gnome,
        descripcion: "Con el escritorio de Zorin OS: Inicio y apps al centro, su menú y los colores de Vortex",
        credito: "Diseño de Windows 11 (Microsoft), con el escritorio de Zorin OS: Zorin Taskbar, Zorin Menu y el tema ZorinGrey-Dark (Zorin OS Technologies, GPL) · sobre GNOME (proyecto GNOME)",
        mb: 480,
    },
    Estilo {
        clave: "kde",
        nombre: "KDE Plasma",
        base: Base::Plasma("org.vortex.kde"),
        descripcion: "El Plasma oficial, con su panel de fábrica y los colores de Vortex",
        credito: "KDE Plasma, de la comunidad KDE (KDE e.V.)",
        mb: 470,
    },
];

impl Estilo {
    /// El paquete de aspecto de Plasma (solo los estilos de Plasma).
    pub fn lnf(&self) -> Option<&'static str> {
        match self.base {
            Base::Plasma(l) => Some(l),
            _ => None,
        }
    }

    /// Las sesiones (`/usr/share/wayland-sessions`) que sirven para este estilo; ninguna para Vortex Shell.
    pub fn sesiones(&self) -> &'static [&'static str] {
        match self.base {
            Base::Hyprland => &[],
            Base::Plasma(_) => &["plasma"],
            Base::Gnome => &["gnome", "gnome-wayland"],
        }
    }

    /// Lo que hay que instalar para este estilo (`vortex escritorio instalar …`) y cómo se llama.
    pub fn falta(&self) -> Option<(&'static str, &'static str)> {
        match self.base {
            Base::Hyprland => None,
            Base::Plasma(_) => Some(("kde", "KDE Plasma")),
            Base::Gnome => Some(("gnome", "GNOME")),
        }
    }

    /// El escritorio de abajo, como lo nombra `comunes`: hyprland, plasma o gnome.
    pub fn base_clave(&self) -> &'static str {
        match self.base {
            Base::Hyprland => crate::comunes::HYPRLAND,
            Base::Plasma(_) => crate::comunes::PLASMA,
            Base::Gnome => crate::comunes::GNOME,
        }
    }

    pub fn es_vortex(&self) -> bool {
        self.base == Base::Hyprland
    }
}

pub fn vortex() -> &'static Estilo {
    &ESTILOS[0]
}

/// El estilo por su clave o por cómo lo diría la gente (también las del login: `plasma`, `vortex-mac`…).
pub fn estilo(clave: &str) -> Option<&'static Estilo> {
    let c = clave.trim().to_lowercase();
    let c = c.strip_prefix("vortex-").unwrap_or(&c);
    let c = match c {
        "" | "vortex" | "shell" | "vortex shell" | "fabrica" | "fábrica" => "vortex",
        "kde" | "plasma" | "kde plasma" | "kde-plasma" => "kde",
        "windows" | "win" | "win11" | "windows11" | "windows 11" | "windows-11" => "windows",
        "mac" | "macos" | "osx" => "mac",
        _ => return None,
    };
    ESTILOS.iter().find(|e| e.clave == c)
}

/// Las carpetas que se usan (de las variables XDG, o las de siempre).
#[derive(Debug, Clone)]
pub struct Rutas {
    pub config: PathBuf,
    pub datos: PathBuf,
    pub estado: PathBuf,
    pub runtime: PathBuf,
    /// Donde viven los paquetes de aspecto (`/usr/share/plasma/look-and-feel` y los del usuario).
    pub lnf: Vec<PathBuf>,
}

impl Rutas {
    pub fn del_entorno() -> Self {
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()));
        let xdg = |var: &str, defecto: &str| {
            std::env::var(var)
                .ok()
                .filter(|v| v.starts_with('/'))
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(defecto))
        };
        let datos = xdg("XDG_DATA_HOME", ".local/share");
        Rutas {
            config: xdg("XDG_CONFIG_HOME", ".config"),
            estado: xdg("XDG_STATE_HOME", ".local/state"),
            runtime: std::env::var("XDG_RUNTIME_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| std::env::temp_dir()),
            lnf: vec![
                datos.join("plasma/look-and-feel"),
                PathBuf::from("/usr/share/plasma/look-and-feel"),
            ],
            datos,
        }
    }

    pub fn eleccion(&self) -> PathBuf {
        self.config.join("vortex/escritorio")
    }
    pub fn escritorios(&self) -> PathBuf {
        self.datos.join("vortex/escritorios")
    }
    /// La marca de «cambiar de escritorio»: la deja `cambiar` antes de cerrar el escritorio y la lee la
    /// sesión (`sesion`) cuando el escritorio termina, para entrar al nuevo sin pedir la contraseña.
    pub fn marca_cambio(&self) -> PathBuf {
        self.runtime.join("vortex-cambiar-escritorio")
    }
}

/// El estilo elegido (Vortex Shell si no hay o no se entiende).
pub fn leer_eleccion(r: &Rutas) -> &'static Estilo {
    fs::read_to_string(r.eleccion())
        .ok()
        .and_then(|t| estilo(&t))
        .unwrap_or_else(vortex)
}

pub fn guardar_eleccion(r: &Rutas, e: &Estilo) -> io::Result<()> {
    let f = r.eleccion();
    if let Some(d) = f.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(f, format!("{}\n", e.clave))
}

/// ¿Se puede entrar directo al prender, con el shell bloqueado? Solo Vortex Shell sabe arrancar bloqueado;
/// con otro estilo (si su escritorio está) sale el inicio de sesión. Si su escritorio no está, la sesión
/// cae a Vortex Shell, así que también se entra directo.
pub fn puede_arrancar_bloqueado(elegido: &Estilo, hay_su_escritorio: bool) -> bool {
    elegido.es_vortex() || !hay_su_escritorio
}

/// Los archivos de Plasma que guardan los paneles y sus widgets: van aparte por estilo.
pub const ARCHIVOS_PANEL: &[&str] = &["plasma-org.kde.plasma.desktop-appletsrc", "plasmashellrc"];

fn mover(de: &Path, a: &Path) -> io::Result<()> {
    if let Some(d) = a.parent() {
        fs::create_dir_all(d)?;
    }
    if fs::rename(de, a).is_err() {
        fs::copy(de, a)?;
        fs::remove_file(de)?;
    }
    Ok(())
}

/// Deja en `~/.config` el panel del estilo `clave` (el que tenía la última vez, o ninguno: Plasma arma
/// entonces el de fábrica del paquete de aspecto). El del estilo anterior se guarda en su carpeta.
pub fn cambiar_panel(r: &Rutas, clave: &str) -> io::Result<()> {
    let marca = r.escritorios().join("plasma-actual");
    let actual = fs::read_to_string(&marca).unwrap_or_default().trim().to_string();
    if actual == clave {
        return Ok(());
    }
    // Lo que hubiera de un Plasma de antes (sin marca) se guarda como «antes», por si acaso.
    let de = if actual.is_empty() {
        "antes".to_string()
    } else {
        actual
    };
    for a in ARCHIVOS_PANEL {
        let vivo = r.config.join(a);
        if vivo.exists() {
            mover(&vivo, &r.escritorios().join(&de).join(a))?;
        }
    }
    for a in ARCHIVOS_PANEL {
        let guardado = r.escritorios().join(clave).join(a);
        if guardado.exists() {
            mover(&guardado, &r.config.join(a))?;
        }
    }
    fs::create_dir_all(r.escritorios())?;
    fs::write(marca, format!("{clave}\n"))
}

/// El paquete de aspecto instalado (el del usuario gana).
pub fn carpeta_lnf(r: &Rutas, id: &str) -> Option<PathBuf> {
    r.lnf
        .iter()
        .map(|d| d.join(id))
        .find(|d| d.join("metadata.json").is_file())
}

/// Prepara Plasma para el estilo `e` antes de arrancarlo: su panel y lo de su paquete de aspecto
/// (colores, barra de título, íconos, letra, sin desenfoque) en los archivos de `~/.config`.
pub fn preparar_plasma(r: &Rutas, e: &Estilo) -> io::Result<()> {
    let Some(id) = e.lnf() else { return Ok(()) };
    cambiar_panel(r, e.clave)?;
    atajo_miku_plasma(r)?;
    let mut cambios = Vec::new();
    if let Some(dir) = carpeta_lnf(r, id) {
        let defaults = fs::read_to_string(dir.join("contents/defaults")).unwrap_or_default();
        cambios = ini::leer_defaults(&defaults);
    }
    cambios.push(ini::Cambio {
        archivo: "kdeglobals".into(),
        grupo: "[KDE]".into(),
        clave: "LookAndFeelPackage".into(),
        valor: id.into(),
    });
    ini::aplicar(&r.config, &cambios)
}

/// Miku (Super+O) como en Vortex Shell (Mike, 02/12/2026: «y miku porq no funciona aqui?»): Plasma abre un
/// lanzador con el atajo del grupo `[services][<lanzador>]` de `kglobalshortcutsrc`. Si ya le pusiste otro
/// atajo (o ninguno, con «none»), se respeta.
pub const LANZADOR_MIKU: &str = "vortex-miku.desktop";

pub fn atajo_miku_plasma(r: &Rutas) -> io::Result<()> {
    let f = r.config.join("kglobalshortcutsrc");
    let texto = fs::read_to_string(&f).unwrap_or_default();
    let grupo = format!("[services][{LANZADOR_MIKU}]");
    if ini::leer(&texto, &grupo, "_launch").is_some() {
        return Ok(());
    }
    fs::create_dir_all(&r.config)?;
    fs::write(f, ini::poner(&texto, &grupo, "_launch", "Meta+O"))
}

/// Miku en GNOME: un atajo propio (Super+O, `vortex-miku`). GNOME trae Super+O para bloquear el giro de la
/// pantalla (solo sirve en tabletas): se le deja su tecla dedicada.
pub const ATAJO_MIKU_GNOME: &str =
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/vortex-miku/";
const ATAJOS_GNOME: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings";
const GIRO_GNOME: &str = "/org/gnome/settings-daemon/plugins/media-keys/rotate-video-lock-static";

fn dconf_leer(clave: &str) -> String {
    std::process::Command::new("dconf")
        .args(["read", clave])
        .stderr(std::process::Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn atajo_miku_gnome() {
    let lista = dconf_leer(ATAJOS_GNOME);
    let nueva = unir_extensiones(&lista, &[ATAJO_MIKU_GNOME]);
    if nueva != lista {
        dconf(&["write", ATAJOS_GNOME, &nueva], None);
    }
    if dconf_leer(&format!("{ATAJO_MIKU_GNOME}binding")).is_empty() {
        dconf(&["write", &format!("{ATAJO_MIKU_GNOME}name"), "'Miku'"], None);
        dconf(
            &["write", &format!("{ATAJO_MIKU_GNOME}command"), "'vortex-miku'"],
            None,
        );
        dconf(
            &["write", &format!("{ATAJO_MIKU_GNOME}binding"), "'<Super>o'"],
            None,
        );
    }
    let giro = dconf_leer(GIRO_GNOME);
    if giro.is_empty() || giro.to_lowercase().contains("<super>o'") {
        dconf(&["write", GIRO_GNOME, "['XF86RotationLockToggle']"], None);
    }
}

/// Las extensiones de GNOME del estilo Windows 11: la barra y el menú de Zorin OS, el tema del shell
/// (ZorinGrey-Dark, con `user-theme`) y la nuestra, que al entrar deja ver el escritorio.
pub const EXTENSIONES_WINDOWS: &[&str] = &[
    "zorin-taskbar@zorinos.com",
    "zorin-menu@zorinos.com",
    "user-theme@gnome-shell-extensions.gcampax.github.com",
    "vortex-windows@vortexine.org",
];

/// Los ajustes de fábrica del estilo Windows 11 (un archivo de `dconf load /`).
pub const DCONF_WINDOWS: &str = "/usr/share/vortex/escritorios/windows.dconf";

/// Junta la lista de extensiones encendidas de GNOME (como la escribe `dconf read`, p. ej.
/// `['a@b', 'c@d']`, o vacía) con las nuestras, sin repetir; devuelve la lista para `dconf write`.
pub fn unir_extensiones(actual: &str, nuestras: &[&str]) -> String {
    let mut v: Vec<String> = actual
        .split('\'')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect();
    for n in nuestras {
        if !v.iter().any(|x| x == n) {
            v.push((*n).to_string());
        }
    }
    let partes: Vec<String> = v.iter().map(|x| format!("'{x}'")).collect();
    format!("[{}]", partes.join(", "))
}

fn dconf(args: &[&str], entrada: Option<&Path>) -> bool {
    let mut c = std::process::Command::new("dconf");
    c.args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(f) = entrada {
        match fs::File::open(f) {
            Ok(f) => {
                c.stdin(f);
            }
            Err(_) => return false,
        }
    }
    c.status().is_ok_and(|s| s.success())
}

/// Prepara GNOME para el estilo Windows 11: la primera vez carga sus ajustes de fábrica (después lo que
/// cambies se queda) y cada vez se asegura de que la barra y el menú de Zorin estén encendidos.
pub fn preparar_gnome(r: &Rutas, ajustes: &Path) -> io::Result<()> {
    let listo = r.escritorios().join("windows/gnome-listo");
    if !listo.exists() && dconf(&["load", "/"], Some(ajustes)) {
        if let Some(d) = listo.parent() {
            fs::create_dir_all(d)?;
        }
        fs::write(&listo, "")?;
    }
    let actual = std::process::Command::new("dconf")
        .args(["read", "/org/gnome/shell/enabled-extensions"])
        .stderr(std::process::Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let lista = unir_extensiones(&actual, EXTENSIONES_WINDOWS);
    dconf(&["write", "/org/gnome/shell/enabled-extensions", &lista], None);
    dconf(
        &["write", "/org/gnome/shell/disable-user-extensions", "false"],
        None,
    );
    atajo_miku_gnome();
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn rutas(dir: &Path) -> Rutas {
        Rutas {
            config: dir.join("config"),
            datos: dir.join("datos"),
            estado: dir.join("estado"),
            runtime: dir.join("run"),
            lnf: vec![dir.join("lnf")],
        }
    }

    #[test]
    fn nombres_que_se_entienden() {
        assert_eq!(estilo("Plasma").unwrap().clave, "kde");
        assert_eq!(estilo("vortex-windows").unwrap().clave, "windows");
        assert_eq!(estilo(" Windows 11\n").unwrap().clave, "windows");
        assert_eq!(estilo("macOS").unwrap().clave, "mac");
        assert_eq!(estilo("").unwrap().clave, "vortex");
        assert!(estilo("gnome").is_none());
        // Al prender: directo y bloqueado solo con Vortex Shell (o si su escritorio ya no está).
        assert!(puede_arrancar_bloqueado(vortex(), true));
        assert!(!puede_arrancar_bloqueado(estilo("mac").unwrap(), true));
        assert!(puede_arrancar_bloqueado(estilo("mac").unwrap(), false));
        assert!(!puede_arrancar_bloqueado(estilo("windows").unwrap(), true));
        // Mac y KDE van sobre Plasma con su paquete; Windows sobre GNOME (Zorin); todos con crédito.
        for e in ESTILOS {
            assert!(!e.credito.is_empty());
            assert_eq!(e.es_vortex(), e.clave == "vortex");
            assert_eq!(e.lnf().is_some(), e.clave == "mac" || e.clave == "kde");
        }
        let w = estilo("windows").unwrap();
        assert_eq!(w.base, Base::Gnome);
        assert_eq!(w.falta(), Some(("gnome", "GNOME")));
        assert!(w.sesiones().contains(&"gnome"));
        assert!(w.credito.contains("Zorin"));
        assert_eq!(estilo("mac").unwrap().falta(), Some(("kde", "KDE Plasma")));
        assert!(vortex().sesiones().is_empty());
    }

    #[test]
    fn extensiones_de_gnome_sin_repetir() {
        let n = &["zorin-taskbar@zorinos.com", "zorin-menu@zorinos.com"];
        assert_eq!(
            unir_extensiones("", n),
            "['zorin-taskbar@zorinos.com', 'zorin-menu@zorinos.com']"
        );
        assert_eq!(
            unir_extensiones("@as []", n),
            "['zorin-taskbar@zorinos.com', 'zorin-menu@zorinos.com']"
        );
        assert_eq!(
            unir_extensiones("['otra@x.org', 'zorin-menu@zorinos.com']\n", n),
            "['otra@x.org', 'zorin-menu@zorinos.com', 'zorin-taskbar@zorinos.com']"
        );
    }

    #[test]
    fn eleccion_y_panel_de_cada_estilo() {
        let d = tempfile::tempdir().unwrap();
        let r = rutas(d.path());
        assert_eq!(leer_eleccion(&r).clave, "vortex");
        guardar_eleccion(&r, estilo("mac").unwrap()).unwrap();
        assert_eq!(leer_eleccion(&r).clave, "mac");

        // Un Plasma de antes: se guarda como «antes» y Windows arranca con su panel de fábrica.
        fs::create_dir_all(&r.config).unwrap();
        fs::write(r.config.join(ARCHIVOS_PANEL[0]), "viejo").unwrap();
        cambiar_panel(&r, "windows").unwrap();
        assert!(!r.config.join(ARCHIVOS_PANEL[0]).exists());
        assert_eq!(
            fs::read_to_string(r.escritorios().join("antes").join(ARCHIVOS_PANEL[0])).unwrap(),
            "viejo"
        );

        // Lo que se movió en Windows se queda en Windows al pasar a Mac y vuelve al regresar.
        fs::write(r.config.join(ARCHIVOS_PANEL[0]), "windows").unwrap();
        cambiar_panel(&r, "mac").unwrap();
        assert!(!r.config.join(ARCHIVOS_PANEL[0]).exists());
        fs::write(r.config.join(ARCHIVOS_PANEL[0]), "mac").unwrap();
        cambiar_panel(&r, "windows").unwrap();
        assert_eq!(
            fs::read_to_string(r.config.join(ARCHIVOS_PANEL[0])).unwrap(),
            "windows"
        );
        // El mismo estilo no mueve nada.
        cambiar_panel(&r, "windows").unwrap();
        assert_eq!(
            fs::read_to_string(r.config.join(ARCHIVOS_PANEL[0])).unwrap(),
            "windows"
        );
    }

    #[test]
    fn prepara_plasma_con_su_paquete() {
        let d = tempfile::tempdir().unwrap();
        let r = rutas(d.path());
        let p = d.path().join("lnf/org.vortex.mac");
        fs::create_dir_all(p.join("contents")).unwrap();
        fs::write(p.join("metadata.json"), "{}").unwrap();
        fs::write(
            p.join("contents/defaults"),
            "[kdeglobals][General]\nColorScheme=VortexBlanco\n[kwinrc][org.kde.kdecoration2]\nButtonsOnLeft=XIA\n",
        )
        .unwrap();
        preparar_plasma(&r, estilo("mac").unwrap()).unwrap();
        let kg = fs::read_to_string(r.config.join("kdeglobals")).unwrap();
        assert_eq!(
            ini::leer(&kg, "[General]", "ColorScheme").as_deref(),
            Some("VortexBlanco")
        );
        assert_eq!(
            ini::leer(&kg, "[KDE]", "LookAndFeelPackage").as_deref(),
            Some("org.vortex.mac")
        );
        let kw = fs::read_to_string(r.config.join("kwinrc")).unwrap();
        assert_eq!(
            ini::leer(&kw, "[org.kde.kdecoration2]", "ButtonsOnLeft").as_deref(),
            Some("XIA")
        );
        // Miku con Super+O, sin pisar un atajo que ya tengas.
        let ks = fs::read_to_string(r.config.join("kglobalshortcutsrc")).unwrap();
        assert_eq!(
            ini::leer(&ks, "[services][vortex-miku.desktop]", "_launch").as_deref(),
            Some("Meta+O")
        );
        fs::write(
            r.config.join("kglobalshortcutsrc"),
            "[services][vortex-miku.desktop]\n_launch=none\n",
        )
        .unwrap();
        preparar_plasma(&r, estilo("kde").unwrap()).unwrap();
        let ks = fs::read_to_string(r.config.join("kglobalshortcutsrc")).unwrap();
        assert_eq!(
            ini::leer(&ks, "[services][vortex-miku.desktop]", "_launch").as_deref(),
            Some("none")
        );
        // Vortex Shell no toca nada de Plasma.
        let d2 = tempfile::tempdir().unwrap();
        let r2 = rutas(d2.path());
        preparar_plasma(&r2, vortex()).unwrap();
        assert!(!r2.config.exists());
    }
}

//! `vortex-onedrive` (1.10): OneDrive como una carpeta más (`~/OneDrive`), con rclone. Sirve con cualquier cuenta de
//! Microsoft (personal, del trabajo o de la escuela). Lo usa el panel «OneDrive» del shell
//! (`shell/src/quickshell/onedrive/`) y también sirve en la terminal (`vortex onedrive …`).
//!
//! ```text
//! vortex-onedrive estado        JSON para el panel
//! vortex-onedrive conectar      instala rclone si falta (pkexec), abre el navegador para iniciar sesión y monta la
//!                               carpeta; se queda montada en cada inicio de sesión
//! vortex-onedrive montar        vuelve a montar la carpeta (si se cayó)
//! vortex-onedrive abrir         abre la carpeta en el gestor de archivos
//! vortex-onedrive desconectar   desmonta y olvida la cuenta (los archivos siguen en OneDrive)
//! ```
//!
//! La carpeta se monta con `rclone mount` y caché completa: los archivos se bajan al abrirlos y lo que guardas se sube
//! solo. La cuenta (token de rclone) queda en `~/.config/vortex/onedrive/rclone.conf` (0600) y no en
//! `~/.config/rclone`, para no mezclarse con el rclone de la persona. rclone no ve «Compartido conmigo»: lo compartido
//! se agrega a «Mis archivos» desde la web (el panel lo explica).
//!
//! De la carpeta y de la caché nunca se borra nada: lo más que se quita es la carpeta vacía y sin montar. Lo que quedó
//! por subir en la caché lo sube rclone al volver a conectar.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use vortex_core::json::{J, cargar, dumps};
use vortex_core::procesos::{correr, cual};
use vortex_core::rutas;

use crate::decir;

const UNIDAD: &str = "vortex-onedrive.service";
const UNIDAD_FALLO: &str = "vortex-onedrive-fallo.service";
const WEB: &str = "https://onedrive.live.com/";
const SIN_SESION: &str =
    "No se completó el inicio de sesión. Vuelve a intentarlo y acepta los permisos en el navegador.";
/// El espacio se vuelve a preguntar a los 5 min.
const ESPACIO_VALE: Duration = Duration::from_secs(300);

struct OneDrive {
    home: String,
    conf_dir: PathBuf,
    rc: PathBuf,
    conectando: PathBuf,
    error: PathBuf,
    about: PathBuf,
    cache: PathBuf,
    carpeta: String,
    unidades: PathBuf,
    marcadores: PathBuf,
}

/// La marca de «conectando», que se quita pase lo que pase.
struct Marca<'a>(&'a Path);

impl Drop for Marca<'_> {
    fn drop(&mut self) {
        quitar(self.0);
    }
}

/// Borra un archivo (nunca una carpeta); si no estaba, nada.
fn quitar(p: &Path) {
    let _ = fs::remove_file(p);
}

fn orden(programa: &str, args: &[&str]) -> Command {
    let mut c = Command::new(programa);
    c.args(args);
    c
}

fn callado(c: &mut Command) -> bool {
    c.stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Lo deja corriendo aparte: sigue aunque este comando termine.
fn aparte(programa: &str, arg: &str) {
    callado(orden("setsid", &["-f", programa, arg]).stdin(Stdio::null()));
}

fn notificar(cuerpo: &str) {
    if cual("notify-send").is_some() {
        let _ = orden(
            "notify-send",
            &["-a", "Vortexine's OS", "-i", "folder-remote", "OneDrive", cuerpo],
        )
        .stderr(Stdio::null())
        .status();
    }
}

fn leer(p: &Path) -> String {
    fs::read(p)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

fn escribir(p: &Path, texto: &str) -> io::Result<()> {
    fs::create_dir_all(p.parent().unwrap_or(Path::new(".")))?;
    fs::write(p, texto)
}

impl OneDrive {
    fn del_entorno() -> Self {
        let home = std::env::var("HOME").unwrap_or_default();
        let config = rutas::config();
        let xdg = config.parent().unwrap_or(Path::new("/")).to_path_buf();
        let estado_dir = rutas::estado();
        let conf_dir = config.join("onedrive");
        OneDrive {
            rc: conf_dir.join("rclone.conf"),
            conf_dir,
            conectando: estado_dir.join("onedrive-conectando"),
            error: estado_dir.join("onedrive-error"),
            about: estado_dir.join("onedrive-espacio.json"),
            cache: rutas::cache().join("onedrive"),
            carpeta: std::env::var("VORTEX_ONEDRIVE_CARPETA")
                .ok()
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| format!("{home}/OneDrive")),
            unidades: xdg.join("systemd/user"),
            marcadores: xdg.join("gtk-3.0/bookmarks"),
            home,
        }
    }

    /// Deja el error para el panel, avisa y lo dice.
    fn fallo(&self, texto: &str) -> i32 {
        let _ = escribir(&self.error, &format!("{texto}\n"));
        notificar(texto);
        eprintln!("vortex-onedrive: {texto}");
        1
    }

    /// 4.0.6: sin drive_id rclone no puede montar («unable to get drive_id and drive_type»): esa cuenta no cuenta como
    /// conectada, y «conectar» vuelve a iniciar sesión.
    fn conectado(&self) -> bool {
        let t = leer(&self.rc);
        let hay = |principio: &str| t.lines().any(|l| l.starts_with(principio));
        hay("[onedrive]")
            && hay("token = ")
            && t.lines()
                .any(|l| l.strip_prefix("drive_id = ").is_some_and(|v| !v.is_empty()))
    }

    fn montado(&self) -> bool {
        callado(&mut orden("mountpoint", &["-q", &self.carpeta]))
    }

    /// Otro «conectar» sigue trabajando. El número solo no basta: la marca puede ser de antes de reiniciar y ese número,
    /// ahora de otro programa.
    fn conectando(&self) -> bool {
        let pid = leer(&self.conectando);
        let pid = pid.trim();
        !pid.is_empty()
            && pid.bytes().all(|b| b.is_ascii_digit())
            && leer(Path::new(&format!("/proc/{pid}/cmdline"))).contains("onedrive")
    }

    fn marcador(&self) -> String {
        format!("file://{} OneDrive", self.carpeta.replace(' ', "%20"))
    }

    /// El acceso a la carpeta en el panel lateral de Thunar.
    fn poner_marcador(&self) {
        let linea = self.marcador();
        let t = leer(&self.marcadores);
        if t.lines().any(|l| l == linea) {
            return;
        }
        let salto = if t.is_empty() || t.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        let _ = fs::create_dir_all(self.marcadores.parent().unwrap_or(Path::new(".")));
        let _ = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&self.marcadores)
            .and_then(|mut f| f.write_all(format!("{salto}{linea}\n").as_bytes()));
    }

    fn quitar_marcador(&self) {
        let linea = self.marcador();
        // Si no se entiende (no es UTF-8) no se toca.
        let Ok(t) = fs::read_to_string(&self.marcadores) else {
            return;
        };
        if t.lines().any(|l| l == linea) {
            let queda: String = t
                .split_inclusive('\n')
                .filter(|l| l.trim_end_matches('\n') != linea)
                .collect();
            let _ = vortex_core::config::escribir_seguro(&self.marcadores, queda);
        }
    }

    fn escribir_unidad(&self) -> io::Result<()> {
        let yo = cual("vortex-onedrive")
            .or_else(|| std::env::current_exe().ok())
            .unwrap_or_else(|| "/usr/local/bin/vortex-onedrive".into());
        let (carpeta, error) = (&self.carpeta, self.error.display());
        let (rc, cache, yo) = (self.rc.display(), self.cache.display(), yo.display());
        escribir(
            &self.unidades.join(UNIDAD),
            &format!(
                r#"# Vortexine's OS (vortex onedrive): OneDrive en {carpeta}. Lo crea y lo borra vortex-onedrive.
[Unit]
Description=OneDrive en la carpeta {carpeta}
After=network-online.target
# 4.0.6: si falla 3 veces en 5 min, se rinde (antes reintentaba cada 20 s para siempre) y
# {UNIDAD_FALLO} deja el aviso para el panel. Un fallo suelto (sin red al arrancar) no avisa.
StartLimitIntervalSec=300
StartLimitBurst=3
OnFailure={UNIDAD_FALLO}

[Service]
Type=notify
ExecStartPre=/usr/bin/mkdir -p "{carpeta}"
ExecStart=/usr/bin/rclone mount onedrive: "{carpeta}" --config "{rc}" --cache-dir "{cache}" --vfs-cache-mode full --vfs-cache-max-size 10G --vfs-cache-max-age 168h --dir-cache-time 1m --poll-interval 1m --volname OneDrive
ExecStop=/usr/bin/fusermount3 -uz "{carpeta}"
Restart=on-failure
RestartSec=20
ExecStartPost=/usr/bin/rm -f "{error}"

[Install]
WantedBy=default.target
"#
            ),
        )?;
        escribir(
            &self.unidades.join(UNIDAD_FALLO),
            &format!(
                r#"# Vortexine's OS (vortex onedrive): cuando {UNIDAD} se rinde, deja el aviso para el panel.
[Unit]
Description=Aviso de OneDrive cuando no se pudo montar

[Service]
Type=oneshot
ExecStart="{yo}" fallo-montaje
"#
            ),
        )
    }

    fn montar(&self) -> Result<(), String> {
        if !self.conectado() {
            return Err("OneDrive no está conectado.".into());
        }
        if self.montado() {
            return Ok(());
        }
        // Encima de archivos tuyos no se monta: quedarían tapados.
        if fs::read_dir(&self.carpeta).is_ok_and(|mut d| d.next().is_some()) {
            let corta = match self.carpeta.strip_prefix(&self.home) {
                Some(r) if !self.home.is_empty() => format!("~{r}"),
                _ => self.carpeta.clone(),
            };
            return Err(format!(
                "Ya tienes una carpeta {corta} con archivos: muévela o cámbiale el nombre y vuelve a intentar."
            ));
        }
        let no_monto =
            || format!("No se pudo montar la carpeta de OneDrive (mira: journalctl --user -u {UNIDAD}).");
        let _ = fs::create_dir_all(&self.carpeta);
        let _ = fs::create_dir_all(&self.cache);
        self.escribir_unidad().map_err(|_| no_monto())?;
        let _ = orden("systemctl", &["--user", "daemon-reload"]).status();
        callado(&mut orden("systemctl", &["--user", "enable", UNIDAD]));
        let arranco = orden("systemctl", &["--user", "restart", UNIDAD])
            .status()
            .is_ok_and(|s| s.success());
        if !arranco {
            return Err(no_monto());
        }
        for i in 0.. {
            if self.montado() {
                break;
            }
            if i == 20 {
                return Err(no_monto());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        self.poner_marcador();
        quitar(&self.error);
        Ok(())
    }

    fn conectar(&self) -> i32 {
        if self.conectando() {
            eprintln!("Ya se está conectando.");
            return 0;
        }
        let _ = fs::create_dir_all(&self.conf_dir);
        let _ = escribir(&self.conectando, &format!("{}\n", std::process::id()));
        {
            let _marca = Marca(&self.conectando);
            quitar(&self.error);
            if let Err(e) = self.iniciar_sesion().and_then(|()| self.montar()) {
                return self.fallo(&e);
            }
            self.espacio();
            // Ya conectó: el aviso de abajo espera el clic y el panel no debe seguir en «Conectando…».
        }
        let clic = orden(
            "notify-send",
            &[
                "-a",
                "Vortexine's OS",
                "-i",
                "folder-remote",
                "-A",
                "abrir=Abrir",
                "OneDrive listo",
                "Tus archivos de OneDrive están en la carpeta OneDrive (también en Thunar, a la izquierda).",
            ],
        )
        .stderr(Stdio::null())
        .output();
        if clic.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "abrir") {
            self.abrir();
        }
        0
    }

    /// Instala lo que falte y, si no hay cuenta, abre el navegador para iniciar sesión.
    fn iniciar_sesion(&self) -> Result<(), String> {
        let faltan: Vec<&str> = [("rclone", "rclone"), ("fusermount3", "fuse3")]
            .iter()
            .filter(|(programa, _)| cual(programa).is_none())
            .map(|(_, paquete)| *paquete)
            .collect();
        if !faltan.is_empty() {
            notificar("Instalando lo necesario (te pide tu contraseña)…");
            let mut c = orden("pkexec", &["pacman", "-S", "--needed", "--noconfirm"]);
            if !callado(c.args(&faltan)) {
                let f = faltan.join(" ");
                return Err(format!("No se pudo instalar {f} (a mano: sudo pacman -S {f})."));
            }
        }
        if !self.conectado() {
            quitar(&self.rc);
            notificar("Se abrió el navegador: inicia sesión con tu cuenta de Microsoft y acepta.");
            let mut c = orden("timeout", &["900", "rclone", "--config"]);
            // Abre el navegador e inicia sesión; lo demás (tipo de cuenta, cuál OneDrive) toma lo de siempre.
            c.arg(&self.rc)
                .args(["config", "create", "onedrive", "onedrive", "config_is_local=true"]);
            let registro = fs::File::create(self.conf_dir.join("conectar.log"));
            if let Ok((a, b)) = registro.and_then(|a| Ok((a.try_clone()?, a))) {
                c.stdout(a).stderr(b);
            }
            if !c.status().is_ok_and(|s| s.success()) || !self.conectado() {
                return Err(SIN_SESION.into());
            }
        }
        let _ = fs::set_permissions(&self.rc, fs::Permissions::from_mode(0o600));
        Ok(())
    }

    /// El espacio guardado todavía sirve.
    fn espacio_al_dia(&self) -> bool {
        fs::metadata(&self.about).is_ok_and(|m| {
            m.len() > 0
                && m.modified().is_ok_and(|t| {
                    SystemTime::now()
                        .duration_since(t)
                        .map_or(true, |d| d < ESPACIO_VALE)
                })
        })
    }

    /// Espacio usado y total, guardado 5 min (pide a internet: el panel no debe esperarlo). Si OneDrive no contesta, se
    /// queda el de antes.
    fn espacio(&self) -> Option<String> {
        if !self.conectado() || cual("rclone").is_none() {
            return None;
        }
        if self.espacio_al_dia() {
            return Some(leer(&self.about));
        }
        let mut c = orden("rclone", &["--config"]);
        c.arg(&self.rc)
            .args(["about", "onedrive:", "--json"])
            .stdin(Stdio::null());
        let o = correr(&mut c, Duration::from_secs(20)).filter(|o| o.status.success())?;
        let t = String::from_utf8_lossy(&o.stdout).trim_end().to_string() + "\n";
        cargar(&t)?.get("total").filter(|x| !x.nulo())?;
        escribir(&self.about, &t).ok()?;
        Some(t)
    }

    fn estado(&self) -> i32 {
        let conectado = self.conectado();
        let rc = leer(&self.rc);
        let tipo = rc
            .lines()
            .find_map(|l| l.strip_prefix("drive_type = "))
            .unwrap_or_default();
        let espacio = cargar(&leer(&self.about));
        let bytes = |clave: &str| {
            espacio
                .as_ref()
                .and_then(|e| e.get(clave))
                .filter(|x| x.verdad() || matches!(x, J::V(serde_json::Value::Number(_))))
                .map_or("-1".into(), |x| dumps(x, None))
        };
        // El espacio se pone al día por detrás, sin hacer esperar al panel.
        if conectado
            && !self.espacio_al_dia()
            && let Ok(yo) = std::env::current_exe()
        {
            aparte(&yo.to_string_lossy(), "espacio");
        }
        let texto = |t: &str| serde_json::Value::from(t).to_string();
        decir(&format!(
            "{{\"rclone\":{},\"conectado\":{conectado},\"montado\":{},\"conectando\":{},\"tipo\":{},\"error\":{},\"carpeta\":{},\"usado\":{},\"total\":{}}}\n",
            cual("rclone").is_some(),
            self.montado(),
            self.conectando(),
            texto(tipo),
            texto(leer(&self.error).trim_end_matches('\n')),
            texto(&self.carpeta),
            bytes("used"),
            bytes("total"),
        ));
        0
    }

    /// Lo llama la unidad cuando rclone no pudo montar: deja el error para el panel y avisa una vez.
    fn fallo_montaje(&self) {
        if self.error.is_file() {
            return;
        }
        let _ = escribir(
            &self.error,
            "OneDrive no pudo abrir tu cuenta. Desconéctalo y vuelve a conectarlo desde el panel.\n",
        );
        notificar("No pudo abrir tu cuenta. Desconéctalo y vuelve a conectarlo desde el panel de OneDrive.");
    }

    /// Lo llama «vortex actualizar»: reescribe la unidad de quien ya tenía OneDrive (con el límite de reintentos) y, si
    /// la cuenta está rota, apaga la unidad para que no se quede reintentando.
    fn poner_al_dia(&self) {
        if !self.unidades.join(UNIDAD).is_file() {
            return;
        }
        if let Err(e) = self.escribir_unidad() {
            eprintln!("vortex-onedrive: no pude escribir {UNIDAD}: {e}");
        }
        let _ = orden("systemctl", &["--user", "daemon-reload"])
            .stderr(Stdio::null())
            .status();
        if !self.conectado() {
            callado(&mut orden("systemctl", &["--user", "disable", "--now", UNIDAD]));
            self.fallo_montaje();
        }
    }

    fn abrir(&self) {
        aparte("xdg-open", if self.montado() { &self.carpeta } else { WEB });
    }

    fn desconectar(&self) {
        // La caché no se borra: si quedó algo por subir, rclone lo sube al volver a conectar.
        callado(&mut orden("systemctl", &["--user", "disable", "--now", UNIDAD]));
        if self.montado() {
            let _ = orden("fusermount3", &["-uz", &self.carpeta])
                .stderr(Stdio::null())
                .status();
        }
        for u in [UNIDAD, UNIDAD_FALLO] {
            quitar(&self.unidades.join(u));
        }
        quitar(&self.about);
        quitar(&self.error);
        let _ = orden("systemctl", &["--user", "daemon-reload"])
            .stderr(Stdio::null())
            .status();
        quitar(&self.rc);
        quitar(&self.conf_dir.join("conectar.log"));
        let _ = fs::remove_dir(&self.conf_dir);
        // `remove_dir` solo quita una carpeta vacía; montada, ni se intenta.
        if Path::new(&self.carpeta).is_dir() && !self.montado() {
            let _ = fs::remove_dir(&self.carpeta);
        }
        self.quitar_marcador();
    }
}

pub fn principal(args: &[String]) -> i32 {
    let o = OneDrive::del_entorno();
    match args.first().map_or("estado", String::as_str) {
        "estado" | "" => return o.estado(),
        "conectar" => return o.conectar(),
        "montar" => {
            if let Err(e) = o.montar() {
                return o.fallo(&e);
            }
        }
        "espacio" => decir(&o.espacio().unwrap_or_default()),
        "abrir" => o.abrir(),
        "desconectar" => o.desconectar(),
        "fallo-montaje" => o.fallo_montaje(),
        "poner-al-dia" => o.poner_al_dia(),
        _ => {
            eprintln!("uso: vortex-onedrive [estado | conectar | montar | abrir | desconectar]");
            return 2;
        }
    }
    0
}

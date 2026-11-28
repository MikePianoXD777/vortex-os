//! DNS sin anuncios (4.6): el sistema pregunta a los DNS de AdGuard (gratis, sin cuenta), que no responden los
//! dominios de anuncios y rastreadores. Así se bloquean en todo el sistema (navegador, apps y juegos) sin nada
//! corriendo en tu PC. Es un archivo de systemd-resolved y se quita borrándolo.
//!
//! `Domains=~.` hace que resolved le pregunte todo a AdGuard: el DNS de la red (el de tu módem, que le pasa
//! NetworkManager) solo se usa para lo que no tiene ruta, y con `~.` todo la tiene. (El DNS «global» de
//! NetworkManager no sirve aquí: con resolved como backend no manda sobre el de la red.)

use std::fs;
use std::path::Path;

use crate::correr;

pub const RESOLVED: &str = "/etc/systemd/resolved.conf.d/vortex-dns.conf";
/// El de la primera prueba de la 4.6 (nunca salió): se borra si está.
const NM_VIEJO: &str = "/etc/NetworkManager/conf.d/vortex-dns.conf";

const AVISO: &str =
    "# Vortexine's OS: DNS que bloquea anuncios (AdGuard DNS). Se quita con «vortex dns normal».\n";

pub fn config_resolved() -> String {
    let servidores = [
        "94.140.14.14",
        "94.140.15.15",
        "2a10:50c0::ad1:ff",
        "2a10:50c0::ad2:ff",
    ]
    .map(|s| format!("{s}#dns.adguard-dns.com"))
    .join(" ");
    format!("{AVISO}[Resolve]\nDNS={servidores}\nDomains=~.\nDNSOverTLS=opportunistic\n")
}

pub fn encendido(resolved: &Path) -> bool {
    resolved.is_file()
}

fn escribir(ruta: &str, texto: &str) -> std::io::Result<()> {
    if let Some(d) = Path::new(ruta).parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(ruta, texto)
}

fn borrar(ruta: &str) -> std::io::Result<()> {
    match fs::remove_file(ruta) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

pub fn principal(sub: &str) -> i32 {
    match sub {
        "estado" => {
            println!(
                "{}",
                if encendido(Path::new(RESOLVED)) {
                    "encendido"
                } else {
                    "apagado"
                }
            );
            0
        }
        "on" | "off" => {
            let r = if sub == "on" {
                escribir(RESOLVED, &config_resolved())
            } else {
                borrar(RESOLVED)
            }
            .and_then(|()| borrar(NM_VIEJO));
            if let Err(e) = r {
                eprintln!("No pude cambiar el DNS ({e}): hace falta sudo.");
                return 1;
            }
            // resolved lee su configuración otra vez; al reiniciarse olvida el DNS de cada red y NetworkManager se lo
            // vuelve a pasar. La conexión no se corta.
            correr("nmcli", &["general", "reload", "conf"]);
            correr("systemctl", &["restart", "systemd-resolved"]);
            correr("nmcli", &["general", "reload", "dns-full"]);
            0
        }
        _ => {
            eprintln!("uso: vortex-utiles dns on|off|estado");
            2
        }
    }
}

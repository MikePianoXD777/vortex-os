//! «Pasar al cel» en el clic derecho de Thunar.

use std::path::Path;

const ACCION: &str = "<action>
	<icon>phone</icon>
	<name>Pasar al cel</name>
	<submenu></submenu>
	<unique-id>vortex-qr</unique-id>
	<command>vortex-qr %F</command>
	<description>Lo bajas en tu cel escaneando un QR, por tu wifi (Vortexine's)</description>
	<range></range>
	<patterns>*</patterns>
	<directories/>
	<audio-files/>
	<image-files/>
	<other-files/>
	<text-files/>
	<video-files/>
</action>
";
const VACIO: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<actions>\n</actions>\n";

/// Agrega la acción a uca.xml sin tocar las que ya tengas.
pub fn accion(uca: &Path) -> std::io::Result<()> {
    let xml = match std::fs::read(uca) {
        Ok(b) => String::from_utf8(b).map_err(|_| std::io::Error::other("uca.xml no es UTF-8"))?,
        Err(_) => VACIO.into(),
    };
    let Some(i) = xml.rfind("</actions>") else {
        return Ok(()); // no es un uca.xml que entendamos: mejor no tocarlo
    };
    if xml.contains("<unique-id>vortex-qr</unique-id>") {
        return Ok(());
    }
    if let Some(d) = uca.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(uca, format!("{}{ACCION}{}", &xml[..i], &xml[i..]))
}

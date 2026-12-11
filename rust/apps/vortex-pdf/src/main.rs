mod thunar;

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output, Stdio};
use std::{env, fs, io};

const LADO: u32 = 2339; // Lado largo de A4 a 200 ppp.
const PPP: &str = "200";
const CALIDAD: &str = "85";
const TITULO_ERROR: &str = "No se pudo hacer el PDF";
const FALTA_MAGICK: &str = "Falta ImageMagick: corre «vortex actualizar».";
const AYUDA: &str =
    "vortex-pdf (Vortex 2.5): fotos de la tarea a PDF. Seleccionas las fotos en Thunar → clic derecho →
«Hacer PDF»: cada foto se endereza, se recorta a la hoja (si se ve la mesa alrededor), se le quitan las
sombras con el fondo en blanco, y todas quedan en un PDF junto a las fotos, en el orden de sus nombres.

  vortex-pdf FOTO...        hace el PDF y avisa con «Abrir» (en la terminal solo dice dónde quedó)
  vortex-pdf accion         pone «Hacer PDF» en el clic derecho de Thunar (si no está); lo corren
                            Hyprland al entrar y vortex actualizar";

fn salida_comando(salida: Output, mensaje: &str) -> io::Result<String> {
    if salida.status.success() {
        return Ok(String::from_utf8_lossy(&salida.stdout).trim().to_owned());
    }
    let detalle = String::from_utf8_lossy(&salida.stderr);
    Err(io::Error::other(if detalle.trim().is_empty() {
        mensaje.to_owned()
    } else {
        detalle.trim().to_owned()
    }))
}

fn magick(argumentos: impl IntoIterator<Item = impl AsRef<OsStr>>) -> io::Result<String> {
    salida_comando(Command::new("magick").args(argumentos).output()?, "magick falló")
}

fn leer_caja(caja: &str) -> Option<(u32, u32, i32, i32)> {
    let (ancho, resto) = caja.split_once('x')?;
    let (alto, resto) = resto.split_once('+')?;
    let (x, y) = resto.split_once('+')?;
    if ![ancho, alto]
        .iter()
        .all(|n| n.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let corregir_borde = |n: &str| n.parse::<i32>().ok().map(|n| n.saturating_sub(1).max(0));
    Some((
        ancho.parse().ok()?,
        alto.parse().ok()?,
        corregir_borde(x)?,
        corregir_borde(y)?,
    ))
}

fn procesar_imagen(entrada: &OsStr, opciones: &[&str], salida: impl AsRef<OsStr>) -> io::Result<String> {
    magick(
        std::iter::once(entrada)
            .chain(opciones.iter().map(OsStr::new))
            .chain(std::iter::once(salida.as_ref())),
    )
}

fn caja(mascara: &OsStr) -> io::Result<Option<(u32, u32, i32, i32)>> {
    let texto = procesar_imagen(
        mascara,
        &["-bordercolor", "black", "-border", "1", "-format", "%@"],
        "info:",
    )?;
    Ok(leer_caja(&texto))
}

fn hoja(foto: &OsStr, base: &Path, mascara: &Path, pagina: &Path) -> io::Result<()> {
    let (base, mascara) = (base.as_os_str(), mascara.as_os_str());
    let tamano = format!("{LADO}x{LADO}>");
    procesar_imagen(foto, &["-auto-orient", "-resize", &tamano, "+repage"], base)?;
    let dimensiones = procesar_imagen(base, &["-format", "%w %h"], "info:")?;
    let (ancho, alto) = dimensiones
        .split_once(' ')
        .and_then(|(ancho, alto)| Some((ancho.parse::<u32>().ok()?, alto.parse::<u32>().ok()?)))
        .ok_or_else(|| io::Error::other("magick no devolvió las dimensiones de la imagen"))?;

    // El umbral de Otsu sobre la foto borrosa separa la hoja de la mesa.
    procesar_imagen(
        base,
        &[
            "-colorspace",
            "gray",
            "-blur",
            "0x6",
            "-auto-threshold",
            "otsu",
            "-morphology",
            "Open",
            "Disk:8",
        ],
        mascara,
    )?;
    let con_mesa = caja(mascara)?.is_some_and(|(w, h, _, _)| {
        let proporcion = (f64::from(w) * f64::from(h)) / (f64::from(ancho) * f64::from(alto));
        (0.25..=0.97).contains(&proporcion)
    });
    let angulo = procesar_imagen(base, &["-deskew", "40%", "-format", "%[deskew:angle]"], "info:")?;
    let angulo = if angulo.is_empty() { "0" } else { &angulo };
    procesar_imagen(
        base,
        &["-background", "white", "-rotate", angulo, "+repage"],
        base,
    )?;

    let mut opciones = Vec::new();
    let geometria;
    if con_mesa {
        procesar_imagen(
            mascara,
            &[
                "-background",
                "black",
                "-rotate",
                angulo,
                "+repage",
                "-threshold",
                "50%",
            ],
            mascara,
        )?;
        if let Some((w, h, x, y)) = caja(mascara)? {
            geometria = format!("{w}x{h}+{x}+{y}");
            let media = procesar_imagen(
                mascara,
                &["-crop", &geometria, "+repage", "-format", "%[fx:mean]"],
                "info:",
            )?;
            // Si el blanco no llena su caja, el umbral ha encontrado una sombra o viñeta.
            if media.parse::<f64>().map_err(io::Error::other)? >= 0.9 {
                opciones.extend(["-crop", &geometria, "+repage"]);
            }
        }
    }

    // Dividir por una copia borrosa elimina las sombras del papel.
    opciones.extend([
        "(",
        "+clone",
        "-blur",
        "0x20",
        ")",
        "-compose",
        "Divide_Src",
        "-composite",
        "-level",
        "12%,94%",
        "-quality",
        CALIDAD,
    ]);
    procesar_imagen(base, &opciones, pagina)?;
    Ok(())
}

fn ordenar_fotos(rutas: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut fotos: Vec<_> = rutas.into_iter().filter(|ruta| ruta.is_file()).collect();
    fotos.sort_by_cached_key(|ruta| {
        ruta.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    fotos
}

fn carpeta(ruta: &Path) -> &Path {
    ruta.parent().unwrap_or(Path::new(""))
}

fn nombre_pdf(primera: &Path, fecha: Option<&str>, numero: usize) -> PathBuf {
    let mut nombre = match fecha {
        Some(fecha) => OsString::from(format!("Tarea {fecha}")),
        None if primera.extension() == Some(OsStr::new("")) => {
            primera.file_name().unwrap_or_default().to_owned()
        }
        None => primera.file_stem().unwrap_or_default().to_owned(),
    };
    if numero > 1 {
        nombre.push(format!(" ({numero})"));
    }
    nombre.push(".pdf");
    carpeta(primera).join(nombre)
}

fn fecha_local() -> io::Result<String> {
    // Coreutils ya forma parte del sistema. Conserva la hora local sin añadir una crate de fechas.
    salida_comando(
        Command::new("date").arg("+%Y-%m-%d %H.%M").output()?,
        "date falló",
    )
}

fn aviso(titulo: &str, cuerpo: &str, destino: Option<&Path>) -> bool {
    let mut comando = Command::new("notify-send");
    comando.args(["-a", "Vortexine's OS", "-i", "application-pdf"]);
    if destino.is_some() {
        comando.args(["-A", "abrir=Abrir", "-A", "carpeta=Ver en la carpeta"]);
    }
    let Ok(salida) = comando.args([titulo, cuerpo]).output() else {
        return false;
    };
    if !salida.status.success() {
        return false;
    }
    if let Some(destino) = destino {
        let ruta = match String::from_utf8_lossy(&salida.stdout).trim() {
            "abrir" => destino,
            "carpeta" if carpeta(destino).as_os_str().is_empty() => Path::new("."),
            "carpeta" => carpeta(destino),
            _ => return true,
        };
        let mut abrir = Command::new("xdg-open");
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut abrir, 0);
        let _ = abrir
            .arg(ruta)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    true
}

fn hacer(rutas: impl IntoIterator<Item = PathBuf>) -> io::Result<ExitCode> {
    let fotos = ordenar_fotos(rutas);
    let Some(primera) = fotos.first() else {
        eprintln!("vortex-pdf: no hay fotos");
        return Ok(ExitCode::FAILURE);
    };

    let fecha = (fotos.len() > 1).then(fecha_local).transpose();
    let temporal = tempfile::Builder::new().prefix("vortex-pdf-").tempdir()?;
    let mut paginas = Vec::with_capacity(fotos.len());
    for (i, foto) in fotos.iter().enumerate() {
        let mut entrada = std::path::absolute(foto)?.into_os_string();
        entrada.push("[0]");
        let pagina = temporal.path().join(format!("{i:03}.jpg"));
        let base = pagina.with_extension("png");
        let mascara = pagina.with_extension("mascara.png");
        if let Err(error) = hoja(&entrada, &base, &mascara, &pagina) {
            let mensaje = if error.kind() == io::ErrorKind::NotFound {
                FALTA_MAGICK.to_owned()
            } else {
                format!(
                    "«{}» no es una imagen que se pueda leer.",
                    foto.file_name().unwrap_or_default().to_string_lossy()
                )
            };
            if !aviso(TITULO_ERROR, &mensaje, None) {
                eprintln!("{mensaje}");
            }
            return Ok(ExitCode::FAILURE);
        }
        fs::remove_file(base)?;
        fs::remove_file(mascara)?;
        paginas.push(pagina);
    }
    if let Some(carpeta) = env::var_os("VORTEX_PDF_PAGINAS").filter(|valor| !valor.is_empty()) {
        for pagina in &paginas {
            let nombre = pagina.file_name().expect("la página temporal tiene nombre");
            fs::copy(pagina, Path::new(&carpeta).join(nombre))?;
        }
    }

    let fecha = fecha?;
    let directorio = carpeta(primera);
    let directorio = if directorio.as_os_str().is_empty() {
        Path::new(".")
    } else {
        directorio
    };
    let mut pdf = tempfile::Builder::new()
        .prefix(".vortex-pdf-")
        .suffix(".pdf")
        .tempfile_in(std::path::absolute(directorio)?)?;
    magick(
        paginas
            .iter()
            .map(|pagina| pagina.as_os_str())
            .chain(
                [
                    "-units",
                    "PixelsPerInch",
                    "-density",
                    PPP,
                    "-compress",
                    "jpeg",
                    "-quality",
                    CALIDAD,
                ]
                .map(OsStr::new),
            )
            .chain([pdf.path().as_os_str()]),
    )?;
    let mut numero = 1;
    let destino = loop {
        let destino = nombre_pdf(primera, fecha.as_deref(), numero);
        match pdf.persist_noclobber(&destino) {
            Ok(_) => break destino,
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                pdf = error.file;
                numero += 1;
            }
            Err(error) => return Err(error.error),
        }
    };
    drop(temporal);
    println!("{}", destino.display());
    let paginas = match fotos.len() {
        1 => "1 página".to_owned(),
        cantidad => format!("{cantidad} páginas"),
    };
    let titulo = format!(
        "Listo: {}",
        destino.file_name().unwrap_or_default().to_string_lossy()
    );
    aviso(&titulo, &format!("{paginas}, junto a tus fotos."), Some(&destino));
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let resultado = match args.as_slice() {
        [] => {
            eprintln!("{AYUDA}");
            return ExitCode::FAILURE;
        }
        [primero, ..] if primero == "-h" || primero == "--help" => {
            eprintln!("{AYUDA}");
            return ExitCode::FAILURE;
        }
        [accion] if accion == "accion" => thunar::instalar().map(|()| ExitCode::SUCCESS),
        _ => hacer(args.into_iter().map(PathBuf::from)),
    };
    resultado.unwrap_or_else(|error| {
        eprintln!("vortex-pdf: {error}");
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn caja_descuenta_el_borde_y_limita_los_desplazamientos() {
        assert_eq!(leer_caja("1100x1500+12+8"), Some((1100, 1500, 11, 7)));
        assert_eq!(leer_caja("40x20+-3+0"), Some((40, 20, 0, 0)));
        for invalida in ["", "40x20-3+0", "40x20+1+2+3", "40x20++2+3", "+40x20+1+2"] {
            assert_eq!(leer_caja(invalida), None, "{invalida}");
        }
    }

    #[test]
    fn nombres_y_colisiones() {
        let primera = Path::new("fotos/Matemáticas 1.jpg");
        assert_eq!(nombre_pdf(primera, None, 1), Path::new("fotos/Matemáticas 1.pdf"));
        assert_eq!(
            nombre_pdf(primera, None, 2),
            Path::new("fotos/Matemáticas 1 (2).pdf")
        );
        assert_eq!(
            nombre_pdf(primera, Some("2026-12-11 19.05"), 3),
            Path::new("fotos/Tarea 2026-12-11 19.05 (3).pdf")
        );
        assert_eq!(nombre_pdf(Path::new("foto.jpg"), None, 1), Path::new("foto.pdf"));
    }

    #[test]
    fn orden_estable_sin_directorios_ni_faltantes() {
        let tmp = tempfile::tempdir().unwrap();
        let otra = tmp.path().join("otra");
        fs::create_dir(&otra).unwrap();
        let (b, a_primera, a_segunda) = (
            tmp.path().join("b.JPG"),
            otra.join("a.jpg"),
            tmp.path().join("A.JPG"),
        );
        for foto in [&b, &a_primera, &a_segunda] {
            fs::write(foto, "").unwrap();
        }
        assert_eq!(
            ordenar_fotos([
                b.clone(),
                a_primera.clone(),
                otra,
                a_segunda.clone(),
                tmp.path().join("falta")
            ]),
            [a_primera, a_segunda, b]
        );
    }
}

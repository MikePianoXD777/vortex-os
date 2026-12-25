//! Lo que cuida tus partidas. Eran cuatro scripts de bash; hacen lo mismo, con los mismos textos y archivos:
//!
//! - [`partida`]: el resumen de la partida (temperaturas, FPS, tirones y clips) y su historial.
//! - [`clips`]: los últimos 30 s con Alt+F10.
//! - [`disco`]: el aviso de disco casi lleno y la salud de los discos.
//! - [`guardados`]: las copias de tus partidas guardadas.
//!
//! Los dos primeros se quedan corriendo mientras juegas: por eso le preguntan a Hyprland por su socket
//! ([`hypr`]) y leen los sensores ellos mismos, sin lanzar un programa por cada dato.

pub mod clips;
pub mod comun;
pub mod disco;
pub mod guardados;
pub mod horas;
pub mod hypr;
pub mod partida;
pub mod sis;

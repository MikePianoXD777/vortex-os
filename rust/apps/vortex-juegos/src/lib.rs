//! Lo que cuida tus partidas. Eran cuatro scripts de bash; hacen lo mismo, con los mismos textos y archivos:
//!
//! - [`partida`]: el resumen de la partida (temperaturas, FPS, tirones y clips) y su historial.
//!
//! Los dos primeros se quedan corriendo mientras juegas: por eso le preguntan a Hyprland por su socket
//! ([`hypr`]) y leen los sensores ellos mismos, sin lanzar un programa por cada dato.

pub mod comun;
pub mod hypr;
pub mod partida;
pub mod sis;

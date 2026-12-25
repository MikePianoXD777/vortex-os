//! El recorrido de la captura larga: girar la rueda, mirar, unir y decidir cuándo parar. La pantalla se pasa por
//! fuera (`Pagina`), así se prueba sin compositor.

use crate::armado::{Armado, Cuadro, Paso, comparar};

/// Cuántos renglones como mucho, y cuánta memoria para los pixeles.
pub const ALTO_MAXIMO: usize = 30_000;
const BYTES_MAXIMOS: usize = 200 * 1024 * 1024;
const PASOS_MAXIMOS: usize = 400;
/// Cuántas muescas de rueda como mucho de un jalón.
const MUESCAS_MAXIMAS: u32 = 8;

pub trait Pagina {
    /// Gira la rueda `muescas` (negativas: hacia arriba).
    fn bajar(&mut self, muescas: i32) -> Result<(), String>;
    /// El cuadro de la zona, ya quieto. `None`: la persona pidió parar.
    fn mirar(&mut self) -> Result<Option<Cuadro>, String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fin {
    /// Llegó al final de la página.
    Final,
    /// No se movió ni una vez: ahí no hay nada que bajar.
    SinBajar,
    /// Esc o clic.
    Detenida,
    /// El límite de alto, memoria o pasos.
    Tope,
    /// Lo nuevo no empata con lo anterior: se guarda hasta donde iba bien.
    Cortada,
}

/// Recorre la página desde `primero`. Devuelve la imagen armada (ancho, alto, RGB) y por qué paró.
pub fn recorrer(pagina: &mut dyn Pagina, primero: Cuadro) -> (usize, usize, Vec<u8>, Fin) {
    let (ancho, alto) = (primero.ancho, primero.alto);
    let tope = ALTO_MAXIMO.min(BYTES_MAXIMOS / (ancho * 3)).max(alto);
    let mut armado = Armado::nuevo(primero);
    let fin = avanzar(pagina, &mut armado, alto, tope);
    let (ancho, mut alto, mut rgb) = armado.terminar();
    if alto > tope {
        alto = tope;
        rgb.truncate(alto * ancho * 3);
    }
    (ancho, alto, rgb, fin)
}

fn avanzar(pagina: &mut dyn Pagina, armado: &mut Armado, alto: usize, tope: usize) -> Fin {
    // Se empieza con una muesca: así se sabe cuánto baja cada una en este programa.
    let (mut muescas, mut limite) = (1u32, MUESCAS_MAXIMAS);
    let mut por_muesca: Option<usize> = None;
    let mut quietas = 0;
    let mut avanzo = false;
    for _ in 0..PASOS_MAXIMOS {
        if armado.alto() >= tope {
            return Fin::Tope;
        }
        // Un fallo de la rueda o de grim a media captura no tira lo que ya se tiene.
        if pagina.bajar(muescas as i32).is_err() {
            return Fin::Cortada;
        }
        let esperado = por_muesca.map(|p| p * muescas as usize);
        let mut cuadro = match pagina.mirar() {
            Ok(Some(c)) => c,
            Ok(None) => return Fin::Detenida,
            Err(_) => return Fin::Cortada,
        };
        let mut paso = comparar(armado.ultimo(), &cuadro, esperado);
        if paso == Paso::SinTraslape {
            // Puede ser un desplazamiento suave a medio camino: se mira otra vez.
            cuadro = match pagina.mirar() {
                Ok(Some(c)) => c,
                Ok(None) => return Fin::Detenida,
                Err(_) => return Fin::Cortada,
            };
            paso = comparar(armado.ultimo(), &cuadro, esperado);
        }
        match paso {
            Paso::Igual => {
                quietas += 1;
                // Algunos programas juntan dos muescas antes de moverse: se insiste dos veces.
                if quietas >= 3 {
                    return if avanzo { Fin::Final } else { Fin::SinBajar };
                }
            }
            Paso::Avanza { subio, pie } => {
                quietas = 0;
                avanzo = true;
                armado.agregar(cuadro, subio, pie);
                let p = (subio / muescas as usize).max(1);
                por_muesca = Some(p);
                // Cada paso baja menos de media zona, para que siempre quede de dónde agarrarse.
                muescas = ((alto * 2 / 5 / p) as u32).clamp(1, limite);
            }
            Paso::SinTraslape => {
                // Se pasó de largo: regresa y sigue de una en una.
                if muescas == 1 || pagina.bajar(-(muescas as i32)).is_err() {
                    return Fin::Cortada;
                }
                (muescas, limite) = (1, 1);
            }
        }
    }
    Fin::Tope
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ANCHO: usize = 96;
    const ALTO: usize = 200;

    fn azar(x: u64) -> u8 {
        let x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (x >> 56) as u8
    }

    /// Una página de `largo` renglones distintos; cada muesca baja `px`.
    struct Falsa {
        largo: usize,
        px: usize,
        d: usize,
        miradas: usize,
        parar_en: usize,
        cambia_en: usize,
    }

    impl Falsa {
        fn nueva(largo: usize, px: usize) -> Falsa {
            Falsa {
                largo,
                px,
                d: 0,
                miradas: 0,
                parar_en: usize::MAX,
                cambia_en: usize::MAX,
            }
        }

        fn cuadro(&self) -> Cuadro {
            let otra = if self.miradas >= self.cambia_en {
                1_000_003
            } else {
                0
            };
            let rgb = (self.d..self.d + ALTO)
                .flat_map(|y| (0..ANCHO * 3).map(move |x| azar(((y + otra) * 1000 + x / 12) as u64)))
                .collect();
            Cuadro {
                ancho: ANCHO,
                alto: ALTO,
                rgb,
            }
        }
    }

    impl Pagina for Falsa {
        fn bajar(&mut self, muescas: i32) -> Result<(), String> {
            let d = self.d as i64 + i64::from(muescas) * self.px as i64;
            self.d = d.clamp(0, (self.largo - ALTO) as i64) as usize;
            Ok(())
        }

        fn mirar(&mut self) -> Result<Option<Cuadro>, String> {
            self.miradas += 1;
            Ok((self.miradas < self.parar_en).then(|| self.cuadro()))
        }
    }

    fn correr(mut p: Falsa) -> (usize, Fin) {
        let primero = p.cuadro();
        let (_, alto, _, fin) = recorrer(&mut p, primero);
        (alto, fin)
    }

    #[test]
    fn llega_al_final_y_para_solo() {
        for px in [3, 40, 57, 120] {
            assert_eq!(correr(Falsa::nueva(1500, px)), (1500, Fin::Final), "{px}");
        }
        assert_eq!(correr(Falsa::nueva(ALTO, 40)), (ALTO, Fin::SinBajar));
    }

    #[test]
    fn esc_cambio_de_pagina_y_tope_guardan_lo_bueno() {
        let mut p = Falsa::nueva(5000, 40);
        p.parar_en = 4;
        let (alto, fin) = correr(p);
        assert_eq!(fin, Fin::Detenida);
        assert!(alto > ALTO && alto < 700, "{alto}");

        let mut p = Falsa::nueva(5000, 40);
        p.cambia_en = 4;
        let (alto, fin) = correr(p);
        assert_eq!(fin, Fin::Cortada);
        assert!(alto > ALTO && alto < 700, "{alto}");

        assert_eq!(correr(Falsa::nueva(90_000, 120)), (ALTO_MAXIMO, Fin::Tope));
    }

    #[test]
    fn una_muesca_que_salta_demasiado_no_arma_una_imagen_rota() {
        // Cada muesca baja más que la zona: no hay de dónde agarrarse.
        assert_eq!(correr(Falsa::nueva(3000, 260)), (ALTO, Fin::Cortada));
    }
}

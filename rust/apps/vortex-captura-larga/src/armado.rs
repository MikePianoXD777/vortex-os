//! Une los cuadros de una página que va bajando. Entre dos cuadros busca cuántos renglones subió el contenido,
//! sin contar lo que no se movió (encabezado, barra de abajo, columnas fijas a los lados), y agrega solo lo nuevo.
//!
//! Cada renglón se resume en unas pocas columnas de brillo promedio: comparar resúmenes es rápido y aguanta las
//! diferencias chicas (suavizado de letras, un cursor que parpadea).

/// En cuántas columnas se resume cada renglón.
const COLUMNAS: usize = 48;
/// Diferencia de brillo (de 0 a 255) que todavía cuenta como igual.
const PARECIDO: u8 = 6;

/// Un cuadro de la zona, en RGB.
#[derive(Clone, PartialEq, Eq)]
pub struct Cuadro {
    pub ancho: usize,
    pub alto: usize,
    pub rgb: Vec<u8>,
}

impl Cuadro {
    /// Lo que entrega `grim -t ppm`: «P6», ancho, alto, 255 y los pixeles.
    pub fn de_ppm(datos: &[u8]) -> Option<Cuadro> {
        let mut pos = 0;
        let mut palabra = || {
            while datos.get(pos).is_some_and(u8::is_ascii_whitespace) {
                pos += 1;
            }
            let desde = pos;
            while datos.get(pos).is_some_and(|c| !c.is_ascii_whitespace()) {
                pos += 1;
            }
            std::str::from_utf8(&datos[desde..pos]).ok()
        };
        if palabra()? != "P6" {
            return None;
        }
        let ancho: usize = palabra()?.parse().ok()?;
        let alto: usize = palabra()?.parse().ok()?;
        if palabra()? != "255" || ancho == 0 || alto == 0 {
            return None;
        }
        let largo = ancho.checked_mul(alto)?.checked_mul(3)?;
        let inicio = pos + 1; // un solo blanco después del 255
        let rgb = datos.get(inicio..inicio.checked_add(largo)?)?.to_vec();
        Some(Cuadro { ancho, alto, rgb })
    }

    fn resumen(&self) -> Vec<[u8; COLUMNAS]> {
        let cuantas = COLUMNAS.min(self.ancho);
        self.rgb
            .chunks_exact(self.ancho * 3)
            .map(|renglon| {
                let mut r = [0u8; COLUMNAS];
                for (c, celda) in r.iter_mut().enumerate().take(cuantas) {
                    let (desde, hasta) = (c * self.ancho / cuantas, (c + 1) * self.ancho / cuantas);
                    let suma: u32 = renglon[desde * 3..hasta * 3]
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|p| (u32::from(p[0]) * 2 + u32::from(p[1]) * 5 + u32::from(p[2])) / 8)
                        .sum();
                    *celda = (suma / (hasta - desde).max(1) as u32) as u8;
                }
                r
            })
            .collect()
    }
}

/// Qué pasó de un cuadro al siguiente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    /// No se movió (llegó al final).
    Igual,
    /// El contenido subió `subio` renglones; abajo hay `pie` renglones que no se mueven.
    Avanza { subio: usize, pie: usize },
    /// No se reconoce lo de antes en lo nuevo: unirlos saldría mal.
    SinTraslape,
}

fn parecidos(a: &[u8; COLUMNAS], b: &[u8; COLUMNAS], activas: &[usize]) -> bool {
    let distintas = activas
        .iter()
        .filter(|&&c| a[c].abs_diff(b[c]) > PARECIDO)
        .count();
    distintas <= activas.len() / 12
}

/// Cuántos renglones desde una orilla no se movieron. En la orilla misma puede haber unos pocos que sí cambian (el
/// marco de la ventana al cambiar de foco, una esquina): se saltan, porque tomar de menos la barra de abajo la
/// repetiría en medio de la imagen.
fn franja(n: usize, fijo: impl Fn(usize) -> bool) -> usize {
    let desde = (0..9).find(|&k| k + 6 <= n && (k..k + 6).all(&fijo)).unwrap_or(0);
    desde + (desde..n).take_while(|&i| fijo(i)).count()
}

/// Cuánto subió el contenido entre `antes` y `ahora`. `esperado` desempata cuando lo repetido deja varias
/// respuestas igual de buenas.
pub fn comparar(antes: &Cuadro, ahora: &Cuadro, esperado: Option<usize>) -> Paso {
    if antes.ancho != ahora.ancho || antes.alto != ahora.alto {
        return Paso::SinTraslape;
    }
    if antes.rgb == ahora.rgb {
        return Paso::Igual;
    }
    let (a, b) = (antes.resumen(), ahora.resumen());
    let alto = a.len();
    // Las columnas que cambiaron en algún lado: las fijas (una barra lateral) no sirven para saber cuánto bajó.
    let activas: Vec<usize> = (0..COLUMNAS)
        .filter(|&c| {
            a.iter()
                .zip(&b)
                .filter(|(x, y)| x[c].abs_diff(y[c]) > PARECIDO)
                .count()
                > alto / 200
        })
        .collect();
    if activas.is_empty() {
        return Paso::Igual;
    }
    let fijo = |y: usize| activas.iter().all(|&c| a[y][c].abs_diff(b[y][c]) <= 2);
    // Solo cambió una cosa chica (un cursor, un reloj): no bajó.
    if (0..alto).filter(|&y| !fijo(y)).count() < (alto / 16).clamp(6, 24) {
        return Paso::Igual;
    }
    // Con tope: en una zona casi en blanco muchos renglones «no cambian» sin ser encabezado ni barra.
    let tope = alto * 2 / 5;
    let cabeza = franja(alto, fijo).min(tope);
    let pie = franja(alto - cabeza, |i| fijo(alto - 1 - i)).min(tope);
    let minimo = (alto / 10).clamp(8, 48);
    let movil = alto - cabeza - pie;
    let con_dibujo = |r: &[[u8; COLUMNAS]], y: usize| y > 0 && !parecidos(&r[y], &r[y - 1], &activas);
    let dibujo_a: Vec<bool> = (0..alto).map(|y| con_dibujo(&a, y)).collect();
    let dibujo_b: Vec<bool> = (0..alto).map(|y| con_dibujo(&b, y)).collect();

    // (renglones subidos, aciertos en renglones con dibujo, aciertos en todos)
    let mut buenos: Vec<(usize, f32, f32)> = Vec::new();
    let mut lisos: Vec<usize> = Vec::new();
    for subio in 1..=movil - minimo {
        let fin = alto - pie - subio;
        let n = fin - cabeza;
        // El cuarto de arriba no se cuenta: ahí caen los encabezados que aparecen al empezar a bajar.
        let desde = cabeza + n / 4;
        let (mut todos, mut dibujo, mut dibujo_bien) = (0usize, 0usize, 0usize);
        let total = fin - desde;
        let mut fallos = 0;
        for y in desde..fin {
            let bien = parecidos(&b[y], &a[y + subio], &activas);
            if bien {
                todos += 1;
            } else {
                fallos += 1;
                if fallos * 8 > total {
                    break;
                }
            }
            if dibujo_b[y] || dibujo_a[y + subio] {
                dibujo += 1;
                dibujo_bien += usize::from(bien);
            }
        }
        if fallos * 8 > total {
            continue;
        }
        let parte = todos as f32 / total as f32;
        if dibujo >= 4 {
            let p = dibujo_bien as f32 / dibujo as f32;
            if p >= 0.85 {
                buenos.push((subio, p, parte));
            }
        } else if parte >= 0.99 {
            lisos.push(subio);
        }
    }
    let elegido = if let Some(mejor) = buenos.iter().map(|c| c.1 + c.2).max_by(f32::total_cmp) {
        let finales: Vec<usize> = buenos
            .iter()
            .filter(|c| c.1 + c.2 >= mejor - 0.01)
            .map(|c| c.0)
            .collect();
        // Con lo repetido empatan varios: se comparan en el mismo tramo, ahora con el cuarto de arriba, donde
        // puede estar el único renglón que los distingue.
        let comun = alto - pie - finales.iter().max().copied().unwrap_or(0);
        let fallan: Vec<usize> = finales
            .iter()
            .map(|&s| {
                (cabeza..comun)
                    .filter(|&y| !parecidos(&b[y], &a[y + s], &activas))
                    .count()
            })
            .collect();
        let menos = fallan.iter().min().copied().unwrap_or(0);
        let mut iguales = finales
            .iter()
            .zip(&fallan)
            .filter(|(_, f)| **f <= menos + 1)
            .map(|(s, _)| *s);
        match esperado {
            Some(e) => iguales.min_by_key(|s| s.abs_diff(e)),
            None => iguales.next(),
        }
    } else {
        // Un tramo en blanco: solo se cree lo que se esperaba bajar.
        esperado.filter(|e| lisos.contains(e))
    };
    match elegido {
        Some(subio) => Paso::Avanza { subio, pie },
        None => Paso::SinTraslape,
    }
}

/// La imagen larga que se va armando.
pub struct Armado {
    ancho: usize,
    alto_cuadro: usize,
    /// Los renglones ya puestos, sin la barra de abajo.
    salida: Vec<u8>,
    ultimo: Cuadro,
    /// Cuánto ha bajado la página en total.
    bajado: usize,
}

impl Armado {
    pub fn nuevo(primero: Cuadro) -> Armado {
        Armado {
            ancho: primero.ancho,
            alto_cuadro: primero.alto,
            salida: primero.rgb.clone(),
            ultimo: primero,
            bajado: 0,
        }
    }

    pub fn ultimo(&self) -> &Cuadro {
        &self.ultimo
    }

    /// Cuántos renglones va midiendo la imagen.
    pub fn alto(&self) -> usize {
        self.salida.len() / (self.ancho * 3)
    }

    /// Agrega lo nuevo de un cuadro que subió `subio` renglones (lo que dio [`comparar`]).
    pub fn agregar(&mut self, cuadro: Cuadro, subio: usize, pie: usize) {
        let largo = self.ancho * 3;
        let hasta = self.alto_cuadro - pie;
        // La primera vez se quita la barra de abajo: vuelve al final, una sola vez.
        if self.bajado == 0 {
            self.salida.truncate(hasta * largo);
        }
        self.bajado += subio;
        let puesto = self.alto();
        // Lo que ya está llega hasta `puesto`; en este cuadro eso es el renglón `puesto - bajado`.
        let desde = puesto.saturating_sub(self.bajado);
        if desde < hasta {
            self.salida
                .extend_from_slice(&cuadro.rgb[desde * largo..hasta * largo]);
        }
        self.ultimo = cuadro;
    }

    /// (ancho, alto, pixeles RGB), con el final del último cuadro (su barra de abajo).
    pub fn terminar(mut self) -> (usize, usize, Vec<u8>) {
        if self.bajado > 0 {
            let largo = self.ancho * 3;
            let desde = (self.alto() - self.bajado).min(self.alto_cuadro);
            self.salida.extend_from_slice(&self.ultimo.rgb[desde * largo..]);
        }
        (self.ancho, self.salida.len() / (self.ancho * 3), self.salida)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ANCHO: usize = 160;
    const ALTO: usize = 200;

    fn azar(mut x: u64) -> u64 {
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    /// Un renglón de «texto»: bloques de gris al azar según la semilla.
    fn renglon(semilla: u64) -> Vec<u8> {
        (0..ANCHO)
            .flat_map(|x| {
                let v = (azar(semilla * 1000 + (x / 4) as u64) % 256) as u8;
                [v, v, v]
            })
            .collect()
    }

    /// Una página de `n` renglones: líneas de texto de 6 con 4 de espacio, todas distintas.
    fn pagina(n: usize) -> Vec<Vec<u8>> {
        (0..n)
            .map(|y| {
                if y % 10 < 6 {
                    renglon(y as u64 + 7)
                } else {
                    vec![250; ANCHO * 3]
                }
            })
            .collect()
    }

    /// El cuadro que se vería bajando `d`: encabezado fijo, la página y la barra de abajo.
    fn vista(doc: &[Vec<u8>], d: usize, cabeza: usize, pie: usize) -> Cuadro {
        let mut rgb = Vec::new();
        for y in 0..cabeza {
            rgb.extend(renglon(90_000 + y as u64));
        }
        for y in d..d + ALTO - cabeza - pie {
            rgb.extend(doc.get(y).cloned().unwrap_or_else(|| vec![250; ANCHO * 3]));
        }
        for y in 0..pie {
            rgb.extend(renglon(80_000 + y as u64));
        }
        Cuadro {
            ancho: ANCHO,
            alto: ALTO,
            rgb,
        }
    }

    /// Lo que debe salir: encabezado, página hasta donde se llegó y la barra de abajo.
    fn esperada(doc: &[Vec<u8>], d: usize, cabeza: usize, pie: usize) -> Vec<u8> {
        let mut rgb = vista(doc, 0, cabeza, pie).rgb[..cabeza * ANCHO * 3].to_vec();
        rgb.extend(doc[..d + ALTO - cabeza - pie].concat());
        rgb.extend_from_slice(&vista(doc, d, cabeza, pie).rgb[(ALTO - pie) * ANCHO * 3..]);
        rgb
    }

    fn unir(doc: &[Vec<u8>], pasos: &[usize], cabeza: usize, pie: usize) -> (usize, Vec<u8>) {
        let mut armado = Armado::nuevo(vista(doc, 0, cabeza, pie));
        let (mut d, mut antes) = (0, None);
        for &p in pasos {
            d += p;
            let cuadro = vista(doc, d, cabeza, pie);
            match comparar(armado.ultimo(), &cuadro, antes) {
                Paso::Avanza { subio, pie: f } => {
                    assert_eq!(subio, p, "en {d}");
                    armado.agregar(cuadro, subio, f);
                }
                otro => panic!("en {d}: {otro:?}"),
            }
            antes = Some(p);
        }
        (d, armado.terminar().2)
    }

    #[test]
    fn pasos_irregulares() {
        let doc = pagina(1000);
        let (d, sale) = unir(&doc, &[40, 97, 13, 150, 1, 88], 0, 0);
        assert!(sale == esperada(&doc, d, 0, 0), "{}", sale.len() / (ANCHO * 3));
    }

    #[test]
    fn encabezado_y_barra_fijos() {
        let doc = pagina(1000);
        for (cabeza, pie) in [(30, 0), (0, 25), (40, 20)] {
            let (d, sale) = unir(&doc, &[50, 70, 33, 90], cabeza, pie);
            assert!(
                sale == esperada(&doc, d, cabeza, pie),
                "{cabeza} {pie}: {}",
                sale.len() / (ANCHO * 3)
            );
        }
    }

    #[test]
    fn el_marco_de_la_ventana_cambia_de_color() {
        // Los 2 renglones de la orilla cambian entre la primera foto y las demás: la barra de abajo sigue fija.
        let doc = pagina(1000);
        let con_marco = |mut c: Cuadro, gris: u8| {
            c.rgb[(ALTO - 2) * ANCHO * 3..].fill(gris);
            c
        };
        let mut armado = Armado::nuevo(con_marco(vista(&doc, 0, 30, 25), 40));
        for i in 1..=3 {
            let cuadro = con_marco(vista(&doc, i * 50, 30, 25), 200);
            let Paso::Avanza { subio, pie } = comparar(armado.ultimo(), &cuadro, Some(50)) else {
                panic!("paso {i}");
            };
            assert_eq!((subio, pie), (50, 25), "paso {i}");
            armado.agregar(cuadro, subio, pie);
        }
        let (_, alto, sale) = armado.terminar();
        assert_eq!(alto, ALTO + 150);
        let limpia = esperada(&doc, 150, 30, 25);
        assert!(sale[..(alto - 2) * ANCHO * 3] == limpia[..(alto - 2) * ANCHO * 3]);
    }

    #[test]
    fn zona_casi_en_blanco() {
        // Arriba y abajo de una franja de color no hay nada: eso no es encabezado ni barra, y sí bajó.
        let mut doc = vec![vec![250u8; ANCHO * 3]; 900];
        for y in (150..190).chain(420..432) {
            doc[y] = renglon(y as u64);
        }
        let a = vista(&doc, 0, 0, 0);
        assert!(matches!(
            comparar(&a, &vista(&doc, 30, 0, 0), None),
            Paso::Avanza { subio: 30, .. }
        ));
    }

    #[test]
    fn huecos_en_blanco_y_barra_lateral() {
        // Un tramo en blanco de media pantalla y una columna fija a la izquierda.
        let mut doc = pagina(900);
        for r in &mut doc[220..330] {
            *r = vec![250; ANCHO * 3];
        }
        let lateral = |mut c: Cuadro| {
            for y in 0..ALTO {
                c.rgb[y * ANCHO * 3..(y * ANCHO + 30) * 3].copy_from_slice(&renglon(70_000 + y as u64)[..90]);
            }
            c
        };
        let mut armado = Armado::nuevo(lateral(vista(&doc, 0, 0, 0)));
        for i in 1..=8 {
            let cuadro = lateral(vista(&doc, i * 60, 0, 0));
            let Paso::Avanza { subio, pie } = comparar(armado.ultimo(), &cuadro, Some(60)) else {
                panic!("paso {i}");
            };
            assert_eq!(subio, 60, "paso {i}");
            armado.agregar(cuadro, subio, pie);
        }
        let (_, alto, _) = armado.terminar();
        assert_eq!(alto, ALTO + 8 * 60);
    }

    #[test]
    fn contenido_repetido() {
        // Una lista de renglones idénticos cada 20, con algún renglón único de vez en cuando.
        let doc: Vec<Vec<u8>> = (0..900)
            .map(|y| match y % 20 {
                0..8 => renglon((y % 20) as u64),
                _ if y / 20 % 7 == 3 && y % 20 < 14 => renglon(y as u64 + 5),
                _ => vec![250; ANCHO * 3],
            })
            .collect();
        let (d, sale) = unir(&doc, &[60, 60, 60, 60, 60], 0, 0);
        assert!(sale == esperada(&doc, d, 0, 0), "{}", sale.len() / (ANCHO * 3));
        // Todo idéntico: entre las respuestas posibles gana la esperada.
        let igual: Vec<Vec<u8>> = (0..900).map(|y| renglon((y % 20) as u64)).collect();
        let a = vista(&igual, 0, 0, 0);
        assert_eq!(
            comparar(&a, &vista(&igual, 46, 0, 0), Some(40)),
            Paso::Avanza { subio: 46, pie: 0 }
        );
    }

    #[test]
    fn final_cursor_y_cambio_de_pagina() {
        let doc = pagina(1000);
        let a = vista(&doc, 100, 0, 0);
        assert_eq!(comparar(&a, &a.clone(), Some(50)), Paso::Igual);
        let mut cursor = a.clone();
        for y in 40..50 {
            cursor.rgb[(y * ANCHO + 8) * 3..(y * ANCHO + 10) * 3].fill(0);
        }
        assert_eq!(comparar(&a, &cursor, Some(50)), Paso::Igual);
        // Otra página, o un salto mayor que la pantalla: no se une a ciegas.
        assert_eq!(comparar(&a, &vista(&doc, 700, 0, 0), Some(50)), Paso::SinTraslape);
        let otra: Vec<Vec<u8>> = (0..400).map(|y| renglon(y + 5000)).collect();
        assert_eq!(comparar(&a, &vista(&otra, 0, 0, 0), None), Paso::SinTraslape);
    }

    #[test]
    fn encabezado_que_aparece_al_bajar() {
        let doc = pagina(1000);
        let mut armado = Armado::nuevo(vista(&doc, 0, 0, 0));
        for i in 1..=3 {
            let mut cuadro = vista(&doc, i * 50, 0, 0);
            for y in 0..24 {
                cuadro.rgb[y * ANCHO * 3..(y + 1) * ANCHO * 3].copy_from_slice(&renglon(60_000 + y as u64));
            }
            let Paso::Avanza { subio, pie } = comparar(armado.ultimo(), &cuadro, Some(50)) else {
                panic!("paso {i}");
            };
            assert_eq!(subio, 50);
            armado.agregar(cuadro, subio, pie);
        }
        let (_, alto, sale) = armado.terminar();
        // Sale la página corrida, sin el encabezado repetido en medio.
        assert_eq!(alto, ALTO + 150);
        assert!(sale[..] == esperada(&doc, 150, 0, 0)[..]);
    }

    #[test]
    fn leer_ppm() {
        let c = Cuadro::de_ppm(b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06").unwrap();
        assert_eq!((c.ancho, c.alto, c.rgb.len()), (2, 1, 6));
        assert!(Cuadro::de_ppm(b"P6\n2 2\n255\n\x01").is_none());
        assert!(Cuadro::de_ppm(b"P5\n1 1\n255\n\x01").is_none());
        assert!(Cuadro::de_ppm(b"").is_none());
    }
}

//! Prueba REAL y de solo lectura contra la API de Flathub (era `apps/shop/pruebas/real_flathub.py`): busca
//! «minecraft», pide la ficha de Prism Launcher, las categorías, las apps de la categoría IA y las recomendadas.
//! No instala nada ni toca el sistema (la caché va a una carpeta temporal).
//!
//! Necesita internet, así que no corre con `cargo test` a secas: la corre `pruebas/tienda.sh` (o
//! `cargo test -p vortex-shop --test flathub_real -- --ignored`). Sin internet se salta (no falla).

use vortex_shop::catalogo::{Catalogo, IA, RECOMENDADAS};

const PRISM: &str = "org.prismlauncher.PrismLauncher";

#[test]
#[ignore = "usa la API real de Flathub (necesita internet)"]
fn flathub_de_verdad() {
    let cache = tempfile::tempdir().unwrap();
    let cat = Catalogo::nuevo(
        Some(cache.path()),
        "es",
        Some(vortex_shop::catalogo::API_POR_DEFECTO),
    );
    let mut fallos: Vec<String> = Vec::new();
    let mut revisar = |nombre: &str, condicion: bool, detalle: String| {
        if condicion {
            println!("  ok  {nombre}");
        } else {
            println!("  MAL {nombre} ({detalle})");
            fallos.push(nombre.to_string());
        }
    };

    let encontradas = match cat.buscar("minecraft") {
        Ok(a) => a,
        Err(e) if e.es_sin_red() => {
            println!("  --  sin internet: se salta la prueba real");
            return;
        }
        Err(e) => panic!("buscar falló: {}", e.mensaje()),
    };
    revisar(
        "buscar «minecraft» devuelve apps",
        encontradas.len() >= 5,
        encontradas.len().to_string(),
    );
    revisar(
        "Prism Launcher está en la búsqueda",
        encontradas.iter().any(|a| a.id == PRISM),
        String::new(),
    );
    revisar(
        "las apps traen nombre, ícono y descargas",
        encontradas
            .iter()
            .all(|a| !a.nombre.is_empty() && a.icono_url.starts_with("https://"))
            && encontradas.iter().any(|a| a.descargas_mes.unwrap_or(0) > 0),
        String::new(),
    );

    let d = cat.detalle(PRISM).expect("la ficha de Prism Launcher");
    revisar(
        "detalle: nombre",
        d.app.nombre == "Prism Launcher",
        d.app.nombre.clone(),
    );
    revisar(
        "detalle: descripción en texto plano con viñetas",
        d.descripcion.contains("• ") && !d.descripcion.contains('<'),
        String::new(),
    );
    revisar(
        "detalle: capturas",
        d.capturas.first().is_some_and(|c| c.starts_with("https://")),
        format!("{:?}", d.capturas),
    );
    revisar(
        "detalle: licencia, web, versión",
        !d.licencia.is_empty() && d.web.is_some() && d.version.is_some(),
        format!("{:?} {:?} {:?}", d.licencia, d.web, d.version),
    );
    revisar(
        "detalle: tamaño de descarga",
        d.tamano_descarga.unwrap_or(0) > 1_000_000,
        format!("{:?}", d.tamano_descarga),
    );
    revisar(
        "detalle: verificada y con categorías",
        d.app.verificado && d.categorias.iter().any(|c| c == "Juegos"),
        format!("{:?}", d.categorias),
    );

    let cats = cat.categorias().expect("las categorías");
    let ids: Vec<&str> = cats.iter().map(|c| c.id.as_str()).collect();
    revisar(
        "categorías",
        cats.len() >= 9 && cats[0].id == "ia" && cats[1].id == "game" && cats[1].nombre == "Juegos",
        format!("{ids:?}"),
    );
    let ia = cat.por_categoria("ia", 1).expect("la categoría IA");
    let faltan: Vec<&str> = IA
        .iter()
        .map(|a| a.id)
        .filter(|id| !ia.iter().any(|x| x.id == *id))
        .collect();
    revisar(
        "todas las apps de IA existen en Flathub (id exacto)",
        faltan.is_empty(),
        format!("{faltan:?}"),
    );
    revisar(
        "las apps de IA traen nombre, ícono de Flathub y gráfica",
        ia.iter()
            .all(|a| !a.nombre.is_empty() && a.icono_url.starts_with("https://") && !a.grafica.is_empty()),
        String::new(),
    );
    let juegos = cat.por_categoria("game", 1).expect("los juegos");
    revisar(
        "juegos: primera página llena",
        juegos.len() == Catalogo::POR_PAGINA,
        juegos.len().to_string(),
    );
    let segunda = cat.por_categoria("game", 2).expect("la segunda página de juegos");
    revisar(
        "juegos: segunda página distinta",
        segunda.first().map(|a| &a.id) != juegos.first().map(|a| &a.id),
        String::new(),
    );

    let recomendadas = cat.recomendadas().expect("las recomendadas");
    let faltan: Vec<&str> = RECOMENDADAS
        .iter()
        .copied()
        .filter(|i| !recomendadas.iter().any(|a| a.id == *i))
        .collect();
    revisar(
        "todas las recomendadas existen en Flathub",
        faltan.is_empty(),
        format!("{faltan:?}"),
    );
    let destacados = cat.destacados().expect("los destacados");
    revisar("destacados", destacados.len() >= 6, destacados.len().to_string());

    assert!(fallos.is_empty(), "fallaron: {fallos:?}");
}

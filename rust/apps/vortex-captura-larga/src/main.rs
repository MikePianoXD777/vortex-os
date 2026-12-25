//! `vortex-captura-larga --zona "X,Y ANCHOxALTO" --salida FOTO.png`: baja sola por lo que haya en la zona y une
//! los cuadros en una sola imagen, que queda en FOTO.png y en el portapapeles. La usan el botón del panel de
//! capturas y `vortex-captura larga`. Se detiene al llegar al final, con Esc o con un clic.
//!
//! La rueda la gira un mouse virtual de Wayland (zwlr_virtual_pointer) y los cuadros los toma grim. Una capa
//! transparente sobre toda la pantalla marca la zona y recibe Esc y los clics; mientras gira la rueda abre un
//! hueco en la zona para que le llegue a la ventana de abajo.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry, delegate_seat,
    delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
    },
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use vortex_captura_larga::armado::Cuadro;
use vortex_captura_larga::recorrido::{Fin, Pagina, recorrer};
use vortex_core::idioma::Textos;
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, WEnum,
    globals::registry_queue_init,
    protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

const APP: &str = "Vortexine's OS";
/// Lo que se oscurece fuera de la zona (BGRA) y el color del marco.
const SOMBRA: [u8; 4] = [0, 0, 0, 0x50];
const MARCO: [u8; 4] = [0xfa, 0xb4, 0x89, 0xff];

/// Un rectángulo en pixeles lógicos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Zona {
    x: i32,
    y: i32,
    ancho: i32,
    alto: i32,
}

/// «X,Y ANCHOxALTO», como lo dan slurp y grim.
fn leer_zona(texto: &str) -> Option<Zona> {
    let (punto, medida) = texto.trim().split_once(' ')?;
    let (x, y) = punto.split_once(',')?;
    let (ancho, alto) = medida.split_once('x')?;
    let z = Zona {
        x: x.parse().ok()?,
        y: y.parse().ok()?,
        ancho: ancho.parse().ok()?,
        alto: alto.parse().ok()?,
    };
    (z.ancho > 0 && z.alto > 0).then_some(z)
}

/// La parte de la zona que cae en la pantalla (x, y, ancho, alto).
fn recortar(z: Zona, p: Zona) -> Option<Zona> {
    let x = z.x.max(p.x);
    let y = z.y.max(p.y);
    let ancho = (z.x + z.ancho).min(p.x + p.ancho) - x;
    let alto = (z.y + z.alto).min(p.y + p.alto) - y;
    (ancho > 0 && alto > 0).then_some(Zona { x, y, ancho, alto })
}

/// El dibujo de la capa: sombra fuera de la zona, un marco alrededor y la zona transparente.
fn pintar(lienzo: &mut [u8], ancho: i32, zona: Zona) {
    // El marco va separado 2 pixeles para que no salga en la foto al escalar.
    let dentro = |x: i32, y: i32, m: i32| {
        x >= zona.x - m && x < zona.x + zona.ancho + m && y >= zona.y - m && y < zona.y + zona.alto + m
    };
    for (i, p) in lienzo.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as i32 % ancho, i as i32 / ancho);
        let color = if dentro(x, y, 2) {
            [0; 4]
        } else if dentro(x, y, 5) {
            MARCO
        } else {
            SOMBRA
        };
        *p = color;
    }
}

struct Estado {
    registro: RegistryState,
    asientos: SeatState,
    salidas: OutputState,
    shm: Shm,
    puntero: Option<wl_pointer::WlPointer>,
    teclado: Option<wl_keyboard::WlKeyboard>,
    configurada: bool,
    parar: bool,
}

struct Sesion {
    cola: EventQueue<Estado>,
    estado: Estado,
    compositor: CompositorState,
    capa: LayerSurface,
    raton: ZwlrVirtualPointerV1,
    /// La pantalla en coordenadas globales, y la zona en las de esa pantalla.
    pantalla: Zona,
    zona: Zona,
    reloj: Instant,
}

impl Sesion {
    /// Espera atendiendo los eventos; `false` si pidieron parar.
    fn esperar(&mut self, ms: u64) -> Result<bool, String> {
        let hasta = Instant::now() + Duration::from_millis(ms);
        loop {
            self.cola.roundtrip(&mut self.estado).map_err(|e| e.to_string())?;
            if self.estado.parar {
                return Ok(false);
            }
            let falta = hasta.saturating_duration_since(Instant::now());
            if falta.is_zero() {
                return Ok(true);
            }
            std::thread::sleep(falta.min(Duration::from_millis(30)));
        }
    }

    /// Qué parte de la capa recibe el mouse: toda, o toda menos la zona.
    fn region(&mut self, con_hueco: bool) -> Result<(), String> {
        let r = Region::new(&self.compositor).map_err(|e| e.to_string())?;
        r.add(0, 0, self.pantalla.ancho, self.pantalla.alto);
        if con_hueco {
            let z = self.zona;
            r.subtract(z.x, z.y, z.ancho, z.alto);
        }
        self.capa.wl_surface().set_input_region(Some(r.wl_region()));
        self.capa.commit();
        Ok(())
    }

    /// Pone el mouse en el centro de la zona (con un pixel de ida y vuelta, para que cambie de ventana).
    fn apuntar(&mut self) {
        let (x, y) = (
            (self.zona.x + self.zona.ancho / 2) as u32,
            (self.zona.y + self.zona.alto / 2) as u32,
        );
        for x in [x + 1, x] {
            let t = self.reloj.elapsed().as_millis() as u32;
            self.raton
                .motion_absolute(t, x, y, self.pantalla.ancho as u32, self.pantalla.alto as u32);
            self.raton.frame();
        }
    }

    fn grim(&self) -> Result<Cuadro, String> {
        let z = self.zona;
        let g = format!(
            "{},{} {}x{}",
            z.x + self.pantalla.x,
            z.y + self.pantalla.y,
            z.ancho,
            z.alto
        );
        let s = Command::new("grim")
            .args(["-t", "ppm", "-g", &g, "-"])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("grim: {e}"))?;
        Cuadro::de_ppm(&s.stdout)
            .ok_or_else(|| format!("grim: {}", String::from_utf8_lossy(&s.stderr).trim()))
    }
}

impl Pagina for Sesion {
    fn bajar(&mut self, muescas: i32) -> Result<(), String> {
        self.region(true)?;
        self.apuntar();
        if !self.esperar(30)? {
            return Ok(());
        }
        let signo = muescas.signum();
        for _ in 0..muescas.abs() {
            let t = self.reloj.elapsed().as_millis() as u32;
            self.raton.axis_source(wl_pointer::AxisSource::Wheel);
            self.raton.axis_discrete(
                t,
                wl_pointer::Axis::VerticalScroll,
                15.0 * f64::from(signo),
                signo,
            );
            self.raton.frame();
            self.esperar(15)?;
        }
        self.esperar(60)?;
        // De vuelta a la capa: así la foto no sale con lo de abajo resaltado por el mouse, y un clic para.
        self.region(false)?;
        self.apuntar();
        Ok(())
    }

    fn mirar(&mut self) -> Result<Option<Cuadro>, String> {
        if !self.esperar(150)? {
            return Ok(None);
        }
        let mut antes = self.grim()?;
        let desde = Instant::now();
        // Hasta que dos fotos seguidas salgan iguales (o algo se mueve siempre, como un video).
        loop {
            if !self.esperar(90)? {
                return Ok(None);
            }
            let ahora = self.grim()?;
            if ahora == antes || desde.elapsed() > Duration::from_millis(1500) {
                return Ok(Some(ahora));
            }
            antes = ahora;
        }
    }
}

fn abrir(zona: Zona) -> Result<Sesion, String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("sin Wayland: {e}"))?;
    let (globales, mut cola) = registry_queue_init(&conn).map_err(|e| e.to_string())?;
    let qh: QueueHandle<Estado> = cola.handle();
    let compositor = CompositorState::bind(&globales, &qh).map_err(|e| e.to_string())?;
    let capas = LayerShell::bind(&globales, &qh).map_err(|e| format!("sin layer-shell: {e}"))?;
    let ratones: ZwlrVirtualPointerManagerV1 = globales
        .bind(&qh, 2..=2, ())
        .map_err(|e| format!("sin mouse virtual: {e}"))?;
    let mut estado = Estado {
        registro: RegistryState::new(&globales),
        asientos: SeatState::new(&globales, &qh),
        salidas: OutputState::new(&globales, &qh),
        shm: Shm::bind(&globales, &qh).map_err(|e| e.to_string())?,
        puntero: None,
        teclado: None,
        configurada: false,
        parar: false,
    };
    cola.roundtrip(&mut estado).map_err(|e| e.to_string())?;
    cola.roundtrip(&mut estado).map_err(|e| e.to_string())?;

    // La pantalla donde cae el centro de la zona.
    let centro = (zona.x + zona.ancho / 2, zona.y + zona.alto / 2);
    let (salida, pantalla) = estado
        .salidas
        .outputs()
        .find_map(|o| {
            let i = estado.salidas.info(&o)?;
            let ((x, y), (ancho, alto)) = (i.logical_position?, i.logical_size?);
            let p = Zona { x, y, ancho, alto };
            (centro.0 >= x && centro.0 < x + ancho && centro.1 >= y && centro.1 < y + alto).then_some((o, p))
        })
        .ok_or("la zona no cae en ninguna pantalla")?;
    let mut zona = recortar(zona, pantalla).ok_or("la zona no cae en ninguna pantalla")?;
    zona.x -= pantalla.x;
    zona.y -= pantalla.y;

    let superficie = compositor.create_surface(&qh);
    let capa = capas.create_layer_surface(
        &qh,
        superficie,
        Layer::Overlay,
        Some("vortex-captura-larga"),
        Some(&salida),
    );
    capa.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    capa.set_exclusive_zone(-1);
    capa.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    capa.commit();
    for _ in 0..20 {
        cola.blocking_dispatch(&mut estado).map_err(|e| e.to_string())?;
        if estado.configurada {
            break;
        }
    }

    let (w, h) = (pantalla.ancho, pantalla.alto);
    let mut pool = SlotPool::new((w * h * 4) as usize, &estado.shm).map_err(|e| e.to_string())?;
    let (buffer, lienzo) = pool
        .create_buffer(w, h, w * 4, wl_shm::Format::Argb8888)
        .map_err(|e| e.to_string())?;
    pintar(lienzo, w, zona);
    buffer.attach_to(capa.wl_surface()).map_err(|e| e.to_string())?;
    capa.wl_surface().damage_buffer(0, 0, w, h);
    let raton = ratones.create_virtual_pointer_with_output(None, Some(&salida), &qh, ());
    let mut sesion = Sesion {
        cola,
        estado,
        compositor,
        capa,
        raton,
        pantalla,
        zona,
        reloj: Instant::now(),
    };
    sesion.region(false)?;
    sesion.apuntar();
    Ok(sesion)
}

/// El final, en la notificación.
fn razon(t: &Textos, fin: Fin) -> String {
    let (clave, respaldo) = match fin {
        Fin::Final => ("done", "Copiada. También quedó en Imágenes/Capturas."),
        Fin::SinBajar => (
            "not_scrolled",
            "Ahí no había nada que bajar: se guardó lo que se veía.",
        ),
        Fin::Detenida => ("stopped", "La detuviste: se guardó hasta donde iba."),
        Fin::Tope => ("limit", "Llegó al alto máximo: se guardó hasta ahí."),
        Fin::Cortada => ("cut", "No se pudo seguir uniendo: se guardó lo que iba bien."),
    };
    t.t(&format!("screenshot.long.{clave}"), respaldo)
}

fn avisar(urgencia: &str, icono: Option<&Path>, titulo: &str, cuerpo: &str) {
    let mut c = Command::new("notify-send");
    c.args(["-a", APP, "-u", urgencia]);
    if let Some(i) = icono {
        c.arg("-i").arg(i);
    }
    let _ = c.args(["--", titulo, cuerpo]).status();
}

fn png(ancho: usize, alto: usize, rgb: &[u8]) -> Result<Vec<u8>, png::EncodingError> {
    let mut datos = Vec::new();
    let mut c = png::Encoder::new(&mut datos, ancho as u32, alto as u32);
    c.set_color(png::ColorType::Rgb);
    c.set_depth(png::BitDepth::Eight);
    c.set_compression(png::Compression::Fast);
    let mut w = c.write_header()?;
    w.write_image_data(rgb)?;
    w.finish()?;
    Ok(datos)
}

fn copiar(datos: &[u8]) -> bool {
    let Ok(mut h) = Command::new("wl-copy")
        .args(["--type", "image/png"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let escrito = h.stdin.take().is_some_and(|mut e| e.write_all(datos).is_ok());
    h.wait().is_ok_and(|s| s.success()) && escrito
}

fn correr(zona: Zona, salida: &Path) -> Result<(), String> {
    let t = Textos::cargar();
    let mut sesion = abrir(zona)?;
    // Un momento para que se vayan el panel o el selector con que se eligió la zona.
    sesion.esperar(250)?;
    // El mouse va y viene una vez antes de la primera foto: así sale con el mismo foco que las demás.
    sesion.bajar(0)?;
    let Some(primero) = sesion.mirar()? else {
        return Ok(()); // canceló antes de empezar
    };
    let (ancho, alto, rgb, fin) = recorrer(&mut sesion, primero);
    // La capa se va antes de avisar.
    drop(sesion);

    let datos = png(ancho, alto, &rgb).map_err(|e| e.to_string())?;
    drop(rgb);
    let guardada = salida.parent().is_none_or(|d| std::fs::create_dir_all(d).is_ok())
        && std::fs::write(salida, &datos).is_ok();
    let copiada = copiar(&datos);
    let titulo = format!(
        "{} ({ancho}×{alto})",
        t.t("screenshot.long.title", "Captura larga")
    );
    if guardada {
        avisar("normal", Some(salida), &titulo, &razon(&t, fin));
    } else {
        let _ = std::fs::remove_file(salida);
        let cuerpo = t.t("screenshot.long.not_saved", "No se pudo guardar en el disco.");
        avisar("critical", None, &titulo, &cuerpo);
        if !copiada {
            return Err("no se guardó ni se copió".into());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let valor = |nombre: &str| {
        args.iter()
            .position(|a| a == nombre)
            .and_then(|i| args.get(i + 1))
    };
    let (Some(zona), Some(salida)) = (valor("--zona").and_then(|z| leer_zona(z)), valor("--salida")) else {
        eprintln!("uso: vortex-captura-larga --zona \"X,Y ANCHOxALTO\" --salida FOTO.png");
        return ExitCode::from(2);
    };
    // Una a la vez: dos girando la rueda se estorbarían.
    let corre = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let Ok(candado) = std::fs::File::create(corre.join("vortex-captura-larga.lock")) else {
        eprintln!(
            "vortex-captura-larga: no puedo crear el candado en {}",
            corre.display()
        );
        return ExitCode::FAILURE;
    };
    if candado.try_lock().is_err() {
        return ExitCode::SUCCESS;
    }
    match correr(zona, Path::new(salida)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("vortex-captura-larga: {e}");
            let t = Textos::cargar();
            avisar(
                "critical",
                None,
                &t.t("screenshot.long.title", "Captura larga"),
                &t.t("screenshot.long.failed", "No se pudo tomar la captura larga."),
            );
            ExitCode::FAILURE
        }
    }
}

impl CompositorHandler for Estado {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for Estado {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.salidas
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for Estado {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.parar = true;
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        self.configurada = true;
    }
}

impl SeatHandler for Estado {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.asientos
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        asiento: wl_seat::WlSeat,
        que: Capability,
    ) {
        if que == Capability::Pointer && self.puntero.is_none() {
            self.puntero = self.asientos.get_pointer(qh, &asiento).ok();
        }
        if que == Capability::Keyboard && self.teclado.is_none() {
            self.teclado = Some(asiento.get_keyboard(qh, ()));
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        _: Capability,
    ) {
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for Estado {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        eventos: &[PointerEvent],
    ) {
        if eventos
            .iter()
            .any(|e| matches!(e.kind, PointerEventKind::Press { .. }))
        {
            self.parar = true;
        }
    }
}

// Esc o cualquier otra tecla para la captura (sin mirar cuál: así no hace falta leer la distribución del teclado,
// y también sirve con Esc cambiado de lugar).
impl Dispatch<wl_keyboard::WlKeyboard, ()> for Estado {
    fn event(
        estado: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        evento: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key {
            state: WEnum::Value(wl_keyboard::KeyState::Pressed),
            ..
        } = evento
        {
            estado.parar = true;
        }
    }
}

wayland_client::delegate_noop!(Estado: ignore ZwlrVirtualPointerManagerV1);
wayland_client::delegate_noop!(Estado: ignore ZwlrVirtualPointerV1);

impl ShmHandler for Estado {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Estado {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registro
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(Estado);
delegate_output!(Estado);
delegate_shm!(Estado);
delegate_seat!(Estado);
delegate_pointer!(Estado);
delegate_layer!(Estado);
delegate_registry!(Estado);

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn zonas() {
        let z = leer_zona("-1920,40 800x600\n").unwrap();
        assert_eq!(
            z,
            Zona {
                x: -1920,
                y: 40,
                ancho: 800,
                alto: 600
            }
        );
        for mala in ["", "1,2", "1,2 0x5", "a,b 1x1", "1 2x3"] {
            assert_eq!(leer_zona(mala), None, "{mala}");
        }
        let p = Zona {
            x: 0,
            y: 0,
            ancho: 1000,
            alto: 700,
        };
        let r = recortar(
            Zona {
                x: 900,
                y: -10,
                ancho: 400,
                alto: 50,
            },
            p,
        );
        assert_eq!(
            r,
            Some(Zona {
                x: 900,
                y: 0,
                ancho: 100,
                alto: 40
            })
        );
        assert_eq!(
            recortar(
                Zona {
                    x: 2000,
                    y: 0,
                    ancho: 10,
                    alto: 10
                },
                p
            ),
            None
        );
    }

    #[test]
    fn la_zona_queda_transparente() {
        let (w, h) = (40, 30);
        let mut lienzo = vec![9u8; (w * h * 4) as usize];
        pintar(
            &mut lienzo,
            w,
            Zona {
                x: 10,
                y: 10,
                ancho: 12,
                alto: 8,
            },
        );
        let en = |x: i32, y: i32| lienzo[((y * w + x) * 4) as usize..][..4].to_vec();
        for (x, y) in [(10, 10), (21, 17), (8, 8), (23, 19)] {
            assert_eq!(en(x, y), [0; 4], "{x},{y}");
        }
        assert_eq!(en(6, 12), MARCO);
        assert_eq!(en(0, 0), SOMBRA);
    }

    #[test]
    fn png_del_tamano_pedido() {
        let d = png(3, 2, &[7; 18]).unwrap();
        let lector = png::Decoder::new(std::io::Cursor::new(d)).read_info().unwrap();
        assert_eq!((lector.info().width, lector.info().height), (3, 2));
    }
}

//! La compañera en GNOME (el estilo Windows 11; Mike, 02/12/2026: «y miku porq no funciona aqui?»). Mutter
//! no tiene layer-shell, así que va en una ventana X11 (por Xwayland): sin bordes ni barra de tareas
//! (override-redirect), con fondo transparente (32 bits) y que solo recibe clics en el muñeco (la forma de
//! entrada de XShape). Camina por la orilla de abajo de la pantalla principal, encima de la barra; las
//! ventanas de Wayland no se ven desde X11, así que aquí no se sube a ellas.

use std::time::{Duration, Instant};

use vortex_mascota::{
    aspecto::{self, Aspecto},
    lienzo,
    mundo::{Entorno, Mascota},
};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    AtomEnum, ClipOrdering, ColormapAlloc, ConfigureWindowAux, ConnectionExt as _, CreateGCAux,
    CreateWindowAux, EventMask, ImageFormat, Rectangle, StackMode, VisualClass, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

const BOTON_IZQUIERDO: u8 = 1;
const BOTON_DERECHO: u8 = 3;
/// La barra de abajo cuando no se sabe cuánto mide (la de Zorin mide 48).
const BARRA: i32 = 48;

/// La pantalla principal (x, y, ancho, alto), de RandR; si no, toda la raíz.
fn monitor_principal(conn: &RustConnection, raiz: Window, ancho: u16, alto: u16) -> (i32, i32, i32, i32) {
    conn.randr_get_monitors(raiz, true)
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|r| {
            let m = r.monitors.iter().find(|m| m.primary).or(r.monitors.first())?;
            Some((
                i32::from(m.x),
                i32::from(m.y),
                i32::from(m.width),
                i32::from(m.height),
            ))
        })
        .unwrap_or((0, 0, i32::from(ancho), i32::from(alto)))
}

/// Lo que dejan libre las barras (`_NET_WORKAREA`, que Mutter pone para las apps X11): dónde está el piso.
fn piso(conn: &RustConnection, raiz: Window, mon: (i32, i32, i32, i32)) -> i32 {
    let atomo = conn
        .intern_atom(true, b"_NET_WORKAREA")
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| r.atom)
        .unwrap_or(0);
    let libre = (atomo != 0)
        .then(|| {
            conn.get_property(false, raiz, atomo, AtomEnum::CARDINAL, 0, 4)
                .ok()
        })
        .flatten()
        .and_then(|c| c.reply().ok())
        .and_then(|r| r.value32().map(|v| v.collect::<Vec<u32>>()))
        .filter(|v| v.len() == 4);
    let fondo = mon.1 + mon.3;
    let bajo = libre
        .map(|v| v[1] as i32 + v[3] as i32)
        .filter(|b| *b > mon.1 + mon.3 / 2 && *b <= fondo)
        .unwrap_or(fondo - BARRA);
    bajo - mon.1
}

struct Compa {
    conn: RustConnection,
    ventana: Window,
    gc: u32,
    raiz: Window,
    /// La pantalla donde vive: esquina y tamaño en coordenadas de X.
    mon: (i32, i32, i32, i32),
    aspecto: Aspecto,
    mascota: Mascota,
    entorno: Entorno,
    w: usize,
    h: usize,
    ancla: (usize, usize),
    /// La esquina de la ventana dentro de la pantalla (arriba, izquierda), como los márgenes de Wayland.
    margen: (i32, i32),
    ultimo_dibujo: Option<(
        usize,
        Option<vortex_mascota::arte::Emote>,
        Option<&'static str>,
        i32,
    )>,
    visible: bool,
    presionado: Option<((f64, f64), Instant)>,
    arrastrando: Option<(f64, f64)>,
    ultimo_clic: Option<Instant>,
    cursor: Option<(i16, i16)>,
    mouse_quieto: f32,
    frase_dicha: Option<&'static str>,
    voz: Option<std::process::Child>,
}

pub fn correr() -> Result<(), String> {
    let (conn, n) = x11rb::connect(None).map_err(|e| format!("sin X11 (Xwayland): {e}"))?;
    let pantalla = conn.setup().roots[n].clone();
    let raiz = pantalla.root;
    let visual = pantalla
        .allowed_depths
        .iter()
        .filter(|d| d.depth == 32)
        .flat_map(|d| d.visuals.iter())
        .find(|v| v.class == VisualClass::TRUE_COLOR)
        .map(|v| v.visual_id)
        .ok_or("X11 sin colores de 32 bits (transparencia)")?;
    let mon = monitor_principal(&conn, raiz, pantalla.width_in_pixels, pantalla.height_in_pixels);
    let suelo = piso(&conn, raiz, mon);

    let (aspecto, error) = aspecto::cargar(super::ESCALA_ORIGINAL);
    if let Some(e) = error {
        eprintln!("vortex-mascota: tu paquete no se pudo leer ({e}); uso la de fábrica");
    }
    let (ancho, arriba, abajo) = aspecto.tamano_maximo();
    let w = ancho.max(lienzo::ANCHO_MINIMO);
    let h = lienzo::BURBUJA + arriba + abajo;

    let mapa = conn.generate_id().map_err(|e| e.to_string())?;
    conn.create_colormap(ColormapAlloc::NONE, mapa, raiz, visual)
        .map_err(|e| e.to_string())?;
    let ventana = conn.generate_id().map_err(|e| e.to_string())?;
    conn.create_window(
        32,
        ventana,
        raiz,
        mon.0 as i16,
        mon.1 as i16,
        w as u16,
        h as u16,
        0,
        WindowClass::INPUT_OUTPUT,
        visual,
        &CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .override_redirect(1)
            .colormap(mapa)
            .event_mask(EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION),
    )
    .map_err(|e| e.to_string())?;
    let _ = conn.change_property8(
        x11rb::protocol::xproto::PropMode::REPLACE,
        ventana,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"vortex-mascota",
    );
    let _ = conn.change_property8(
        x11rb::protocol::xproto::PropMode::REPLACE,
        ventana,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"vortex-mascota\0vortex-mascota\0",
    );
    let gc = conn.generate_id().map_err(|e| e.to_string())?;
    conn.create_gc(gc, ventana, &CreateGCAux::new())
        .map_err(|e| e.to_string())?;
    // Al principio no recibe ningún clic (hasta que se dibuja el muñeco).
    let _ = conn.shape_rectangles(
        shape::SO::SET,
        shape::SK::INPUT,
        ClipOrdering::UNSORTED,
        ventana,
        0,
        0,
        &[],
    );
    conn.map_window(ventana).map_err(|e| e.to_string())?;
    conn.flush().map_err(|e| e.to_string())?;

    let semilla = Instant::now().elapsed().as_nanos() as u64 ^ u64::from(std::process::id()) << 17;
    let mut mascota = Mascota::nueva(mon.2 as f32 / 3.0, (w / 2) as f32, semilla);
    mascota.ocios = aspecto.ocios();
    mascota.y = (lienzo::BURBUJA + arriba) as f32;
    let mut c = Compa {
        conn,
        ventana,
        gc,
        raiz,
        mon,
        aspecto,
        mascota,
        entorno: Entorno {
            ancho: mon.2 as f32,
            piso: suelo as f32,
            orillas: vec![],
            mouse_quieto: 0.0,
            esconder: false,
        },
        w,
        h,
        ancla: (w / 2, lienzo::BURBUJA + arriba),
        margen: (-1, -1),
        ultimo_dibujo: None,
        visible: true,
        presionado: None,
        arrastrando: None,
        ultimo_clic: None,
        cursor: None,
        mouse_quieto: 0.0,
        frase_dicha: None,
        voz: None,
    };
    let mut reloj = Instant::now();
    let mut revision = 10.0f32;
    loop {
        while let Some(ev) = c
            .conn
            .poll_for_event()
            .map_err(|e| format!("X11 se cerró: {e}"))?
        {
            c.evento(ev);
        }
        let dt = reloj.elapsed().as_secs_f32().min(0.25);
        reloj = Instant::now();
        c.mouse_quieto += dt;
        revision += dt;
        if revision >= 0.5 {
            revision = 0.0;
            c.revisar();
        }
        if !c.tick(dt) {
            return Ok(());
        }
        let espera = if !c.visible {
            500
        } else if c.mascota.activa() || c.arrastrando.is_some() {
            33
        } else {
            100
        };
        std::thread::sleep(Duration::from_millis(espera));
    }
}

impl Compa {
    /// Cada medio segundo: el mouse (para que se quede quieta mirándolo) y si se juega.
    fn revisar(&mut self) {
        let cursor = self
            .conn
            .query_pointer(self.raiz)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| (r.root_x, r.root_y));
        if cursor.is_some() && cursor != self.cursor {
            self.mouse_quieto = 0.0;
        }
        self.cursor = cursor;
        self.entorno.esconder = super::modo_juego();
    }

    /// Un paso; `false` cuando se despidió.
    fn tick(&mut self, dt: f32) -> bool {
        self.entorno.mouse_quieto = self.mouse_quieto;
        if self.entorno.esconder {
            if self.visible {
                self.visible = false;
                let _ = self.conn.unmap_window(self.ventana);
                let _ = self.conn.flush();
            }
            return true;
        }
        if !self.visible {
            self.visible = true;
            self.ultimo_dibujo = None;
            let _ = self.conn.map_window(self.ventana);
        }
        self.mascota.paso(dt, &self.entorno);
        if self.mascota.terminar {
            return false;
        }
        self.mascota.y = self.mascota.y.max(self.ancla.1 as f32);
        if self.mascota.frase != self.frase_dicha {
            self.frase_dicha = self.mascota.frase;
            if let Some(f) = self.frase_dicha {
                self.decir(f);
            }
        }
        self.dibujar();
        true
    }

    fn decir(&mut self, frase: &str) {
        if let Some(h) = &mut self.voz {
            if matches!(h.try_wait(), Ok(None)) {
                return;
            }
            self.voz = None;
        }
        if super::callada() || super::modo_juego() || super::miku_abierta() {
            return;
        }
        self.voz = std::process::Command::new("vortex-miku")
            .args([
                "decir",
                "--voz",
                super::VOZ,
                &vortex_mascota::arte::frase_hablada(frase),
            ])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok();
    }

    fn dibujar(&mut self) {
        let m = &self.mascota;
        let img = self.aspecto.cuadro(m.anim(), m.t, m.dir);
        let emote = self.aspecto.emote(m.anim(), m.emote());
        let fase = if emote.is_some() { (m.t * 8.0) as i32 } else { 0 };
        let clave = (img as *const _ as usize, emote, m.frase, fase);
        let izquierda = (m.x as i32 - self.ancla.0 as i32).clamp(0, (self.mon.2 - self.w as i32).max(0));
        let arriba = (m.y as i32 - self.ancla.1 as i32).max(0);
        let movio = (arriba, izquierda) != self.margen;
        let cambio = self.ultimo_dibujo != Some(clave);
        if !movio && !cambio {
            return;
        }
        if movio {
            let _ = self.conn.configure_window(
                self.ventana,
                &ConfigureWindowAux::new()
                    .x(self.mon.0 + izquierda)
                    .y(self.mon.1 + arriba)
                    .stack_mode(StackMode::ABOVE),
            );
            self.margen = (arriba, izquierda);
        }
        if cambio {
            let d = lienzo::componer(self.w, self.h, self.ancla, img, emote, m.frase, m.t);
            let mut bytes = Vec::with_capacity(d.px.len() * 4);
            for p in &d.px {
                bytes.extend_from_slice(&p.to_le_bytes());
            }
            let _ = self.conn.put_image(
                ImageFormat::Z_PIXMAP,
                self.ventana,
                self.gc,
                self.w as u16,
                self.h as u16,
                0,
                0,
                0,
                32,
                &bytes,
            );
            let (x, y, ancho, alto) = d.clic;
            let _ = self.conn.shape_rectangles(
                shape::SO::SET,
                shape::SK::INPUT,
                ClipOrdering::UNSORTED,
                self.ventana,
                0,
                0,
                &[Rectangle {
                    x: x as i16,
                    y: y as i16,
                    width: ancho.max(0) as u16,
                    height: alto.max(0) as u16,
                }],
            );
            self.ultimo_dibujo = Some(clave);
        }
        let _ = self.conn.flush();
    }

    /// El mouse: lo mismo que en Wayland (clic, doble clic, arrastrar y despedirla con el derecho).
    fn evento(&mut self, ev: Event) {
        match ev {
            Event::ButtonPress(e) if e.event == self.ventana => {
                self.mouse_quieto = 0.0;
                let pos = (f64::from(e.event_x), f64::from(e.event_y));
                match e.detail {
                    BOTON_IZQUIERDO => self.presionado = Some((pos, Instant::now())),
                    BOTON_DERECHO => self.mascota.despedir(),
                    _ => {}
                }
            }
            Event::MotionNotify(e) if e.event == self.ventana => {
                self.mouse_quieto = 0.0;
                let Some((inicio, _)) = self.presionado else {
                    return;
                };
                // Con la ventana moviéndose, lo seguro es la posición en la pantalla.
                let pos = (
                    f64::from(e.root_x) - f64::from(self.mon.0 + self.margen.1),
                    f64::from(e.root_y) - f64::from(self.mon.1 + self.margen.0),
                );
                if self.arrastrando.is_none() && (pos.0 - inicio.0).hypot(pos.1 - inicio.1) > 5.0 {
                    self.arrastrando = Some((inicio.0 - self.ancla.0 as f64, inicio.1 - self.ancla.1 as f64));
                    self.mascota.agarrar();
                }
                if let Some(agarre) = self.arrastrando {
                    let x = f64::from(self.margen.1) + pos.0 - agarre.0;
                    let y = f64::from(self.margen.0) + pos.1 - agarre.1;
                    self.mascota.arrastrar(x as f32, y as f32);
                    self.dibujar();
                }
            }
            Event::ButtonRelease(e) if e.event == self.ventana && e.detail == BOTON_IZQUIERDO => {
                if self.arrastrando.take().is_some() {
                    self.mascota.soltar();
                } else if self.presionado.is_some() {
                    let doble = self
                        .ultimo_clic
                        .is_some_and(|t| t.elapsed() < Duration::from_millis(400));
                    if doble {
                        super::abrir_chat();
                        self.ultimo_clic = None;
                    } else {
                        self.mascota.clic();
                        self.ultimo_clic = Some(Instant::now());
                    }
                }
                self.presionado = None;
            }
            _ => {}
        }
    }
}

//! `nube`: los modelos en la nube con tu propia llave de API (Ajustes → «Modelos en la nube»). Agregar,
//! editar, quitar y probar un proveedor. Solo existe en la app de Rust: los QML lo buscan con
//! `typeof nube !== "undefined"`, así la de Python sigue abriendo igual.
//!
//! Las llaves nunca vuelven a QML: la lista solo dice si hay una y sus últimos 4 caracteres.
#![allow(unsafe_code)] // el código que genera cxx-qt

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qproperty(QVariant, plantillas, READ, CONSTANT)]
        #[qproperty(QVariant, lista, READ, CONSTANT)]
        #[qproperty(bool, probando, READ, NOTIFY = probando_cambio)]
        type Nube = super::NubeRust;

        #[qsignal]
        #[cxx_name = "probandoCambio"]
        fn probando_cambio(self: Pin<&mut Nube>);
        /// El resultado de `probar`: si funcionó, el mensaje y los modelos sugeridos («a, b, c»).
        #[qsignal]
        fn probado(self: Pin<&mut Nube>, ok: bool, mensaje: &QString, modelos: &QString);

        /// Agrega o cambia un proveedor. Una llave vacía deja la que tenía. Regresa si se guardó.
        #[qinvokable]
        fn guardar(
            self: Pin<&mut Nube>,
            anterior: &QString,
            nombre: &QString,
            formato: &QString,
            url: &QString,
            llave: &QString,
            modelos: &QString,
        ) -> bool;
        #[qinvokable]
        fn borrar(self: Pin<&mut Nube>, nombre: &QString);
        /// Prueba la llave pidiendo la lista de modelos (en un hilo aparte; contesta con `probado`).
        #[qinvokable]
        fn probar(
            self: Pin<&mut Nube>,
            anterior: &QString,
            formato: &QString,
            url: &QString,
            llave: &QString,
        );
    }

    impl cxx_qt::Initialize for Nube {}
    impl cxx_qt::Threading for Nube {}
}

use crate::arranque::ffi::json_a_variante;
use crate::comun::{avisar, comun, en_modelos};
use crate::lista::Lista;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QVariant};
use serde_json::{Value, json};
use vortex_local_ai::nube::{self, Formato, PLANTILLAS, Proveedor};

pub struct NubeRust {
    plantillas: QVariant,
    lista: QVariant,
    probando: bool,
    proveedores: Lista,
}

impl Default for NubeRust {
    fn default() -> Self {
        let proveedores = Lista::nueva(&[
            ("nombre", json!("")),
            ("formato", json!("openai")),
            ("url", json!("")),
            ("modelos", json!("")),
            ("cuantos", json!(0)),
            ("llave", json!("")),
        ]);
        let plantillas: Vec<Value> = PLANTILLAS
            .iter()
            .map(|p| {
                json!({
                    "nombre": p.nombre, "formato": p.formato.clave(), "url": p.url, "pagina": p.pagina,
                    "texto": if p.url.is_empty() { "Otro (compatible con OpenAI)" } else { p.nombre },
                })
            })
            .collect();
        NubeRust {
            plantillas: json_a_variante(&Value::Array(plantillas).to_string()),
            lista: proveedores.variante(),
            probando: false,
            proveedores,
        }
    }
}

impl cxx_qt::Initialize for qobject::Nube {
    fn initialize(self: Pin<&mut Self>) {
        self.llenar();
    }
}

/// «sk-…7890»: lo justo para reconocer cuál pegaste, sin enseñarla.
fn tapada(llave: &str) -> String {
    let n = llave.chars().count();
    if n <= 8 {
        return "••••".into();
    }
    let fin: String = llave.chars().skip(n - 4).collect();
    format!("••••{fin}")
}

fn modelos_de(texto: &str) -> Vec<String> {
    texto
        .split([',', '\n'])
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .map(str::to_string)
        .collect()
}

impl qobject::Nube {
    fn llenar(&self) {
        let n = comun().nube.lock().unwrap();
        let filas = n
            .proveedores()
            .iter()
            .map(|p| {
                json!({
                    "nombre": p.nombre, "formato": p.formato.clave(), "url": p.url,
                    "modelos": p.modelos.join(", "), "cuantos": p.modelos.len(),
                    "llave": n.llave(&p.nombre).map(tapada).unwrap_or_default(),
                })
            })
            .collect();
        self.rust().proveedores.poner(filas);
    }

    /// La lista cambió: se repinta y el chat se entera de los modelos nuevos.
    fn cambio(&self) {
        self.llenar();
        en_modelos(|m| m.avisar_instalados());
    }

    fn guardar(
        self: Pin<&mut Self>,
        anterior: &QString,
        nombre: &QString,
        formato: &QString,
        url: &QString,
        llave: &QString,
        modelos: &QString,
    ) -> bool {
        let p = Proveedor {
            nombre: nombre.to_string(),
            formato: Formato::de_clave(&formato.to_string()),
            url: url.to_string(),
            modelos: modelos_de(&modelos.to_string()),
        };
        let llave = llave.to_string();
        let r = comun()
            .nube
            .lock()
            .unwrap()
            .guardar(&anterior.to_string(), p, Some(&llave));
        match r {
            Ok(()) => {
                self.cambio();
                avisar("Listo: sus modelos ya salen en el chat.", "exito");
                true
            }
            Err(e) => {
                avisar(e, "error");
                false
            }
        }
    }

    fn borrar(self: Pin<&mut Self>, nombre: &QString) {
        let r = comun().nube.lock().unwrap().borrar(&nombre.to_string());
        match r {
            Ok(()) => {
                self.cambio();
                avisar("Quité el proveedor y su llave.", "info");
            }
            Err(e) => avisar(e, "error"),
        }
    }

    fn poner_probando(mut self: Pin<&mut Self>, valor: bool) {
        if self.rust().probando != valor {
            self.as_mut().rust_mut().probando = valor;
            self.as_mut().probando_cambio();
        }
    }

    fn probar(
        mut self: Pin<&mut Self>,
        anterior: &QString,
        formato: &QString,
        url: &QString,
        llave: &QString,
    ) {
        if self.rust().probando {
            return;
        }
        let llave = Some(llave.to_string().trim().to_string())
            .filter(|l| !l.is_empty())
            .or_else(|| {
                let n = comun().nube.lock().unwrap();
                n.llave_para(&anterior.to_string(), &url.to_string())
                    .map(str::to_string)
            });
        let p = Proveedor {
            nombre: Some(anterior.to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "La API".into()),
            formato: Formato::de_clave(&formato.to_string()),
            url: url.to_string().trim().trim_end_matches('/').to_string(),
            modelos: vec![],
        };
        if !p.url.starts_with("http://") && !p.url.starts_with("https://") {
            self.probado(
                false,
                &QString::from("La dirección tiene que empezar con https:// (o http:// si es en tu PC)."),
                &QString::default(),
            );
            return;
        }
        self.as_mut().poner_probando(true);
        let hilo = self.qt_thread();
        std::thread::spawn(move || {
            let r = nube::modelos_disponibles(&p, llave.as_deref());
            let _ = hilo.queue(move |mut n| {
                n.as_mut().poner_probando(false);
                match r {
                    Ok(todos) => {
                        let sugeridos = nube::sugeridos(&todos);
                        let mensaje = if todos.is_empty() {
                            "La llave funciona, pero la API no dice qué modelos tiene: escríbelos tú."
                                .to_string()
                        } else if sugeridos.len() < todos.len() {
                            format!(
                                "¡Funciona! Tiene {} modelos; te puse {} (edita la lista si quieres otros).",
                                todos.len(),
                                sugeridos.len()
                            )
                        } else {
                            format!("¡Funciona! Tiene {} modelos.", todos.len())
                        };
                        n.probado(
                            true,
                            &QString::from(mensaje.as_str()),
                            &QString::from(sugeridos.join(", ").as_str()),
                        );
                    }
                    Err(e) => n.probado(false, &QString::from(e.as_str()), &QString::default()),
                }
            });
        });
    }
}

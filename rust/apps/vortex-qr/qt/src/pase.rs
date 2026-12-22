//! `Pase`: lo que la ventana muestra (el QR y el archivo) y cómo va la bajada.
#![allow(unsafe_code)] // el código que genera cxx-qt

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QUrl, qr)]
        #[qproperty(QString, archivo)]
        type Pase = super::PaseRust;

        /// 0: nadie lo ha pedido; 1: bajándose; 2: ya está en el cel.
        #[qinvokable]
        fn fase(self: &Pase) -> i32;
    }
}

use cxx_qt_lib::{QString, QUrl};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use vortex_qr::servidor::Estado;

/// Lo que se pasa, puesto por `main` antes de abrir la ventana.
pub struct Datos {
    pub qr: PathBuf,
    pub archivo: String,
    pub estado: Arc<Estado>,
}

pub static DATOS: OnceLock<Datos> = OnceLock::new();

pub struct PaseRust {
    qr: QUrl,
    archivo: QString,
}

impl Default for PaseRust {
    fn default() -> Self {
        let (qr, archivo) = DATOS
            .get()
            .map_or_else(Default::default, |d| (d.qr.to_string_lossy(), d.archivo.as_str()));
        Self {
            qr: QUrl::from_local_file(&QString::from(&*qr)),
            archivo: QString::from(archivo),
        }
    }
}

impl qobject::Pase {
    fn fase(&self) -> i32 {
        let Some(d) = DATOS.get() else {
            return 0;
        };
        if d.estado.listo.load(Ordering::SeqCst) {
            2
        } else {
            i32::from(d.estado.bajando.load(Ordering::SeqCst))
        }
    }
}

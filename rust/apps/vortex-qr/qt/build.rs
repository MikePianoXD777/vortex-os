// Compila el QObject («Pase») y mete el QML dentro del binario: son una ventana y un archivo.
use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("Vortex.Qr").qml_file("qml/Main.qml"))
        .qt_module("Quick")
        .files(["src/pase.rs"])
        .build();
}

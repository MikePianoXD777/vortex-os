// El arranque de vortex-codify: lo que cxx-qt-lib no trae (setContextProperty, el estilo, la letra, el
// ícono y el entorno antes de crear la app). El QObject `Codify` es de Rust (src/puente.rs).
#include "arranque.h"

#include <QtCore/QDir>
#include <QtCore/QFile>
#include <QtCore/QFileInfo>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QTimer>
#include <QtCore/QUrl>
#include <QtGui/QFont>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlContext>
#include <QtQuick/QQuickWindow>
#include <QtQuickControls2/QQuickStyle>
#include <cstdio>
#include <functional>
#include <memory>
#include <vector>

// Encabezado que genera cxx-qt-build (ruta «<crate>/src/<archivo>.cxxqt.h»).
#include "vortex-codify-qt/src/puente.cxxqt.h"

namespace {

QString de(rust::Str s)
{
    return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size()));
}

QString memoria(const char *clave)
{
    QFile estado(QStringLiteral("/proc/self/status"));
    if (estado.open(QIODevice::ReadOnly))
        for (const auto &l : QString::fromUtf8(estado.readAll()).split(u'\n'))
            if (l.startsWith(QString::fromLatin1(clave) + u':'))
                return l.mid(static_cast<qsizetype>(qstrlen(clave)) + 1).trimmed();
    return {};
}

// Lo que recorre la prueba de `tests/interfaz.rs`: la bienvenida, un archivo de Vex, correrlo, un error,
// los bloques con una receta (y armados a mano: agregar, mover, duplicar, deshacer), una guía y un archivo de Python. Guarda capturas si se pide
// (VORTEX_CODIFY_CAPTURAS=/carpeta) y al final imprime «DATOS{json}».
void recorrer(QGuiApplication &app, QObject *ventana, const QString &carpeta, const QStringList &errores)
{
    auto datos = std::make_shared<QJsonObject>();
    const QString capturas = qEnvironmentVariable("VORTEX_CODIFY_CAPTURAS");
    auto capturar = [ventana, capturas](const QString &nombre) {
        if (auto *w = qobject_cast<QQuickWindow *>(ventana); w && !capturas.isEmpty())
            w->grabWindow().save(QDir(capturas).filePath(nombre + QStringLiteral(".png")));
    };
    auto llamar = [ventana](const char *funcion, const QVariant &arg = {}) {
        if (arg.isValid())
            QMetaObject::invokeMethod(ventana, funcion, Q_ARG(QVariant, arg));
        else
            QMetaObject::invokeMethod(ventana, funcion);
    };
    auto prop = [ventana](const char *nombre) { return ventana->property(nombre); };

    // Cada paso: lo que hace y cuánto se espera antes del siguiente.
    std::vector<std::pair<std::function<void()>, int>> pasos;
    pasos.push_back({[=] {
        (*datos)[QStringLiteral("bloques_catalogo")] = prop("totalBloques").toInt();
        (*datos)[QStringLiteral("archivos_arbol")] = prop("totalArbol").toInt();
        capturar(QStringLiteral("1-bienvenida"));
        llamar("abrirArchivo", carpeta + QStringLiteral("/principal.vx"));
    }, 600});
    pasos.push_back({[=] {
        (*datos)[QStringLiteral("lenguaje")] = prop("lenguajeActual").toString();
        (*datos)[QStringLiteral("pestanas")] = prop("totalPestanas").toInt();
        capturar(QStringLiteral("2-editor-vex"));
        llamar("correrActual");
    }, 4000});
    pasos.push_back({[=] {
        (*datos)[QStringLiteral("salida")] = prop("textoSalida").toString();
        capturar(QStringLiteral("3-salida"));
        llamar("ponerTextoActual", QStringLiteral("nombre = \"Mike\"\nmuestra(nombr)\n"));
    }, 900});
    pasos.push_back({[=] {
        (*datos)[QStringLiteral("problemas")] = prop("totalProblemas").toInt();
        (*datos)[QStringLiteral("primer_problema")] = prop("primerProblema").toString();
        capturar(QStringLiteral("4-error"));
        llamar("ponerTextoActual", QStringLiteral("nombre = \"Mike\"\nmu"));
        llamar("pedirSugerencias");
    }, 600});
    pasos.push_back({[=] {
        (*datos)[QStringLiteral("sugerencias")] = prop("totalSugerencias").toInt();
        capturar(QStringLiteral("5-sugerencias"));
        llamar("mostrarBloques");
        llamar("cargarReceta", QStringLiteral("adivina"));
    }, 900});
    pasos.push_back({[=] {
        (*datos)[QStringLiteral("codigo_bloques")] = prop("codigoBloques").toString();
        (*datos)[QStringLiteral("bloques_lienzo")] = prop("totalLienzo").toInt();
        capturar(QStringLiteral("6-bloques"));
        llamar("probarBloques");
    }, 500});
    pasos.push_back({[=] {
        (*datos)[QStringLiteral("bloques_a_mano")] = prop("codigoBloques").toString();
        llamar("abrirGuia", QStringLiteral("si"));
    }, 800});
    pasos.push_back({[=] {
        (*datos)[QStringLiteral("guia")] = prop("tituloGuia").toString();
        capturar(QStringLiteral("7-guia"));
        llamar("abrirArchivo", carpeta + QStringLiteral("/hola.py"));
    }, 800});
    pasos.push_back({[=] {
        (*datos)[QStringLiteral("lenguaje_py")] = prop("lenguajeActual").toString();
        capturar(QStringLiteral("8-python"));
        (*datos)[QStringLiteral("errores")] = QJsonArray::fromStringList(errores);
        (*datos)[QStringLiteral("vmhwm")] = memoria("VmHWM");
        (*datos)[QStringLiteral("rss")] = memoria("VmRSS");
        std::printf("DATOS%s\n", QJsonDocument(*datos).toJson(QJsonDocument::Compact).constData());
        std::fflush(stdout);
        // exit y no quit: quit le pregunta a la ventana, y con archivos sin guardar la ventana dice que no.
        QCoreApplication::exit(0);
    }, 0});
    int espera = 1200;
    for (auto &[paso, despues] : pasos) {
        QTimer::singleShot(espera, &app, paso);
        espera += despues;
    }
}

} // namespace

int vortex_codify_correr(rust::Str qml, rust::Str abrir, rust::Str datos, bool prueba, bool bloques)
{
    // Antes de crear la app: el resaltado de Vex del repo y lo que hay que abrir.
    if (datos.size() > 0) {
        QByteArray actuales = qgetenv("XDG_DATA_DIRS");
        if (actuales.isEmpty())
            actuales = "/usr/local/share:/usr/share";
        qputenv("XDG_DATA_DIRS", de(datos).toUtf8() + ':' + actuales);
    }
    qputenv("VORTEX_CODIFY_ABRIR", de(abrir).toUtf8());

    static int argc = 1;
    static char nombre[] = "vortex-codify";
    static char *argv[] = {nombre, nullptr};
    QGuiApplication app(argc, argv);
    const QString ruta_qml = de(qml);
    QGuiApplication::setApplicationName(QStringLiteral("vortex-codify"));
    QGuiApplication::setApplicationDisplayName(QStringLiteral("Vortex Codify"));
    QGuiApplication::setOrganizationName(QStringLiteral("Vortexine's"));
    QGuiApplication::setDesktopFileName(QStringLiteral("vortex-codify"));
    QGuiApplication::setWindowIcon(QIcon::fromTheme(QStringLiteral("vortex-codify"),
                                                    QIcon(QFileInfo(ruta_qml).absolutePath() + QStringLiteral("/logo.svg"))));
    QFont fuente(QStringLiteral("Inter"));
    fuente.setFamilies({QStringLiteral("Inter"), QStringLiteral("Adwaita Sans"), QStringLiteral("Noto Sans")});
    fuente.setPixelSize(13);
    QGuiApplication::setFont(fuente);
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    QQmlApplicationEngine motor;
    QStringList errores;
    QObject::connect(&motor, &QQmlEngine::warnings, [&](const QList<QQmlError> &ws) {
        for (const auto &w : ws)
            errores << w.toString();
    });
    auto *codify = new Codify();
    codify->setParent(&app);
    motor.rootContext()->setContextProperty(QStringLiteral("codify"), codify);
    motor.rootContext()->setContextProperty(QStringLiteral("modoPrueba"), prueba);
    motor.rootContext()->setContextProperty(QStringLiteral("empezarEnBloques"), bloques);
    motor.load(QUrl::fromLocalFile(ruta_qml));
    if (motor.rootObjects().isEmpty())
        return 1;
    if (prueba)
        recorrer(app, motor.rootObjects().first(), de(abrir), errores);
    return app.exec();
}

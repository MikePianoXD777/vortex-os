// El arranque de vortex-player-rs: lo de `__main__.py` que cxx-qt-lib no trae (setContextProperty, el
// estilo, la fuente) y lo poco de Qt que usa el puente (JSON ↔ QVariant, el portapapeles, el color de una
// portada, los datos medidos). Los QObject `Puente`, `Rep` y `Colores` son de Rust (src/*.rs).
#include "arranque.h"

#include <QtCore/QElapsedTimer>
#include <QtCore/QFile>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QThread>
#include <QtCore/QTimer>
#include <QtCore/QUrl>
#include <QtGui/QClipboard>
#include <QtNetwork/QTcpSocket>
#include <QtGui/QColor>
#include <QtGui/QFont>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QImage>
#include <QtNetwork/QNetworkInformation>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlContext>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <QtQuickControls2/QQuickStyle>
#include <algorithm>
#include <cstdio>
#include <functional>
#include <utility>

// Encabezados que genera cxx-qt-build (ruta «<crate>/src/<archivo>.cxxqt.h»).
#include "vortex-player-qt/src/colores.cxxqt.h"
#include "vortex-player-qt/src/puente.cxxqt.h"
#include "vortex-player-qt/src/rep.cxxqt.h"

QVariant json_a_variante(rust::Str texto)
{
    const QByteArray cuerpo = "[" + QByteArray(texto.data(), static_cast<qsizetype>(texto.size())) + "]";
    const auto doc = QJsonDocument::fromJson(cuerpo);
    if (!doc.isArray() || doc.array().isEmpty())
        return {};
    return doc.array().at(0).toVariant();
}

rust::String variante_a_json(const QVariant &valor)
{
    const QByteArray j = QJsonDocument(QJsonArray{QJsonValue::fromVariant(valor)}).toJson(QJsonDocument::Compact);
    const QByteArray sin = j.mid(1, j.size() - 2); // «[valor]» → «valor»
    return rust::String(sin.constData(), static_cast<std::size_t>(sin.size()));
}

void copiar_texto(rust::Str texto)
{
    if (auto *p = QGuiApplication::clipboard())
        p->setText(QString::fromUtf8(texto.data(), static_cast<qsizetype>(texto.size())));
}

// El promedio de los pixeles con más color de la portada, oscurecido para que se lea el texto (colorDe de
// puente.py, igual).
rust::String color_de_imagen(rust::Str archivo)
{
    QImage img(QString::fromUtf8(archivo.data(), static_cast<qsizetype>(archivo.size())));
    if (img.isNull())
        return rust::String();
    img = img.scaled(24, 24);
    double r = 0, g = 0, b = 0, peso = 0;
    for (int x = 0; x < img.width(); ++x)
        for (int y = 0; y < img.height(); ++y) {
            const QColor c = img.pixelColor(x, y);
            const double w = 0.05 + c.hsvSaturationF() * c.hsvSaturationF() * c.valueF();
            r += c.redF() * w;
            g += c.greenF() * w;
            b += c.blueF() * w;
            peso += w;
        }
    const QColor c = QColor::fromRgbF(float(r / peso), float(g / peso), float(b / peso));
    const float h = c.hsvHueF(), sat = std::min(0.75f, c.hsvSaturationF() * 1.2f),
                v = std::min(0.45f, std::max(0.28f, c.valueF()));
    const QByteArray nombre = QColor::fromHsvF(std::max(0.0f, h), sat, v).name().toUtf8();
    return rust::String(nombre.constData(), static_cast<std::size_t>(nombre.size()));
}

bool datos_medidos()
{
    static bool cargado = QNetworkInformation::loadDefaultBackend();
    (void)cargado;
    auto *i = QNetworkInformation::instance();
    return i && i->supports(QNetworkInformation::Feature::Metered) && i->isMetered();
}

void salir_de_la_app()
{
    QMetaObject::invokeMethod(qApp, "quit", Qt::QueuedConnection);
}

// --- modo de pruebas (lo de pruebas/test_interfaz.py) ---

static bool esperar(const std::function<bool()> &condicion, int ms = 15000)
{
    QElapsedTimer t;
    t.start();
    while (t.elapsed() < ms) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
        if (condicion())
            return true;
        QThread::msleep(20);
    }
    return condicion();
}

static void dormir(int ms)
{
    esperar([] { return false; }, ms);
}

static QJsonArray titulos(QObject *vp)
{
    QJsonArray a;
    for (const auto &c : vp->property("canciones").toList())
        a.append(c.toMap().value("titulo").toString());
    return a;
}

template <typename... Args> static void llamar(QObject *o, const char *metodo, Args &&...args)
{
    QMetaObject::invokeMethod(o, metodo, Qt::DirectConnection, std::forward<Args>(args)...);
}

static void prueba(QGuiApplication &app, QQmlApplicationEngine &motor, QObject *vp, QObject *rep,
                   const QStringList &errores)
{
    auto *v = qobject_cast<QQuickWindow *>(motor.rootObjects().first());
    QJsonObject d;
    d["escaneo"] = esperar([&] { return vp->property("canciones").toList().size() == 3; });
    // VORTEX_PLAYER_WRAPPED fuerza Tu 2026 al arrancar: se abre solo; se cierra para seguir con lo demás
    if (!qEnvironmentVariable("VORTEX_PLAYER_WRAPPED").isEmpty()) {
        d["wrapped_forzado_abre"] = esperar([&] { return v->property("wrappedAbierto").toBool(); }, 4000);
        v->setProperty("wrappedAbierto", false);
    }
    d["totales"] = QJsonObject::fromVariantMap(vp->property("totales").toMap());
    d["canciones"] = titulos(vp);
    QJsonArray etiquetas;
    for (const auto &c : vp->property("canciones").toList())
        etiquetas.append(c.toMap().value("etiqueta").toString());
    d["etiquetas"] = etiquetas;

    // ❤️
    const QString ruta = vp->property("canciones").toList().value(0).toMap().value("ruta").toString();
    bool antes = true, despues = false;
    QMetaObject::invokeMethod(vp, "leGusta", Qt::DirectConnection, Q_RETURN_ARG(bool, antes), Q_ARG(QString, ruta),
                              Q_ARG(int, 0));
    const int version = vp->property("versionGustos").toInt();
    llamar(vp, "alternarMeGusta", Q_ARG(QString, ruta));
    QMetaObject::invokeMethod(vp, "leGusta", Qt::DirectConnection, Q_RETURN_ARG(bool, despues), Q_ARG(QString, ruta),
                              Q_ARG(int, 0));
    d["me_gusta"] = QJsonArray{antes, despues, vp->property("versionGustos").toInt() > version};

    llamar(vp, "ordenar", Q_ARG(QString, QStringLiteral("calidad")));
    d["por_calidad"] = titulos(vp);

    // tocar, la cola, siguiente, pausa y repetir
    llamar(vp, "tocar", Q_ARG(int, 0));
    esperar([&] { return rep->property("posicion").toDouble() > 0.3; }, 8000);
    d["sonando"] = rep->property("cancion").toMap().value("titulo").toString();
    d["avanza"] = rep->property("posicion").toDouble() > 0.3;
    d["cola"] = QJsonArray{rep->property("colaRestantes").toInt(), rep->property("colaSiguientes").toList().size()};
    v->setProperty("pagina", QStringLiteral("cola"));
    dormir(200);
    llamar(rep, "siguiente");
    esperar([&] { return rep->property("cancion").toMap().value("titulo").toString() != d["sonando"].toString(); }, 5000);
    d["siguiente"] = rep->property("cancion").toMap().value("titulo").toString();
    dormir(500);
    llamar(rep, "alternar");
    esperar([&] { return rep->property("pausado").toBool(); }, 5000);
    d["pausado"] = rep->property("pausado").toBool();
    llamar(rep, "alternarRepetir");
    llamar(rep, "alternarRepetir");
    dormir(100);
    d["repetir"] = rep->property("repetir").toString();

    // playlists
    int pid = -1;
    QMetaObject::invokeMethod(vp, "crearPlaylist", Qt::DirectConnection, Q_RETURN_ARG(int, pid),
                              Q_ARG(QString, QStringLiteral("Para correr")));
    llamar(vp, "agregarAPlaylist", Q_ARG(int, pid),
           Q_ARG(QString, vp->property("canciones").toList().value(2).toMap().value("ruta").toString()));
    llamar(vp, "verPlaylist", Q_ARG(int, pid));
    d["playlist"] = titulos(vp);
    QJsonArray nombres;
    for (const auto &p : vp->property("playlists").toList())
        nombres.append(p.toMap().value("nombre").toString());
    d["playlists"] = nombres;
    llamar(vp, "buscarParaPlaylist", Q_ARG(int, pid), Q_ARG(QString, QString()));
    d["para_agregar"] = vp->property("paraAgregar").toList().size();
    llamar(vp, "verPlaylist", Q_ARG(int, -1));

    // todas las páginas cargan sin errores; con VORTEX_PLAYER_CAPTURAS=<carpeta>, de cada una se guarda un PNG
    // (inicio primero, con la canción ya sonando para ver el fondo con la portada)
    const QString carpetaCapturas = qEnvironmentVariable("VORTEX_PLAYER_CAPTURAS");
    if (!carpetaCapturas.isEmpty()) {
        v->resize(1240, 800);
        v->setProperty("pagina", QStringLiteral("inicio"));
        dormir(1800);
        v->grabWindow().save(carpetaCapturas + QStringLiteral("/inicio.png"));
    }
    for (const char *p : {"agregar", "ecualizador", "ajustes", "letra", "cola", "canciones"}) {
        v->setProperty("pagina", QString::fromLatin1(p));
        dormir(250);
        if (!carpetaCapturas.isEmpty()) {
            dormir(900);
            v->grabWindow().save(carpetaCapturas + QLatin1Char('/') + QString::fromLatin1(p) + QStringLiteral(".png"));
        }
    }
    if (!carpetaCapturas.isEmpty()) {   // y con el fondo con la portada apagado
        llamar(vp, "ponerFondoPortada", Q_ARG(bool, false));
        v->setProperty("pagina", QStringLiteral("inicio"));
        dormir(1200);
        v->grabWindow().save(carpetaCapturas + QStringLiteral("/inicio-solido.png"));
        llamar(vp, "ponerFondoPortada", Q_ARG(bool, true));
    }
    // --- las mejoras: Inicio, artista, álbum, atrás, aleatorio inteligente, biblioteca, letra, Tu 2026, remoto ---
    QJsonObject n;
    auto foto = [&](const QString &nombre) {
        if (carpetaCapturas.isEmpty())
            return;
        dormir(900);
        v->grabWindow().save(carpetaCapturas + QLatin1Char('/') + nombre + QStringLiteral(".png"));
    };
    auto mapa = [](QObject *o, const char *prop) { return o->property(prop).toMap(); };
    // llama a una función de QML de la ventana (cada una con su número exacto de argumentos)
    auto invocar = [&](const char *metodo, const QVariantList &a = {}) {
        switch (a.size()) {
        case 0:
            QMetaObject::invokeMethod(v, metodo, Qt::DirectConnection);
            break;
        case 2:
            QMetaObject::invokeMethod(v, metodo, Qt::DirectConnection, Q_ARG(QVariant, a[0]), Q_ARG(QVariant, a[1]));
            break;
        default:
            QMetaObject::invokeMethod(v, metodo, Qt::DirectConnection, Q_ARG(QVariant, a[0]), Q_ARG(QVariant, a[1]),
                                      Q_ARG(QVariant, a[2]));
        }
    };

    // Inicio: lo reciente, tus artistas, lo más escuchado y el saludo con tu nombre
    llamar(vp, "probarSembrar");
    llamar(vp, "refrescarInicio");
    dormir(300);
    {
        const QVariantMap ini = mapa(vp, "inicio");
        n["inicio_nombre"] = ini.value("nombre").toString();
        n["inicio_recientes"] = ini.value("recientes").toList().size();
        n["inicio_artistas"] = ini.value("artistas").toList().size();
        n["inicio_mas"] = ini.value("masEscuchadas").toList().size();
        n["inicio_wrapped"] = ini.value("wrapped").toMap().value("disponible").toBool();
    }
    v->setProperty("pagina", QStringLiteral("inicio"));
    foto(QStringLiteral("inicio-completo"));

    // artista y álbum (con el catálogo de mentira), con el botón de atrás
    invocar("irArtista", {QStringLiteral("Artista A"), QStringLiteral("UCprueba")});
    esperar([&] { return !mapa(vp, "artista").value("cargando").toBool() && !mapa(vp, "artista").isEmpty(); }, 8000);
    dormir(300);
    {
        const QVariantMap a = mapa(vp, "artista");
        n["artista"] = QJsonArray{a.value("nombre").toString(), a.value("populares").toList().size(),
                                  a.value("tuyas").toList().size(), a.value("albumes").toList().size(),
                                  a.value("cargando").toBool()};
    }
    foto(QStringLiteral("artista"));
    invocar("irAlbum", {QStringLiteral("MPREbprueba"), QStringLiteral("Disco A"), QStringLiteral("Artista A")});
    esperar([&] { return !mapa(vp, "album").value("cargando").toBool() && !mapa(vp, "album").isEmpty(); }, 8000);
    dormir(300);
    {
        const QVariantMap a = mapa(vp, "album");
        n["album"] = QJsonArray{a.value("canciones").toList().size(), a.value("cargando").toBool()};
        n["pagina_album"] = v->property("pagina").toString();
    }
    foto(QStringLiteral("album"));
    invocar("volver");
    n["atras"] = QJsonArray{v->property("pagina").toString(), v->property("pila").toList().size()};
    invocar("volver");
    n["atras2"] = v->property("pagina").toString();

    // aleatorio de tres estados
    QJsonArray modos{rep->property("aleatorioModo").toString()};
    for (int i = 0; i < 3; ++i) {
        llamar(rep, "ciclarAleatorio");
        dormir(250);
        modos.append(rep->property("aleatorioModo").toString());
    }
    n["aleatorio"] = modos;   // no, si, inteligente, no
    llamar(rep, "ciclarAleatorio");
    llamar(rep, "ciclarAleatorio");
    dormir(1200);
    v->setProperty("pagina", QStringLiteral("cola"));
    foto(QStringLiteral("cola-inteligente"));
    n["aleatorio_final"] = rep->property("aleatorioModo").toString();
    llamar(rep, "ciclarAleatorio");
    dormir(200);

    // la biblioteca del lateral: filtros, orden y vista
    v->setProperty("pagina", QStringLiteral("inicio"));
    llamar(vp, "verBiblioteca", Q_ARG(QString, QStringLiteral("artistas")), Q_ARG(QString, QStringLiteral("escuchadas")),
           Q_ARG(QString, QString()));
    dormir(300);
    {
        const QVariantMap b = mapa(vp, "bibliotecaVista");
        n["bib_artistas"] = QJsonArray{b.value("chip").toString(), b.value("orden").toString(),
                                       b.value("items").toList().size(),
                                       b.value("items").toList().value(0).toMap().value("tipo").toString()};
    }
    foto(QStringLiteral("biblioteca-artistas"));
    llamar(vp, "ponerVistaBiblioteca", Q_ARG(QString, QStringLiteral("cuadricula")));
    dormir(300);
    n["bib_vista"] = mapa(vp, "bibliotecaVista").value("vista").toString();
    foto(QStringLiteral("biblioteca-cuadricula"));
    llamar(vp, "ponerVistaBiblioteca", Q_ARG(QString, QStringLiteral("lista")));
    llamar(vp, "verBiblioteca", Q_ARG(QString, QStringLiteral("albumes")), Q_ARG(QString, QStringLiteral("az")),
           Q_ARG(QString, QStringLiteral("disco")));
    dormir(300);
    {
        const QVariantMap b = mapa(vp, "bibliotecaVista");
        n["bib_albumes"] = QJsonArray{b.value("chip").toString(), b.value("orden").toString(),
                                      b.value("items").toList().size(), b.value("vista").toString()};
    }
    llamar(vp, "verBiblioteca", Q_ARG(QString, QStringLiteral("playlists")), Q_ARG(QString, QStringLiteral("recientes")),
           Q_ARG(QString, QString()));
    dormir(200);

    // la letra traducida y la pronunciación
    llamar(vp, "ponerModoLetra", Q_ARG(QString, QStringLiteral("traduccion")));
    llamar(vp, "tocar", Q_ARG(int, 0));
    esperar([&] { return !mapa(vp, "letra").value("lineas").toList().isEmpty(); }, 5000);
    v->setProperty("pagina", QStringLiteral("letra"));
    esperar([&] { return mapa(vp, "letraTrad").value("estado").toString() == QStringLiteral("lista"); }, 5000);
    dormir(400);
    {
        const QVariantMap t = mapa(vp, "letraTrad");
        n["letra"] = QJsonArray{mapa(vp, "letra").value("lineas").toList().size(), t.value("estado").toString(),
                                t.value("hayTraduccion").toBool(), t.value("hayRomaji").toBool(),
                                t.value("traduccion").toList().size()};
    }
    foto(QStringLiteral("letra-traduccion"));
    llamar(vp, "ponerModoLetra", Q_ARG(QString, QStringLiteral("pronunciacion")));
    dormir(300);
    n["letra_modo"] = mapa(vp, "ajustes").value("letra_modo").toString();
    foto(QStringLiteral("letra-pronunciacion"));
    llamar(vp, "ponerModoLetra", Q_ARG(QString, QStringLiteral("original")));

    // Tu 2026
    llamar(vp, "cargarWrapped");
    dormir(200);
    {
        const QVariantMap w = mapa(vp, "wrappedDatos");
        n["wrapped"] = QJsonArray{w.value("anio").toInt(), w.value("minutos").toDouble() > 0,
                                  w.value("topCanciones").toList().size(), w.value("topArtistas").toList().size(),
                                  w.value("mesTop").toInt()};
    }
    v->setProperty("pagina", QStringLiteral("inicio"));
    v->setProperty("wrappedAbierto", true);
    dormir(300);
    QObject *wp = v->findChild<QObject *>(QStringLiteral("paginaWrapped"));
    if (!wp && v->contentItem())
        wp = v->contentItem()->findChild<QObject *>(QStringLiteral("paginaWrapped"));
    n["wrapped_hay_pagina"] = wp != nullptr;
    if (wp) {
        n["wrapped_total"] = wp->property("total").toInt();
        dormir(6500);   // pasa sola en ~6 s
        n["wrapped_auto"] = wp->property("pantalla").toInt();
        for (int i = 0; i < wp->property("total").toInt(); ++i) {
            wp->setProperty("pantalla", i);
            dormir(1700);
            if (!carpetaCapturas.isEmpty())
                v->grabWindow().save(carpetaCapturas + QStringLiteral("/wrapped-") + QString::number(i + 1) +
                                     QStringLiteral(".png"));
        }
        QMetaObject::invokeMethod(wp, "siguiente", Qt::DirectConnection);
        n["wrapped_ultima"] = wp->property("pantalla").toInt();
        QMetaObject::invokeMethod(wp, "cerrar", Qt::DirectConnection);   // lo mismo que Esc
        dormir(200);
        n["wrapped_cerrado"] = !v->property("wrappedAbierto").toBool();
    }
    // «Tocar tu top»
    llamar(vp, "tocarTop");
    dormir(500);
    n["top_origen"] = rep->property("origen").toString();

    // el control desde el cel: enlazar con un código, mandar «alternar»
    {
        const QVariantMap r0 = mapa(vp, "remoto");
        n["remoto_prendido"] = r0.value("prendido").toBool();
        n["remoto_nombre"] = r0.value("nombre").toString();
        const quint16 puerto = quint16(r0.value("puerto").toUInt());
        n["remoto_puerto_ok"] = puerto > 0;
        QTcpSocket cel;
        QByteArray entrada;
        QList<QJsonObject> mensajes;
        auto leer = [&] {
            entrada += cel.readAll();
            int i;
            while ((i = entrada.indexOf('\n')) >= 0) {
                mensajes.append(QJsonDocument::fromJson(entrada.left(i)).object());
                entrada.remove(0, i + 1);
            }
        };
        auto hay = [&](const QString &tipo) {
            leer();
            return std::any_of(mensajes.begin(), mensajes.end(),
                               [&](const QJsonObject &m) { return m.value("t").toString() == tipo; });
        };
        auto mandar = [&](const QJsonObject &m) {
            cel.write(QJsonDocument(m).toJson(QJsonDocument::Compact) + "\n");
            cel.flush();
        };
        cel.connectToHost(QStringLiteral("127.0.0.1"), puerto);
        n["remoto_conecta"] = esperar([&] { return cel.state() == QAbstractSocket::ConnectedState; }, 5000);
        mandar({{"t", "enlazar"}, {"id", "cel-prueba"}, {"nombre", "Cel de prueba"}});
        n["remoto_pide"] = esperar([&] { return !mapa(vp, "remoto").value("pide").toMap().isEmpty(); }, 5000);
        const QString codigo = mapa(vp, "remoto").value("pide").toMap().value("codigo").toString();
        n["remoto_codigo_4"] = codigo.size() == 4;
        v->setProperty("conectarAbierto", false);
        foto(QStringLiteral("aviso-codigo"));
        v->setProperty("conectarAbierto", true);
        foto(QStringLiteral("conectar"));
        mandar({{"t", "codigo"}, {"codigo", codigo}});
        n["remoto_ok"] = esperar([&] { return hay(QStringLiteral("ok")); }, 5000);
        n["remoto_enlazado"] = esperar([&] { return mapa(vp, "remoto").value("aparatos").toList().size() == 1; }, 5000);
        const bool pausado0 = rep->property("pausado").toBool();
        mandar({{"t", "cmd"}, {"c", "alternar"}});
        n["remoto_alterna"] = esperar([&] { return rep->property("pausado").toBool() != pausado0; }, 5000);
        n["remoto_controlador"] = esperar([&] { return !mapa(vp, "remoto").value("controlador").toString().isEmpty(); }, 3000);
        n["remoto_estado"] = esperar([&] { return hay(QStringLiteral("estado")); }, 5000);
        mandar({{"t", "cmd"}, {"c", "aleatorio"}});
        n["remoto_aleatorio"] = esperar([&] { return rep->property("aleatorioModo").toString() != QStringLiteral("no"); }, 5000);
        foto(QStringLiteral("conectar-enlazado"));
        v->setProperty("conectarAbierto", false);
        mandar({{"t", "cmd"}, {"c", "aleatorio"}});
        esperar([&] { return rep->property("aleatorioModo").toString() == QStringLiteral("inteligente"); }, 3000);
        mandar({{"t", "cmd"}, {"c", "aleatorio"}});
        esperar([&] { return rep->property("aleatorioModo").toString() == QStringLiteral("no"); }, 3000);
        cel.disconnectFromHost();
    }
    d["mejoras"] = n;
    v->setProperty("pagina", QStringLiteral("inicio"));

    QString color;
    QMetaObject::invokeMethod(vp, "colorDe", Qt::DirectConnection, Q_RETURN_ARG(QString, color), Q_ARG(QString, ruta));
    d["eq_bandas"] = vp->property("eq").toMap().value("bandas").toList().size();
    d["perfiles"] = vp->property("perfiles").toList().size();
    d["ajustes_navegadores"] = vp->property("ajustes").toMap().value("navegadores").toList().size();

    QFile estado(QStringLiteral("/proc/self/status"));
    if (estado.open(QIODevice::ReadOnly))
        for (const auto &l : QString::fromUtf8(estado.readAll()).split(u'\n'))
            if (l.startsWith(QStringLiteral("VmHWM:")))
                d["vmhwm"] = l.mid(6).trimmed();
    const QString captura = qEnvironmentVariable("VORTEX_PLAYER_CAPTURA");
    if (!captura.isEmpty())
        v->grabWindow().save(captura);
    d["errores"] = QJsonArray::fromStringList(errores);
    std::printf("DATOS%s\n", QJsonDocument(d).toJson(QJsonDocument::Compact).constData());
    std::fflush(stdout);
    app.quit();
}

int vortex_player_correr(rust::Str qml, bool modo_prueba)
{
    static int argc = 1;
    static char nombre[] = "vortex-player";
    static char *argv[] = {nombre, nullptr};
    QQuickStyle::setStyle(QStringLiteral("Basic"));
    QGuiApplication app(argc, argv);
    QGuiApplication::setApplicationName(QStringLiteral("vortex-player"));
    QGuiApplication::setApplicationDisplayName(QStringLiteral("Vortex Player"));
    QGuiApplication::setOrganizationName(QStringLiteral("Vortexine's"));
    QGuiApplication::setDesktopFileName(QStringLiteral("vortex-player"));
    const QString ruta = QString::fromUtf8(qml.data(), static_cast<qsizetype>(qml.size()));
    const QString carpeta = ruta.left(ruta.lastIndexOf(u'/'));
    QGuiApplication::setWindowIcon(
        QIcon::fromTheme(QStringLiteral("vortex-player"), QIcon(carpeta + QStringLiteral("/logo.svg"))));
    QFont fuente(QStringLiteral("Adwaita Sans"));
    fuente.setFamilies({QStringLiteral("Adwaita Sans"), QStringLiteral("Noto Sans")});
    fuente.setPixelSize(14);
    QGuiApplication::setFont(fuente);

    QQmlApplicationEngine motor;
    QStringList errores;
    QObject::connect(&motor, &QQmlEngine::warnings, [&](const QList<QQmlError> &ws) {
        for (const auto &w : ws)
            errores << w.toString();
    });
    // El reproductor primero: el puente lo usa al arrancar.
    auto *rep = new Rep();
    rep->setParent(&app);
    auto *vp = new Puente();
    vp->setParent(&app);
    auto *colores = new Colores();
    colores->setParent(&app);
    motor.rootContext()->setContextProperty(QStringLiteral("vp"), vp);
    motor.rootContext()->setContextProperty(QStringLiteral("rep"), rep);
    motor.rootContext()->setContextProperty(QStringLiteral("colores"), colores);
    motor.load(QUrl::fromLocalFile(ruta));
    if (motor.rootObjects().isEmpty()) {
        for (const auto &e : errores)
            std::fprintf(stderr, "QML: %s\n", e.toUtf8().constData());
        return 1;
    }
    // Al cerrar: la sesión (el segundo exacto), lo que suena a la nube, y mpv.
    QObject::connect(&app, &QCoreApplication::aboutToQuit, vp, [vp] {
        QMetaObject::invokeMethod(vp, "cerrar", Qt::DirectConnection);
    });
    if (modo_prueba)
        QTimer::singleShot(300, &app, [&] { prueba(app, motor, vp, rep, errores); });
    return app.exec();
}

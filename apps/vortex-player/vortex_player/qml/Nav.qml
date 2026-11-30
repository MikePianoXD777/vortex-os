pragma Singleton
// La navegación entre páginas, para que cualquier fila o botón (en el archivo que sea) pueda abrir la página
// de un artista o de un álbum sin conocer la ventana. `Main.qml` escucha estas señales.
import QtQuick

QtObject {
    signal artista(string nombre, string canal)
    signal album(string id, string titulo, string artista)
    signal volver()
    signal conectar()
    signal wrapped()
    signal irA(string pagina)
}

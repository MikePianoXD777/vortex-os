pragma Singleton
import QtQuick

QtObject {
    property int cierres: 0
    function cerrar() { cierres++; }
}

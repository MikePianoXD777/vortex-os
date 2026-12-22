pragma Singleton
import QtQuick
QtObject {
    property var screens: Registro.monitores.map(n => ({ name: n }))
    function execDetached(c) { Registro.comandos = Registro.comandos.concat([c.join(" ")]); }
    function env(n) { return ""; }
}

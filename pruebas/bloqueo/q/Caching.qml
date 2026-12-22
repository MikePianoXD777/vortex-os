pragma Singleton
import QtQuick
QtObject {
    property string serpantinumDir: "/s"
    function getRunDir(n) { return "/run/" + n; }
    function getCacheDir(n) { return "/cache/" + n; }
}

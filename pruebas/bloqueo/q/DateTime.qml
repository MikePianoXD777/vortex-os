pragma Singleton
import QtQuick
QtObject {
    property date now: new Date()
    property bool is12Hour: false
    signal hourChanged()
}

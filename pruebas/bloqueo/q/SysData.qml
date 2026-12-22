pragma Singleton
import QtQuick
QtObject {
    property real cpu: 0
    property real temp: 0
    property real ramPercent: 0
    property real ramGb: 0
    property real netRx: 0
    property real netTx: 0
    property real diskPercent: 0
    property real diskGb: 0
    property real diskTotalGb: 0
    function subscribe() {}
    function unsubscribe() {}
}

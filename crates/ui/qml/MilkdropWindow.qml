import QtQuick
import QtQuick.Window

// The window of Milkdrop's full screen (`MilkdropFull.qml`): opened by `Windows.qml` on the
// big window's screen, which shows it in full screen.
Window {
    id: window

    /** The KlangApp object. */
    property var klang
    /** MilkdropState. */
    property var milk
    signal closeAsked()

    title: "klang Milkdrop"
    color: "black"
    visible: false
    onActiveChanged: klang.setWindowActive(active)
    onClosing: closeAsked()

    MilkdropFull {
        anchors.fill: parent
        app: window.klang
        milk: window.milk
    }
}

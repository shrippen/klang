import QtQuick

// Whether somebody can see the window this stands in: `Window.visibility` alone misses a
// window minimized under Wayland. Without klang's own items (tests) it says yes.
Item {
    id: seen

    /** Asks the window; {exposed}. */
    property var probe: null
    readonly property bool exposed: !probe || probe.exposed

    Component.onCompleted: {
        var maker = Qt.createComponent("ExposureStage.qml")
        if (maker.status === Component.Ready) {
            probe = maker.createObject(seen)
        }
    }
}

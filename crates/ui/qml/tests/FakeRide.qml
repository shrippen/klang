import QtQuick

// Stands in for the 3D ride (LinieStage.qml), which needs Vulkan and the app.
Item {
    required property var view
    readonly property bool ready: false
    readonly property bool failed: false
    readonly property int world: -1
}

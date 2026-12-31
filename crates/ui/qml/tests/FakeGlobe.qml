import QtQuick

// Stands in for the globe (GlobusStage.qml), which needs Vulkan and the app: it notes what
// the page asks of it and says what the test puts under the crosshair and the pointer.
Item {
    required property var view
    readonly property bool ready: true
    readonly property bool failed: false
    property bool moving: false
    property string cross: ""
    property string pointed: ""
    property var calls: []
    property var twins: ({})
    property string zone: ""

    function note(what) { calls = calls.concat([what]) }
    function look(lat, lon, height) { note("look " + lat + " " + lon + " " + height) }
    function eye() { return Qt.vector3d(12, 34, 0.5) }
    function drag(dx, dy) { note("drag") }
    function glide(vx, vy) { note("glide") }
    function zoom(factor) { note(factor < 1 ? "nearer" : "farther") }
    function fly(id) { note("fly " + id); moving = true }
    function placeAt(x, y, reach) { return pointed }
    function underCross(reach) { return cross }
    function tick() {}
    function twin(id) { return twins[id] || "" }
    function zoneCity() { return zone }

    Component.onCompleted: view.begin(this)
}

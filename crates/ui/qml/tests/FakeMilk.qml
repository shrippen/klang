import QtQuick

// Stands in for Milkdrop's picture (MilkdropStage.qml), which needs Vulkan and the app: it
// shows what it follows, and a preset of its own when asked.
Item {
    required property var view
    readonly property string follow: view.follow
    property int status: 4
    property bool ready: true
    property bool failed: false
    property bool dark: false
    property bool exposed: true
    readonly property int stocked: view.milk.stocked
    /** As MilkdropItem.missing: a preset to follow that is not there. */
    property string missing: ""
    readonly property string gone: "/p/gone.milk"
    // as MilkdropStage passes them on
    readonly property bool live: view.playing
    readonly property string title: view.title
    readonly property bool mute: view.mute
    readonly property bool drawing: live && visible
    property string preset: "/p/first.milk"
    // as MilkdropItem: of the content, the same wherever the file lies
    readonly property string fingerprint: "print of " + preset.replace(/.*\//, "")
    property bool noFavorite: false
    readonly property string presetName: preset.replace(/.*\//, "").replace(/\.milk$/, "")
    /** The wishes it got. */
    property var asked: []

    function take() {
        if (follow === gone) {
            missing = follow
        } else if (follow !== "") {
            preset = follow
        }
    }
    onFollowChanged: take()
    Component.onCompleted: take()

    function next() {
        asked = asked.concat(["next"])
        preset = "/p/next" + asked.length + ".milk"
    }
    function previous() {
        asked = asked.concat(["previous"])
        preset = "/p/previous" + asked.length + ".milk"
    }
}

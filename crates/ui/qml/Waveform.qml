import QtQuick
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// The loudness of the song that plays, as bars; the played part in the accent. A click or a drag
// goes to that place in the song. Its room is always there: without a wave a flat line stands in
// it, the bars grow out of the line, and on a new song the old ones sink into it first.
Item {
    id: wave

    /** The KlangApp object. */
    property var app
    /** The song to draw; "" when none plays. */
    property string songId: ""
    /** Where the song is, in seconds. */
    property real position: 0
    /** The song's length in seconds. */
    property real length: 0
    /** The song plays: a place can be gone to. */
    property bool playable: false
    /** Loads the song's waveform; false where another one beside it does. */
    property bool asks: true

    readonly property var shape: app ? JSON.parse(app.wave) : ({ id: "", points: [] })
    readonly property var points: songId !== "" && shape.id === songId ? shape.points : []
    readonly property bool ready: points.length > 0
    /** Where a hand holds the bars, 0 to 1; -1 when none does. */
    property real scrub: -1
    readonly property real played: scrub >= 0 ? scrub : (length > 0 ? Math.max(0, Math.min(1, position / length)) : 0)

    /** The bars that stand, and the song they are of; the song before while they sink. */
    property var drawn: []
    property string drawnFor: ""
    /** How far they have grown out of the line, 0 to 1. */
    property real grow: 0
    readonly property int soft: !KanteStyle.motion || Kirigami.Units.longDuration === 0 ? 0
        : (KanteStyle.active ? KanteStyle.duration : Kirigami.Units.longDuration)

    function rise(to) {
        rising.stop()
        if (soft === 0 || grow === to) {
            grow = to
            settled()
            return
        }
        rising.to = to
        rising.start()
    }

    // Sunk: the line is free for the bars of the song now.
    function settled() {
        if (grow === 0 && drawn.length > 0 && drawnFor !== songId) {
            drawn = []
            follow()
        }
    }

    function follow() {
        if (drawn.length > 0 && drawnFor !== songId) {
            rise(0)
            return
        }
        // Read from `shape`: `points` and `ready` may not have followed yet. Bars of this song
        // stay, though another load took the app's wave.
        if (songId !== "" && shape.id === songId && shape.points.length > 0) {
            drawn = shape.points
            drawnFor = songId
        }
        rise(drawn.length > 0 ? 1 : 0)
    }
    onPointsChanged: {
        if (complete) {
            follow()
        }
    }

    NumberAnimation {
        id: rising
        target: wave
        property: "grow"
        duration: wave.soft
        easing.type: Easing.InOutQuad
        onFinished: wave.settled()
    }

    implicitHeight: sizes.height
    Accessible.role: Accessible.Slider
    Accessible.name: ready ? Lang.t("Wellenform", "Waveform")
        : songId === "" || failed ? Lang.t("Keine Wellenform", "No waveform")
        : Lang.t("Wellenform lädt", "Loading the waveform")

    /** Its own load failed, and why ("" if nobody knows). */
    property bool failed: false
    property string reason: ""
    property int request: 0
    Connections {
        target: wave.app
        function onLoaded(id, kind, outcome, why) {
            if (id === wave.request) {
                wave.failed = outcome === "failed" || outcome === "empty"
                wave.reason = why
            }
        }
    }

    // Not before the app is set as well.
    property bool complete: false
    // Not for a wave that is there already: a second load would replace the first.
    function ask() {
        if (asks && songId !== "" && app && shape.id !== songId) {
            failed = false
            request = app.loadWave(songId)
        }
    }
    onAsksChanged: {
        if (complete) {
            ask()
        }
    }
    onSongIdChanged: {
        if (complete) {
            failed = false
            ask()
            follow()
        }
    }
    // A wave that is there already stands at once.
    Component.onCompleted: {
        complete = true
        if (ready) {
            drawn = points
            drawnFor = songId
            grow = 1
        }
        ask()
    }

    QtObject {
        id: sizes
        readonly property real height: KanteStyle.unit(44)
        readonly property real gap: 1
        // Never thinner than a line: silence still shows.
        readonly property real least: 2
    }

    // One row of bars; drawn twice, muted and, clipped to the played part, in the accent.
    component Bars: Item {
        property color tint
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: wave.width
        // Scaled as a whole: no bar is worked out anew while they grow.
        transform: Scale { origin.y: wave.height / 2; yScale: wave.grow }
        Repeater {
            objectName: "barRepeater"
            model: wave.drawn
            Rectangle {
                required property int index
                required property var modelData
                readonly property real slot: wave.width / wave.drawn.length
                x: index * slot
                width: Math.max(1, slot - sizes.gap)
                height: Math.max(sizes.least, modelData * wave.height)
                y: (wave.height - height) / 2
                color: tint
            }
        }
    }

    Rectangle {
        objectName: "flat"
        visible: wave.grow < 1
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: sizes.least
        color: KanteStyle.mutedTextColor
        opacity: KanteStyle.dimOpacity
    }

    Bars {
        objectName: "bars"
        tint: KanteStyle.mutedTextColor
        opacity: KanteStyle.dimOpacity
    }
    Item {
        objectName: "played"
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: wave.drawnFor === wave.songId ? wave.width * wave.played : 0
        clip: true
        Bars { tint: KanteStyle.accentColor }
    }

    MouseArea {
        id: area
        objectName: "wave"
        anchors.fill: parent
        enabled: wave.playable && wave.length > 0
        function at(x) { return Math.max(0, Math.min(1, x / width)) }
        onPressed: function (mouse) { wave.scrub = at(mouse.x) }
        onPositionChanged: function (mouse) { wave.scrub = at(mouse.x) }
        onReleased: function (mouse) {
            wave.app.seek(at(mouse.x) * wave.length)
            wave.scrub = -1
        }
        onCanceled: wave.scrub = -1
    }
}

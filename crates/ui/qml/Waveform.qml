import QtQuick
import Kante
import "lang.js" as Lang

// The loudness of the song that plays, as bars; the played part in the accent. A click or a drag
// goes to that place in the song. Shows nothing while the waveform loads or if there is none:
// the seek slider under it does the job then.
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

    implicitHeight: ready ? sizes.height : 0
    visible: ready
    Accessible.role: Accessible.Slider
    Accessible.name: Lang.t("Wellenform", "Waveform")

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
            ask()
        }
    }
    Component.onCompleted: {
        complete = true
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
        Repeater {
            objectName: "barRepeater"
            model: wave.points
            Rectangle {
                required property int index
                required property var modelData
                readonly property real slot: wave.width / wave.points.length
                x: index * slot
                width: Math.max(1, slot - sizes.gap)
                height: Math.max(sizes.least, modelData * wave.height)
                y: (wave.height - height) / 2
                color: tint
            }
        }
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
        width: wave.width * wave.played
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

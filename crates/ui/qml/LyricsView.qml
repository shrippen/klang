import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// The words of a song. Timed ones follow it, the line sung now lit and in the middle; a tap on
// a line goes there. Words without times are there to be read.
Item {
    id: view

    /** The KlangApp object. */
    property var app
    property string songId: ""
    /** Where the song is, in seconds. */
    property real position: 0
    /** The song plays: a line can be gone to. */
    property bool playable: false

    readonly property var words: app ? JSON.parse(app.lyrics) : ({ id: "", lines: [] })
    readonly property var lines: load.phase === "ok" && words.id === songId ? words.lines : []
    readonly property bool timed: lines.length > 0 && lines[0].at !== null
    /** The line sung now; -1 before the first, and without times. */
    readonly property int current: timed ? lineAt(position) : -1

    /** A tap that no line takes: no words, or words without times. */
    signal tapped()
    readonly property bool untimed: load.phase === "empty" || (lines.length > 0 && !timed)

    function lineAt(seconds) {
        var after = lines.findIndex(function (line) { return line.at > seconds })
        return (after < 0 ? lines.length : after) - 1
    }

    // Not before the app is set as well.
    property bool complete: false
    function ask() { load.request = songId !== "" ? app.loadLyrics(songId) : 0 }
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
        readonly property real gap: KanteStyle.unit(6)
        readonly property real fontScale: 1.25
        // How long the words stay where the person moved them.
        readonly property int holdMs: 4000
    }

    // The view glides to the line sung now, unless the person has just moved it.
    function follow() {
        // Before the first line begins, that one.
        var line = timed ? rows.itemAt(Math.max(0, current)) : null
        if (!line || list.held) {
            return
        }
        var middle = line.y + line.height / 2 - list.height / 2
        glide.to = Math.max(0, Math.min(middle, list.contentHeight - list.height))
        glide.restart()
    }
    onCurrentChanged: follow()

    // Not a ListView: that knows the places of its visible lines only, and comes back to the
    // line sung now not before the next one begins.
    Flickable {
        id: list
        objectName: "lines"
        anchors.fill: parent
        clip: true
        contentHeight: column.height

        // On the view, not on its content: that is empty without words.
        TapHandler {
            parent: list
            enabled: view.untimed
            onTapped: view.tapped()
        }
        onHeightChanged: Qt.callLater(view.follow)
        onContentHeightChanged: Qt.callLater(view.follow)

        // The person has moved the words: they stay there until a while after the last touch.
        property bool held: false
        function holdOn() {
            held = true
            glide.stop()
            hold.restart()
        }
        onDraggingChanged: holdOn()
        Timer {
            id: hold
            interval: sizes.holdMs
            onTriggered: {
                if (list.dragging || bar.pressed) {
                    restart()
                    return
                }
                list.held = false
                view.follow()
            }
        }
        NumberAnimation {
            id: glide
            target: list
            property: "contentY"
            duration: KanteStyle.durationSlow
            easing.type: Easing.InOutQuad
        }
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {
            id: bar
            onPressedChanged: list.holdOn()
        }
        Kirigami.WheelHandler {
            id: wheelHandler
            target: list
            onWheel: list.holdOn()
        }

        activeFocusOnTab: true
        Accessible.role: Accessible.List
        Accessible.name: Lang.t("Songtext", "Lyrics")
        Keys.onUpPressed: {
            holdOn()
            wheelHandler.scrollUp()
        }
        Keys.onDownPressed: {
            holdOn()
            wheelHandler.scrollDown()
        }

        Column {
            id: column
            width: list.width
            Repeater {
                id: rows
                model: view.lines
                // A new text begins at its top.
                onModelChanged: {
                    glide.stop()
                    list.contentY = 0
                }
                delegate: Line {}
            }
        }
    }
    component Line: QQC2.AbstractButton {
        id: line
        required property int index
        required property var modelData
        readonly property bool sung: index === view.current

        objectName: "line"
        width: list.width
        padding: sizes.gap
        rightPadding: bar.width + sizes.gap
        focusPolicy: Qt.NoFocus
        enabled: view.timed && view.playable
        // Nobody sings for a while, or a gap between verses.
        text: modelData.text.trim() !== "" ? modelData.text : (view.timed ? "♪" : " ")
        onClicked: view.app.seek(modelData.at)
        contentItem: QQC2.Label {
            text: line.text
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pointSize: Kirigami.Theme.defaultFont.pointSize * sizes.fontScale
            color: line.sung ? KanteStyle.accentTextColor
                : line.hovered || !view.timed ? KanteStyle.textColor : KanteStyle.mutedTextColor
            Behavior on color { ColorAnimation { duration: KanteStyle.duration } }
        }
    }
    Rectangle {
        anchors.fill: parent
        visible: list.activeFocus
        color: "transparent"
        border.width: KanteStyle.borderWidth
        border.color: KanteStyle.focusColor
    }

    LoadState {
        id: load
        app: view.app
        emptyTitle: Lang.t("Kein Songtext", "No lyrics")
        emptyText: Lang.t("Navidrome hat zu diesem Song keinen Text.", "Navidrome has no words for this song.")
    }
}

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Window
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang

// The words of a song. Timed ones follow it, the line sung now lit and in the middle; a tap on
// a line goes there. Words without times are there to be read. Where each word has its time,
// the words light up as they are sung. Under a line its transcription and translation:
//
//   [Transcription] [Translation]
//   Lit words, then| the rest        <- one line, sung up to "|"
//   transcription
//   translation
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

    // Kept by the window, among its other choices of look; without one that can, here.
    property bool showTranslation: !Window.window || Window.window.uiTranslation !== false
    property bool showPronunciation: !Window.window || Window.window.uiPronunciation !== false
    readonly property bool hasTranslation: lines.some(function (l) { return l.also && l.also.translations.length > 0 })
    readonly property bool hasPronunciation: lines.some(function (l) { return l.also && l.also.pronunciation })
    /** The translation shown, of the song's: the system language's, else its first. */
    readonly property string language: {
        var own = Lang.de ? ["de", "deu", "ger"] : ["en", "eng"]
        var all = lines.reduce(function (found, l) { return found.concat(l.also ? l.also.translations : []) }, [])
        var mine = all.find(function (t) { return own.indexOf(t.lang.toLowerCase().split("-")[0]) >= 0 })
        return mine ? mine.lang : (all.length > 0 ? all[0].lang : "")
    }

    function translationOf(line) {
        var found = line.also ? line.also.translations.find(function (t) { return t.lang === view.language }) : null
        return found ? found.text : ""
    }

    function keep(name, shown) {
        var window = view.Window.window
        if (window && window[name] !== undefined) {
            window[name] = shown
            return true
        }
        return false
    }

    // From `from` to `to` by `share` (0..1).
    function blend(from, to, share) {
        function mix(a, b) { return a + (b - a) * share }
        return Qt.rgba(mix(from.r, to.r), mix(from.g, to.g), mix(from.b, to.b), mix(from.a, to.a))
    }

    // Plain words inside the markup of a line with timed words.
    function escaped(text) {
        return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
    }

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
        // Between a line and what stands under it.
        readonly property real alsoGap: KanteStyle.unit(2)
        // The status tells the song's second this often: a word glides from one to the next.
        readonly property int stepMs: 100
        // A word with no end and nothing after it.
        readonly property real wordS: 1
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

    Row {
        id: chips
        visible: view.hasTranslation || view.hasPronunciation
        height: visible ? implicitHeight : 0
        anchors { top: parent.top; left: parent.left; leftMargin: sizes.gap }
        spacing: sizes.gap

        KanteChip {
            objectName: "showPronunciation"
            chipColor: KanteStyle.mutedTextColor
            visible: view.hasPronunciation
            text: Lang.t("Umschrift", "Transcription")
            checkable: true
            choice: true
            checked: view.showPronunciation
            onClicked: {
                if (!view.keep("uiPronunciation", !checked)) {
                    view.showPronunciation = !checked
                }
            }
        }
        KanteChip {
            objectName: "showTranslation"
            chipColor: KanteStyle.mutedTextColor
            visible: view.hasTranslation
            text: Lang.t("Übersetzung", "Translation")
            checkable: true
            choice: true
            checked: view.showTranslation
            onClicked: {
                if (!view.keep("uiTranslation", !checked)) {
                    view.showTranslation = !checked
                }
            }
        }
    }

    // Not a ListView: that knows the places of its visible lines only, and comes back to the
    // line sung now not before the next one begins.
    Flickable {
        id: list
        objectName: "lines"
        anchors { fill: parent; topMargin: chips.visible ? chips.height + sizes.gap : 0 }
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
        Wheel {
            id: wheelHandler
            target: list
            keys: false
            follows: false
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
        Keys.onPressed: function (event) {
            var far = ({ [Qt.Key_PageUp]: -height, [Qt.Key_PageDown]: height,
                         [Qt.Key_Home]: -contentHeight, [Qt.Key_End]: contentHeight })[event.key]
            if (far === undefined) {
                return
            }
            event.accepted = true
            holdOn()
            far < 0 ? wheelHandler.scrollUp(-far) : wheelHandler.scrollDown(far)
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
    component Also: QQC2.Label {
        width: parent.width
        visible: text !== ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: KanteStyle.mutedTextColor
        Accessible.ignored: true
    }
    component Line: QQC2.AbstractButton {
        id: line
        required property int index
        required property var modelData
        readonly property bool sung: index === view.current
        readonly property var words: modelData.words || []
        readonly property string pronunciation:
            view.showPronunciation && modelData.also && modelData.also.pronunciation || ""
        readonly property string translation: view.showTranslation ? view.translationOf(modelData) : ""

        // The second of the song the words are lit up to; it stays when the next line is sung,
        // so that this one fades as it was.
        property real sweep: 0
        Binding on sweep {
            when: line.sung && line.words.length > 0
            value: view.position
            restoreMode: Binding.RestoreNone
        }
        Behavior on sweep { NumberAnimation { duration: KanteStyle.animate ? sizes.stepMs : 0 } }
        property real glow: sung ? 1 : 0
        Behavior on glow { NumberAnimation { duration: KanteStyle.duration } }
        /** How lit each word is, 0..1. */
        readonly property var lit: words.map(function (word, i) { return line.glow * line.done(i) })

        // How much of word `i` is sung: until its end, else the next word, else the next line.
        function done(i) {
            var word = words[i]
            var next = i + 1 < words.length ? words[i + 1] : view.lines[index + 1]
            var end = word.end !== null ? word.end : (next ? next.at : word.at + sizes.wordS)
            if (end <= word.at) {
                return sweep >= word.at ? 1 : 0
            }
            return Math.max(0, Math.min(1, (sweep - word.at) / (end - word.at)))
        }

        objectName: "line"
        width: list.width
        padding: sizes.gap
        rightPadding: bar.width + sizes.gap
        focusPolicy: Qt.NoFocus
        enabled: view.timed && view.playable
        // Nobody sings for a while, or a gap between verses.
        text: modelData.text.trim() !== "" ? modelData.text : (view.timed ? "♪" : " ")
        Accessible.name: [text, pronunciation, translation].filter(function (t) { return t !== "" }).join(", ")
        onClicked: view.app.seek(modelData.at)
        contentItem: Column {
            spacing: sizes.alsoGap
            QQC2.Label {
                id: label
                // The words not yet sung, and the whole line where only it is timed.
                property color base: line.words.length > 0
                    ? (line.hovered ? KanteStyle.textColor : KanteStyle.mutedTextColor)
                    : line.sung ? KanteStyle.accentTextColor
                    : line.hovered || !view.timed ? KanteStyle.textColor : KanteStyle.mutedTextColor
                Behavior on base { ColorAnimation { duration: KanteStyle.duration } }

                // Lit or not, the same markup: nothing moves.
                function marked() {
                    return line.words.map(function (word, i) {
                        var color = view.blend(base, KanteStyle.accentTextColor, line.lit[i])
                        return '<font color="' + color + '">' + view.escaped(word.text) + "</font>"
                    }).join("")
                }

                objectName: "sung"
                width: parent.width
                text: line.words.length > 0 ? marked() : line.text
                textFormat: line.words.length > 0 ? Text.StyledText : Text.PlainText
                wrapMode: Text.Wrap
                font.pointSize: Kirigami.Theme.defaultFont.pointSize * sizes.fontScale
                color: base
                Accessible.ignored: true
            }
            Also {
                objectName: "pronunciation"
                text: line.pronunciation
            }
            Also {
                objectName: "translation"
                text: line.translation
            }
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

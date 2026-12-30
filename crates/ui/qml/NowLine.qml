import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante

// One quiet line saying what is heard: title, artist, and how the next song will follow.
// For modes that do not show the song in their own way.
Column {
    id: line
    /** The player's parsed status. */
    property var status: ({})
    property color ink: KanteStyle.textColor
    /** Lines a long title may take before it is cut. */
    property int titleLines: 1
    /** The title takes the room of all its lines, also when it is short. */
    property bool holdTitleLines: false
    /** False where the page has scrolled the line away: nothing runs there. */
    property bool inSight: true
    spacing: Kirigami.Units.smallSpacing / 2

    readonly property var song: status.song || null

    // A line keeps its font's height: another script's taller letters move nothing below.
    FontMetrics { id: titleLine; font: title.font }
    FontMetrics { id: aboutLine; font: about.font }

    // Not shown: how high all the title's lines are.
    QQC2.Label {
        id: held
        textFormat: Text.PlainText
        visible: false
        text: "M" + "\nM".repeat(line.titleLines - 1)
        font: title.font
    }
    // Too long for its place, title and artist run to and fro (`KanteRunningText`), one at a
    // time. The next song's title does not wait for the turn.
    property bool titleTurn: true
    readonly property string names: run.text + "\n" + about.text
    onNamesChanged: titleTurn = true

    Item {
        id: heading
        objectName: "nowHeading"
        width: line.width
        height: line.holdTitleLines ? held.implicitHeight
            : line.titleLines > 1 && !rolled ? title.implicitHeight : Math.ceil(titleLine.height)

        // Where its lines cut a title of several, it runs in one instead.
        readonly property bool rolled: line.titleLines > 1 && title.truncated && run.moves
        // Cut and still: the whole title is told.
        readonly property bool hint: line.titleLines > 1 && title.truncated && !run.moves && pointer.hovered

        QQC2.ToolTip.text: KanteStyle.tipText(line.song && line.song.title || "")
        QQC2.ToolTip.visible: hint
        HoverHandler { id: pointer }

        QQC2.Label {
            id: title
            textFormat: Text.PlainText
            visible: line.titleLines > 1
            // Still measured while the running line stands in for it.
            opacity: heading.rolled ? 0 : 1
            Accessible.ignored: heading.rolled
            width: parent.width
            height: parent.height
            // Capitals turn ß into SS in Kante's fonts.
            text: line.song ? KanteStyle.caps(line.song.title, font) : ""
            font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
            color: line.ink
            wrapMode: Text.WordWrap
            maximumLineCount: line.titleLines
            elide: Text.ElideRight
        }
        KanteRunningText {
            id: run
            objectName: "nowTitle"
            visible: line.titleLines === 1 || heading.rolled
            // Of the room for two lines it takes the lower one, next to the artist.
            y: heading.height - height
            width: parent.width
            height: Math.ceil(titleLine.height)
            text: title.text
            font: title.font
            color: line.ink
            inSight: line.inSight
            allowed: !about.cut || line.titleTurn
            onRested: line.titleTurn = false
        }
    }
    KanteRunningText {
        id: about
        objectName: "nowAbout"
        width: line.width
        height: Math.ceil(aboutLine.height)
        text: line.song ? [line.song.artist, line.song.album].filter(Boolean).join(" · ") : ""
        color: line.ink
        opacity: KanteStyle.dimOpacity
        inSight: line.inSight
        allowed: !(run.visible && run.cut) || !line.titleTurn
        onRested: line.titleTurn = true
    }
}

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
    spacing: Kirigami.Units.smallSpacing / 2

    readonly property var song: status.song || null

    // A line keeps its font's height: another script's taller letters move nothing below.
    FontMetrics { id: titleLine; font: title.font }
    FontMetrics { id: aboutLine; font: about.font }

    // Not shown: how high all the title's lines are.
    QQC2.Label {
        id: held
        visible: false
        text: "M" + "\nM".repeat(line.titleLines - 1)
        font: title.font
    }
    QQC2.Label {
        id: title
        width: line.width
        height: line.holdTitleLines ? held.implicitHeight : line.titleLines > 1 ? implicitHeight : Math.ceil(titleLine.height)
        // Capitals turn ß into SS in Kante's fonts.
        text: line.song ? KanteStyle.caps(line.song.title, font) : ""
        font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
        color: line.ink
        wrapMode: line.titleLines > 1 ? Text.WordWrap : Text.NoWrap
        maximumLineCount: line.titleLines
        elide: Text.ElideRight
    }
    QQC2.Label {
        id: about
        width: line.width
        height: Math.ceil(aboutLine.height)
        text: line.song ? [line.song.artist, line.song.album].filter(Boolean).join(" · ") : ""
        color: line.ink
        opacity: KanteStyle.dimOpacity
        elide: Text.ElideRight
    }
}

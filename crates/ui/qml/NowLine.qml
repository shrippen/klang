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
    spacing: Kirigami.Units.smallSpacing / 2

    readonly property var song: status.song || null

    QQC2.Label {
        width: line.width
        // Capitals turn ß into SS in Kante's fonts.
        text: line.song ? KanteStyle.caps(line.song.title, font) : ""
        font: KanteStyle.headingFont(Kirigami.Theme.defaultFont.pointSize * 1.4)
        color: line.ink
        wrapMode: line.titleLines > 1 ? Text.WordWrap : Text.NoWrap
        maximumLineCount: line.titleLines
        elide: Text.ElideRight
    }
    QQC2.Label {
        width: line.width
        text: line.song ? line.song.artist + " · " + line.song.album : ""
        color: line.ink
        opacity: KanteStyle.dimOpacity
        elide: Text.ElideRight
    }
}

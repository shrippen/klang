import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "lookback.js" as Back

// What a mode's history lacks of Navidrome's plays, said as "Looking back" says it, and the way
// to the yes where only that is missing: the question first, then the yes.
//
//   HistoryNote { app: page.app; told: page.told; onAgreed: page.reload() }
ColumnLayout {
    id: note

    /** The KlangApp object. */
    property var app
    /** The last `history`: {by, unread}; {} while none is there. */
    property var told: ({})
    /** false: the mode says `words` itself. */
    property bool worded: true
    /** What is missing; "": nothing. */
    readonly property string words: app ? Back.missing(told, app.connection, Lang.de) : ""
    /** The question is out. */
    property bool asking: false
    /** The yes was given: the history is to be loaded anew. */
    signal agreed()

    onToldChanged: asking = false

    spacing: KanteStyle.unit(6)

    QQC2.Label {
        objectName: "historyNote"
        Layout.fillWidth: true
        visible: note.worded && text !== ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font: KanteStyle.smallFont
        text: note.words
    }
    KanteButton {
        objectName: "askPlain"
        Layout.alignment: Qt.AlignHCenter
        visible: note.told.by === "plain" && !note.asking
        text: Lang.t("Anmelden …", "Sign in …")
        onClicked: note.asking = true
    }
    QQC2.Label {
        objectName: "plainAsk"
        Layout.fillWidth: true
        visible: note.asking
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font: KanteStyle.smallFont
        text: note.asking
            ? Back.plainAsk((JSON.parse(note.app.settings).navidrome || {}).url || "", Lang.de) : ""
    }
    KanteButton {
        objectName: "signInAnyway"
        Layout.alignment: Qt.AlignHCenter
        visible: note.asking
        text: Lang.t("Trotzdem anmelden", "Sign in anyway")
        Accessible.description: Lang.t("klang merkt sich das für diesen Server.", "klang remembers this for this server.")
        onClicked: {
            Back.signInAnyway(note.app)
            note.agreed()
        }
    }
}

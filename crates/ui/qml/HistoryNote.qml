import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "lookback.js" as Back

// What a mode's history lacks of Navidrome's plays, in one line as "Looking back" says it, and
// where only the yes is missing a button to the question, asked in a dialog.
//
//   HistoryNote { app: page.app; told: page.told; stage: hall; onAgreed: page.reload() }
RowLayout {
    id: note

    /** The KlangApp object. */
    property var app
    /** The last `history`: {by, unread, rows}; {} while none is there. */
    property var told: ({})
    /** false: the mode says `words` itself; only the button stands here, in the middle. */
    property bool worded: true
    /** What takes the keys once the question is closed. */
    property Item stage
    /** What is missing; "": nothing. */
    readonly property string words: app ? Back.missing(told, app.connection, Lang.de) : ""
    /** The yes was given: the history is to be loaded anew. */
    signal agreed()

    spacing: KanteStyle.unit(8)

    Item {
        visible: !note.worded
        Layout.fillWidth: true
    }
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
        visible: note.told.by === "plain"
        // Hidden, it must not keep the keys.
        enabled: visible
        text: Lang.t("Anmelden …", "Sign in …")
        onClicked: question.open()
    }
    Item {
        visible: !note.worded
        Layout.fillWidth: true
    }

    KanteDialog {
        id: question
        objectName: "plainDialog"
        parent: QQC2.Overlay.overlay
        anchors.centerIn: parent
        modal: true
        focus: true
        title: Lang.t("Nur über http", "Over http only")
        size: KanteDialog.Size.Small
        standardButtons: QQC2.Dialog.Ok | QQC2.Dialog.Cancel
        acceptText: Lang.t("Trotzdem anmelden", "Sign in anyway")
        rejectText: Lang.t("Abbrechen", "Cancel")
        // The keys rest on the way out: no yes to a readable password by accident.
        onOpened: rejectButton().forceActiveFocus(Qt.TabFocusReason)
        // It still takes clicks while it fades: one yes for each opening.
        property bool said: false
        onAboutToShow: said = false
        onClosed: Qt.callLater(note.stage.forceActiveFocus)
        onAccepted: {
            if (said) {
                return
            }
            said = true
            Back.signInAnyway(note.app)
            note.agreed()
        }

        QQC2.Label {
            objectName: "plainAsk"
            width: parent ? parent.width : implicitWidth
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            text: question.visible && note.app
                ? Back.plainAsk((JSON.parse(note.app.settings).navidrome || {}).url || "", Lang.de) : ""
        }
    }
}

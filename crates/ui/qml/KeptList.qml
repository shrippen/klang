import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "commands.js" as Commands
import "comingqueue.js" as Coming
import "radio.js" as Radio
import "kept.js" as Kept

// The stations kept from the globe, in the tab "Sender". A tap or Enter tunes in, on the one
// that is on it pauses or goes on; the star or S drops it. Without the yes to Radio Browser
// they show and do not play.
//
//   KEPT
//   Hafenfunk                ★
//     Nordhafen
//   Leuchtturm               ★
//     Westdorf · No longer exists
Column {
    id: list

    /** The KlangApp object. */
    property var app

    readonly property var rows: app ? JSON.parse(app.kept) : []
    readonly property var status: app ? JSON.parse(app.status) : ({})
    readonly property var air: status.onAir || null
    readonly property bool agreed: !!app && JSON.parse(app.settings)["radio-browser"] === true
    // The row that gets the focus once the one dropped is gone; -1 while the keys are
    // elsewhere and stay there.
    property int refocus: -1
    // What was dropped from there: while it is still listed, nothing was.
    property string dropped: ""

    /** The last row went, and the keys were in the list. */
    signal emptied()

    visible: rows.length > 0
    height: visible ? implicitHeight : 0
    // Apart from the card's edge above and the radios below.
    topPadding: KanteStyle.unit(8)
    bottomPadding: KanteStyle.unit(16)
    spacing: KanteStyle.unit(4)

    function ask() {
        if (!app) {
            return
        }
        app.loadKept()
    }
    function press(row) {
        if (!agreed || row.gone) {
            return
        }
        if (air && Kept.names(row, air.station)) {
            tuning.request = 0
            Commands.playPause(app, Coming.running(status))
            return
        }
        // The list may be older than what is asked: the kept id still means this station.
        tuning.request = app.tuneStation(row.kept)
    }
    // The row that has the focus, itself or on its star.
    function focused() {
        for (var i = 0; i < repeater.count; i++) {
            if (repeater.itemAt(i).activeFocus) {
                return i
            }
        }
        return -1
    }
    function drop(i) {
        var at = focused()
        refocus = at > i ? at - 1 : at
        dropped = rows[i].kept
        app.dropStation(dropped)
    }
    function about(row) {
        return [row.place, row.gone ? Lang.t("Gibt es nicht mehr", "No longer exists") : ""].filter(Boolean).join(" · ")
    }
    function focusRow() {
        var row = repeater.itemAt(Math.min(refocus, repeater.count - 1))
        refocus = -1
        if (row) {
            row.forceActiveFocus()
        } else {
            list.emptied()
        }
    }

    onRowsChanged: {
        if (refocus < 0) {
            return
        }
        // A drop that failed: the keys are not moved by a later change.
        if (Kept.holds(rows, dropped)) {
            refocus = -1
            return
        }
        Qt.callLater(focusRow)
    }
    // Not while the page is made: it asks once, when it is there.
    property bool made: false
    onAgreedChanged: {
        if (made) {
            ask()
        }
    }
    Component.onCompleted: {
        made = true
        ask()
    }

    // The station being tuned: the line under the heading says that it is, or why not.
    LoadState {
        id: tuning
        app: list.app
        display: false
        visible: false
        onFinished: {
            if (tuning.replaced) {
                tuning.request = 0
            }
        }
    }

    KanteSectionLabel {
        x: KanteStyle.unit(16)
        width: parent.width - 2 * x
        textFormat: Text.PlainText
        text: Lang.t("Gemerkt", "Kept")
    }
    Text {
        objectName: "keptNote"
        visible: !list.agreed
        x: KanteStyle.unit(16)
        width: parent.width - 2 * x
        wrapMode: Text.WordWrap
        textFormat: Text.PlainText
        color: KanteStyle.mutedTextColor
        font: KanteStyle.defaultFont
        text: Lang.t("Zum Abspielen braucht klang dein Ja zur Senderliste (im Modus Globus oder in den Einstellungen).",
                     "To play them klang needs your yes to the station list (in the mode Globe or in the settings).")
    }
    QQC2.Label {
        x: KanteStyle.unit(16)
        width: parent.width - 2 * x
        visible: tuning.phase === "failed" || tuning.phase === "loading"
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: tuning.phase === "failed" ? KanteStyle.negativeTextColor : KanteStyle.mutedTextColor
        text: tuning.phase === "loading" ? Lang.t("Sender wird geladen …", "Tuning …")
            : Lang.t("Sender nicht gestartet: %1", "The station did not start: %1").arg(Radio.loadReason(tuning.reason, Lang.de))
    }
    Repeater {
        id: repeater
        model: list.rows

        delegate: KanteListRow {
            id: row
            required property var modelData
            required property int index

            objectName: "kept" + index
            x: KanteStyle.unit(8)
            width: list.width - 2 * x
            text: modelData.name
            subtitle: list.about(modelData)
            selected: !!list.air && Kept.names(modelData, list.air.station)
            density: KanteListRow.Density.Comfortable
            onClicked: list.press(modelData)
            Keys.onEnterPressed: list.press(modelData)
            Keys.onPressed: function (event) {
                var s = Kept.sKey(event)
                if (s === "act") {
                    list.drop(index)
                }
                event.accepted = s !== ""
            }
            Accessible.onPressAction: list.press(modelData)

            trailing: KeepButton {
                kept: true
                // A click leaves the keys where they are.
                focusPolicy: Qt.TabFocus
                onClicked: list.drop(row.index)
            }
        }
    }
}

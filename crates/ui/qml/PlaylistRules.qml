import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "rules.js" as Rules

// The rules of a smart playlist, of a new one or of one that is there. The server fills the
// list by them; rules klang cannot express are not offered to change. Leaving with changes
// not saved asks first (`holds`).
//
//   Name        [                 ]
//   Songs, die  [alle|eine] Bedingungen erfüllen
//   [Feld] [Vergleich] [Wert] [−]
//   [Bedingung hinzufügen]
//   Reihenfolge [ ] [auf|ab]   Höchstens [ ]
//   "Songs: … "                           [Speichern]
Item {
    id: page

    /** The KlangApp object. */
    property var app
    /** "" for a playlist to be made. */
    property string playlistId
    signal back()
    signal saved()

    objectName: "rulesPage"

    property var info: null
    property var genres: []
    property int genreRequest: 0
    property int saveRequest: 0
    property string saveError: ""
    // What the form held when it was loaded or saved.
    property string kept: ""
    // Most songs; 0: all that match.
    property int most: 0
    // Counts up with every change of the rows, which a binding does not see.
    property int revision: 0

    readonly property int year: new Date().getFullYear()
    // The server a sign-in would send the password to readable: asked first; else "".
    readonly property string plain: info !== null && info.plain ? info.plain : ""
    readonly property bool editable: info !== null && info.editable
    readonly property var rules: {
        revision
        var conditions = []
        for (var i = 0; i < rows.count; i++) {
            conditions.push(Rules.ruleOf(rows.get(i)))
        }
        var sort = Rules.SORTS[Math.max(0, sorting.currentIndex)].id
        return { match: matching.currentIndex === 1 ? "any" : "all", conditions: conditions, sort: sort,
                 order: direction.currentIndex === 1 ? "desc" : "asc", limit: most > 0 ? most : null }
    }
    readonly property string form: JSON.stringify([name.text, rules])
    readonly property bool dirty: editable && kept !== "" && form !== kept
    readonly property bool ready: editable && saveRequest === 0 && name.text.trim() !== ""
        && rules.conditions.length > 0 && rules.conditions.every(Rules.complete)
        && (playlistId === "" || dirty)

    QtObject {
        id: sizes
        readonly property real margin: KanteStyle.unit(20)
        readonly property real widest: KanteStyle.unit(720)
        readonly property real choice: KanteStyle.unit(180)
        readonly property int step: 10
    }

    // With changes not saved: asks, calls `go` if they are dropped, and says it holds.
    function holds(go) {
        if (!dirty || saveRequest !== 0) {
            return false
        }
        discard.go = go
        discard.open()
        return true
    }

    function show(found) {
        info = found
        name.text = found.name
        var had = found.rules
        rows.clear()
        var conditions = had ? had.conditions : [null]
        conditions.forEach(function (rule) {
            rows.append(rule ? Rules.rowOf(rule, page.year) : Rules.blankRow("genre", page.year))
        })
        matching.currentIndex = had && had.match === "any" ? 1 : 0
        sorting.currentIndex = had ? Rules.SORTS.indexOf(Rules.named(Rules.SORTS, had.sort)) : 0
        direction.currentIndex = had && had.order === "desc" ? 1 : 0
        most = had && had.limit ? had.limit : 0
        revision++
        kept = form
    }

    function change(index, key, value) {
        rows.setProperty(index, key, value)
        var row = rows.get(index)
        if (key === "op") {
            rows.setProperty(index, "number", Math.max(row.number, Rules.least(row.field, value)))
        }
        revision++
    }

    // Not from within the removed row's own handler.
    function drop(index) {
        Qt.callLater(function () {
            rows.remove(index)
            page.revision++
        })
    }

    function save() {
        saveError = ""
        saveRequest = app.saveRules(playlistId, name.text.trim(), JSON.stringify(rules))
    }

    // The yes is kept and counts for the server named, not for one typed in the settings since.
    function signInAnyway() {
        app.setSetting("navidrome.plain-login", JSON.stringify(plain))
        load.request = app.loadRules(playlistId)
    }

    ListModel { id: rows }

    Component.onCompleted: {
        load.request = app.loadRules(playlistId)
        genreRequest = app.loadGenres()
    }

    Connections {
        target: page.app
        function onLoaded(id, kind, outcome, why) {
            if (id === page.genreRequest && outcome === "ok") {
                page.genres = JSON.parse(page.app.genres).map(function (genre) { return genre.name })
                return
            }
            if (id !== page.saveRequest) {
                return
            }
            page.saveRequest = 0
            if (outcome !== "ok") {
                page.saveError = why
                return
            }
            page.kept = page.form
            page.saved()
        }
    }

    Flickable {
        id: flick
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: column.implicitHeight + 2 * sizes.margin
        flickableDirection: Flickable.VerticalFlick
        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
        Wheel { target: flick }

        ColumnLayout {
            id: column
            x: sizes.margin
            y: sizes.margin
            width: Math.min(flick.width - 2 * sizes.margin, sizes.widest)
            spacing: KanteStyle.unit(12)

            BackButton { onClicked: page.back() }
            KanteHeading {
                Layout.fillWidth: true
                level: 2
                wrapMode: Text.Wrap
                text: page.playlistId === "" ? Lang.t("Neue Playlist nach Regeln", "New playlist by rules")
                                             : Lang.t("Regeln", "Rules")
            }
            QQC2.Label {
                textFormat: Text.PlainText
                objectName: "foreign"
                Layout.fillWidth: true
                visible: page.info !== null && !page.editable && page.plain === ""
                wrapMode: Text.Wrap
                text: Lang.t("Diese Regeln lassen sich hier nicht ändern. klang lässt sie, wie sie sind.",
                             "These rules cannot be changed here. klang leaves them as they are.")
            }

            ColumnLayout {
                objectName: "plain"
                Layout.fillWidth: true
                visible: page.plain !== ""
                spacing: KanteStyle.unit(12)

                QQC2.Label {
                    objectName: "plainText"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    text: Lang.t("Dein Navidrome (%1) ist nur über http erreichbar. Für Regeln muss klang sich dort eigens anmelden und schickt dabei dein Passwort unverschlüsselt. Wer in deinem Netz mitliest, kann es sehen. Mit https im Server geht es verschlüsselt. Das Ja gilt nur für Regeln.",
                                 "Your Navidrome (%1) is reached over http only. Rules need a sign-in of their own, which sends your password unencrypted. Anyone listening in your network can read it. With https on the server it goes encrypted. The yes is for rules only.").arg(page.plain)
                }
                KanteButton {
                    objectName: "signInAnyway"
                    text: Lang.t("Trotzdem anmelden", "Sign in anyway")
                    onClicked: page.signInAnyway()
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: Lang.t("klang merkt sich das für diesen Server.", "klang remembers this for this server.")
                    color: KanteStyle.mutedTextColor
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                visible: page.editable
                spacing: KanteStyle.unit(12)

                KanteTextField {
                    id: name
                    objectName: "rulesName"
                    Layout.fillWidth: true
                    placeholderText: Lang.t("Name", "Name")
                    Accessible.name: placeholderText
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: KanteStyle.unit(8)
                    QQC2.Label {
                        textFormat: Text.PlainText
                        height: KanteStyle.heightMedium
                        verticalAlignment: Text.AlignVCenter
                        text: Lang.t("Songs, für die gilt:", "Songs for which holds:")
                    }
                    KanteSegmented {
                        id: matching
                        objectName: "match"
                        model: [Lang.t("alles", "all"), Lang.t("eines davon", "any of it")]
                    }
                }
                Repeater {
                    model: rows
                    delegate: RuleRow {
                        required property int index
                        required property var model
                        objectName: "rule" + index
                        Layout.fillWidth: true
                        field: model.field
                        op: model.op
                        text: model.text
                        number: model.number
                        end: model.end
                        flag: model.flag
                        genres: page.genres
                        bpm: page.info !== null && page.info.bpm
                        onEdited: function (key, value) { page.change(index, key, value) }
                        onFieldPicked: function (field) {
                            rows.set(index, Rules.blankRow(field, page.year))
                            page.revision++
                        }
                        onRemoved: page.drop(index)
                    }
                }
                KanteButton {
                    objectName: "addCondition"
                    text: Lang.t("Bedingung hinzufügen", "Add condition")
                    onClicked: {
                        rows.append(Rules.blankRow("genre", page.year))
                        page.revision++
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: KanteStyle.unit(8)
                    QQC2.Label {
                        textFormat: Text.PlainText
                        height: KanteStyle.heightMedium
                        verticalAlignment: Text.AlignVCenter
                        text: Lang.t("Reihenfolge", "Order")
                    }
                    KanteComboBox {
                        id: sorting
                        objectName: "sort"
                        width: sizes.choice
                        model: Rules.SORTS.map(Rules.label)
                        Accessible.name: Lang.t("Reihenfolge", "Order")
                    }
                    KanteSegmented {
                        id: direction
                        objectName: "direction"
                        visible: Rules.SORTS[Math.max(0, sorting.currentIndex)].id !== "random"
                        model: [Lang.t("aufsteigend", "ascending"), Lang.t("absteigend", "descending")]
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: KanteStyle.unit(8)
                    QQC2.Label {
                        textFormat: Text.PlainText
                        height: KanteStyle.heightMedium
                        verticalAlignment: Text.AlignVCenter
                        text: Lang.t("Höchstens", "At most")
                    }
                    NumberField {
                        id: limit
                        objectName: "limit"
                        width: sizes.choice
                        from: 0
                        to: Rules.MOST
                        stepSize: sizes.step
                        optional: true
                        given: page.most
                        // The words make room for a number to be typed.
                        format: function (value) {
                            if (value === 0) {
                                return typing ? "" : Lang.t("alle Songs", "all songs")
                            }
                            return String(value)
                        }
                        valueFromText: function (words) { return parseInt(words) || 0 }
                        onPicked: function (now) { page.most = now }
                        Accessible.name: Lang.t("Höchstzahl der Songs", "Most songs")
                    }
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "sentence"
                    Layout.fillWidth: true
                    visible: text !== ""
                    wrapMode: Text.Wrap
                    text: Rules.sentence(page.rules)
                    color: KanteStyle.mutedTextColor
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "saveError"
                    Layout.fillWidth: true
                    visible: text !== ""
                    wrapMode: Text.Wrap
                    text: page.saveError
                    color: KanteStyle.negativeTextColor
                }
                KanteButton {
                    objectName: "save"
                    visible: page.editable
                    enabled: page.ready
                    emphasis: KanteButton.Emphasis.Primary
                    text: Lang.t("Speichern", "Save")
                    onClicked: page.save()
                }
            }
        }
    }

    KanteFocusFollow { flickable: flick }

    LoadState {
        id: load
        app: page.app
        onFinished: function (kind, outcome) {
            if (outcome === "ok") {
                page.show(JSON.parse(page.app.rules))
            }
        }
    }

    KanteDialog {
        id: discard
        objectName: "discard"
        /** What the person wanted to do. */
        property var go: null
        title: Lang.t("Änderungen verwerfen?", "Discard changes?")
        size: KanteDialog.Size.Small
        destructive: true
        standardButtons: QQC2.Dialog.Ok | QQC2.Dialog.Cancel
        acceptText: Lang.t("Verwerfen", "Discard")
        rejectText: Lang.t("Weiter bearbeiten", "Keep editing")
        onAccepted: {
            page.kept = page.form
            go()
        }
        QQC2.Label {
            textFormat: Text.PlainText
            width: parent ? parent.width : implicitWidth
            wrapMode: Text.Wrap
            text: Lang.t("Die Regeln sind noch nicht gespeichert.", "The rules are not saved yet.")
        }
    }
}

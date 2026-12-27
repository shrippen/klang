import QtQuick
import QtQuick.Controls as QQC2
import Kante
import "lang.js" as Lang
import "rules.js" as Rules

// One condition of a smart playlist, read like a sentence: field, comparison, value, remove.
// Its parts go to the next line where the window is narrow.
Flow {
    id: row

    property string field
    property string op
    property string text
    property int number
    property int end
    property bool flag
    /** The genres of the library, to search and pick from. */
    property var genres: []
    /** Whether a rule on the tempo can find songs. */
    property bool bpm: false

    /** A value of the row changed: its name and what it is now. */
    signal edited(string key, var value)
    /** Another field was picked: the row starts anew. */
    signal fieldPicked(string name)
    signal removed()

    readonly property string kind: Rules.kindOf(field)
    readonly property var fields: Rules.FIELDS.filter(function (one) {
        return one.id !== "bpm" || row.bpm || row.field === "bpm"
    })
    readonly property var ops: Rules.named(Rules.FIELDS, field).ops
    // The genre of a rule stays offered though the library no longer lists it.
    readonly property var genreChoices: text === "" || genres.indexOf(text) >= 0 ? genres : [text].concat(genres)
    readonly property bool numeric: kind === Rules.KIND.year || kind === Rules.KIND.stars
        || kind === Rules.KIND.days || kind === Rules.KIND.count || kind === Rules.KIND.bpm

    readonly property bool backwards: op === "range" && end < number

    QtObject {
        id: sizes
        readonly property real choice: KanteStyle.unit(160)
        readonly property real value: KanteStyle.unit(200)
        readonly property real number: KanteStyle.unit(110)
    }

    spacing: KanteStyle.unit(8)

    component Amount: NumberField {
        width: sizes.number
        from: Rules.least(row.field, row.op)
        to: row.kind === Rules.KIND.stars ? Rules.MOST_STARS : Rules.MOST
        // Not the locale's: a year has no thousands separator.
        textFromValue: function (value) { return String(value) }
        valueFromText: function (words) { return parseInt(words) || from }
    }

    KanteComboBox {
        objectName: "field"
        width: sizes.choice
        model: row.fields.map(Rules.label)
        currentIndex: row.fields.indexOf(Rules.named(Rules.FIELDS, row.field))
        onModelChanged: currentIndex = Qt.binding(function () { return row.fields.indexOf(Rules.named(Rules.FIELDS, row.field)) })
        onActivated: function (index) { row.fieldPicked(row.fields[index].id) }
        Accessible.name: Lang.t("Feld", "Field")
    }
    KanteComboBox {
        objectName: "comparison"
        width: sizes.choice
        visible: row.kind !== Rules.KIND.flag
        model: row.ops.map(function (op) { return Rules.label(Rules.OPS[op]) })
        currentIndex: row.ops.indexOf(row.op)
        onModelChanged: currentIndex = Qt.binding(function () { return row.ops.indexOf(row.op) })
        onActivated: function (index) { row.edited("op", row.ops[index]) }
        Accessible.name: Lang.t("Vergleich", "Comparison")
    }
    KanteSearchCombo {
        objectName: "genre"
        width: sizes.value
        height: KanteStyle.heightMedium
        visible: row.kind === Rules.KIND.genre
        model: row.genreChoices
        currentIndex: row.genreChoices.indexOf(row.text)
        allowNew: true
        newText: Lang.t("„%1“ nehmen", "Use “%1”")
        placeholderText: Lang.t("Genre suchen", "Search genres")
        onActivated: function (index) { row.edited("text", row.genreChoices[index]) }
        onNewEntered: function (words) { row.edited("text", words) }
        Accessible.name: Lang.t("Genre", "Genre")
    }
    KanteTextField {
        objectName: "words"
        width: sizes.value
        visible: row.kind === Rules.KIND.text
        text: row.text
        placeholderText: Lang.t("Text", "Text")
        onTextEdited: row.edited("text", text)
        Accessible.name: Lang.t("Wert", "Value")
    }
    KanteComboBox {
        objectName: "yesNo"
        width: sizes.choice
        visible: row.kind === Rules.KIND.flag
        model: [Lang.t("ja", "yes"), Lang.t("nein", "no")]
        currentIndex: row.flag ? 0 : 1
        onActivated: function (index) { row.edited("flag", index === 0) }
        Accessible.name: Lang.t("Favorit", "Favourite")
    }
    Amount {
        objectName: "number"
        visible: row.numeric
        value: row.number
        onValueModified: row.edited("number", value)
        onTyped: function (now) { row.edited("number", now) }
        Accessible.name: Lang.t("Wert", "Value")
    }
    Amount {
        objectName: "end"
        visible: row.op === "range"
        value: row.end
        invalid: row.backwards
        onValueModified: row.edited("end", value)
        onTyped: function (now) { row.edited("end", now) }
        Accessible.name: Lang.t("Bis", "To")
    }
    QQC2.Label {
        objectName: "backwards"
        visible: row.backwards
        height: KanteStyle.heightMedium
        verticalAlignment: Text.AlignVCenter
        text: Lang.t("Das Ende liegt vor dem Anfang.", "The end lies before the start.")
        color: KanteStyle.negativeTextColor
    }
    QQC2.Label {
        visible: row.kind === Rules.KIND.days || row.kind === Rules.KIND.stars
        height: KanteStyle.heightMedium
        verticalAlignment: Text.AlignVCenter
        text: row.kind === Rules.KIND.days ? Lang.t("Tagen", "days") : Lang.t("Sterne", "stars")
    }
    KanteToolButton {
        objectName: "remove"
        height: KanteStyle.heightMedium
        display: QQC2.AbstractButton.IconOnly
        icon.name: "list-remove"
        text: Lang.t("Bedingung entfernen", "Remove condition")
        QQC2.ToolTip.text: text
        QQC2.ToolTip.visible: hovered
        onClicked: row.removed()
    }
}

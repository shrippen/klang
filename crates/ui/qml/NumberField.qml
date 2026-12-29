import QtQuick
import Kante

// A number to type or step. What is typed counts at once: Qt's own spin box waits for Enter,
// and its `live` runs in circles with a text of its own (Qt 6.12).
KanteSpinBox {
    id: number

    /** The number to show. Not `value`: the Plasma style writes that itself. */
    property int given: 0
    /** The number in words; not the locale's: a year has no thousands separator. */
    property var format: function (value) { return String(value) }
    /** Left empty it means 0; else an empty field keeps its number. */
    property bool optional: false
    /** Another number was typed or stepped to. */
    signal picked(int value)

    readonly property bool typing: contentItem !== null && contentItem.activeFocus

    editable: true
    // The wheel scrolls the page; the desktop's style would step the number.
    wheelEnabled: false
    textFromValue: typing ? asTyped : format
    onValueModified: picked(value)
    onValueChanged: write()
    onTextFromValueChanged: write()
    onGivenChanged: show()
    onFromChanged: show()
    onToChanged: show()
    Component.onCompleted: show()

    function show() { value = given }

    // Qt writes the text only when the value changes, not when the field is entered or left.
    function write() {
        var item = number.contentItem
        var words = item ? textFromValue(value, locale) : ""
        if (item && item.text !== words) {
            item.text = words
        }
    }

    // A text that means the number already is left alone: "100" without its 1 is "00", which
    // written anew would leave nothing to put a 2 before.
    function asTyped(value) {
        var item = number.contentItem
        return item.acceptableInput && valueFromText(item.text, locale) === value ? item.text : format(value)
    }

    Connections {
        target: number.contentItem
        ignoreUnknownSignals: true
        function onTextEdited() {
            var item = number.contentItem
            if (item.acceptableInput || (number.optional && item.text === "")) {
                number.picked(number.valueFromText(item.text, number.locale))
            }
        }
    }
}

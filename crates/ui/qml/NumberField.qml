import QtQuick
import Kante

// A number to type or step. What is typed counts at once: Qt's own spin box waits for Enter,
// and its `live` runs in circles with a text of its own (Qt 6.12).
KanteSpinBox {
    id: number

    /** A number was typed; not yet in `value`. */
    signal typed(int value)

    editable: true

    Connections {
        target: number.contentItem
        ignoreUnknownSignals: true
        function onTextEdited() {
            var item = number.contentItem
            if (item.acceptableInput) {
                number.typed(number.valueFromText(item.text, number.locale))
            }
        }
    }
}

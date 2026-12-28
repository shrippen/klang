import QtQuick

// Kirigami before 6.33 keeps the page row's Back and Forward keys on with nowhere to go. A page's
// own Back key (an album in the player) is then ambiguous and neither acts; a mode's Backspace is
// taken. Gives them 6.33's condition.
QtObject {
    /** The window's `pageStack`. */
    required property Item row

    Component.onCompleted: {
        for (var i = 0; i < row.data.length; i++) {
            var key = row.data[i]
            if (String(key).startsWith("QQuickShortcut")) {
                guard(key)
            }
        }
    }

    function guard(key) {
        if (key.sequences[0] === StandardKey.Back) {
            key.enabled = Qt.binding(function () { return row.layers.depth > 1 || row.currentIndex > 0 })
        }
        if (key.sequences[0] === StandardKey.Forward) {
            key.enabled = Qt.binding(function () { return row.currentIndex < row.depth - 1 })
        }
    }
}

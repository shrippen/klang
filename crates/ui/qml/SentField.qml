import QtQuick
import Kante

// A text the service keeps: sends what differs from what it sent last, which may not be
// reported back yet (the key store can take long).
//
//   "" ─ type "x", leave ─▶ sends "x" ─ empty, leave ─▶ sends ""
//
// What is reported while the person types waits: half a word is not replaced.
KanteTextField {
    id: field

    /** The text as reported. */
    property string value
    /** How often file and key store were read: shows `value` anew though it reads as before. */
    property int read: 0

    signal edited(string text)

    property string sent

    function show() {
        var typing = activeFocus && text !== sent
        sent = value
        if (typing || text === value) {
            return
        }
        var wasEmpty = text === ""
        text = value
        // The person saw an empty field: what is typed next takes the place of what came.
        if (activeFocus && wasEmpty) {
            selectAll()
        }
    }

    onValueChanged: show()
    onReadChanged: show()
    onEditingFinished: {
        if (text !== sent) {
            sent = text
            edited(text)
        }
    }
}

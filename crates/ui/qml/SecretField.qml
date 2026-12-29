import QtQuick
import Kante

// A password or token: sends what differs from what it sent last, which may not be reported
// back yet (the key store can take long).
//
//   "" ─ type "x", leave ─▶ sends "x" ─ empty, leave ─▶ sends ""
KanteTextField {
    id: field

    /** The secret as reported. */
    property string value

    signal edited(string text)

    property string sent

    echoMode: TextInput.Password
    text: value
    onValueChanged: sent = value
    onEditingFinished: {
        if (text !== sent) {
            sent = text
            edited(text)
        }
    }
}

import QtQuick
import org.kde.kirigami as Kirigami
import "lang.js" as Lang
import "radio.js" as Radio

// A problem the person can act on (no server, nothing analysed), over the top of the page.
Kirigami.InlineMessage {
    id: message

    /** The KlangApp object. */
    property var app
    readonly property string trouble: app ? app.trouble : ""
    readonly property var air: app && app.status ? JSON.parse(app.status).onAir || null : null

    objectName: "trouble"
    z: 10
    anchors { left: parent.left; right: parent.right; top: parent.top; margins: Kirigami.Units.largeSpacing }
    type: Kirigami.MessageType.Warning
    // What an internet radio's trouble names as its reason is in the person's language.
    text: Radio.told(trouble, Lang.de, air ? air.name : "")
    showCloseButton: true

    // Set, not bound: the close button sets `visible` too, which would end a binding, and no
    // later problem would show.
    visible: false
    onTroubleChanged: visible = trouble !== ""
    // Closed by the person (the page itself still shows): it is seen to, so the same words
    // later are a new problem.
    onVisibleChanged: {
        if (!visible && trouble !== "" && parent && parent.visible) {
            app.trouble = ""
        }
    }
    Component.onCompleted: visible = trouble !== ""
}

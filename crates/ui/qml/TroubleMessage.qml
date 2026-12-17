import QtQuick
import org.kde.kirigami as Kirigami

// A problem the person can act on (no server, nothing analysed), over the top of the page.
Kirigami.InlineMessage {
    id: message

    /** The KlangApp object. */
    property var app
    readonly property string trouble: app ? app.trouble : ""

    objectName: "trouble"
    z: 10
    anchors { left: parent.left; right: parent.right; top: parent.top; margins: Kirigami.Units.largeSpacing }
    type: Kirigami.MessageType.Warning
    text: trouble
    showCloseButton: true

    // Set, not bound: the close button sets `visible` too, which would end a binding, and no
    // later problem would show.
    visible: false
    onTroubleChanged: visible = trouble !== ""
    Component.onCompleted: visible = trouble !== ""
}

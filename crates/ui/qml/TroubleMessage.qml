import QtQuick
import org.kde.kirigami as Kirigami
import "lang.js" as Lang
import "radio.js" as Radio
import "troubles.js" as Troubles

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
    // The player's words where HE-AAC plays without its SBR (`NO_SBR` in runner.rs).
    readonly property string noSbr: "HE-AAC: this system cannot decode it fully, so such music plays "
        + "without its highs, some in mono. Install the full libfdk-aac "
        + "(Fedora: package fdk-aac from RPM Fusion nonfree)."

    // That, and what an internet radio's trouble names as its reason, in the person's language.
    function told(said, german) {
        if (german && said === noSbr) {
            return "HE-AAC: Dieses System kann das nicht vollständig dekodieren, solche Musik klingt ohne "
                + "Höhen, manche in Mono. Abhilfe: die vollständige libfdk-aac "
                + "(Fedora: Paket fdk-aac aus RPM Fusion nonfree)."
        }
        return Radio.told(Troubles.about(said, app ? app.connection : "", german), german, air ? air.name : "")
    }

    // "": nothing to show of it.
    readonly property string words: told(trouble, Lang.de)
    text: words
    showCloseButton: true

    // Set, not bound: the close button sets `visible` too, which would end a binding, and no
    // later problem would show.
    visible: false
    // Closing another message lays bare the file's words again: those do not come back for that.
    property bool closing: false
    onWordsChanged: visible = words !== "" && !closing
    // Said again, shown again: the words of an unwritten file stay the same.
    onTroubleChanged: {
        if (trouble !== "") {
            visible = told(trouble, Lang.de) !== ""
        }
    }
    // Closed by the person (the page itself still shows): it is seen to, so the same words
    // later are a new problem.
    onVisibleChanged: {
        if (!visible && words !== "" && parent && parent.visible) {
            closing = true
            app.trouble = ""
            closing = false
        }
    }
    Component.onCompleted: visible = words !== ""
}

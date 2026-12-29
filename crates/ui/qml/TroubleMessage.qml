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

    // The window's words where the player speaks another protocol (`wired.rs`).
    readonly property string newerPlayer: "klang's player is newer than this window. Close the window and start the newly installed klang, or quit klang from its panel symbol and start it again."
    readonly property string olderPlayer: "klang's player is older than this window and cannot be replaced. Quit klang from its panel symbol, or install klang again."

    // That, and what an internet radio's trouble names as its reason, in the person's language;
    // then what keeps the settings from being saved.
    function told(said, german) {
        var connection = app ? app.connection : ""
        var words = Radio.told(Troubles.reason(said, connection, german), german, air ? air.name : "")
        if (german && said === noSbr) {
            words = "HE-AAC: Dieses System kann das nicht vollständig dekodieren, solche Musik klingt ohne "
                + "Höhen, manche in Mono. Abhilfe: die vollständige libfdk-aac "
                + "(Fedora: Paket fdk-aac aus RPM Fusion nonfree)."
        }
        if (german && said === newerPlayer) {
            words = "Der Player von klang ist neuer als dieses Fenster. Fenster schließen und das neu "
                + "installierte klang starten, oder klang über das Symbol in der Leiste beenden und neu starten."
        }
        if (german && said === olderPlayer) {
            words = "Der Player von klang ist älter als dieses Fenster und lässt sich nicht ersetzen. "
                + "klang über das Symbol in der Leiste beenden, oder klang neu installieren."
        }
        return Troubles.withFile(words, connection, german)
    }

    // "": nothing to show of it.
    readonly property string words: told(trouble, Lang.de)
    text: words
    showCloseButton: true

    // Set, not bound: the close button sets `visible` too, which would end a binding, and no
    // later problem would show. Closing only hides: the trouble stands for who else reads it.
    visible: false
    // Not before all of it is made: half the words would pass for other words.
    property bool made: false
    function show() {
        if (words !== "" && !Troubles.isClosed(words)) {
            Troubles.forget()
        }
        visible = words !== "" && !Troubles.isClosed(words)
    }
    onWordsChanged: {
        if (made) {
            show()
        }
    }
    // Told again, shown again (`KlangApp` says so also of the same words).
    Connections {
        target: message.app
        ignoreUnknownSignals: true
        function onTroubleChanged() {
            Troubles.forget()
            message.visible = message.told(message.app.trouble, Lang.de) !== ""
        }
    }
    // Closed by the person: the page itself still shows.
    onVisibleChanged: {
        if (!visible && words !== "" && parent && parent.visible) {
            Troubles.close(words)
        }
    }
    Component.onCompleted: {
        made = true
        show()
    }
}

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
    // The player says in English that HE-AAC cannot be decoded fully here.
    readonly property bool noSbr: trouble.indexOf("HE-AAC: ") === 0
    // What an internet radio's trouble names as its reason is in the person's language.
    text: noSbr && Lang.de ? "HE-AAC: Die libfdk-aac dieses Systems kann das nicht vollständig, solche Musik "
            + "klingt ohne Höhen, manche in Mono. Abhilfe: die vollständige Bibliothek "
            + "(Fedora: Paket fdk-aac aus RPM Fusion nonfree)."
        : Radio.told(trouble, Lang.de, air ? air.name : "")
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

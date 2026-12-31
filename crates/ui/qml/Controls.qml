import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import Kante
import "lang.js" as Lang
import "commands.js" as Commands

// The buttons of playback: back, play or pause, next; in full also shuffle and repeat.
RowLayout {
    id: controls

    enum Extent {
        Transport,
        Full
    }

    /** The KlangApp object. */
    property var app
    property int extent: Controls.Extent.Transport
    /** A song is heard and not paused. */
    property bool running: false
    /** An internet radio is on: only play and pause. */
    property bool live: false
    /** The next song waits for the bar line: pressed again, it comes at once. */
    property bool waiting: false
    /** What happens at the end: "off", "one" (the song again) or "all" (the queue again). */
    property string repeat: "off"
    /** The next mode in the repeat button's round. */
    readonly property string repeatNext: repeat === "off" ? "all" : (repeat === "all" ? "one" : "off")

    readonly property bool full: extent === Controls.Extent.Full
    readonly property string lang: Lang.t("de", "en")

    spacing: KanteStyle.unit(16)
    // Along time, not along the reading direction.
    LayoutMirroring.enabled: false

    /** The keys go to play or pause. */
    function takeKeys() {
        play.forceActiveFocus(Qt.TabFocusReason)
    }

    component Control: KanteToolButton {
        /** The window's key for it, named in the tooltip. */
        property string key
        display: QQC2.AbstractButton.IconOnly
        icon.width: Kirigami.Units.iconSizes.medium
        icon.height: Kirigami.Units.iconSizes.medium
        implicitWidth: KanteStyle.heightLarge
        implicitHeight: KanteStyle.heightLarge
        QQC2.ToolTip.text: KanteStyle.tipText(key ? text + " (" + key + ")" : text)
        QQC2.ToolTip.visible: hovered
    }

    Control {
        objectName: "shuffle"
        enabled: !controls.live
        visible: controls.full
        icon.name: "media-playlist-shuffle"
        text: Lang.t("Mischen", "Shuffle")
        onClicked: controls.app.shuffle()
    }
    Control {
        objectName: "back"
        enabled: !controls.live
        icon.name: "media-skip-backward"
        text: Lang.t("Zurück", "Back")
        key: Commands.keys("back", controls.lang)
        onClicked: controls.app.back()
    }
    Control {
        id: play
        objectName: "play"
        icon.name: controls.running ? "media-playback-pause" : "media-playback-start"
        text: controls.running ? Lang.t("Pause", "Pause") : Lang.t("Abspielen", "Play")
        key: Commands.keys("toggle", controls.lang)
        onClicked: Commands.playPause(controls.app, controls.running)
    }
    Control {
        objectName: "skip"
        enabled: !controls.live
        icon.name: "media-skip-forward"
        checked: controls.waiting
        text: controls.waiting ? Lang.t("Wartet auf den Takt, nochmal: sofort", "Waiting for the bar, again: at once")
            : Lang.t("Nächster Song", "Next song")
        key: Commands.keys("skip", controls.lang)
        onClicked: controls.app.skip()
    }
    Control {
        objectName: "repeat"
        enabled: !controls.live
        visible: controls.full
        icon.name: controls.repeat === "one" ? "media-repeat-single" : "media-playlist-repeat"
        checked: controls.repeat !== "off"
        text: controls.repeat === "one" ? Lang.t("Song wiederholen", "Repeating the song")
            : (controls.repeat === "all" ? Lang.t("Alles wiederholen", "Repeating all")
            : Lang.t("Nicht wiederholen", "Not repeating"))
        onClicked: controls.app.repeat(controls.repeatNext)
    }
}

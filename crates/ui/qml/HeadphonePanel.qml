import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import Kante
import "headtracking.js" as Tracking
import "lang.js" as Lang

// What one changes of headphones while listening; all else is in the settings.
//
//   Listen on      [Speakers|Headphones]
//   Headtracking                    [on]
//   The camera is on. Your head: ahead.
//   [Front is here]
//   Crossfeed                       [  ]
//   Headphone curve                 [on]
//   Example Studio 400
//
// On speakers all but "Listen on" and the way to the settings are inactive and off; what
// is kept comes back with headphones.
//   [Set up headphones …]
ColumnLayout {
    id: panel

    /** The KlangApp object. */
    property var app
    /** The player's parsed status. */
    property var status: ({})
    signal setUp()

    readonly property var settings: app ? JSON.parse(app.settings) : ({})
    readonly property var dsp: settings.dsp || ({})
    readonly property bool headphones: dsp.hearing === "headphones"
    readonly property var head: Tracking.of(status)
    readonly property bool follows: !!settings.head && settings.head.follow === true
    readonly property bool crossed: !!dsp.crossfeed && dsp.crossfeed !== "off"
    /** The crossfeed switched on again. */
    property string level: "light"
    readonly property var curve: dsp["headphone-curve"] || ({})
    readonly property bool curved: (curve.bands || []).length > 0
    onCrossedChanged: remember()
    Component.onCompleted: remember()

    function remember() {
        if (crossed) {
            level = dsp.crossfeed
        }
    }
    function t(de, en) { return Lang.t(de, en) }
    function set(key, value) { app.setSetting(key, JSON.stringify(value)) }

    spacing: KanteStyle.unit(8)

    KanteSegmented {
        objectName: "panelHearing"
        Accessible.name: panel.t("Hören über", "Listen on")
        model: [panel.t("Lautsprecher", "Speakers"), panel.t("Kopfhörer", "Headphones")]
        currentIndex: panel.headphones ? 1 : 0
        onActivated: function (index) { panel.set("dsp.hearing", index === 1 ? "headphones" : "speakers") }
    }
    Line {
        title: "Headtracking"
        KanteSwitch {
            objectName: "panelFollow"
            Accessible.name: "Headtracking"
            enabled: panel.headphones
            checked: panel.headphones && panel.follows
            onToggled: panel.set("head.follow", checked)
        }
    }
    Note {
        objectName: "panelHead"
        visible: panel.follows && panel.headphones && text !== ""
        text: Tracking.said(panel.head)
    }
    KanteButton {
        objectName: "panelCentre"
        visible: !panel.headphones || Tracking.films(panel.head)
        enabled: panel.headphones && !Tracking.calibrating(panel.head)
        text: panel.t("Vorn ist hier", "Front is here")
        onClicked: panel.app.headWish("front")
    }
    // "Front is here" found no head.
    Note {
        objectName: "panelMiddle"
        visible: panel.headphones && !!panel.head.calibration && panel.head.calibration.step === "unseen"
        text: visible ? Tracking.calibration(panel.head) : ""
    }
    Line {
        title: "Crossfeed"
        KanteSwitch {
            objectName: "panelCrossfeed"
            Accessible.name: "Crossfeed"
            enabled: panel.headphones
            checked: panel.headphones && panel.crossed
            onToggled: panel.set("dsp.crossfeed", checked ? panel.level : "off")
        }
    }
    Note {
        objectName: "panelRoom"
        visible: panel.follows && panel.headphones
        text: panel.t("Beim Headtracking ersetzt der Raum den Crossfeed.", "With headtracking the room takes the place of crossfeed.")
    }
    Line {
        title: panel.t("Kopfhörerkurve", "Headphone curve")
        KanteSwitch {
            objectName: "panelCurve"
            Accessible.name: panel.t("Kopfhörerkurve", "Headphone curve")
            enabled: panel.headphones && panel.curved
            checked: panel.headphones && panel.curved && panel.curve.enabled === true
            // For the device heard, as on the settings page.
            onToggled: panel.app.setSound(panel.settings["sound-of"] ? panel.settings["sound-of"].id : "",
                                          JSON.stringify({ "dsp.headphone-curve.enabled": checked }))
        }
    }
    Note {
        objectName: "panelProfile"
        text: !panel.curved
            ? panel.t("Noch keine: wähle sie in den Einstellungen unter „Kopfhörer“.",
                      "None yet: choose one in the settings under \"Headphones\".")
            : panel.curve.name || panel.t("Profil aus Datei", "Profile from a file")
    }
    KanteButton {
        objectName: "panelSetUp"
        Layout.fillWidth: true
        text: panel.t("Kopfhörer einstellen …", "Set up headphones …")
        onClicked: panel.setUp()
    }

    component Line: RowLayout {
        property alias title: words.text
        Layout.fillWidth: true
        spacing: KanteStyle.unit(12)
        QQC2.Label {
            id: words
            Layout.fillWidth: true
            textFormat: Text.PlainText
        }
    }
    component Note: QQC2.Label {
        Layout.fillWidth: true
        // Its words wrap in the width the controls give the panel, and widen nothing.
        Layout.preferredWidth: 0
        textFormat: Text.PlainText
        wrapMode: Text.WordWrap
        color: KanteStyle.mutedTextColor
        font: KanteStyle.smallFont
    }
}

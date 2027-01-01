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
//   Equalizer · Example Studio 400  [on]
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
            enabled: panel.headphones || panel.follows
            checked: panel.follows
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
        visible: Tracking.films(panel.head)
        enabled: !Tracking.calibrating(panel.head)
        text: panel.t("Vorn ist hier", "Front is here")
        onClicked: panel.app.headWish("front")
    }
    // "Front is here" found no head.
    Note {
        objectName: "panelMiddle"
        visible: !!panel.head.calibration && panel.head.calibration.step === "unseen"
        text: visible ? Tracking.calibration(panel.head) : ""
    }
    Line {
        title: "Crossfeed"
        KanteSwitch {
            objectName: "panelCrossfeed"
            Accessible.name: "Crossfeed"
            enabled: panel.headphones
            checked: panel.crossed
            onToggled: panel.set("dsp.crossfeed", checked ? panel.level : "off")
        }
    }
    Note {
        objectName: "panelRoom"
        visible: panel.follows && panel.headphones
        text: panel.t("Beim Headtracking ersetzt der Raum den Crossfeed.", "With headtracking the room takes the place of crossfeed.")
    }
    Line {
        title: "Equalizer"
        KanteSwitch {
            objectName: "panelEq"
            Accessible.name: "Equalizer"
            checked: !!panel.dsp.eq && panel.dsp.eq.enabled === true
            // For the device heard, as the equalizer's own switch.
            onToggled: panel.app.setSound(panel.settings["sound-of"] ? panel.settings["sound-of"].id : "",
                                          JSON.stringify({ "dsp.eq.enabled": checked }))
        }
    }
    Note {
        objectName: "panelProfile"
        visible: text !== ""
        text: panel.settings["eq-profile"] || ""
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

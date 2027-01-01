import QtQuick
import QtQuick.Layouts
import Kante
import "lang.js" as Lang

// The settings' card "Headphones": whether one listens on them, and all that only they have.
// On speakers the rows stay in sight, inactive, and say why.
KanteSettingGroup {
    id: card

    /** The settings page: it reads and sets. */
    required property var page

    readonly property var hearings: ["speakers", "headphones"]
    readonly property var crossfeeds: ["off", "light", "medium", "strong"]
    readonly property bool headphones: page.get("dsp.hearing", "speakers") === "headphones"
    readonly property var head: page.get("head", ({}))
    readonly property string onlyThem: Lang.t("Nur bei „Hören über: Kopfhörer“.", "Only with \"Listen on: Headphones\".")

    title: Lang.t("Kopfhörer", "Headphones")

    /** Lets go of what the pointer holds: it is not for the new device. */
    function drop() { curve.drop() }

    KanteSettingRow {
        id: hearing
        objectName: "hearingRow"
        Layout.fillWidth: true
        title: card.page.t("Hören über", "Listen on")
        hint: card.headphones && card.page.binauralMissing
            ? card.page.t("Binaurales Hören ist auf diesem Ausgabegerät nicht verfügbar, meist weil es weder mit 44,1 noch mit 48 kHz läuft: Klänge an einem Ort kommen über die Lautsprecher.", "Binaural hearing is not available on this output device, mostly because it runs at neither 44.1 nor 48 kHz: sounds at a place come through the speakers.")
            : card.page.t("Kopfhörer: Klänge an einem Ort kommen binaural von dort, auch von hinten und oben.", "Headphones: sounds at a place come binaurally from there, also from behind and above.")
        KanteSegmented {
            objectName: "hearing"
            Accessible.name: hearing.title
            model: [card.page.t("Lautsprecher", "Speakers"), card.page.t("Kopfhörer", "Headphones")]
            currentIndex: Math.max(0, card.hearings.indexOf(card.page.get("dsp.hearing", "speakers")))
            onActivated: function (index) { card.page.set("dsp.hearing", card.hearings[index]) }
        }
    }
    KanteSettingRow {
        id: crossfeed
        objectName: "crossfeedRow"
        Layout.fillWidth: true
        title: card.page.t("Kopfhörer-Crossfeed", "Headphone crossfeed")
        hint: !card.headphones ? card.onlyThem
            : card.head.follow === true ? card.page.t("Beim Headtracking ersetzt der Raum den Crossfeed.", "With headtracking the room takes the place of crossfeed.")
            : ""
        KanteSegmented {
            objectName: "crossfeed"
            Accessible.name: crossfeed.title
            enabled: card.headphones
            model: [card.page.t("Aus", "Off"), card.page.t("Leicht", "Light"), card.page.t("Mittel", "Medium"), card.page.t("Stark", "Strong")]
            currentIndex: card.headphones ? Math.max(0, card.crossfeeds.indexOf(card.page.get("dsp.crossfeed", "off"))) : 0
            onActivated: function (index) { card.page.set("dsp.crossfeed", card.crossfeeds[index]) }
        }
    }
    HeadphoneCurve {
        id: curve
        objectName: "headphoneCurve"
        Layout.fillWidth: true
        app: card.page.app
        curve: card.page.get("dsp.headphone-curve", ({}))
        limited: card.page.get("dsp.limiter.enabled", true)
        headphones: card.headphones
        device: card.page.soundDevice
        agreed: card.page.get("opra", false)
        onlyThem: card.onlyThem
        onSoundSet: function (device, changes) { card.page.setSound(device, changes) }
    }
    HeadSection {
        objectName: "headSection"
        Layout.fillWidth: true
        app: card.page.app
        headphones: card.headphones
        asked: card.head
        shown: card.page.inSight
        onPicked: function (key, value) { card.page.set(key, value) }
    }
}

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Kante
import "lang.js" as Lang
import "dj.js" as Dj

// The DJ's switch above the queue: how often it brings a guest, and which DJ it is.
//
//   DJ
//   [ Off | Rare | Sometimes | Often ]
//   (Explorer) (Alike) (Same artist) …        while the DJ is on
//   What the chosen one does, in one sentence.
ColumnLayout {
    id: dj

    /** The KlangApp object. */
    property var app
    /** The queue repeats: it takes no guests while it does. */
    property bool repeating: false

    readonly property var settings: app ? JSON.parse(app.settings) : ({})
    readonly property int level: Dj.at(settings)
    readonly property var mode: Dj.mode(settings)
    readonly property bool muse: !!app && app.muse

    spacing: KanteStyle.unit(4)

    KanteSectionLabel { text: "DJ" }
    KanteSegmented {
        id: levels
        objectName: "djLevels"
        Accessible.name: "DJ"
        edgeColor: KanteStyle.dialogColor
        Layout.fillWidth: true
        Layout.maximumWidth: implicitWidth
        model: Dj.LEVELS.map(function (level) { return Lang.t(level.de, level.en) })
        tooltips: Dj.LEVELS.map(function (level) {
            if (level.songs === 0) {
                return Lang.t("Keine Gäste", "No guests")
            }
            return dj.repeating ? Lang.t("Beim Wiederholen kommen keine Gäste", "No guests while repeating")
                : Dj.often(level, dj.mode)
        })
        // A tap sets the index itself. Back to what holds: the service may say no, or be gone.
        onActivated: function (index) {
            Dj.set(dj.app, Dj.LEVELS[index].id)
            currentIndex = dj.level
        }
        Binding on currentIndex {
            value: dj.level
            restoreMode: Binding.RestoreNone
        }
    }

    Flow {
        visible: dj.level > 0
        Layout.fillWidth: true
        spacing: KanteStyle.unit(6)

        Repeater {
            model: Dj.MODES
            delegate: KanteChip {
                id: chip
                required property var modelData
                readonly property bool locked: Dj.locked(modelData, dj.muse)
                objectName: "djMode:" + modelData.id
                text: Lang.t(modelData.de, modelData.en)
                chipColor: KanteStyle.focusColor
                checkable: true
                choice: true
                checked: dj.mode.id === modelData.id
                enabled: !locked
                interactive: !locked
                opacity: locked ? KanteStyle.dimOpacity : 1
                onClicked: Dj.setMode(dj.app, modelData.id)
            }
        }
    }
    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "djSays"
        visible: dj.level > 0
        Layout.fillWidth: true
        wrapMode: Text.WordWrap
        color: KanteStyle.mutedTextColor
        text: Lang.t(dj.mode.saysDe, dj.mode.saysEn)
    }
    QQC2.Label {
        textFormat: Text.PlainText
        objectName: "djLocked"
        visible: dj.level > 0 && !dj.muse
        Layout.fillWidth: true
        wrapMode: Text.WordWrap
        color: KanteStyle.mutedTextColor
        text: Dj.lockedWords()
    }
}

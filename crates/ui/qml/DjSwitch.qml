import QtQuick
import QtQuick.Layouts
import Kante
import "lang.js" as Lang
import "dj.js" as Dj

// The DJ's switch above the queue: how often it brings a guest.
//
//   DJ
//   [ Off | Rare | Sometimes | Often ]
ColumnLayout {
    id: dj

    /** The KlangApp object. */
    property var app
    /** The queue repeats: it takes no guests while it does. */
    property bool repeating: false

    readonly property int level: Dj.at(app ? JSON.parse(app.settings) : ({}))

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
                : Lang.t("Jeder %1. Song ist ein Gast", "A guest every %1 songs").arg(level.songs)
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
}
